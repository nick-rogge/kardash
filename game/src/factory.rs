//! Everything players build, and how it runs. Whole numbers and a fixed order
//! only, so the same factory always behaves the same way.
use crate::rules::{Cost, Rules};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Belts move one tile every this many ticks: 4 tiles, or items, a second.
pub const BELT_TICKS: u64 = 5;
pub const BUFFER_HOLDS: u32 = 200;
/// Splitter rules that aren't an item id.
pub const ANYTHING: u8 = 0;
pub const OVERFLOW: u8 = 254;
pub const NOTHING: u8 = 255;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Belt, Splitter, Buffer, Outlet, Inlet, Drill, Smelter, Assembler, Tank, Fence, Lever, Sensor, Clock, And, Or, Xor, Not, Toggle, Lamp }
use Kind::*;

impl Kind {
    pub const ALL: [Kind; 19] = [Belt, Splitter, Buffer, Outlet, Inlet, Drill, Smelter, Assembler, Tank, Fence, Lever, Sensor, Clock, And, Or, Xor, Not, Toggle, Lamp];
    /// Sends a signal down its wires.
    pub fn signals(self) -> bool { matches!(self, Lever | Sensor | Clock | And | Or | Xor | Not | Toggle) }
    /// Can have a wire coming in. For things that aren't logic, the wire turns them on and off.
    pub fn listens(self) -> bool { !matches!(self, Lever | Sensor | Clock | Inlet | Fence) }
    fn is_logic(self) -> bool { self.signals() || self == Lamp }
}

/// What the player has chosen for a thing. Which parts matter depends on its kind.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// Outlet: the item to take out.
    pub item: u8,
    /// Smelter and assembler.
    pub recipe: u32,
    /// Splitter: left, front, right.
    pub sides: [u8; 3],
    /// Sensor: how much a buffer must hold. Clock: ticks per half beat. Switch: 1 for on.
    pub n: u32,
    /// Inventory tank: what to send out, in turn. Each is an item and how many.
    pub send: [(u8, u8); 4],
}

/// Counts what passed through lately, to show it as a rate. Never saved.
#[derive(Clone, Copy, Debug, Default)]
pub struct Meter { slots: [[u16; 3]; Meter::SLOTS + 1], age: usize }
#[derive(Clone, Copy)]
pub enum Flow { In, Out, Made }
impl Meter {
    /// It looks back over this many slots of three seconds.
    pub const SLOTS: usize = 6;
    pub const SLOT_TICKS: u64 = 60;
    pub fn count(&mut self, flow: Flow, n: u32) { let s = &mut self.slots[0][flow as usize]; *s = s.saturating_add(n as u16); }
    pub fn roll(&mut self) {
        self.slots.rotate_right(1);
        self.slots[0] = [0; 3];
        self.age = (self.age + 1).min(Meter::SLOTS);
    }
    /// How many a minute.
    pub fn rate(&self, flow: Flow, tick: u64) -> u32 {
        let total: u64 = lately(&self.slots[..=self.age]).map(|s| s[flow as usize] as u64).sum();
        per_minute(total, self.age, tick)
    }
}
/// Full slots only, once there are any. A part-filled one would make the rate wobble.
pub fn lately<T>(slots: &[T]) -> impl Iterator<Item = &T> { slots.iter().skip((slots.len() > 1) as usize) }
pub fn per_minute(total: u64, age: usize, tick: u64) -> u32 {
    let ticks = if age > 0 { age as u64 * Meter::SLOT_TICKS } else { (tick % Meter::SLOT_TICKS).max(20) };
    ((total * 1200 + ticks / 2) / ticks) as u32
}
/// The most a belt can carry in a minute.
pub const BELT_RATE: u32 = (1200 / BELT_TICKS) as u32;

