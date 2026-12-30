//! One world: the land, what's been dug, storage, pads and the factory.
use crate::factory::{Choice, Factory, Kind, Storage, Thing, NOTHING, OVERFLOW};
use crate::rules::{Cost, Rules};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use worldgen::{item, tile, Tile, EDGE};

/// A player can gather once every this many ticks.
const GATHER_EVERY: u64 = 4;
const MAX_THINGS: usize = 20_000;
const MAX_AT_ONCE: usize = 400;
const MAX_PAD: i32 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Story, Creative }

pub enum Out { Text(String), Bytes(Vec<u8>) }

/// What a player can ask of the world they're in.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ask {
    /// The part of the map on screen, so only changes there are sent.
    View { x0: i32, y0: i32, x1: i32, y1: i32 },
    Look { x: i32, y: i32 },
    Gather { x: i32, y: i32 },
    Build { list: Vec<Place> },
    Pad { x: i32, y: i32, w: i32, h: i32 },
    Unpad { x: i32, y: i32 },
    Remove { list: Vec<(i32, i32)> },
    Turn { id: u32 },
    Choose { id: u32, choice: Choice },
    /// Joins two things with a wire, or takes the wire away if it's there.
    Wire { from: u32, to: u32 },
    Example,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Place {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    pub r: u8,
    #[serde(default)]
    pub choice: Option<Choice>,
}

/// A rectangle of concrete. Pads that touch count as one.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pad { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Pad {
    fn has(&self, x: i32, y: i32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    fn tiles(self) -> impl Iterator<Item = (i32, i32)> { (0..self.w * self.h).map(move |n| (self.x + n % self.w, self.y + n / self.w)) }
}

#[derive(Default)]
struct Player { view: (i32, i32, i32, i32), wants: Option<(i32, i32)>, ready_at: u64 }

/// Everything that needs saving. The land isn't here: it comes from the seed.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub tick: u64,
    pub next_id: u32,
    pub storage: Storage,
    pub pads: Vec<Pad>,
    pub things: Vec<Thing>,
    /// What's left of each deposit someone has dug into.
    pub dug: Vec<(i32, i32, u32)>,
}

pub struct World {
    pub seed_text: String,
    pub seed: u64,
    pub mode: Mode,
    pub spawn: (i32, i32),
    pub dug: HashMap<(i32, i32), u32>,
    pub storage: Storage,
    pub pads: Vec<Pad>,
    pub factory: Factory,
    players: BTreeMap<i64, Player>,
    tick: u64,
    next_id: u32,
    /// Messages to pass on: to one player, or to everyone.
    pub mail: Vec<(Option<i64>, Out)>,
    pub unsaved: bool,
}

impl World {
    pub fn new(rules: &Rules, seed_text: &str, mode: Mode, save: Save) -> World {
        let seed = worldgen::noise::seed_from_text(seed_text);
        let mut w = World {
            seed_text: seed_text.into(), seed, mode,
            spawn: worldgen::spawn(seed),
            dug: save.dug.into_iter().map(|d| ((d.0, d.1), d.2)).collect(),
            storage: Storage { endless: mode == Mode::Creative, holds: rules.tank, ..save.storage },
            pads: save.pads,
            factory: Factory { things: save.things, ..Default::default() },
            players: BTreeMap::new(),
            tick: save.tick, next_id: save.next_id.max(1), mail: vec![], unsaved: false,
        };
        w.storage.tanks.retain(|id, _| rules.item(*id).is_some()); // items that no longer exist
        w.factory.connect(rules);
        w.survey();
        w
    }

    pub fn save(&self) -> Save {
        Save {
            tick: self.tick, next_id: self.next_id, storage: self.storage.clone(), pads: self.pads.clone(), things: self.factory.things.clone(),
            dug: self.dug.iter().map(|(at, left)| (at.0, at.1, *left)).collect(),
        }
    }

    fn unlocked(&self, rules: &Rules, era: usize) -> bool { self.mode == Mode::Creative || era <= rules.era }

