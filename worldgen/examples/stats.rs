//! `cargo run --release -p worldgen --example stats` : what a typical world is made of.
use worldgen::{noise::seed_from_text, *};
fn main() {
    let (mut kinds, mut total) = ([0u64; 16], 0u64);
    let t = std::time::Instant::now();
    for seed in 0..10 { for b in overview(seed_from_text(&seed.to_string())) { kinds[b as usize & 15] += 1; total += 1; } }
    println!("whole map: {} ms", t.elapsed().as_millis() / 10);
    let names = ["deep", "sea", "fresh", "sand", "grass", "dirt", "rock", "snow", "tree", "stone", "iron", "copper", "coal", "limestone", "clay", "oil"];
    for (n, name) in names.iter().enumerate() { println!("{name:10} {:5.2}%", kinds[n] as f64 * 100.0 / total as f64); }
}
