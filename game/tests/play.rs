use game::factory::{Choice, Kind, NOTHING, OVERFLOW};
use game::world::{Pad, Place, Save};
use game::{Ask, Mode, Rules, World};
use worldgen::item;

fn rules() -> Rules { Rules::parse(include_str!("../../game.json")).unwrap() }

/// A creative world with a big pad, and helpers that build relative to it.
struct Lab { w: World, r: Rules, x: i32, y: i32 }
impl Lab {
    fn new() -> Lab {
        let r = rules();
        let mut w = World::new(&r, "test", Mode::Creative, Save::default());
        w.enter(1, "TEST22");
        let (sx, sy) = w.spawn;
        for n in 0..4000 {
            let (x, y) = (sx + n % 60 * 5 - 150, sy + n / 60 * 5 - 150);
            if w.lay_pad(&r, Pad { x, y, w: 30, h: 16 }).is_ok() { return Lab { w, r, x, y }; }
        }
        panic!("no room")
    }
    fn put(&mut self, kind: Kind, x: i32, y: i32, r: u8, choice: Option<Choice>) -> u32 {
        self.w.build(&self.r, &[Place { kind, x: self.x + x, y: self.y + y, r, choice }]).unwrap();
        self.id(x, y)
    }
    fn id(&self, x: i32, y: i32) -> u32 { self.w.factory.things[self.w.factory.at[&(self.x + x, self.y + y)]].id }
    fn belts(&mut self, x0: i32, x1: i32, y: i32) { for x in x0..=x1 { self.put(Kind::Belt, x, y, 0, None); } }
    fn supply(&mut self, x: i32, y: i32, item: u8) -> u32 { self.put(Kind::Outlet, x, y, 0, Some(Choice { item, ..Default::default() })) }
    fn wire(&mut self, from: u32, to: u32) { self.w.handle(&self.r, 1, Ask::Wire { from, to }); }
    fn flip(&mut self, id: u32, on: bool) { self.w.handle(&self.r, 1, Ask::Choose { id, choice: Choice { n: on as u32, ..Default::default() } }); }
    fn run(&mut self, ticks: u32) { for _ in 0..ticks { self.w.step(&self.r); } }
    fn on(&self, id: u32) -> bool { self.w.factory.get(id).unwrap().on }
    fn total(&self, id: u32) -> u64 { self.w.factory.get(id).unwrap().total }
}

#[test]
fn a_belt_carries_four_a_second_and_loses_nothing() {
    let mut l = Lab::new();
    l.supply(0, 0, item::STONE);
    l.belts(1, 10, 0);
    let end = l.put(Kind::Inlet, 11, 0, 0, None);
    l.run(20 * 20);
    let first = l.total(end);
    l.run(20 * 10);
    assert_eq!(l.total(end) - first, 40);
}

#[test]
fn a_blocked_belt_fills_up_and_waits() {
    let mut l = Lab::new();
    l.supply(0, 0, item::STONE);
    l.belts(1, 6, 0);
    l.run(200);
    assert!((1..=6).all(|x| l.w.factory.get(l.id(x, 0)).unwrap().held == item::STONE));
}

#[test]
fn merging_lines_take_turns() {
    let mut l = Lab::new();
    l.supply(0, 1, item::STONE);
    l.belts(1, 6, 1);
    l.put(Kind::Outlet, 3, 0, 1, Some(Choice { item: item::COAL, ..Default::default() })); // from the side
    let sort = l.put(Kind::Splitter, 7, 1, 0, Some(Choice { sides: [NOTHING, item::STONE, item::COAL], ..Default::default() }));
    let stone = l.put(Kind::Inlet, 8, 1, 0, None);
    let coal = l.put(Kind::Inlet, 7, 2, 0, None);
    l.run(20 * 60);
    let (s, c) = (l.total(stone) as i64, l.total(coal) as i64);
    assert!((s - c).abs() <= 2 && s + c > 200, "{s} stone, {c} coal through {sort}");
}