fn is_one(n: &i32) -> bool { *n == 1 }
fn is_zero<T: Default + PartialEq>(v: &T) -> bool { *v == T::default() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thing {
    pub id: u32,
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    /// Which way it faces: 0 right, 1 down, 2 left, 3 up.
    pub r: u8,
    #[serde(default)]
    pub choice: Choice,
    /// Ids of the things its signal goes to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<u32>,

    /// The item riding on a belt or splitter.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub held: u8,
    /// Ingredients waiting in a machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<(u8, u32)>,
    /// Finished items waiting to leave, or what a buffer holds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub out: (u8, u32),
    #[serde(default, skip_serializing_if = "is_zero")]
    pub progress: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub on: bool,
    /// Memory: what its input was a tick ago.
    #[serde(default, skip_serializing_if = "is_zero")]
    was: bool,
    /// The player's own switch. Off stops it, whatever its wires say.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub off: bool,
    /// How many items it has made, moved in or dug up in total.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub total: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    turn: u8,

    /// Tiles across. Kept with each thing, so a new size in game.json leaves
    /// what's already built as it is.
    #[serde(default, skip_serializing_if = "is_one")]
    pub size: i32,

    // ---- worked out again whenever something is built
    /// Drill: what's underneath, and how many tiles of it.
    #[serde(skip)]
    pub ground: (u8, u32),
    /// Where items can go next: just the front, or left, front and right.
    #[serde(skip)]
    pub outs: [Option<usize>; 3],
    #[serde(skip)]
    behind: Option<usize>,
    #[serde(skip)]
    feeders: Vec<usize>,
    #[serde(skip)]
    listens_to: Vec<usize>,
    /// The step in which `held` arrived, which way it came, and from whom.
    #[serde(skip)]
    arrived: u64,
    #[serde(skip)]
    came: u8,
    #[serde(skip)]
    last_from: Option<usize>,
    #[serde(skip)]
    pub sent: u8,
    #[serde(skip)]
    pub meter: Meter,
    /// A belt carrying items off a pad, where an output meter stands.
    #[serde(skip)]
    pub gate: bool,
}

impl Thing {
    pub fn new(kind: Kind, x: i32, y: i32, r: u8, choice: Choice) -> Thing {
        Thing {
            id: 0, kind, x, y, r: r % 4, choice, wires: vec![], held: 0, stock: vec![], out: (0, 0), progress: 0, on: false,
            was: false, off: false, meter: Meter::default(), gate: false, total: 0, turn: 0, size: 1, ground: (0, 0), outs: [None; 3], behind: None, feeders: vec![],
            listens_to: vec![], arrived: 0, came: 4, last_from: None, sent: 0,
        }
    }
    /// Inventory tank: takes out the next item on its list. It waits for one that has run
    /// out instead of skipping it, so a mixed belt always keeps the amounts asked for.
    fn organize(&mut self, store: &mut Storage) {
        for _ in 0..=self.choice.send.len() {
            let (item, n) = self.choice.send[self.turn as usize % 4];
            if item != 0 && self.progress < n as u32 {
                if store.pay(&Cost::from([(item, 1)]), 1).is_ok() { self.out = (item, 1); self.progress += 1; }
                return;
            }
            (self.turn, self.progress) = ((self.turn + 1) % 4, 0);
        }
    }
    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> {
        let (x, y, s) = (self.x, self.y, self.size);
        (0..s * s).map(move |n| (x + n % s, y + n / s))
    }
    /// The tile just outside its middle on one side.
    pub fn next_to(&self, side: u8) -> (i32, i32) {
        let m = (self.size - 1) / 2;
        match side % 4 {
            0 => (self.x + self.size, self.y + m),
            1 => (self.x + m, self.y + self.size),
            2 => (self.x - 1, self.y + m),
            _ => (self.x + m, self.y - 1),
        }
    }
    /// Its own tile in the middle of one side, where items pass in or out.
    fn door(&self, side: u8) -> (i32, i32) {
        let (x, y) = self.next_to(side);
        match side % 4 { 0 => (x - 1, y), 1 => (x, y - 1), 2 => (x + 1, y), _ => (x, y + 1) }
    }
    /// Does it take items moving this way, onto this tile? Machines have one way in,
    /// opposite their way out. The inventory tank has one on each of its other three sides.
    fn takes(&self, way: u8, at: (i32, i32)) -> bool {
        let side_fits = match self.kind { Buffer | Smelter | Assembler => way == self.r, Tank => (way + 2) % 4 != self.r, _ => true };
        side_fits && self.door(way + 2) == at
    }
    /// Its changing state in one byte, for drawing. Belts: the item, and which way
    /// it just moved (4 for not at all). Buffers: how full. Others: on or off.
    pub fn state(&self, step: u64) -> u8 {
        match self.kind {
            Belt | Splitter if self.held == 0 => 0,
            Belt | Splitter => self.held | (if self.arrived == step { self.came } else { 4 }) << 5,
            Buffer => (self.out.1 * 31).div_ceil(BUFFER_HOLDS) as u8,
            Drill | Smelter | Assembler => (self.progress > 0 && !self.off) as u8,
            _ => self.on as u8,
        }
    }
}

/// The player's storage: one tank per item. In creative it never runs out.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Storage {
    pub tanks: std::collections::BTreeMap<u8, u64>,
    #[serde(skip)]
    pub endless: bool,
    #[serde(skip)]
    pub holds: u64,
    #[serde(skip)]
    pub changed: bool,
}

