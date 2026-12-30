//! Makes the map. Give it a seed and a chunk position and it returns the same
//! ground, water and resources every time, so nothing here needs to be saved.
pub mod noise;
use noise::{hash, layered, smooth, unit};

/// Raise this whenever a change below would alter existing maps.
pub const GENERATOR_VERSION: i64 = 2;

/// A chunk is 32 x 32 tiles, sent with a 1-tile border so edges draw cleanly.
pub const CHUNK: i32 = 32;
pub const SIDE: usize = CHUNK as usize + 2;
/// Two bytes a tile: (ground + deposit x 16), then height.
pub const CHUNK_BYTES: usize = SIDE * SIDE * 2;
/// Furthest tile from the middle of the world, in any direction.
pub const EDGE: i32 = 1024;
/// The whole-world picture is this many dots across, one for every MAP_STEP tiles.
pub const MAP_STEP: i32 = 4;
pub const MAP_SIDE: usize = (EDGE * 2 / MAP_STEP) as usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Ground { Deep, Sea, Fresh, Sand, Grass, Dirt, Rock, Snow }
use Ground::*;

/// Everything that can be collected. The numbers match "id" in game.json.
pub mod item {
    pub const TREE: u8 = 1;
    pub const STONE: u8 = 2;
    pub const IRON: u8 = 3;
    pub const COPPER: u8 = 4;
    pub const COAL: u8 = 5;
    pub const LIMESTONE: u8 = 6;
    pub const CLAY: u8 = 7;
    pub const OIL: u8 = 8;
    // These come from the ground itself and never run out.
    pub const SAND: u8 = 10;
    pub const WATER: u8 = 11;
    /// Everything found in the world.
    pub const FOUND: [u8; 10] = [TREE, STONE, IRON, COPPER, COAL, LIMESTONE, CLAY, OIL, SAND, WATER];
}

impl Ground {
    pub fn is_water(self) -> bool { matches!(self, Deep | Sea | Fresh) }

