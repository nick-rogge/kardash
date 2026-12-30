//! Seeded randomness. Only whole-number hashing and basic arithmetic are used,
//! so a seed gives exactly the same map on every computer.

/// Scrambles a seed and a position into a random-looking number.
pub fn hash(seed: u64, x: i32, y: i32) -> u64 {
    let mut h = seed
        ^ (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(31);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// The same, as a number from 0 up to (not including) 1.
pub fn unit(seed: u64, x: i32, y: i32) -> f64 {
    (hash(seed, x, y) >> 11) as f64 / (1u64 << 53) as f64
}

/// Turns whatever the player typed into a seed.
pub fn seed_from_text(text: &str) -> u64 {
    text.trim().bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3))
}

fn slope(seed: u64, ix: i32, iy: i32, dx: f64, dy: f64) -> f64 {
    const D: f64 = std::f64::consts::FRAC_1_SQRT_2;
    match hash(seed, ix, iy) >> 61 {
        0 => dx,
        1 => -dx,
        2 => dy,
        3 => -dy,
        4 => (dx + dy) * D,
        5 => (dx - dy) * D,
        6 => (dy - dx) * D,
        _ => -(dx + dy) * D,
    }
}

/// Smooth rolling noise, roughly -1 to 1.
pub fn smooth(seed: u64, x: f64, y: f64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32, fy as i32);
    let (dx, dy) = (x - fx, y - fy);
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let (u, v) = (fade(dx), fade(dy));
    let top = mix(slope(seed, ix, iy, dx, dy), slope(seed, ix + 1, iy, dx - 1.0, dy), u);
    let bottom = mix(slope(seed, ix, iy + 1, dx, dy - 1.0), slope(seed, ix + 1, iy + 1, dx - 1.0, dy - 1.0), u);
    mix(top, bottom, v) * 1.5
}

/// Several layers of smooth noise: big shapes plus finer and finer detail.
pub fn layered(seed: u64, x: f64, y: f64, layers: u32) -> f64 {
    let (mut sum, mut size, mut freq, mut total) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..layers {
        sum += smooth(seed.wrapping_add(i as u64 * 7919), x * freq, y * freq) * size;
        total += size;
        size *= 0.5;
        freq *= 2.0;
    }
    sum / total
}