    /// The tile as it is now: generated, then with what's been dug.
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        let mut t = tile(self.seed, x, y);
        if let Some(&left) = self.dug.get(&(x, y)) {
            t.amount = left;
            if left == 0 { t.deposit = 0; }
        }
        t
    }

    // ---- players

    pub fn enter(&mut self, player: i64, code: &str) {
        self.players.insert(player, Player::default());
        let lands: Vec<_> = worldgen::isles(self.seed)[1..].iter().map(|i| [i.x as i32, i.y as i32]).collect();
        self.tell(player, json!({
            "type": "world", "code": code, "seed": self.seed_text, "mode": self.mode, "x": self.spawn.0, "y": self.spawn.1, "lands": lands,
            "tanks": self.storage.tanks, "pads": self.pads, "things": self.factory.things.iter().map(plan).collect::<Vec<_>>(),
        }));
    }
    pub fn exit(&mut self, player: i64) { self.players.remove(&player); }
    pub fn tell(&mut self, player: i64, what: Value) { self.mail.push((Some(player), Out::Text(what.to_string()))); }
    fn tell_all(&mut self, what: Value) { self.mail.push((None, Out::Text(what.to_string()))); }

    pub fn handle(&mut self, rules: &Rules, player: i64, ask: Ask) {
        if !self.players.contains_key(&player) { return; }
        let done = match ask {
            Ask::View { x0, y0, x1, y1 } => { self.look_at(player, (x0, y0, x1, y1)); Ok(()) }
            Ask::Look { x, y } => { if inside(x, y) { let about = self.describe(rules, x, y); self.tell(player, about); } Ok(()) }
            Ask::Gather { x, y } => { if inside(x, y) { self.players.get_mut(&player).unwrap().wants = Some((x, y)); } Ok(()) }
            Ask::Build { list } => self.build(rules, &list),
            Ask::Pad { x, y, w, h } => self.lay_pad(rules, Pad { x, y, w, h }),
            Ask::Unpad { x, y } => self.lift_pad(rules, x, y),
            Ask::Remove { list } => { self.remove(rules, &list); Ok(()) }
            Ask::Turn { id } => { self.change(rules, id, |t| { t.r = (t.r + 1) % 4; Ok(()) }) }
            Ask::Choose { id, choice } => self.choose(rules, id, choice),
            Ask::Wire { from, to } => self.wire(rules, from, to),
            Ask::Example => self.example(rules),
        };
        if let Err(why) = done { self.tell(player, json!({ "type": "refused", "text": why })); }
    }

    fn look_at(&mut self, player: i64, view: (i32, i32, i32, i32)) {
        self.players.get_mut(&player).unwrap().view = view;
        let step = self.tick / crate::factory::BELT_TICKS;
        let all = states(self.factory.things.iter().filter(|t| in_view(t, view)).map(|t| (t.id, t.state(step) & if t.held != 0 { 31 } else { 255 } | if t.held != 0 { 4 << 5 } else { 0 })));
        self.mail.push((Some(player), Out::Bytes(all)));
    }

    pub fn describe(&self, rules: &Rules, x: i32, y: i32) -> Value {
        let t = self.tile(x, y);
        let id = t.item();
        let thing = self.factory.at.get(&(x, y)).map(|i| {
            let t = &self.factory.things[*i];
            json!({ "id": t.id, "stock": t.stock.iter().filter(|s| s.1 > 0).collect::<Vec<_>>(), "out": t.out, "held": t.held, "on": t.on, "working": t.progress > 0, "total": t.total, "ground": t.ground })
        });
        json!({
            "type": "tile", "x": x, "y": y, "ground": t.ground as u8, "item": id,
            "left": (t.deposit != 0 && self.mode == Mode::Story).then_some(t.amount),
            "can": id != 0 && t.land == 0 && self.mode == Mode::Story && self.unlocked(rules, rules.item(id).map_or(0, |i| i.era)),
            "abroad": t.land != 0, "pad": self.on_pad(x, y), "thing": thing,
        })
    }

    // ---- building

    fn has_tank(&self) -> bool { self.factory.things.iter().any(|t| t.kind == Kind::Tank) }
    fn on_pad(&self, x: i32, y: i32) -> bool { self.pads.iter().any(|p| p.has(x, y)) }

    /// Can anything at all go here?
    fn buildable(&self, x: i32, y: i32) -> Result<Tile, String> {
        if !inside(x, y) { return Err("That's off the edge of the world.".into()); }
        let t = self.tile(x, y);
        if t.ground.is_water() { return Err("You can't build on water.".into()); }
        if t.land != 0 { return Err("You need a bridge or tunnel to build over there.".into()); }
        Ok(t)
    }

    fn clear_trees(&mut self, at: &[(i32, i32)]) {
        let trees: Vec<_> = at.iter().filter(|p| self.tile(p.0, p.1).deposit == item::TREE).copied().collect();
        for p in &trees { self.dug.insert(*p, 0); }
        self.show_tiles(&trees);
    }

    pub fn build(&mut self, rules: &Rules, list: &[Place]) -> Result<(), String> {
        let (mut new, mut gone, mut problem) = (vec![], vec![], None);
        for p in list.iter().take(MAX_AT_ONCE) {
            match self.place(rules, p) {
                Ok((id, replaced)) => { new.push(id); gone.extend(replaced); }
                Err(why) => { problem.get_or_insert(why); }
            }
        }
        if !new.is_empty() {
            self.rewire(rules);
            self.show_things(&new, &gone);
        }
        problem.map_or(Ok(()), Err)
    }

    /// Adds one thing. `rewire` has to run afterwards.
    fn place(&mut self, rules: &Rules, p: &Place) -> Result<(u32, Option<u32>), String> {
        let b = rules.building(p.kind);
        if !self.unlocked(rules, b.era) { return Err(format!("{} opens in the {} era.", b.name, rules.eras[b.era].name)); }
        if self.factory.things.len() >= MAX_THINGS { return Err("This world is full of machines.".into()); }
        let has_tank = self.has_tank();
        if p.kind == Kind::Tank && has_tank { return Err("You already have an inventory tank.".into()); }
        if p.kind != Kind::Tank && !has_tank && self.mode == Mode::Story { return Err(FIRST_TANK.into()); }
        let mut t = Thing::new(p.kind, p.x, p.y, p.r, p.choice.unwrap_or_else(|| default_choice(rules, p.kind)));
        check_choice(rules, p.kind, &t.choice)?;
        t.size = b.size;
        let tiles: Vec<_> = t.tiles().collect();
        let mut diggable = false;
        for (x, y) in &tiles {
            let ground = self.buildable(*x, *y)?;
            let pad = self.on_pad(*x, *y);
            if b.pad && !pad { return Err(format!("{} needs a concrete pad under all of it.", b.name)); }
            if p.kind == Kind::Drill && pad { return Err("Drills go straight on the ground, not on a pad.".into()); }
            diggable |= drillable(&ground);
        }
        if p.kind == Kind::Drill && !diggable { return Err("There's nothing here to drill. Put it on an ore deposit or on sand.".into()); }
        // Belts and splitters can be drawn over each other; anything else must be clear.
        let flat = |k: Kind| matches!(k, Kind::Belt | Kind::Splitter);
        let mut replaced = None;
        for at in &tiles {
            if let Some(i) = self.factory.at.get(at) {
                let old = &self.factory.things[*i];
                if !(flat(p.kind) && flat(old.kind)) { return Err("Something is already there.".into()); }
                replaced = Some(*i);
            }
        }
        self.storage.pay(&b.cost, 1).map_err(|id| format!("Not enough {} in storage.", rules.item(id).map_or("", |i| &i.name).to_lowercase()))?;
        self.clear_trees(&tiles);
        if let Some(i) = replaced {
            // Keep its place, wires and cargo; just swap what it is.
            let old = &mut self.factory.things[i];
            self.storage.refund(&rules.building(old.kind).cost, 1);
            if old.kind != p.kind { old.choice = t.choice; }
            (old.kind, old.r) = (p.kind, p.r % 4);
            return Ok((old.id, None));
        }
        t.id = self.next_id;
        self.next_id += 1;
        let index = self.factory.things.len();
        for at in tiles { self.factory.at.insert(at, index); }
        let id = t.id;
        self.factory.things.push(t);
        Ok((id, None))
    }

    pub fn lay_pad(&mut self, rules: &Rules, pad: Pad) -> Result<(), String> {
        if !self.unlocked(rules, rules.blueprint.era) { return Err(format!("Pads unlock with {}.", rules.blueprint.needs)); }
        if pad.w < 1 || pad.h < 1 || pad.w > MAX_PAD || pad.h > MAX_PAD { return Err(format!("A pad can be up to {MAX_PAD} tiles on each side.")); }
        let tiles: Vec<_> = pad.tiles().collect();
        for (x, y) in &tiles {
            let t = self.buildable(*x, *y)?;
            if t.deposit > item::TREE { return Err("That would bury a resource. Leave it open for a drill.".into()); }
            if self.on_pad(*x, *y) { return Err("That overlaps another pad. Lay it right alongside to extend one.".into()); }
            if self.factory.at.get(&(*x, *y)).is_some_and(|i| self.factory.things[*i].kind == Kind::Drill) { return Err("There's a drill in the way.".into()); }
        }
        if self.mode == Mode::Story && !self.has_tank() { return Err(FIRST_TANK.into()); }
        self.storage.pay(&rules.pad_cost, tiles.len() as u64).map_err(|_| "Not enough concrete in storage.")?;
        self.clear_trees(&tiles);
        self.pads.push(pad);
        self.unsaved = true;
        self.tell_all(json!({ "type": "pads", "pads": self.pads }));
        Ok(())
    }

    fn lift_pad(&mut self, rules: &Rules, x: i32, y: i32) -> Result<(), String> {
        let Some(n) = self.pads.iter().position(|p| p.has(x, y)) else { return Ok(()) };
        if self.pads[n].tiles().any(|at| self.factory.at.get(&at).is_some_and(|i| rules.building(self.factory.things[*i].kind).pad)) {
            return Err("Remove the machines on this pad first.".into());
        }
        let pad = self.pads.remove(n);
        self.storage.refund(&rules.pad_cost, (pad.w * pad.h) as u64);
        self.unsaved = true;
        self.tell_all(json!({ "type": "pads", "pads": self.pads }));
        Ok(())
    }

    fn remove(&mut self, rules: &Rules, list: &[(i32, i32)]) {
        let mut gone: Vec<u32> = list.iter().take(MAX_AT_ONCE).filter_map(|at| self.factory.at.get(at)).map(|i| self.factory.things[*i].id).collect();
        gone.sort();
        gone.dedup();
        if gone.is_empty() { return; }
        for id in &gone { self.storage.refund(&rules.building(self.factory.get(*id).unwrap().kind).cost, 1); }
        self.factory.things.retain(|t| gone.binary_search(&t.id).is_err());
        let mut cut = vec![];
        for t in &mut self.factory.things {
            let before = t.wires.len();
            t.wires.retain(|w| gone.binary_search(w).is_err());
            if t.wires.len() != before { cut.push(t.id); }
        }
        self.rewire(rules);
        self.show_things(&cut, &gone);
    }

    fn change(&mut self, rules: &Rules, id: u32, how: impl FnOnce(&mut Thing) -> Result<(), String>) -> Result<(), String> {
        let Some(t) = self.factory.get_mut(id) else { return Ok(()) };
        how(t)?;
        self.rewire(rules);
        self.show_things(&[id], &[]);
        Ok(())
    }

    fn choose(&mut self, rules: &Rules, id: u32, choice: Choice) -> Result<(), String> {
        let Some(t) = self.factory.get(id) else { return Ok(()) };
        check_choice(rules, t.kind, &choice)?;
        self.change(rules, id, |t| {
            if t.choice.recipe != choice.recipe { t.stock.clear(); t.out = (0, 0); t.progress = 0; }
            t.choice = choice;
            Ok(())
        })
    }

    fn wire(&mut self, rules: &Rules, from: u32, to: u32) -> Result<(), String> {
        let (Some(a), Some(b)) = (self.factory.get(from), self.factory.get(to)) else { return Ok(()) };
        let name = |k| &rules.building(k).name;
        if from == to { return Err("Wire it to something else.".into()); }
        if !a.kind.signals() { return Err(format!("A {} doesn't send a signal. Start from a switch, sensor or gate.", name(a.kind).to_lowercase())); }
        if !b.kind.listens() { return Err(format!("A {} has nowhere to plug a wire in.", name(b.kind).to_lowercase())); }
        self.change(rules, from, |t| {
            match t.wires.iter().position(|w| *w == to) {
                Some(n) => { t.wires.remove(n); }
                None if t.wires.len() >= 32 => return Err("That already has 32 wires.".into()),
                None => t.wires.push(to),
            }
            Ok(())
        })
    }

    fn rewire(&mut self, rules: &Rules) {
        self.factory.connect(rules);
        self.survey();
        self.unsaved = true;
    }

    /// Notes what each drill is standing on: whichever deposit there's most of, or sand if there's none.
    fn survey(&mut self) {
        for i in 0..self.factory.things.len() {
            if self.factory.things[i].kind != Kind::Drill { continue; }
            let mut count = BTreeMap::new();
            for (x, y) in self.factory.things[i].tiles() {
                let t = self.tile(x, y);
                if drillable(&t) { *count.entry((t.deposit != 0, t.item())).or_insert(0) += 1; }
            }
            self.factory.things[i].ground = count.into_iter().max_by_key(|((ore, _), n)| (*ore, *n)).map_or((0, 0), |((_, id), n)| (id, n));
        }
    }

    // ---- time

    pub fn step(&mut self, rules: &Rules) {
        self.tick += 1;
        self.gather(rules);
        self.drill();
        let moved = self.factory.step(self.tick, rules, &mut self.storage);
        if !self.factory.things.is_empty() { self.unsaved = true; }

        // Send each player only what changed on their screen. A moving belt counts
        // as a change every time, so its items slide.
        let step = self.tick / crate::factory::BELT_TICKS;
        let mut changed = vec![];
        for (i, t) in self.factory.things.iter_mut().enumerate() {
            let state = t.state(step);
            let rides = moved && t.held != 0 && state >> 5 != 4;
            let belt = matches!(t.kind, Kind::Belt | Kind::Splitter);
            if rides || (state != t.sent && (moved || !belt)) { t.sent = state; changed.push((i, state)); }
        }
        if !changed.is_empty() {
            for (id, p) in &self.players {
                let list = states(changed.iter().filter(|c| in_view(&self.factory.things[c.0], p.view)).map(|c| (self.factory.things[c.0].id, c.1)));
                if list.len() > 1 { self.mail.push((Some(*id), Out::Bytes(list))); }
            }
        }
        if self.storage.changed && self.tick % 5 == 0 {
            self.storage.changed = false;
            self.unsaved = true;
            self.tell_all(json!({ "type": "tanks", "tanks": self.storage.tanks }));
        }
    }

    fn gather(&mut self, rules: &Rules) {
        let now = self.tick;
        let has_tank = self.has_tank();
        let ready: Vec<_> = self.players.iter_mut().filter(|(_, p)| p.ready_at <= now).filter_map(|(id, p)| p.wants.take().map(|at| (*id, at))).collect();
        for (player, (x, y)) in ready {
            let t = self.tile(x, y);
            let Some(item) = rules.item(t.item()) else { continue };
            if t.land != 0 || self.mode == Mode::Creative || !self.unlocked(rules, item.era) { continue; }
            if !has_tank { self.tell(player, json!({ "type": "refused", "text": FIRST_TANK })); continue; }
            let room = self.storage.room(item.id);
            if room == 0 { self.tell(player, json!({ "type": "refused", "text": format!("Your {} tank is full.", item.name.to_lowercase()) })); continue; }
            let mut got = (item.gather as u64).min(room) as u32;
            if t.deposit != 0 {
                got = got.min(t.amount);
                self.dig(x, y, t.amount - got);
            }
            self.storage.add(item.id, got as u64);
            self.players.get_mut(&player).unwrap().ready_at = now + GATHER_EVERY;
            let about = self.describe(rules, x, y);
            self.tell(player, about);
        }
    }

    fn dig(&mut self, x: i32, y: i32, left: u32) {
        self.dug.insert((x, y), left);
        self.unsaved = true;
        if left == 0 { self.show_tiles(&[(x, y)]); }
    }

    /// A drill with ore under all of it digs one item a second; with less, slower.
    fn drill(&mut self) {
        let mut emptied = false;
        for i in self.factory.drills() {
            let t = &mut self.factory.things[i];
            if t.out.1 >= 5 { t.progress = 0; continue; }
            t.progress += t.ground.1;
            if t.progress < (20 * t.size * t.size) as u32 { continue; }
            t.progress = 1;
            t.out = (t.ground.0, t.out.1 + 1);
            t.total += 1;
            let (want, tiles) = (t.ground.0, t.tiles().collect::<Vec<_>>());
            if self.mode == Mode::Creative { continue; } // the ground never runs out
            if let Some((x, y, left)) = tiles.into_iter().map(|(x, y)| (x, y, self.tile(x, y))).find(|(_, _, t)| t.deposit == want).map(|(x, y, t)| (x, y, t.amount)) {
                self.dig(x, y, left - 1);
                emptied |= left == 1;
            }
        }
        if emptied {
            for t in &mut self.factory.things { if t.kind == Kind::Drill { t.progress = 0; } }
            self.survey();
        }
    }

    // ---- telling players

    fn show_things(&mut self, ids: &[u32], gone: &[u32]) {
        let things: Vec<_> = ids.iter().filter_map(|id| self.factory.get(*id)).map(plan).collect();
        self.tell_all(json!({ "type": "things", "things": things, "gone": gone }));
    }

    fn show_tiles(&mut self, at: &[(i32, i32)]) {
        if at.is_empty() { return; }
        let mut bytes = vec![2u8];
        for (x, y) in at {
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.push(self.tile(*x, *y).pack());
        }
        self.mail.push((None, Out::Bytes(bytes)));
    }

    /// Removes emptied deposits from a freshly generated chunk.
    pub fn clear_dug(&self, cx: i32, cy: i32, tiles: &mut [u8]) {
        if self.dug.is_empty() { return; }
        for (n, t) in tiles.chunks_exact_mut(2).enumerate() {
            let x = cx * worldgen::CHUNK - 1 + (n % worldgen::SIDE) as i32;
            let y = cy * worldgen::CHUNK - 1 + (n / worldgen::SIDE) as i32;
            if t[0] >> 4 != 0 && self.dug.get(&(x, y)) == Some(&0) { t[0] &= 15; }
        }
    }

    // ---- a small working factory to learn from

    fn example(&mut self, rules: &Rules) -> Result<(), String> {
        const W: i32 = 18;
        const H: i32 = 10;
        let clear = |w: &World, x: i32, y: i32| (0..W * H).all(|n| {
            let (x, y) = (x + n % W, y + n / W);
            w.buildable(x, y).is_ok_and(|t| t.deposit <= item::TREE) && !w.on_pad(x, y) && !w.factory.at.contains_key(&(x, y))
        });
        let (sx, sy) = (self.spawn.0 - W / 2, self.spawn.1 - H / 2);
        let spot = (0i32..12).flat_map(|ring| (-ring..=ring).flat_map(move |j| (-ring..=ring).map(move |i| (i, j))).filter(move |(i, j)| i.abs().max(j.abs()) == ring))
            .map(|(i, j)| (sx + i * 7, sy + j * 7)).find(|(x, y)| clear(self, *x, *y));
        let Some((ox, oy)) = spot else { return Err("There's no clear space near the start for the example.".into()) };
        self.lay_pad(rules, Pad { x: ox, y: oy, w: W, h: H })?;
        let mut list = vec![];
        let mut put = |kind, x: i32, y: i32, r, choice: Choice| list.push(Place { kind, x: ox + x, y: oy + y, r, choice: Some(choice) });
        let none = Choice::default();
        let item = |item| Choice { item, ..none };
        let recipe = |recipe| Choice { recipe, ..none };
        let n = |n| Choice { n, ..none };
        put(Kind::Outlet, 1, 2, 0, item(3)); // iron ore
        for x in 2..4 { put(Kind::Belt, x, 2, 0, none); }
        put(Kind::Smelter, 4, 1, 0, recipe(1)); // into bars
        for x in 7..8 { put(Kind::Belt, x, 2, 0, none); }
        put(Kind::Splitter, 8, 2, 0, Choice { sides: [NOTHING, 0, 0], ..none });
        for x in 9..11 { put(Kind::Belt, x, 2, 0, none); }
        put(Kind::Assembler, 11, 1, 0, recipe(6)); // into gears
        for x in 14..16 { put(Kind::Belt, x, 2, 0, none); }
        put(Kind::Inlet, 16, 2, 0, none);
        for y in 3..5 { put(Kind::Belt, 8, y, 1, none); }
        put(Kind::Buffer, 7, 5, 1, none);
        put(Kind::Sensor, 10, 6, 2, n(20)); // on once the buffer holds 20...
        put(Kind::Not, 12, 7, 0, none);
        put(Kind::Lamp, 13, 5, 0, none);
        put(Kind::Clock, 1, 7, 0, n(10)); // a counter: each memory runs at half the speed of the last
        put(Kind::Toggle, 3, 7, 0, none);
        put(Kind::Toggle, 5, 7, 0, none);
        put(Kind::Lamp, 3, 5, 0, none);
        put(Kind::Lamp, 5, 5, 0, none);
        self.build(rules, &list)?;
        let id = |w: &World, x: i32, y: i32| w.factory.things[w.factory.at[&(ox + x, oy + y)]].id;
        // ...which turns NOT off, which stops the belt feeding the buffer.
        for (a, b) in [((10, 6), (12, 7)), ((10, 6), (13, 5)), ((12, 7), (8, 3)), ((1, 7), (3, 7)), ((3, 7), (5, 7)), ((3, 7), (3, 5)), ((5, 7), (5, 5))] {
            self.wire(rules, id(self, a.0, a.1), id(self, b.0, b.1))?;
        }
        self.tell_all(json!({ "type": "example", "x": ox + W / 2, "y": oy + H / 2 }));
        Ok(())
    }
}