impl Storage {
    pub fn has(&self, id: u8) -> u64 { if self.endless { u64::MAX } else { self.tanks.get(&id).copied().unwrap_or(0) } }
    pub fn room(&self, id: u8) -> u64 { if self.endless { u64::MAX } else { self.holds.saturating_sub(self.has(id)) } }
    pub fn add(&mut self, id: u8, n: u64) {
        if self.endless { return; }
        *self.tanks.entry(id).or_default() += n;
        self.changed = true;
    }
    /// Takes everything on the list, or nothing if any tank is short.
    pub fn pay(&mut self, cost: &Cost, times: u64) -> Result<(), u8> {
        if self.endless { return Ok(()); }
        if let Some((id, _)) = cost.iter().find(|(id, n)| self.has(**id) < **n * times) { return Err(*id); }
        for (id, n) in cost { *self.tanks.get_mut(id).expect("just checked") -= n * times; }
        self.changed = true;
        Ok(())
    }
    /// Gives back what was paid, even if that overfills a tank.
    pub fn refund(&mut self, cost: &Cost, times: u64) { for (id, n) in cost { self.add(*id, n * times); } }
}

#[derive(Default)]
pub struct Factory {
    pub things: Vec<Thing>,
    pub at: HashMap<(i32, i32), usize>,
    pub(crate) by_id: HashMap<u32, usize>,
    /// Things that hand items on, furthest downstream first, so a full belt moves as one.
    pub(crate) order: Vec<usize>,
    /// Items that went through an output meter: which belt, and what.
    pub(crate) passed: Vec<(u32, u8)>,
}