    /// What digging here gives when there's no deposit on top. 0 is nothing: soil is just soil.
    pub fn yields(self) -> u8 {
        match self {
            Deep | Sea | Fresh => item::WATER,
            Sand => item::SAND,
            Grass | Dirt => 0,
            Rock | Snow => item::STONE,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tile {
    pub ground: Ground,
    /// 0 for none, otherwise an item id.
    pub deposit: u8,
    /// How much the deposit starts with.
    pub amount: u32,
    pub height: u8,
    /// Which land this belongs to: 0 is home, the rest are across the sea.
    pub land: u8,
}

impl Tile {
    /// The item you'd get here, or 0.
    pub fn item(&self) -> u8 { if self.deposit != 0 { self.deposit } else { self.ground.yields() } }
    pub fn pack(&self) -> u8 { self.ground as u8 | self.deposit << 4 }
}

/// How each deposit is scattered. The world is cut into squares `spacing` tiles
/// wide, and each square has `chance` of holding one patch.
struct Patch {
    id: u8,
    spacing: i32,
    chance: f64,
    radius: (f64, f64),
    amount: (f64, f64),
    grows_on: &'static [Ground],
    near_fresh_water: bool,
}

const LAND: &[Ground] = &[Grass, Dirt, Rock];
#[rustfmt::skip]
const PATCHES: &[Patch] = &[
    Patch { id: item::OIL,       spacing: 150, chance: 0.75, radius: (1.8, 3.6), amount: (4000.0, 9000.0), grows_on: &[Sand, Dirt, Grass, Sea], near_fresh_water: false },
    Patch { id: item::IRON,      spacing: 64,  chance: 0.75, radius: (3.0, 6.0), amount: (300.0, 700.0),   grows_on: LAND, near_fresh_water: false },
    Patch { id: item::COPPER,    spacing: 70,  chance: 0.75, radius: (2.8, 5.4), amount: (300.0, 600.0),   grows_on: LAND, near_fresh_water: false },
    Patch { id: item::COAL,      spacing: 76,  chance: 0.75, radius: (3.0, 6.0), amount: (300.0, 700.0),   grows_on: LAND, near_fresh_water: false },
    Patch { id: item::LIMESTONE, spacing: 84,  chance: 0.70, radius: (3.0, 5.5), amount: (300.0, 600.0),   grows_on: &[Grass, Dirt, Rock, Sand], near_fresh_water: false },
    Patch { id: item::CLAY,      spacing: 26,  chance: 0.80, radius: (2.0, 4.5), amount: (80.0, 200.0),    grows_on: &[Grass, Dirt, Sand], near_fresh_water: true },
    Patch { id: item::STONE,     spacing: 38,  chance: 0.70, radius: (1.4, 3.0), amount: (100.0, 260.0),   grows_on: LAND, near_fresh_water: false },
];

/// One patch near the chunk being made.
struct Spot { kind: &'static Patch, x: f64, y: f64, radius: f64, rich: f64, salt: u64 }

struct Land { ground: Ground, height: f64, wet: f64, by_fresh: bool, land: u8 }

/// An island: its middle and rough radius. The coastline is bent by noise later.
#[derive(Clone, Copy, Debug)]
pub struct Isle { pub x: f64, pub y: f64, pub radius: f64 }

/// The home island in the middle, with smaller lands around it.
pub fn isles(seed: u64) -> [Isle; 9] {
    const D: f64 = std::f64::consts::FRAC_1_SQRT_2;
    const AROUND: [(f64, f64); 8] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D), (-1.0, 0.0), (-D, -D), (0.0, -1.0), (D, -D)];
    let mut all = [Isle { x: 0.0, y: 0.0, radius: 500.0 }; 9];
    for (n, (dx, dy)) in AROUND.into_iter().enumerate() {
        let roll = |k| unit(seed ^ 21, n as i32, k);
        // Corners have more room than sides.
        let away = if dx * dy == 0.0 { 780.0 } else { 840.0 } + roll(0) * 30.0;
        all[n + 1] = Isle { x: dx * away + roll(1) * 50.0 - 25.0, y: dy * away + roll(2) * 50.0 - 25.0, radius: 60.0 + roll(3) * 50.0 };
    }
    all
}

/// The shape of the land at one tile, before any deposits.
fn land(seed: u64, isles: &[Isle], x: i32, y: i32) -> Land {
    let (fx, fy) = (x as f64, y as f64);
    // Nudging the position bends straight-looking shapes into natural ones.
    let bx = fx + smooth(seed ^ 11, fx / 90.0, fy / 90.0) * 26.0;
    let by = fy + smooth(seed ^ 12, fx / 90.0, fy / 90.0) * 26.0;

    // How far inland this is, in tiles; negative means out at sea.
    let cx = bx + smooth(seed ^ 13, fx / 250.0, fy / 250.0) * 75.0;
    let cy = by + smooth(seed ^ 14, fx / 250.0, fy / 250.0) * 75.0;
    let (mut inland_by, mut which) = (f64::MIN, 0);
    for (n, i) in isles.iter().enumerate() {
        let mut d = i.radius - ((cx - i.x).powi(2) + (cy - i.y).powi(2)).sqrt();
        // Big bays and headlands, so home isn't a circle.
        if n == 0 { d += (layered(seed ^ 16, fx / 260.0, fy / 260.0, 2) * 260.0 - 25.0).clamp(-190.0, 60.0); }
        if d > inland_by { inland_by = d; which = n as u8; }
    }
    let rim = (EDGE - 40) as f64 - fx.abs().max(fy.abs()); // always open sea at the edge
    let coast = inland_by.min(rim) / 200.0 + layered(seed ^ 15, fx / 60.0, fy / 60.0, 3) * 0.12;
    let hills = 0.1 + (layered(seed ^ 1, bx / 300.0, by / 300.0, 5) * 1.25 + 0.18).max(0.0);
    let base = coast.min(hills).max(-0.4);
    // Mountains: ridges that only rise where the land is already high.
    let ridge = 1.0 - layered(seed ^ 2, bx / 170.0, by / 170.0, 4).abs() * 2.6;
    let inland = ((base - 0.12) / 0.4).clamp(0.0, 1.0);
    let mut height = base + ridge.max(0.0) * inland * 0.55;

    let dry = layered(seed ^ 3, fx / 420.0 + 40.0, fy / 420.0, 3);
    let wet = layered(seed ^ 4, fx / 120.0, fy / 120.0 + 40.0, 3);

    // Rivers follow the line where one noise crosses zero; lakes fill its low spots.
    let river = smooth(seed ^ 5, bx / 230.0, by / 230.0).abs();
    let lake = smooth(seed ^ 6, bx / 75.0, by / 75.0) - 0.62;
    let width = 0.020 - 0.012 * (height / 0.7).clamp(0.0, 1.0);
    let lowland = height > 0.0 && height < 0.62;
    let fresh = lowland && (river < width || (lake > 0.0 && dry < 0.25));
    let by_fresh = lowland && !fresh && (river < width + 0.035 || (lake > -0.12 && dry < 0.25));
    if fresh { height = height.min(0.1); }

    let ground = if height < -0.16 { Deep }
        else if height < 0.0 { Sea }
        else if fresh { Fresh }
        else if height < 0.035 + 0.03 * wet { Sand }
        else if height > 0.98 { Snow }
        else if height > 0.72 { Rock }
        else if dry > 0.27 { Sand }
        else if dry > 0.17 || wet < -0.42 || height > 0.64 { Dirt }
        else { Grass };
    Land { ground, height, wet, by_fresh, land: which }
}

/// All the patches that could reach into this rectangle.
fn spots(seed: u64, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Spot> {
    let mut found = vec![];
    for kind in PATCHES {
        let reach = kind.radius.1 as i32 + 3;
        let salt = hash(seed, kind.id as i32, 77);
        for cy in (y0 - reach).div_euclid(kind.spacing)..=(y1 + reach).div_euclid(kind.spacing) {
            for cx in (x0 - reach).div_euclid(kind.spacing)..=(x1 + reach).div_euclid(kind.spacing) {
                if unit(salt, cx, cy) >= kind.chance { continue; }
                let roll = |n: u64| unit(salt ^ n, cx, cy);
                let between = |(a, b): (f64, f64), t: f64| a + (b - a) * t;
                found.push(Spot {
                    kind,
                    x: (cx as f64 + roll(1)) * kind.spacing as f64,
                    y: (cy as f64 + roll(2)) * kind.spacing as f64,
                    radius: between(kind.radius, roll(3)),
                    rich: between(kind.amount, roll(4)),
                    salt,
                });
            }
        }
    }
    found
}

fn fill(seed: u64, isles: &[Isle], x: i32, y: i32, spots: &[Spot]) -> Tile {
    let land = land(seed, isles, x, y);
    let (mut deposit, mut amount) = (0, 0);
    for s in spots {
        let (dx, dy) = (x as f64 - s.x, y as f64 - s.y);
        if dx.abs() > s.radius + 2.0 || dy.abs() > s.radius + 2.0 { continue; }
        if !s.kind.grows_on.contains(&land.ground) || (s.kind.near_fresh_water && !land.by_fresh) { continue; }
        // A wobbly edge, richest in the middle.
        let edge = s.radius * (1.0 + 0.35 * smooth(s.salt, x as f64 / 3.0, y as f64 / 3.0));
        let away = (dx * dx + dy * dy).sqrt() / edge;
        if away >= 1.0 { continue; }
        // Lands across the sea are worth the bridge.
        let bonus = if land.land == 0 { 1.0 } else { 4.0 };
        deposit = s.kind.id;
        amount = (s.rich * (1.0 - 0.6 * away) * bonus) as u32;
        break;
    }
    if deposit == 0 {
        // Trees: thick woods where it's wet, scattered ones elsewhere.
        let chance = match land.ground {
            Grass => ((land.wet + 0.05) * 2.6).clamp(0.02, 0.72),
            Dirt => 0.015,
            _ => 0.0,
        };
        let roll = unit(seed ^ 9, x, y);
        if roll < chance {
            deposit = item::TREE;
            amount = 4 + (hash(seed ^ 10, x, y) % 5) as u32;
        }
    }
    Tile { ground: land.ground, deposit, amount, height: ((land.height + 0.6) * 128.0).clamp(0.0, 255.0) as u8, land: land.land }
}

pub fn tile(seed: u64, x: i32, y: i32) -> Tile {
    fill(seed, &isles(seed), x, y, &spots(seed, x, y, x, y))
}

/// One chunk with its border, row by row.
pub fn chunk(seed: u64, cx: i32, cy: i32) -> Vec<Tile> {
    let (x0, y0) = (cx * CHUNK - 1, cy * CHUNK - 1);
    let end = SIDE as i32 - 1;
    let near = spots(seed, x0, y0, x0 + end, y0 + end);
    let isles = isles(seed);
    (0..=end).flat_map(|j| (0..=end).map(move |i| (i, j))).map(|(i, j)| fill(seed, &isles, x0 + i, y0 + j, &near)).collect()
}

/// A chunk in the compact form the browser draws from.
pub fn chunk_bytes(seed: u64, cx: i32, cy: i32) -> Vec<u8> {
    chunk(seed, cx, cy).iter().flat_map(|t| [t.pack(), t.height]).collect()
}

/// The whole world as a small picture, one byte a dot. The low half is the ground
/// (0-7) or, from 8 up, the deposit on it (id + 7). The high half is light and shade.
pub fn overview(seed: u64) -> Vec<u8> {
    let isles = isles(seed);
    let side = MAP_SIDE as i32;
    let at = |n: i32| n * MAP_STEP - EDGE + MAP_STEP / 2;
    let mut out = Vec::with_capacity(MAP_SIDE * MAP_SIDE);
    let mut above = vec![0i32; MAP_SIDE];
    for row in (0..side).step_by(16) {
        for j in row..row + 16 {
            let mut before = 0;
            for bx in (0..side).step_by(16) {
                let near = spots(seed, at(bx), at(j), at(bx + 15), at(j));
                for i in bx..bx + 16 {
                    let t = fill(seed, &isles, at(i), at(j), &near);
                    let h = t.height as i32;
                    let light = match t.ground {
                        Fresh => 0.0,
                        Deep | Sea => (h - 70) as f64 * 0.35,
                        _ => (h * 2 - before - above[i as usize]) as f64 * 0.9,
                    };
                    let kind = if t.deposit == 0 { t.ground as u8 } else { t.deposit + 7 };
                    out.push(kind | ((light / 3.5 + 8.0).clamp(0.0, 15.0) as u8) << 4);
                    before = h;
                    above[i as usize] = h;
                }
            }
        }
    }
    out
}

/// The closest place on the home island to get an item, looking chunk by chunk in growing squares.
/// `used_up` lets the caller skip deposits the player has already emptied.
pub fn nearest(seed: u64, x: i32, y: i32, id: u8, max_chunks: i32, used_up: impl Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    let (cx, cy) = (x.div_euclid(CHUNK), y.div_euclid(CHUNK));
    let isles = isles(seed);
    let mut best: Option<(i64, i32, i32)> = None;
    for ring in 0..=max_chunks {
        // Nothing in this ring can be closer than this, so stop once it can't win.
        let floor = ((ring - 1).max(0) * CHUNK) as i64;
        if best.is_some_and(|b| b.0 <= floor * floor) { break; }
        for j in -ring..=ring {
            for i in -ring..=ring {
                if i.abs().max(j.abs()) != ring { continue; }
                let (ax, ay) = ((cx + i) * CHUNK, (cy + j) * CHUNK);
                let near = spots(seed, ax, ay, ax + CHUNK - 1, ay + CHUNK - 1);
                // Skip the slow part when no patch of this kind is close by.
                if (item::STONE..=item::OIL).contains(&id) && !near.iter().any(|s| s.kind.id == id) { continue; }
                for ty in ay..ay + CHUNK {
                    for tx in ax..ax + CHUNK {
                        if tx.abs() > EDGE || ty.abs() > EDGE { continue; }
                        let t = fill(seed, &isles, tx, ty, &near);
                        if t.land != 0 { continue; }
                        let gives = if t.deposit != 0 && !used_up(tx, ty) { t.deposit } else { t.ground.yields() };
                        // Bare rock can be picked up by hand, but only a deposit is worth walking to.
                        if id == item::STONE && t.deposit != id { continue; }
                        if gives != id { continue; }
                        let (dx, dy) = ((tx - x) as i64, (ty - y) as i64);
                        let d = dx * dx + dy * dy;
                        if best.is_none_or(|b| d < b.0) { best = Some((d, tx, ty)); }
                    }
                }
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// What a new world should have close to where the player starts.
const STARTER: &[u8] = &[item::TREE, item::STONE, item::IRON, item::COPPER, item::COAL, item::CLAY, item::SAND, item::WATER];
/// "Close" means within this many tiles, left, right, up or down.
pub const START_REACH: i32 = 80;

/// Finds a good place to start: dry grass with every basic resource nearby.
pub fn spawn(seed: u64) -> (i32, i32) {
    let isles = isles(seed);
    let mut best = (0, (0, 0));
    for ring in 0i32..24 {
        for j in -ring..=ring {
            for i in -ring..=ring {
                if i.abs().max(j.abs()) != ring { continue; }
                let (x, y) = (i * 48, j * 48);
                if land(seed, &isles, x, y).ground != Grass { continue; }
                let near = spots(seed, x - START_REACH, y - START_REACH, x + START_REACH, y + START_REACH);
                let (mut seen, mut fresh) = (0u32, false);
                for ty in (y - START_REACH..=y + START_REACH).step_by(2) {
                    for tx in (x - START_REACH..=x + START_REACH).step_by(2) {
                        let t = fill(seed, &isles, tx, ty, &near);
                        fresh |= t.ground == Fresh;
                        seen |= 1 << if t.deposit != 0 { t.deposit } else { t.ground.yields() };
                    }
                }
                let score = STARTER.iter().filter(|id| seen & (1 << **id) != 0).count() + fresh as usize;
                if score > best.0 { best = (score, (x, y)); }
                if score == STARTER.len() + 1 { return (x, y); }
            }
        }
    }
    best.1
}
