//! The arena: a small, pure copy of a universe's physics in which residents can watch a
//! population, not just one contact. A patch of ground (matter sampled from their world,
//! random matter, or empty), a few kinds placed on it, a number of epochs, a fixed light or
//! the world's own sky. Each trial draws its chance from its own seed, so the same request
//! always gives the same runs, and the universe itself is never touched.

use std::collections::HashMap;

use crate::laws::Laws;
use crate::rng::{hash_bytes, mix, Stream};
use crate::universe::{distance, Universe};

/// Kin of a placed pattern: tapes within this many values of it (shift-tolerant).
pub const KIN: usize = 8;

pub struct Placement {
    pub body: Vec<u8>,
    pub copies: u32,
    /// Centre of a square block; `None` scatters the copies over the arena.
    pub at: Option<(usize, usize)>,
}

pub enum Ground {
    /// Tapes drawn (with replacement) from this pool, e.g. all matter in the resident's world.
    Matter(Vec<Vec<u8>>),
    Random,
    /// Every value the null byte.
    Empty,
}

pub struct Spec {
    pub size: usize,
    pub epochs: u64,
    /// Fixed light everywhere; `None` keeps the world's suns, ambient and seasons.
    pub light: Option<u32>,
    pub ground: Ground,
    pub place: Vec<Placement>,
    /// Kin are counted at epoch 0 and every `every` epochs after.
    pub every: u64,
}

pub struct Run {
    pub trial: u64,
    /// Per placement, kin counts at each checkpoint.
    pub series: Vec<Vec<u32>>,
    /// The most common exact patterns at the end, with their counts.
    pub top: Vec<(Vec<u8>, u32)>,
    /// Distinct patterns with at least 4 copies at the end.
    pub forms: u32,
    pub steps: u64,
}

pub fn run(laws: &Laws, spec: &Spec, trial: u64) -> Run {
    let mut l = laws.clone();
    l.seed = mix(laws.seed ^ mix(0xA2E4A ^ trial));
    if let Some(light) = spec.light {
        l.suns.clear();
        l.ambient = light.min(255) as u16;
        l.season = 0;
        l.drift = 0;
    }
    let size = spec.size;
    let len = l.tape_len;
    let mut s = Stream::new(l.seed ^ 0x9A0D);
    let mut u = Universe::big_bang(l.clone(), size, size);
    match &spec.ground {
        Ground::Random => {}
        Ground::Empty => u.tapes.iter_mut().for_each(|b| *b = l.null),
        Ground::Matter(pool) if !pool.is_empty() => {
            for c in 0..size * size {
                let t = &pool[s.below(pool.len() as u64) as usize];
                u.tapes[c * len..(c + 1) * len].copy_from_slice(&t[..len]);
            }
        }
        Ground::Matter(_) => {}
    }
    for p in &spec.place {
        let n = (p.copies as usize).min(size * size);
        let cells: Vec<usize> = match p.at {
            Some((x, y)) => {
                let side = (n as f64).sqrt().ceil() as usize;
                (0..n)
                    .map(|k| {
                        let (dx, dy) = ((k % side) as isize - side as isize / 2, (k / side) as isize - side as isize / 2);
                        let cx = (x as isize + dx).rem_euclid(size as isize) as usize;
                        let cy = (y as isize + dy).rem_euclid(size as isize) as usize;
                        cy * size + cx
                    })
                    .collect()
            }
            None => (0..n).map(|_| s.below((size * size) as u64) as usize).collect(),
        };
        for c in cells {
            u.tapes[c * len..(c + 1) * len].copy_from_slice(&p.body[..len]);
        }
    }
    let kin = |u: &Universe| -> Vec<u32> {
        spec.place
            .iter()
            .map(|p| u.tapes.chunks(len).filter(|t| distance(t, &p.body) <= KIN).count() as u32)
            .collect()
    };
    let mut series: Vec<Vec<u32>> = vec![Vec::new(); spec.place.len()];
    let mut push = |counts: Vec<u32>| counts.into_iter().enumerate().for_each(|(i, c)| series[i].push(c));
    push(kin(&u));
    let every = spec.every.max(1);
    for e in 1..=spec.epochs {
        u.step();
        if e % every == 0 || e == spec.epochs {
            push(kin(&u));
        }
    }
    let mut counts: HashMap<u64, (u32, usize)> = HashMap::new();
    for (c, t) in u.tapes.chunks(len).enumerate() {
        counts.entry(hash_bytes(t)).or_insert((0, c)).0 += 1;
    }
    let mut top: Vec<(u32, usize)> = counts.values().copied().collect();
    top.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let forms = top.iter().filter(|(n, _)| *n >= crate::universe::MIN_COPIES).count() as u32;
    let top = top
        .into_iter()
        .take(5)
        .filter(|(n, _)| *n >= 2)
        .map(|(n, c)| (u.tapes[c * len..(c + 1) * len].to_vec(), n))
        .collect();
    Run { trial, series, top, forms, steps: u.steps_acc }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(ground: Ground) -> Spec {
        Spec { size: 16, epochs: 128, light: Some(200), ground, place: vec![], every: 64 }
    }

    #[test]
    fn same_trial_same_run_and_trials_differ() {
        let laws = Laws::bff(7);
        let body: Vec<u8> = (0..laws.tape_len as u8).collect();
        let mk = || Spec { place: vec![Placement { body: body.clone(), copies: 9, at: Some((8, 8)) }], ..spec(Ground::Random) };
        let (a, b, c) = (run(&laws, &mk(), 1), run(&laws, &mk(), 1), run(&laws, &mk(), 2));
        assert_eq!(a.series, b.series);
        assert_eq!(a.top, b.top);
        assert_eq!(a.series[0][0], 9, "nine copies placed, nine kin at epoch 0");
        assert_eq!(a.series[0].len(), 3);
        assert!(a.steps != c.steps || a.series != c.series, "different trials draw different chance");
    }

    #[test]
    fn empty_ground_is_null() {
        let laws = Laws::bff(3);
        let r = run(&laws, &Spec { epochs: 0, ..spec(Ground::Empty) }, 0);
        assert_eq!(r.top[0].1, 256);
        assert!(r.top[0].0.iter().all(|&v| v == laws.null));
    }
}