#[test]
fn splitters_share_evenly_and_overflow_last() {
    let mut l = Lab::new();
    l.supply(0, 5, item::STONE);
    l.belts(1, 2, 5);
    let s = l.put(Kind::Splitter, 3, 5, 0, None);
    let ends = [l.put(Kind::Inlet, 3, 4, 0, None), l.put(Kind::Inlet, 4, 5, 0, None), l.put(Kind::Inlet, 3, 6, 0, None)];
    l.run(20 * 30);
    let got = ends.map(|e| l.total(e));
    assert!(got.iter().max().unwrap() - got.iter().min().unwrap() <= 1, "{got:?}");
    l.w.handle(&l.r, 1, Ask::Choose { id: s, choice: Choice { sides: [OVERFLOW, 0, NOTHING], ..Default::default() } });
    l.run(200);
    assert_eq!((l.total(ends[0]), l.total(ends[2])), (got[0], got[2]), "nothing overflows while the front is open");
}

#[test]
fn a_production_line_makes_motors() {
    let mut l = Lab::new();
    let recipe = |recipe| Some(Choice { recipe, ..Default::default() });
    // One belt carries both ingredients, in the amounts the tank was told to send.
    l.put(Kind::Tank, 0, 0, 0, Some(Choice { send: [(18, 2), (19, 4), (0, 0), (0, 0)], ..Default::default() }));
    l.belts(5, 7, 2);
    l.put(Kind::Assembler, 8, 1, 0, recipe(9));
    let end = l.put(Kind::Inlet, 11, 2, 0, None);
    l.run(20 * 63);
    assert!((18..=21).contains(&l.total(end)), "{}", l.total(end)); // one every 3 seconds
}

#[test]
fn gates_tell_the_truth() {
    let mut l = Lab::new();
    let (a, b) = (l.put(Kind::Lever, 0, 0, 0, None), l.put(Kind::Lever, 0, 2, 0, None));
    let gates = [Kind::And, Kind::Or, Kind::Xor, Kind::Not].map(|k| l.put(k, 3, k as i32 % 15, 0, None));
    for g in gates { l.wire(a, g); l.wire(b, g); }
    for (x, y) in [(false, false), (false, true), (true, false), (true, true)] {
        l.flip(a, x);
        l.flip(b, y);
        l.run(3);
        assert_eq!(gates.map(|g| l.on(g)), [x && y, x || y, x != y, !(x || y)], "{x} {y}");
    }
}

/// The point of it all: players can build something that counts.
#[test]
fn memories_make_a_counter() {
    let mut l = Lab::new();
    let button = l.put(Kind::Lever, 0, 0, 0, None);
    // Each memory flips when the one before turns off, which a NOT turns into "on".
    let bits = [2, 4, 6].map(|x| l.put(Kind::Toggle, x, 0, 0, None));
    let nots = [2, 4].map(|x| l.put(Kind::Not, x, 2, 0, None));
    l.wire(button, bits[0]);
    for n in 0..2 { l.wire(bits[n], nots[n]); l.wire(nots[n], bits[n + 1]); }
    l.run(10);
    let read = |l: &Lab| bits.iter().enumerate().map(|(n, b)| (l.on(*b) as u32) << n).sum::<u32>();
    let start = read(&l);
    for presses in 1..=10 {
        l.flip(button, true);
        l.run(10);
        l.flip(button, false);
        l.run(10);
        assert_eq!(read(&l), (start + presses) % 8);
    }
}

#[test]
fn a_wire_stops_a_machine() {
    let mut l = Lab::new();
    let tap = l.supply(0, 0, item::STONE);
    let end = l.put(Kind::Inlet, 1, 0, 0, None);
    let switch = l.put(Kind::Lever, 0, 3, 0, None);
    l.wire(switch, tap);
    l.run(100);
    assert_eq!(l.total(end), 0);
    l.flip(switch, true);
    l.run(100);
    assert!(l.total(end) > 15);
}

