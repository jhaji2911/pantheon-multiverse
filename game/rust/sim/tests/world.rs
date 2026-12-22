use sim::*;

fn run(place: (i32, i32, i32), scale: usize, seed: u64, seconds: f32) -> World {
    let mut w = World::new(place, scale, seed);
    for _ in 0..(seconds / DT) as usize { w.step(Steer::default()); }
    w
}

#[test]
fn same_seed_same_world() {
    assert_eq!(run((0, 0, 0), 1, 7, 120.0).fingerprint(), run((0, 0, 0), 1, 7, 120.0).fingerprint());
    assert_ne!(run((0, 0, 0), 1, 7, 20.0).fingerprint(), run((0, 0, 0), 1, 8, 20.0).fingerprint());
}

#[test]
fn a_copy_continues_identically() {
    let mut a = run((0, 0, 0), 1, 3, 30.0);
    let mut b = a.clone();
    for _ in 0..900 { a.step(Steer::default()); b.step(Steer::default()); }
    assert_eq!(a.fingerprint(), b.fingerprint());
}

#[test]
fn home_keeps_all_five_species() {
    let alive = (0..6).filter(|&s| run((0, 0, 0), 1, s, 600.0).counts.iter().all(|&n| n > 0)).count();
    assert!(alive >= 5, "only {alive} of 6 Home worlds kept every species for 6 years");
}

#[test]
fn a_frozen_world_dies_of_cold() {
    let mut w = World::new((0, 0, 0), 1, 1);
    w.laws.heat = 0.0;
    for _ in 0..(300.0 / DT) as usize { w.step(Steer::default()); }
    assert!(w.deaths[Cause::Climate as usize] > 0);
    assert!(w.creatures.len() < 40, "{} alive", w.creatures.len());
}

#[test]
fn lineages_adapt_to_a_warmer_world() {
    let mut w = World::new((0, 0, 0), 2, 5);
    w.laws.heat = 1.3;
    let mean = |w: &World| w.creatures.iter().map(|c| c.genes.climate).sum::<f32>() / w.creatures.len() as f32;
    let before = mean(&w);
    for _ in 0..(600.0 / DT) as usize { w.step(Steer::default()); }
    assert!(mean(&w) > before + 0.05, "{} to {}", before, mean(&w));
}

#[test]
fn a_steered_body_goes_where_it_is_told() {
    let mut w = World::new((0, 0, 0), 1, 2);
    let id = w.creatures.iter().find(|c| c.kind as usize == MOTE).unwrap().id;
    assert!(w.become_creature(id));
    let x = w.you().unwrap().x;
    for _ in 0..60 { w.step(Steer { on: true, angle: 0.0 }); }
    if let Some(y) = w.you() { assert!(wrap(y.x - x, w.size()) > 30.0); }
}
