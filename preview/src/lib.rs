//! The real game, minus the network and database, callable from a web page.
use game::{Ask, Mode, Out, Rules, World};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::VecDeque};

struct Page { rules: Rules, world: Option<World>, mail: VecDeque<Vec<u8>>, input: Vec<u8> }
thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page {
        rules: Rules::parse(include_str!("../../game.json")).unwrap(), world: None, mail: VecDeque::new(), input: vec![],
    });
}
const ME: i64 = 1;

impl Page {
    /// Queues a message, marked 0 for text or 1 for bytes.
    fn send(&mut self, out: Out) {
        let (mark, body) = match out { Out::Text(t) => (0, t.into_bytes()), Out::Bytes(b) => (1, b) };
        let mut msg = vec![mark];
        msg.extend(body);
        self.mail.push_back(msg);
    }
    fn say(&mut self, v: Value) { self.send(Out::Text(v.to_string())) }

    fn ask(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let num = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
        match v["type"].as_str().unwrap_or("") {
            "enter" => {
                let mode = if v["mode"] == "creative" { Mode::Creative } else { Mode::Story };
                let save = serde_json::from_value(v["save"].clone()).unwrap_or_default();
                let mut w = World::new(&self.rules, v["seed"].as_str().unwrap_or(""), mode, save);
                w.enter(ME, v["code"].as_str().unwrap_or(""));
                self.world = Some(w);
            }
            "leave" => self.world = None,
            "chunk" => {
                let Some(w) = &self.world else { return };
                let (cx, cy) = (num("cx"), num("cy"));
                let mut tiles = worldgen::chunk_bytes(w.seed, cx, cy);
                w.clear_dug(cx, cy, &mut tiles);
                let mut msg = vec![1u8];
                msg.extend(cx.to_le_bytes());
                msg.extend(cy.to_le_bytes());
                msg.extend(tiles);
                self.send(Out::Bytes(msg));
            }
            "map" => {
                let Some(w) = &self.world else { return };
                let mut msg = vec![3u8];
                msg.extend(worldgen::overview(w.seed));
                self.send(Out::Bytes(msg));
            }
            "find" => {
                let Some(w) = &self.world else { return };
                let item = num("item") as u8;
                let at = worldgen::nearest(w.seed, num("x"), num("y"), item, 64, |x, y| w.dug.get(&(x, y)) == Some(&0));
                self.say(json!({ "type": "found", "item": item, "at": at }));
            }
            _ => if let (Some(w), Ok(ask)) = (&mut self.world, serde_json::from_value::<Ask>(v)) { w.handle(&self.rules, ME, ask); }
        }
        self.collect();
    }
    fn collect(&mut self) {
        let mail = self.world.as_mut().map(|w| std::mem::take(&mut w.mail)).unwrap_or_default();
        for (_, out) in mail { self.send(out); }
    }
}

/// Makes room for a message of this length and says where to write it.
#[no_mangle] pub extern "C" fn input(len: usize) -> *mut u8 {
    PAGE.with_borrow_mut(|p| { p.input = vec![0; len]; p.input.as_mut_ptr() })
}
#[no_mangle] pub extern "C" fn ask() {
    PAGE.with_borrow_mut(|p| { let text = String::from_utf8(std::mem::take(&mut p.input)).unwrap_or_default(); p.ask(&text); })
}
#[no_mangle] pub extern "C" fn tick() {
    PAGE.with_borrow_mut(|p| { if let Some(w) = &mut p.world { w.step(&p.rules); } p.collect(); })
}
/// Moves the next message into the input buffer. 0 when there are none left.
#[no_mangle] pub extern "C" fn next() -> usize {
    PAGE.with_borrow_mut(|p| p.mail.pop_front().map_or(0, |m| { p.input = m; p.input.len() }))
}
#[no_mangle] pub extern "C" fn buffer() -> *const u8 { PAGE.with_borrow(|p| p.input.as_ptr()) }
/// Writes the save into the input buffer, or gives 0 if nothing changed.
#[no_mangle] pub extern "C" fn save() -> usize {
    PAGE.with_borrow_mut(|p| {
        let Some(w) = p.world.as_mut().filter(|w| w.unsaved) else { return 0 };
        w.unsaved = false;
        p.input = serde_json::to_vec(&w.save()).unwrap();
        p.input.len()
    })
}
#[no_mangle] pub extern "C" fn version() -> u32 { worldgen::GENERATOR_VERSION as u32 }