fn inside(x: i32, y: i32) -> bool { (-EDGE..EDGE).contains(&x) && (-EDGE..EDGE).contains(&y) }

/// Drills work on solid deposits and on open sand, but not on soil or bare rock.
/// Trees are cut and fluids are pumped, so drills leave those alone.
fn drillable(t: &Tile) -> bool {
    if t.deposit != 0 { !matches!(t.deposit, item::TREE | item::OIL) } else { t.item() == item::SAND }
}
const FIRST_TANK: &str = "Place your inventory tank first. It's free, and it holds everything you own.";

fn in_view(t: &Thing, v: (i32, i32, i32, i32)) -> bool { t.x + t.size > v.0 && t.y + t.size > v.1 && t.x <= v.2 && t.y <= v.3 }

/// Message 4: an id and a state byte for each.
fn states(list: impl Iterator<Item = (u32, u8)>) -> Vec<u8> {
    let mut bytes = vec![4u8];
    for (id, state) in list { bytes.extend(id.to_le_bytes()); bytes.push(state); }
    bytes
}

/// The unchanging part of a thing, which is all a browser needs to place it.
fn plan(t: &Thing) -> Value { json!({ "id": t.id, "kind": t.kind, "x": t.x, "y": t.y, "r": t.r, "size": t.size, "choice": t.choice, "wires": t.wires }) }