#[test]
fn the_example_works() {
    let r = rules();
    let mut w = World::new(&r, "genesis", Mode::Creative, Save::default());
    w.enter(1, "TEST22");
    w.handle(&r, 1, Ask::Example);
    for _ in 0..20 * 120 { w.step(&r); }
    let find = |k| w.factory.things.iter().find(|t| t.kind == k).unwrap();
    assert!(find(Kind::Inlet).total > 30, "gears arrive: {}", find(Kind::Inlet).total);
    let held = find(Kind::Buffer).out.1;
    assert!((20..=23).contains(&held), "the logic stops the buffer near 20, not {held}");
}

#[test]
fn building_rules() {
    let mut l = Lab::new();
    let r = rules();
    let try_at = |l: &mut Lab, kind, x, y| l.w.build(&r, &[Place { kind, x, y, r: 0, choice: None }]);
    let (x, y) = (l.x, l.y);
    assert!(try_at(&mut l, Kind::Smelter, x - 1, y).is_err(), "machines need a pad under all of them");
    assert!(try_at(&mut l, Kind::Smelter, x, y).is_ok());
    assert!(try_at(&mut l, Kind::Belt, x + 1, y + 1).is_err(), "no building on top of things");
    assert!(try_at(&mut l, Kind::Drill, x + 5, y + 5).is_err(), "no drills on pads");
    let near = |id| worldgen::nearest(l.w.seed, x, y, id, 40, |_, _| false).unwrap();
    let (iron, water) = (near(item::IRON), near(item::WATER));
    assert!(try_at(&mut l, Kind::Belt, water.0, water.1).is_err(), "no building on water");
    assert!(try_at(&mut l, Kind::Belt, iron.0, iron.1).is_ok(), "logistics go on open ground");
    assert!(l.w.lay_pad(&r, Pad { x: iron.0, y: iron.1, w: 1, h: 1 }).is_err(), "pads don't bury ore");
    l.w.handle(&r, 1, Ask::Remove { list: vec![iron] });
    assert!(try_at(&mut l, Kind::Drill, iron.0, iron.1).is_ok());
    for _ in 0..400 { l.w.step(&r); }
    assert_eq!(l.w.factory.things.last().unwrap().out, (item::IRON, 5));
}

/// Somewhere clear, out of the way of the spot a test uses.
fn place_tank(w: &mut World, r: &Rules) {
    let (x, y) = w.spawn;
    let mut tank = |n: i32| w.build(r, &[Place { kind: Kind::Tank, x: x + 8 + n % 8 * 5, y: y + n / 8 * 5, r: 0, choice: None }]);
    assert!((0..64).any(|n| tank(n).is_ok()));
    assert!((0..64).all(|n| tank(n).unwrap_err().contains("already have")), "only one each");
}

#[test]
fn machines_have_one_way_in() {
    let made = |x: i32, y: i32, r: u8| {
        let mut l = Lab::new();
        let smelter = l.put(Kind::Smelter, 5, 5, 0, Some(Choice { recipe: 1, ..Default::default() }));
        l.put(Kind::Outlet, x, y, r, Some(Choice { item: item::IRON, ..Default::default() }));
        l.run(200);
        l.total(smelter)
    };
    assert!(made(4, 6, 0) > 0, "the middle of the back");
    for (x, y, r) in [(4, 5, 0), (4, 7, 0), (6, 4, 1), (6, 8, 3), (8, 6, 2)] { assert_eq!(made(x, y, r), 0, "{x} {y}"); }
}

