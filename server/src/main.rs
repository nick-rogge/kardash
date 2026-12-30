//! The game server. Browsers hold one WebSocket each, ask for the parts of the
//! map they can see, and send what the player wants to do. The server owns the
//! world and decides the result.
mod db;

use axum::{
    Router,
    extract::{State, ws::{Message, WebSocket, WebSocketUpgrade}},
    response::IntoResponse,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use game::{Mode, Out, Rules, TICKS_PER_SECOND, World};
use serde::Deserialize;
use serde_json::json;
use sqlx::sqlite::SqlitePool;
use std::collections::HashMap;
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};
use tower_http::services::{ServeDir, ServeFile};

/// No look-alikes (O/0, I/1), so codes are easy to read out loud.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_CHUNKS_PER_REQUEST: usize = 64;
const MAX_SEED_LETTERS: usize = 40;

/// What a browser can ask for besides the things a world handles (game::Ask).
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Ask {
    Hello { token: String },
    New { seed: String, mode: Mode },
    Open { code: String },
    Chunks { list: Vec<(i32, i32)> },
    Find { item: u8, x: i32, y: i32 },
    Map,
    Leave,
}

/// What goes down one browser's connection.
enum Post { Send(Out), Close }

struct Seat {
    conn: u64,
    post: mpsc::Sender<Post>,
    /// Their connection couldn't keep up and missed something.
    behind: bool,
}

/// A world with people in it.
struct Room { code: String, world: World, seats: HashMap<i64, Seat> }

impl Room {
    /// Delivers whatever the world has to say. Never waits: anyone who falls
    /// behind is sent the whole world again once their connection recovers.
    fn deliver(&mut self) {
        for (id, seat) in &mut self.seats {
            if seat.behind && seat.post.capacity() > QUEUE / 2 {
                seat.behind = false;
                self.world.enter(*id, &self.code);
            }
        }
        for (to, out) in std::mem::take(&mut self.world.mail) {
            for (id, seat) in &mut self.seats {
                if to.is_some_and(|t| t != *id) || seat.behind { continue; }
                let copy = match &out { Out::Text(t) => Out::Text(t.clone()), Out::Bytes(b) => Out::Bytes(b.clone()) };
                if seat.post.try_send(Post::Send(copy)).is_err() { seat.behind = true; }
            }
        }
    }
}

const QUEUE: usize = 2048;
type SharedRoom = Arc<Mutex<Room>>;
struct App {
    db: SqlitePool,
    rules: Rules,
    /// Worlds someone is in. Lock this before a room, never after.
    rooms: Mutex<HashMap<String, SharedRoom>>,
    conns: AtomicU64,
}
type Shared = Arc<App>;

fn setting(name: &str, default: &str) -> String { std::env::var(name).unwrap_or_else(|_| default.into()) }

#[tokio::main]
async fn main() {
    let file = setting("GAME_RULES", "game.json");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("Couldn't read {file}: {e}. Run this from the project folder."));
    let rules = Rules::parse(&text).unwrap_or_else(|e| panic!("{file} has a mistake in it: {e}"));
    let db = db::open(&setting("GAME_DB", "game.db")).await.expect("couldn't open the database");
    let app: Shared = Arc::new(App { db, rules, rooms: Default::default(), conns: AtomicU64::new(0) });

    tokio::spawn(save_loop(app.clone()));

    let site = setting("GAME_SITE", "client/dist");
    let files = ServeDir::new(&site).fallback(ServeFile::new(format!("{site}/index.html")));
    let router = Router::new().route("/ws", get(ws)).fallback_service(files).with_state(app.clone());
    let address = format!("{}:{}", setting("HOST", "127.0.0.1"), setting("PORT", "3000"));
    let listener = tokio::net::TcpListener::bind(&address).await.unwrap_or_else(|e| panic!("Couldn't use {address}: {e}"));
    println!("Server running on http://{address}");
    tokio::select! {
        result = axum::serve(listener, router) => result.unwrap(),
        _ = stop_signal() => {
            println!("Saving...");
            save_all(&app).await;
        }
    }
}

async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).unwrap();
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

// ---- keeping worlds running and saved

/// Runs a world's ticks for as long as anyone is in it.
async fn run_room(app: Shared, room: SharedRoom) {
    let mut tick = tokio::time::interval(Duration::from_millis(1000 / TICKS_PER_SECOND));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        let mut r = room.lock().await;
        if r.seats.is_empty() { return; }
        r.world.step(&app.rules);
        r.deliver();
    }
}

async fn save(app: &App, room: &SharedRoom) -> bool {
    // Copy it out first, so the factory keeps running while the disk is busy.
    let (code, copy) = {
        let mut r = room.lock().await;
        if !r.world.unsaved { return true; }
        r.world.unsaved = false;
        (r.code.clone(), r.world.save())
    };
    if let Err(e) = db::save(&app.db, &code, &copy).await {
        eprintln!("Couldn't save world {code}: {e}");
        room.lock().await.world.unsaved = true;
        return false;
    }
    true
}