fn default_choice(rules: &Rules, kind: Kind) -> Choice {
    Choice {
        item: if kind == Kind::Outlet { item::IRON } else { 0 },
        recipe: rules.recipes.iter().find(|r| r.machine == kind).map_or(0, |r| r.id),
        n: match kind { Kind::Clock => 20, Kind::Sensor => 1, _ => 0 },
        ..Default::default()
    }
}

fn check_choice(rules: &Rules, kind: Kind, c: &Choice) -> Result<(), String> {
    let solid = |id: u8| rules.item(id).is_some_and(|i| !i.fluid);
    let fine = match kind {
        Kind::Outlet => c.item == 0 || solid(c.item),
        Kind::Smelter | Kind::Assembler => rules.recipe(c.recipe).is_some_and(|r| r.machine == kind),
        Kind::Splitter => c.sides.iter().all(|s| matches!(*s, 0 | OVERFLOW | NOTHING) || solid(*s)),
        Kind::Tank => c.send.iter().all(|(id, n)| *id == 0 || (solid(*id) && (1..=50).contains(n))),
        Kind::Clock => (1..=1200).contains(&c.n),
        _ => c.n <= 10_000,
    };
    if fine { Ok(()) } else { Err("That setting doesn't work here.".into()) }
}

/// For worlds saved before storage tanks: turns old bags into tanks.
pub fn from_old(bag: Vec<(u8, u64)>, dug: Vec<(i32, i32, u32)>) -> Save {
    Save { storage: Storage { tanks: Cost::from_iter(bag), ..Default::default() }, dug, ..Default::default() }
}