#[test]
fn the_tank_takes_items_on_three_sides() {
    let r = rules();
    let mut w = World::new(&r, "test", Mode::Creative, Save::default());
    let lab = Lab::new();
    w.lay_pad(&r, Pad { x: lab.x, y: lab.y, w: 30, h: 16 }).unwrap();
    let mut l = Lab { w, r, ..lab };
    let tank = l.put(Kind::Tank, 5, 5, 0, None);
    for (x, y, r) in [(4, 7, 0), (7, 4, 1), (7, 10, 3), (10, 7, 2), (4, 6, 0)] { l.put(Kind::Outlet, x, y, r, Some(Choice { item: item::COAL, ..Default::default() })); }
    l.run(100);
    let held = |x, y| l.w.factory.get(l.id(x, y)).unwrap().out.1;
    assert!((59..=61).contains(&l.total(tank)), "{}", l.total(tank)); // four a second through each of three
    assert_eq!((held(10, 7), held(4, 6)), (1, 1), "the way out and off-center are closed");
}

fn told(w: &mut World, kind: &str) -> Vec<serde_json::Value> {
    w.mail.drain(..).filter_map(|m| match m.1 { game::world::Out::Text(t) => serde_json::from_str::<serde_json::Value>(&t).ok(), _ => None }).filter(|v| v["type"] == kind).collect()
}

#[test]
fn stats_show_what_a_machine_manages() {
    let mut l = Lab::new();
    l.supply(0, 6, item::IRON);
    l.belts(1, 4, 6);
    let smelter = l.put(Kind::Smelter, 5, 5, 0, Some(Choice { recipe: 1, ..Default::default() }));
    l.belts(8, 9, 6);
    l.put(Kind::Inlet, 10, 6, 0, None);
    l.run(20 * 40);
    let look = |l: &Lab, x, y| l.w.describe(&l.r, l.x + x, l.y + y)["thing"]["stats"].clone();
    let s = look(&l, 6, 6);
    assert_eq!((&s["in"], &s["made"], &s["out"]), (&serde_json::json!([60, 60]), &serde_json::json!([60, 60]), &serde_json::json!([60, 60])));
    assert_eq!((&s["loaded"], &s["power"]), (&serde_json::json!([[3, 4, 4]]), &serde_json::json!(40)));
    assert_eq!(look(&l, 3, 6)["out"], serde_json::json!([60, 240]));
    l.w.handle(&l.r, 1, Ask::Switch { id: smelter, on: false });
    l.run(20 * 30);
    assert_eq!(look(&l, 6, 6)["made"], serde_json::json!([0, 60]));
    l.w.handle(&l.r, 1, Ask::Switch { id: smelter, on: true });
    l.run(20 * 30);
    assert_eq!(look(&l, 6, 6)["made"], serde_json::json!([60, 60]));
}

#[test]
fn a_meter_counts_what_leaves_a_pad() {
    let mut l = Lab::new();
    let Lab { x, y, .. } = l;
    // Off whichever end of the pad has dry ground beside it.
    let (at, step, r) = [(29, 1, 0u8), (0, -1, 2)].into_iter().find(|(at, step, _)| (1..=3).all(|n| { let t = l.w.tile(x + at + step * n, y + 4); !t.ground.is_water() && t.land == 0 })).expect("open ground");
    l.put(Kind::Outlet, at - step * 2, 4, r, Some(Choice { item: item::COAL, ..Default::default() }));
    for n in -1..=1 { l.put(Kind::Belt, at + step * n, 4, r, None); }
    l.put(Kind::Inlet, at + step * 2, 4, 0, None);
    l.run(20 * 30);
    let last = told(&mut l.w, "meters").pop().unwrap();
    assert_eq!(last["list"], serde_json::json!([[l.id(at, 4), [[item::COAL, 240]]]]));
}