async fn save_all(app: &App) {
    // Holding the list means nobody can leave, save and reopen a world halfway through.
    let rooms = app.rooms.lock().await;
    for room in rooms.values() { save(app, room).await; }
}

async fn save_loop(app: Shared) {
    let mut every = tokio::time::interval(Duration::from_secs(5));
    loop {
        every.tick().await;
        save_all(&app).await;
    }
}

// ---- players coming and going

async fn new_world(app: &App, player: i64, seed: &str, mode: Mode) -> Result<String, String> {
    let mut seed: String = seed.trim().chars().take(MAX_SEED_LETTERS).collect();
    if seed.is_empty() { seed = (rand::random::<u32>()).to_string(); }
    let mode = if mode == Mode::Creative { "creative" } else { "story" };
    for _ in 0..20 {
        let code: String = (0..6).map(|_| LETTERS[(rand::random::<u32>() as usize) % LETTERS.len()] as char).collect();
        if db::new_world(&app.db, &code, player, &seed, mode).await.map_err(broken)? { return Ok(code); }
    }
    Err("Couldn't make a world. Try again.".into())
}

fn broken(e: sqlx::Error) -> String {
    eprintln!("Database error: {e}");
    "The server had a problem. Try again in a moment.".into()
}

async fn enter(app: &Shared, player: i64, code: &str, conn: u64, post: mpsc::Sender<Post>) -> Result<SharedRoom, String> {
    let code = code.trim().to_uppercase();
    let row = db::world(&app.db, &code, player).await.map_err(broken)?.ok_or(format!("You don't have a world called {code}."))?;
    let mut rooms = app.rooms.lock().await;
    let (room, first) = match rooms.get(&code) {
        Some(r) => (r.clone(), false),
        None => {
            let save = db::load(&app.db, &code, row.old_map).await.map_err(broken)?;
            let mode = if row.mode == "creative" { Mode::Creative } else { Mode::Story };
            let world = World::new(&app.rules, &row.seed, mode, save);
            let r = Arc::new(Mutex::new(Room { code: code.clone(), world, seats: HashMap::new() }));
            rooms.insert(code.clone(), r.clone());
            (r, true)
        }
    };
    let mut r = room.lock().await;
    // Open in another tab? That one stops and this one carries on.
    if let Some(old) = r.seats.insert(player, Seat { conn, post, behind: false }) {
        let _ = old.post.try_send(Post::Send(Out::Text(json!({ "type": "moved" }).to_string())));
        let _ = old.post.try_send(Post::Close);
    }
    r.world.enter(player, &code);
    r.deliver();
    drop(r);
    if first { tokio::spawn(run_room(app.clone(), room.clone())); }
    Ok(room)
}

async fn leave(app: &App, room: &SharedRoom, player: i64, conn: u64) {
    let mut rooms = app.rooms.lock().await;
    if room.lock().await.seats.get(&player).is_none_or(|s| s.conn != conn) { return; }
    let saved = save(app, room).await;
    let mut r = room.lock().await;
    if r.seats.len() == 1 && !saved { return; } // keep it in memory so saving can be tried again
    r.seats.remove(&player);
    r.world.exit(player);
    if r.seats.is_empty() { rooms.remove(&r.code); }
}

// ---- one browser

async fn ws(upgrade: WebSocketUpgrade, State(app): State<Shared>) -> impl IntoResponse {
    upgrade.max_message_size(512 * 1024).on_upgrade(move |socket| browser(socket, app))
}

async fn browser(socket: WebSocket, app: Shared) {
    let (mut sink, mut stream) = socket.split();
    let (out, mut queue) = mpsc::channel::<Post>(QUEUE);
    let writer = tokio::spawn(async move {
        while let Some(msg) = queue.recv().await {
            let msg = match msg {
                Post::Send(Out::Text(t)) => Message::Text(t.into()),
                Post::Send(Out::Bytes(b)) => Message::Binary(b.into()),
                Post::Close => break,
            };
            if sink.send(msg).await.is_err() { break; }
        }
        let _ = sink.close().await;
    });

    let conn = app.conns.fetch_add(1, Ordering::Relaxed) + 1;
    let mut player = None;
    let mut inside: Option<SharedRoom> = None;
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(ask) = serde_json::from_str::<Ask>(&text) else {
            // Not for the server itself, so it's for the world they're in.
            if let (Some(room), Some(id), Ok(ask)) = (&inside, player, serde_json::from_str::<game::Ask>(&text)) {
                let mut r = room.lock().await;
                if r.seats.get(&id).is_some_and(|s| s.conn == conn) {
                    r.world.handle(&app.rules, id, ask);
                    r.deliver();
                }
            }
            continue;
        };
        if let Err(problem) = answer(&app, ask, conn, &out, &mut player, &mut inside).await {
            if out.send(Post::Send(Out::Text(json!({ "type": "error", "text": problem }).to_string()))).await.is_err() { break; }
        }
    }
    if let (Some(room), Some(id)) = (&inside, player) { leave(&app, room, id, conn).await; }
    drop(out);
    let _ = writer.await;
}

