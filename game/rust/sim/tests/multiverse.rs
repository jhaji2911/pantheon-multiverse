use sim::multiverse::*;
use sim::{Laws, Steer, GLIDER};

#[test]
fn places_are_fixed_and_neighbours_are_alike() {
    assert_eq!(name((0, 0, 0)), "Home");
    assert_eq!(name((8, -3, 2)), name((8, -3, 2)));
    assert_eq!(begin((8, -3, 2), 1).fingerprint(), begin((8, -3, 2), 1).fingerprint());
    let gap = |a: Laws, b: Laws| (a.heat - b.heat).abs() + (a.gravity - b.gravity).abs() + (a.light - b.light).abs();
    let (mut near, mut far) = (0.0, 0.0);
    for i in 10..210 { near += gap(Laws::of(i, 5, 1), Laws::of(i + 1, 5, 1)); far += gap(Laws::of(i, 5, 1), Laws::of(i + 5000, 900, 1)); }
    assert!(near < far * 0.75, "{near} {far}");
}

#[test]
fn wishes_come_true() {
    let l = |w| { let p = find(w, (4000, -2000, 3)); Laws::of(p.0, p.1, p.2) };
    assert!(l(Wish::Frozen).heat < 0.35 && l(Wish::Burning).heat > 1.65);
    assert!(l(Wish::Weightless).gravity < 0.35 && l(Wish::Folded).warp > 0.6);
}

#[test]
fn other_universes_keep_living() {
    let mut m = Multiverse::new((0, 0, 0), 1);
    m.wake((2, 0, 0), begin((2, 0, 0), 1));
    let t = m.away[0].world.time;
    for _ in 0..300 { m.step(Steer::default()); }
    assert!(m.away[0].world.time > t + 3.0);
    assert!(m.enter((2, 0, 0), 0) && m.here.place == (2, 0, 0) && m.away[0].place == (0, 0, 0));
    assert!(!m.enter((9, 9, 9), 0));
}

#[test]
fn shifting_carries_you_and_your_kin() {
    let mut m = Multiverse::new((0, 0, 0), 1);
    m.wake((2, 0, 0), begin((2, 0, 0), 1));
    let id = m.here.world.creatures.iter().find(|c| c.kind as usize == GLIDER).unwrap().id;
    m.here.world.become_creature(id);
    let genes = m.here.world.you().unwrap().genes;
    let total = m.here.world.creatures.len() + m.away[0].world.creatures.len();
    let kin = m.shift((2, 0, 0)).unwrap();
    assert_eq!(m.here.place, (2, 0, 0));
    assert_eq!(m.here.world.you().unwrap().genes, genes);
    assert_eq!(m.here.world.creatures.len() + m.away[0].world.creatures.len(), total);
    assert!(m.away[0].world.you().is_none() && kin <= 8);
}

#[test]
fn a_split_makes_two_futures() {
    let mut m = Multiverse::new((0, 0, 0), 1);
    assert_eq!(m.split(), 1);
    assert_eq!(m.here.world.fingerprint(), m.away[0].world.fingerprint());
    m.here.world.laws.heat = 0.2;
    for _ in 0..900 { m.here.world.step(Steer::default()); m.away[0].world.step(Steer::default()); }
    assert_ne!(m.here.world.fingerprint(), m.away[0].world.fingerprint());
    assert_eq!(m.split(), 2);
}

#[test]
fn only_a_few_stay_awake() {
    let mut m = Multiverse::new((0, 0, 0), 1);
    let w = begin((1, 0, 0), 1);
    for i in 1..12 { m.wake((i, 0, 0), w.clone()); }
    assert_eq!(m.away.len() + 1, AWAKE);
    assert!(m.awake((11, 0, 0)) && !m.awake((1, 0, 0)));
}