#[test]
fn groups_copy_move_and_go() {
    let mut l = Lab::new();
    let r = rules();
    let switch = l.put(Kind::Lever, 0, 0, 0, None);
    let smelter = l.put(Kind::Smelter, 2, 0, 0, None);
    l.wire(switch, smelter);
    let (x, y) = (l.x, l.y);
    let at = |kind, dx, dy| Place { kind, x: x + dx, y: y + dy, r: 0, choice: None };
    l.w.handle(&r, 1, Ask::Paste { pads: vec![], things: vec![at(Kind::Lever, 0, 5), at(Kind::Smelter, 2, 5)], wires: vec![(0, 1)] });
    assert_eq!(l.w.factory.get(l.id(0, 5)).unwrap().wires, [l.id(2, 5)]);
    // One bad spot and nothing at all is built.
    let count = l.w.factory.things.len();
    l.w.handle(&r, 1, Ask::Paste { pads: vec![], things: vec![at(Kind::Lever, 0, 9), at(Kind::Smelter, 2, 5)], wires: vec![] });
    assert_eq!(l.w.factory.things.len(), count);
    // A move onto its own old tiles, keeping the wire and the ids.
    let to = |id, dx, dy| game::world::Shift { id, x: x + dx, y: y + dy, r: 1 };
    l.w.handle(&r, 1, Ask::Move { pads: vec![], things: vec![to(switch, 1, 0), to(smelter, 3, 1)] });
    assert_eq!((l.id(1, 0), l.id(5, 3)), (switch, smelter));
    assert_eq!(l.w.factory.get(switch).unwrap().wires, [smelter]);
    // Pads can't go, or shrink, from under a machine.
    let pads = l.w.pads.clone();
    l.w.handle(&r, 1, Ask::Demolish { ids: vec![switch], pads: vec![(x, y)] });
    l.w.handle(&r, 1, Ask::Resize { x, y, to: Pad { x, y, w: 4, h: 4 } });
    assert_eq!((l.w.pads.clone(), l.id(1, 0)), (pads, switch));
    l.w.handle(&r, 1, Ask::Resize { x, y, to: Pad { x, y, w: 30, h: 12 } });
    assert_eq!(l.w.pads, [Pad { x, y, w: 30, h: 12 }]);
    let all = l.w.factory.things.iter().map(|t| t.id).collect();
    l.w.handle(&r, 1, Ask::Demolish { ids: all, pads: vec![(x, y)] });
    assert!(l.w.pads.is_empty() && l.w.factory.things.is_empty());
}

#[test]
fn pasting_costs_and_moving_is_free() {
    let mut r = rules();
    r.era = 3;
    let mut save = Save::default();
    save.storage.tanks.insert(13, 3); // enough copper for three belts
    let mut w = World::new(&r, "test", Mode::Story, save);
    w.enter(1, "TEST22");
    place_tank(&mut w, &r);
    let (x, y) = w.spawn;
    let belt = |n| Place { kind: Kind::Belt, x: x + n, y, r: 0, choice: None };
    w.handle(&r, 1, Ask::Paste { pads: vec![], things: (0..4).map(belt).collect(), wires: vec![] });
    assert_eq!((w.storage.has(13), w.factory.things.len()), (3, 1), "too dear, so nothing is built");
    w.handle(&r, 1, Ask::Paste { pads: vec![], things: (0..3).map(belt).collect(), wires: vec![] });
    assert_eq!((w.storage.has(13), w.factory.things.len()), (0, 4));
    // Everything at once, the inventory tank too.
    let things = w.factory.things.iter().map(|t| game::world::Shift { id: t.id, x: t.x, y: t.y + 1, r: t.r }).collect();
    w.handle(&r, 1, Ask::Move { pads: vec![], things });
    assert!(told(&mut w, "refused").iter().all(|m| !m["text"].as_str().unwrap().contains("tank first")));
    assert_eq!((w.storage.has(13), w.factory.things.len()), (0, 4));
}