async fn answer(app: &Shared, ask: Ask, conn: u64, out: &mpsc::Sender<Post>, player: &mut Option<i64>, inside: &mut Option<SharedRoom>) -> Result<(), String> {
    let text = |v: serde_json::Value| Post::Send(Out::Text(v.to_string()));
    if let Ask::Hello { token } = &ask {
        if player.is_some() { return Ok(()); }
        if !(16..=64).contains(&token.len()) || !token.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("Your browser sent a broken player id. Clear this site's data and reload.".into());
        }
        let id = db::player(&app.db, token).await.map_err(broken)?;
        *player = Some(id);
        let worlds = db::worlds(&app.db, id).await.map_err(broken)?;
        let _ = out.send(text(json!({ "type": "hello", "rules": app.rules, "worlds": worlds }))).await;
        return Ok(());
    }
    let Some(id) = *player else { return Ok(()) };
    let far = |x: i32, y: i32| x.unsigned_abs().max(y.unsigned_abs()) > worldgen::EDGE as u32;

    match ask {
        Ask::New { .. } | Ask::Open { .. } | Ask::Leave => {
            if let Some(old) = inside.take() { leave(app, &old, id, conn).await; }
            let code = match ask {
                Ask::New { seed, mode } => new_world(app, id, &seed, mode).await?,
                Ask::Open { code } => code,
                _ => {
                    let worlds = db::worlds(&app.db, id).await.map_err(broken)?;
                    let _ = out.send(text(json!({ "type": "worlds", "worlds": worlds }))).await;
                    return Ok(());
                }
            };
            *inside = Some(enter(app, id, &code, conn, out.clone()).await?);
        }
        Ask::Chunks { mut list } => {
            let Some(room) = inside else { return Ok(()) };
            list.truncate(MAX_CHUNKS_PER_REQUEST);
            let edge = worldgen::EDGE / worldgen::CHUNK;
            list.retain(|c| c.0.unsigned_abs().max(c.1.unsigned_abs()) <= edge as u32);
            let seed = room.lock().await.world.seed;
            // Generating is pure number crunching, so it's done off to the side.
            let made = tokio::task::spawn_blocking(move || {
                list.into_iter().map(|(cx, cy)| (cx, cy, worldgen::chunk_bytes(seed, cx, cy))).collect::<Vec<_>>()
            }).await.map_err(|_| "Couldn't draw that part of the map.")?;
            for (cx, cy, mut tiles) in made {
                let mut msg = Vec::with_capacity(9 + tiles.len());
                msg.push(1u8);
                msg.extend(cx.to_le_bytes());
                msg.extend(cy.to_le_bytes());
                // Hold the world while this is queued, so no change can slip in between.
                let r = room.lock().await;
                r.world.clear_dug(cx, cy, &mut tiles);
                msg.extend(tiles);
                let queued = out.try_send(Post::Send(Out::Bytes(msg))).is_ok();
                drop(r);
                if !queued { return Err("Your connection is too slow to keep up. Try zooming in.".into()); }
            }
        }
        Ask::Map => {
            let Some(room) = inside else { return Ok(()) };
            let seed = room.lock().await.world.seed;
            let dots = tokio::task::spawn_blocking(move || worldgen::overview(seed)).await.map_err(|_| "Couldn't draw the map.")?;
            let mut msg = Vec::with_capacity(1 + dots.len());
            msg.push(3u8);
            msg.extend(dots);
            let _ = out.send(Post::Send(Out::Bytes(msg))).await;
        }
        Ask::Find { item, x, y } if !far(x, y) && worldgen::item::FOUND.contains(&item) => {
            let Some(room) = inside else { return Ok(()) };
            let (seed, gone) = {
                let w = &room.lock().await.world;
                let gone: std::collections::HashSet<_> = w.dug.iter().filter(|c| *c.1 == 0).map(|c| *c.0).collect();
                (w.seed, gone)
            };
            let found = tokio::task::spawn_blocking(move || worldgen::nearest(seed, x, y, item, 40, |x, y| gone.contains(&(x, y)))).await.ok().flatten();
            let _ = out.send(text(json!({ "type": "found", "item": item, "at": found }))).await;
        }
        _ => {}
    }
    Ok(())
}