impl Factory {
    pub fn get(&self, id: u32) -> Option<&Thing> { self.by_id.get(&id).map(|i| &self.things[*i]) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Thing> { self.by_id.get(&id).map(|i| &mut self.things[*i]) }

    /// Works out who is next to whom. Call after building, removing, turning or wiring.
    pub fn connect(&mut self, rules: &Rules) {
        self.at.clear();
        self.by_id.clear();
        for (i, t) in self.things.iter_mut().enumerate() {
            // Saves from before sizes were kept: these were 2 across.
            if t.size == 0 { t.size = if matches!(t.kind, Drill | Smelter | Buffer) { 2 } else { rules.building(t.kind).size }; }
            t.feeders.clear();
            t.listens_to.clear();
            t.last_from = None;
            self.by_id.insert(t.id, i);
            for at in t.tiles() { self.at.insert(at, i); }
        }
        let count = self.things.len();
        for i in 0..count {
            let t = &self.things[i];
            let look = |side: u8| self.at.get(&t.next_to(side)).copied();
            let outs = match t.kind {
                Belt | Buffer | Outlet | Drill | Smelter | Assembler | Tank | Sensor => [look(t.r), None, None],
                Splitter => [look(t.r + 3), look(t.r), look(t.r + 1)],
                _ => [None; 3],
            };
            let behind = look(t.r + 2);
            let wires: Vec<usize> = t.wires.iter().filter_map(|id| self.by_id.get(id).copied()).collect();
            let hands_on = t.kind != Sensor;
            self.things[i].outs = outs;
            self.things[i].behind = behind;
            if hands_on { for o in outs.into_iter().flatten() { self.things[o].feeders.push(i); } }
            for w in wires { self.things[w].listens_to.push(i); }
        }
        // Walk each line to its end, then list it backwards.
        self.order.clear();
        let mut seen = vec![false; count];
        for start in 0..count {
            let mut path = vec![(start, 0)];
            if std::mem::replace(&mut seen[start], true) { continue; }
            while let Some((i, n)) = path.last_mut() {
                let (i, side) = (*i, *n);
                if side == 3 || self.things[i].kind == Sensor {
                    self.order.push(i);
                    path.pop();
                    continue;
                }
                *n += 1;
                if let Some(o) = self.things[i].outs[side] {
                    if !std::mem::replace(&mut seen[o], true) { path.push((o, 0)); }
                }
            }
        }
    }

    /// A wired machine or belt runs only while one of its wires is on.
    fn runs(&self, i: usize) -> bool {
        if self.things[i].off { return false; }
        let from = &self.things[i].listens_to;
        from.is_empty() || from.iter().any(|w| self.things[*w].on)
    }

    /// One tick. Returns true if belts moved.
    pub fn step(&mut self, tick: u64, rules: &Rules, store: &mut Storage) -> bool {
        if tick % Meter::SLOT_TICKS == 0 { for t in &mut self.things { t.meter.roll(); } }
        self.think(tick);
        self.work(rules, store);
        let moves = tick % BELT_TICKS == 0;
        if moves { for n in 0..self.order.len() { self.hand_on(self.order[n], tick / BELT_TICKS, rules, store); } }
        moves
    }

    /// Logic. Every signal takes exactly one tick to pass through a gate, so
    /// loops behave and players can build memory, counters and more.
    fn think(&mut self, tick: u64) {
        let mut next = vec![];
        for (i, t) in self.things.iter().enumerate() {
            if !t.kind.is_logic() { continue; }
            let on = t.listens_to.iter().filter(|w| self.things[**w].on).count();
            let value = match t.kind {
                Lever => t.choice.n > 0,
                Clock => (tick / t.choice.n.max(1) as u64) % 2 == 1,
                Sensor => t.outs[0].is_some_and(|o| self.senses(o, t.choice.n)),
                And => on > 0 && on == t.listens_to.len(),
                Or | Lamp => on > 0,
                Xor => on % 2 == 1,
                Not => on == 0,
                Toggle => t.on != (on > 0 && !t.was),
                _ => false,
            };
            if value != t.on || (on > 0) != t.was { next.push((i, value, on > 0)); }
        }
        for (i, on, was) in next { (self.things[i].on, self.things[i].was) = (on, was); }
    }

    fn senses(&self, i: usize, enough: u32) -> bool {
        let t = &self.things[i];
        match t.kind {
            Belt | Splitter => t.held != 0,
            Buffer => t.out.1 >= enough.max(1),
            Drill | Smelter | Assembler => t.progress > 0,
            _ => t.on,
        }
    }

    fn work(&mut self, rules: &Rules, store: &mut Storage) {
        for i in 0..self.things.len() {
            if !matches!(self.things[i].kind, Outlet | Smelter | Assembler | Tank) || !self.runs(i) { continue; }
            let t = &mut self.things[i];
            if t.kind == Outlet {
                let item = t.choice.item;
                if t.out.1 == 0 && item != 0 && store.pay(&Cost::from([(item, 1)]), 1).is_ok() { t.out = (item, 1); }
                continue;
            }
            if t.kind == Tank {
                if t.out.1 == 0 { t.organize(store); }
                continue;
            }
            let Some(recipe) = rules.recipe(t.choice.recipe) else { continue };
            if t.progress > 0 {
                t.progress += 1;
                if t.progress > recipe.ticks {
                    t.progress = 0;
                    t.out = (recipe.makes.0, t.out.1 + recipe.makes.1);
                    t.total += recipe.makes.1 as u64;
                    t.meter.count(Flow::Made, recipe.makes.1);
                }
            }
            // Start the next one straight away if there's room for it.
            if t.progress == 0 && t.out.1 < recipe.makes.1 * 2 + 2 {
                let has = |id: &u8| t.stock.iter().find(|s| s.0 == *id).map_or(0, |s| s.1);
                if recipe.needs.iter().all(|(id, n)| has(id) >= *n) {
                    for s in &mut t.stock { s.1 -= recipe.needs.get(&s.0).copied().unwrap_or(0); }
                    t.progress = 1;
                }
            }
        }
    }

    /// Drills are run by the world, which owns the ground.
    pub fn drills(&self) -> Vec<usize> {
        (0..self.things.len()).filter(|i| self.things[*i].kind == Drill && self.things[*i].ground.1 > 0 && self.runs(*i)).collect()
    }

    /// Passes one item on from this thing, if whatever comes next will take it.
    fn hand_on(&mut self, i: usize, step: u64, rules: &Rules, store: &mut Storage) {
        let t = &self.things[i];
        let item = match t.kind {
            Belt | Splitter if t.held != 0 && t.arrived < step => t.held,
            Buffer | Outlet | Drill | Smelter | Assembler | Tank if t.out.1 > 0 => t.out.0,
            _ => return,
        };
        if !self.runs(i) { return; }
        let r = t.r;
        let sent = if t.kind == Splitter {
            let (sides, turn) = (t.choice.sides, t.turn);
            let chosen = if sides.contains(&item) { item } else { ANYTHING };
            // Take turns between the sides that want it, then try the overflow.
            [chosen, OVERFLOW].into_iter().find_map(|rule| {
                (0..3).map(|n| (turn + n) % 3).find(|s| {
                    sides[*s as usize] == rule && self.outs_accept(i, *s as usize, item, (r + 3 + s) % 4, step, rules, store)
                })
            }).inspect(|s| self.things[i].turn = (s + 1) % 3).is_some()
        } else {
            self.outs_accept(i, 0, item, r, step, rules, store)
        };
        if !sent { return; }
        let t = &mut self.things[i];
        if matches!(t.kind, Belt | Splitter) { t.held = 0; } else { t.out.1 -= 1; }
        t.meter.count(Flow::Out, 1);
        if t.gate { self.passed.push((t.id, item)); }
    }

    #[allow(clippy::too_many_arguments)]
    fn outs_accept(&mut self, i: usize, side: usize, item: u8, way: u8, step: u64, rules: &Rules, store: &mut Storage) -> bool {
        let Some(o) = self.things[i].outs[side] else { return false };
        let to = &self.things[o];
        if !to.takes(way, self.things[i].next_to(way)) { return false; }
        match to.kind {
            Belt | Splitter => {
                if to.held != 0 { return false; }
                // Belts take from behind and the sides, splitters only from behind.
                if if to.kind == Belt { to.outs[0] == Some(i) } else { to.behind != Some(i) } { return false; }
                // When lines merge they take turns, so neither gets stuck.
                if to.last_from == Some(i) && to.feeders.iter().any(|f| *f != i && self.waiting(*f, step)) { return false; }
                let to = &mut self.things[o];
                (to.held, to.arrived, to.came, to.last_from) = (item, step, way, Some(i));
            }
            Buffer => {
                if to.out.1 >= BUFFER_HOLDS || (to.out.1 > 0 && to.out.0 != item) { return false; }
                let to = &mut self.things[o];
                to.out = (item, to.out.1 + 1);
            }
            Smelter | Assembler => {
                let Some(need) = rules.recipe(to.choice.recipe).and_then(|r| r.needs.get(&item)) else { return false };
                let to = &mut self.things[o];
                match to.stock.iter_mut().find(|s| s.0 == item) {
                    Some(s) if s.1 >= need * 2 + 2 => return false,
                    Some(s) => s.1 += 1,
                    None => to.stock.push((item, 1)),
                }
            }
            Inlet | Tank => {
                if store.room(item) == 0 { return false; }
                store.add(item, 1);
                self.things[o].total += 1;
            }
            _ => return false,
        }
        self.things[o].meter.count(Flow::In, 1);
        true
    }

    /// Has something ready for the belt it points at. Splitters may be waiting
    /// for another side, so nobody holds back for them.
    fn waiting(&self, i: usize, step: u64) -> bool {
        let t = &self.things[i];
        self.runs(i) && match t.kind {
            Belt => t.held != 0 && t.arrived < step,
            Splitter => false,
            _ => t.out.1 > 0,
        }
    }
}