#[test]
fn drills_like_ore_and_sand_but_not_rock() {
    let r = rules();
    let mut l = Lab::new();
    let seed = l.w.seed;
    let (mut lone, mut sand, mut rock) = (None, None, None);
    for n in 0..400 * 400 {
        let (x, y) = (l.w.spawn.0 + n % 400 - 200, l.w.spawn.1 + n / 400 - 200);
        let t: Vec<_> = (0..9).map(|i| worldgen::tile(seed, x + i % 3, y + i / 3)).collect();
        if t.iter().any(|t| t.ground.is_water() || t.land != 0) || (0..9).any(|i| l.w.factory.at.contains_key(&(x + i % 3, y + i / 3)) || l.w.pads[0].x <= x + i % 3 && x < l.w.pads[0].x + 30 && l.w.pads[0].y <= y + 2 && y < l.w.pads[0].y + 16) { continue; }
        let ore = t.iter().filter(|t| t.deposit != 0).count();
        if ore == 1 && t.iter().any(|t| t.deposit == item::IRON) { lone = Some((x, y)); }
        if ore == 0 && t.iter().all(|t| t.item() == item::SAND) { sand = Some((x, y)); }
        if ore == 0 && t.iter().all(|t| t.item() == item::STONE) { rock = Some((x, y)); }
    }
    let mut drill = |(x, y)| l.w.build(&r, &[Place { kind: Kind::Drill, x, y, r: 0, choice: None }]).map(|_| l.w.factory.things.last().unwrap().ground);
    assert_eq!(drill(lone.expect("some edge of an iron patch")), Ok((item::IRON, 1)));
    assert_eq!(drill(sand.expect("a beach")), Ok((item::SAND, 9)));
    if let Some(rock) = rock { assert!(drill(rock).is_err()); }
}

#[test]
fn story_takes_the_cost_from_tanks() {
    let mut r = rules();
    let mut save = Save::default();
    for id in [13, 16] { save.storage.tanks.insert(id, 100); }
    let mut w = World::new(&r, "test", Mode::Story, save);
    w.enter(1, "TEST22");
    let (x, y) = w.spawn;
    let buffer = |w: &mut World, r: &Rules, x| w.build(r, &[Place { kind: Kind::Buffer, x, y, r: 0, choice: None }]);
    assert!(buffer(&mut w, &r, x).unwrap_err().contains("Copper era"));
    r.era = 2;
    assert!(w.build(&r, &[Place { kind: Kind::Belt, x, y, r: 0, choice: None }]).unwrap_err().contains("inventory tank first"));
    place_tank(&mut w, &r);
    assert_eq!((w.storage.has(13), w.storage.has(16)), (100, 100), "the tank is free");
    buffer(&mut w, &r, x).unwrap();
    assert_eq!((w.storage.has(13), w.storage.has(16)), (96, 96));
    w.handle(&r, 1, Ask::Remove { list: vec![(x + 1, y + 1)] });
    assert_eq!((w.storage.has(13), w.storage.has(16)), (100, 100), "removing gives it back");
    w.storage.tanks.insert(13, 3);
    assert!(buffer(&mut w, &r, x).unwrap_err().contains("copper bar"));
    assert_eq!((w.storage.has(13), w.storage.has(16)), (3, 100), "nothing is taken if you're short");
}

#[test]
fn gathering_fills_a_tank_then_stops() {
    let r = rules();
    let mut w = World::new(&r, "test", Mode::Story, Save::default());
    w.enter(1, "TEST22");
    let at = |id| worldgen::nearest(w.seed, w.spawn.0, w.spawn.1, id, 40, |_, _| false).unwrap();
    let (tree, water, iron) = (at(item::TREE), at(item::WATER), at(item::IRON));
    let wood = w.tile(tree.0, tree.1).amount as u64;
    let gather = |w: &mut World, p: (i32, i32), ticks| for _ in 0..ticks { w.handle(&r, 1, Ask::Gather { x: p.0, y: p.1 }); w.step(&r); };
    gather(&mut w, tree, 10);
    assert_eq!(w.storage.has(item::TREE), 0, "nowhere to keep it yet");
    place_tank(&mut w, &r);
    gather(&mut w, tree, 100);
    assert_eq!((w.storage.has(item::TREE), w.tile(tree.0, tree.1).deposit), (wood, 0));
    gather(&mut w, water, 1000);
    assert_eq!(w.storage.has(item::WATER), r.tank);
    gather(&mut w, iron, 20);
    assert_eq!(w.storage.has(item::IRON), 0, "iron needs a later era");
}

