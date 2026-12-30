use worldgen::{noise::seed_from_text, *};

#[test]
fn same_seed_same_map() {
    let s = seed_from_text("hello");
    assert_eq!(chunk_bytes(s, -3, 7), chunk_bytes(s, -3, 7));
    assert_ne!(chunk_bytes(s, 0, 0), chunk_bytes(seed_from_text("hello!"), 0, 0));
}

/// Tiles must not depend on which chunk they were made with, or seams appear.
#[test]
fn chunks_line_up() {
    let s = seed_from_text("seams");
    for (cx, cy) in [(0, 0), (-1, -1), (5, -9), (20, -14)] {
        for (n, t) in chunk(s, cx, cy).iter().enumerate() {
            let (i, j) = ((n % SIDE) as i32, (n / SIDE) as i32);
            assert_eq!(*t, tile(s, cx * CHUNK - 1 + i, cy * CHUNK - 1 + j));
        }
    }
}

/// Every new world must start somewhere playable.
#[test]
fn starts_have_the_basics() {
    for n in 0..200 {
        let s = seed_from_text(&n.to_string());
        let (x, y) = spawn(s);
        assert_eq!(tile(s, x, y).ground, Ground::Grass, "seed {n} starts off grass");
        for id in [1, 2, 3, 4, 5, 7, 10, 11] {
            let (tx, ty) = nearest(s, x, y, id, 6, |_, _| false).unwrap_or_else(|| panic!("seed {n}: no item {id}"));
            // The far corner of the starting area is the most this can be.
            assert!((tx - x).pow(2) + (ty - y).pow(2) <= 2 * START_REACH.pow(2), "seed {n}: item {id} is too far");
        }
    }
}

/// Nobody should need a bridge to finish an era.
#[test]
fn home_has_everything() {
    for n in 0..60 {
        let s = seed_from_text(&n.to_string());
        let (x, y) = spawn(s);
        for id in item::FOUND {
            assert!(nearest(s, x, y, id, 40, |_, _| false).is_some(), "seed {n} has no item {id} at home");
        }
    }
}

/// Walk everywhere reachable on dry land or fresh water: it must never touch another land.
#[test]
fn lands_are_apart() {
    for n in 0..40 {
        let s = seed_from_text(&n.to_string());
        let picture = overview(s);
        let side = MAP_SIDE as i32;
        let dry = |i: i32, j: i32| ![0, 1, 15].contains(&(picture[(j * side + i) as usize] & 15));
        let at = |k: i32| k * MAP_STEP - EDGE + MAP_STEP / 2;
        let (x, y) = spawn(s);
        let mut todo = vec![((x + EDGE) / MAP_STEP, (y + EDGE) / MAP_STEP)];
        let mut seen = vec![false; picture.len()];
        let mut size = 0;
        while let Some((i, j)) = todo.pop() {
            if i < 0 || j < 0 || i >= side || j >= side || seen[(j * side + i) as usize] || !dry(i, j) { continue; }
            seen[(j * side + i) as usize] = true;
            size += 1;
            assert_eq!(tile(s, at(i), at(j)).land, 0, "seed {n}: home touches another land");
            todo.extend([(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)]);
        }
        assert!(size > 25_000, "seed {n}: home is only {size} dots");
        let abroad = (0..side * side).filter(|k| dry(k % side, k / side) && !seen[*k as usize]).count();
        assert!(abroad > 1_000, "seed {n}: hardly any other land");
        for k in 0..side { assert!(!dry(k, 0) && !dry(0, k) && !dry(k, side - 1) && !dry(side - 1, k), "seed {n}: land at the edge"); }
    }
}

/// `nearest` takes shortcuts; check it against the slow, obvious way.
#[test]
fn nearest_is_nearest() {
    let s = seed_from_text("near");
    let (x, y) = spawn(s);
    for id in [2, 3, 7, 11] {
        let d = |(a, b): (i32, i32)| (a - x).pow(2) + (b - y).pow(2);
        let slow = (-90..=90).flat_map(|j| (-90..=90).map(move |i| (x + i, y + j)))
            .filter(|p| { let t = tile(s, p.0, p.1); (if t.deposit != 0 { t.deposit } else { t.ground.yields() }) == id })
            .map(d).min().unwrap();
        assert_eq!(d(nearest(s, x, y, id, 10, |_, _| false).unwrap()), slow);
    }
}

/// If this fails, saved worlds would change shape. Either undo the change or
/// raise GENERATOR_VERSION and update the number.
#[test]
fn map_has_not_changed() {
    let s = seed_from_text("genesis");
    let mut sum = 0u64;
    for cy in -8..8 { for cx in -8..8 { for b in chunk_bytes(s, cx * 4, cy * 4) { sum = sum.wrapping_mul(31).wrapping_add(b as u64); } } }
    assert_eq!(sum, 6612317843590844736, "fingerprint {sum}");
}