/// Stopping and restarting must not change what a factory does.
#[test]
fn saving_changes_nothing() {
    let r = rules();
    let mut a = World::new(&r, "genesis", Mode::Creative, Save::default());
    a.enter(1, "TEST22");
    a.handle(&r, 1, Ask::Example);
    for _ in 0..500 { a.step(&r); }
    let text = serde_json::to_string(&a.save()).unwrap();
    let mut b = World::new(&r, "genesis", Mode::Creative, serde_json::from_str(&text).unwrap());
    for _ in 0..500 { a.step(&r); b.step(&r); }
    let all = |w: &World| serde_json::to_string(&w.save()).unwrap();
    let count = |w: &World| w.factory.things.iter().map(|t| t.total).sum::<u64>();
    assert_eq!(count(&a), count(&b));
    assert_eq!(all(&a).len(), all(&b).len());
}

/// Drills and smelters grew from 2 tiles to 3. Factories built before that must keep running.
#[test]
fn old_saves_keep_their_small_machines() {
    let r = rules();
    let l = Lab::new();
    let (x, y) = (l.x, l.y);
    let thing = |id: u32, kind: &str, dx: i32, dy: i32, choice: &str| format!(r#"{{"id":{id},"kind":"{kind}","x":{},"y":{},"r":0,"choice":{choice}}}"#, x + dx, y + dy);
    // As the old game saved them: no sizes, with belts right up against a 2-tile smelter.
    let things = [
        thing(1, "outlet", 0, 0, r#"{"item":3}"#), thing(2, "belt", 1, 0, "{}"), thing(3, "smelter", 2, 0, r#"{"recipe":1}"#),
        thing(4, "belt", 4, 0, "{}"), thing(5, "inlet", 5, 0, "{}"),
    ].join(",");
    let save: Save = serde_json::from_str(&format!(r#"{{"next_id":6,"things":[{things}]}}"#)).unwrap();
    let mut w = World::new(&r, "test", Mode::Creative, save);
    for _ in 0..400 { w.step(&r); }
    assert_eq!(w.factory.get(3).unwrap().size, 2);
    assert!(w.factory.get(5).unwrap().total > 12, "{}", w.factory.get(5).unwrap().total);
    // And again after the new game has saved it.
    let again: Save = serde_json::from_str(&serde_json::to_string(&w.save()).unwrap()).unwrap();
    let w = World::new(&r, "test", Mode::Creative, again);
    assert_eq!([3, 4, 5].map(|id| w.factory.get(id).unwrap().size), [2, 1, 1]);
}

/// `cargo test --release -p game -- --ignored --nocapture`
#[test]
#[ignore]
fn how_fast_is_a_big_factory() {
    let mut l = Lab::new();
    for y in 0..16 { l.supply(0, y, item::STONE); l.belts(1, 28, y); l.put(Kind::Inlet, 29, y, 0, None); }
    // Copy the same lines many times over, away from the map's rules.
    let base = l.w.factory.things.clone();
    for n in 1..40 { for t in &base { let mut t = t.clone(); t.y += n * 100; t.id += n as u32 * 10_000; l.w.factory.things.push(t); } }
    l.w.factory.connect(&l.r);
    let t = std::time::Instant::now();
    l.run(1000);
    println!("{} things: {:.2} ms a tick (a tick is 50 ms)", l.w.factory.things.len(), t.elapsed().as_secs_f64());
}
