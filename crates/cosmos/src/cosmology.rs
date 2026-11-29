//! The cosmos of a universe, above its chemistry.
//!
//! SIMULATED: a box of matter, its density rippled by the universe's own seed, collapses
//! under the universe's own gravity against its own expansion into a web of filaments and
//! halos. Each halo that holds together is a galaxy. Only basic IEEE operations (+ − × ÷ √)
//! touch this simulation, in a fixed order per particle, so it is bit-identical on any
//! machine and any thread count, like the chemistry below it.
//!
//! DERIVED: what a galaxy's matter has become — how many stars it formed and when, which
//! have died and into what (white dwarfs, neutron stars and pulsars, black holes) — follows
//! from its simulated mass and formation time and the universe's stellar constants. A
//! galaxy's individual stars, a star's planets and a planet's surface are computed from the
//! seed when someone looks, the same every time.

use std::collections::HashMap;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::rng::{draw, mix, Stream};

/// Particles per side of the initial lattice (SIDE³ particles in all).
pub const SIDE: usize = 12;
pub const BOX: f64 = 1000.0;
/// Steps of structure formation; after this the web is settled (stars keep evolving).
pub const FORMATION_STEPS: u32 = 256;
/// Chemistry epochs per cosmic step.
pub const EPOCHS_PER_STEP: u64 = 1024;
/// Particles a halo needs to count as a galaxy.
pub const MIN_GALAXY: usize = 10;
const DT: f64 = 1.0;
const SOFTEN2: f64 = 225.0;

pub fn cosmic_step(epoch: u64) -> u32 {
    (epoch / EPOCHS_PER_STEP).min(u32::MAX as u64) as u32
}

/// The universe's large-scale physics. Drawn at its big bang; a branch may nudge one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cosmic {
    /// Strength of gravity (multiplier).
    pub gravity: f64,
    /// Strength of expansion, which works against collapse (multiplier).
    pub expansion: f64,
    /// Size of the primordial ripples, as a fraction of the mean spacing of matter.
    pub ripples: f64,
    /// Share of a galaxy's gas turned into stars per dynamical time.
    pub star_efficiency: f64,
    /// Slope of the initial mass function: higher = fewer massive stars.
    pub imf_slope: f64,
    pub max_star_mass: f64,
    /// Lifetime of a mass-1 star, in cosmic steps.
    pub star_burn: f64,
    /// Stars born heavier than this end as black holes.
    pub collapse_mass: f64,
    /// Steps a newborn neutron star shines as a pulsar.
    pub pulsar_life: f64,
}

impl Cosmic {
    pub fn generate(seed: u64) -> Cosmic {
        let mut s = Stream::new(seed ^ 0xC05_0057);
        let u = |s: &mut Stream, lo: f64, hi: f64| lo + (hi - lo) * (s.below(1_000_001) as f64 / 1_000_000.0);
        Cosmic {
            gravity: u(&mut s, 0.5, 1.8),
            expansion: u(&mut s, 0.6, 1.6),
            ripples: u(&mut s, 0.15, 0.9),
            star_efficiency: u(&mut s, 0.02, 0.25),
            imf_slope: u(&mut s, 1.8, 2.9),
            max_star_mass: u(&mut s, 40.0, 150.0),
            star_burn: u(&mut s, 300.0, 3000.0),
            collapse_mass: u(&mut s, 15.0, 45.0),
            pulsar_life: u(&mut s, 5.0, 60.0),
        }
    }

    /// One constant changed by a branch, and a sentence saying which.
    pub fn perturb(&self, salt: u64) -> (Cosmic, String) {
        let mut s = Stream::new(salt ^ 0x9E7);
        let mut c = self.clone();
        let up = s.chance(500);
        let f = if up { 1.3 } else { 1.0 / 1.3 };
        let what = match s.below(6) {
            0 => { c.gravity = (c.gravity * f).clamp(0.3, 2.5); format!("gravity {:.2} → {:.2}", self.gravity, c.gravity) }
            1 => { c.expansion = (c.expansion * f).clamp(0.3, 2.2); format!("expansion {:.2} → {:.2}", self.expansion, c.expansion) }
            2 => { c.star_efficiency = (c.star_efficiency * f).clamp(0.01, 0.4); format!("star formation {:.3} → {:.3}", self.star_efficiency, c.star_efficiency) }
            3 => { c.imf_slope = (c.imf_slope * if up { 1.08 } else { 1.0 / 1.08 }).clamp(1.5, 3.2); format!("stellar mass slope {:.2} → {:.2}", self.imf_slope, c.imf_slope) }
            4 => { c.star_burn = (c.star_burn * f).clamp(150.0, 5000.0); format!("star lifetimes ×{:.2}", c.star_burn / self.star_burn) }
            _ => { c.collapse_mass = (c.collapse_mass * f).clamp(10.0, 60.0); format!("black-hole threshold {:.0} → {:.0}", self.collapse_mass, c.collapse_mass) }
        };
        (c, what)
    }
}

/// Constants in force from a cosmic step onward.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Era {
    pub from_step: u32,
    pub c: Cosmic,
}

/// A universe's cosmic history: the seed of its primordial ripples (shared by every branch
/// that descends from the same big bang) and the eras of its constants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CosmicLine {
    pub seed: u64,
    pub eras: Vec<Era>,
}

impl CosmicLine {
    pub fn big_bang(seed: u64) -> CosmicLine {
        CosmicLine { seed, eras: vec![Era { from_step: 0, c: Cosmic::generate(seed) }] }
    }

    pub fn at(&self, step: u32) -> &Cosmic {
        &self.eras.iter().rev().find(|e| e.from_step <= step).unwrap_or(&self.eras[0]).c
    }

    /// Identity of the history up to `step`, for caching.
    pub fn key(&self, step: u32) -> u64 {
        let mut h = self.seed;
        for e in self.eras.iter().filter(|e| e.from_step <= step) {
            h = mix(h ^ e.from_step as u64 ^ e.c.gravity.to_bits() ^ e.c.expansion.to_bits().rotate_left(7));
        }
        h
    }
}

/* ------------------------------------------------------------------ the web (simulated) */

#[derive(Clone, Debug)]
pub struct Web {
    pub step: u32,
    pub pos: Vec<[f64; 3]>,
    pub vel: Vec<[f64; 3]>,
    /// Step at which each particle first belonged to a galaxy (u32::MAX = never yet).
    pub bound_since: Vec<u32>,
    /// Gravity scale and softening² (calibrated defaults; exposed for experiments).
    pub g0: f64,
    pub soften2: f64,
    /// Steps for expansion to halve gravity's reach (at expansion 1).
    pub freeze: f64,
    /// Every galaxy that has ever formed, followed by its core from birth (a galaxy that
    /// falls into a cluster keeps orbiting in it until its core reaches another's).
    pub catalog: Vec<Tracked>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tracked {
    /// The particle at its core when it formed: its identity.
    pub core: usize,
    pub born: u32,
    /// Most matter it has held, in particles.
    pub mass: usize,
    pub mergers: u32,
    /// The galaxy it merged into, if it has.
    pub merged_into: Option<usize>,
    pub merged_at: u32,
}

/// Calibrated 2026-11-29 (examples/cosmo.rs): with these, weak-gravity universes stay nearly
/// dark, moderate ones form ~40 galaxies and a few clusters, strong ones a great cluster.
pub const G0: f64 = 250.0;
pub const FREEZE: f64 = 8.0;

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn lattice_value(seed: u64, x: i64, y: i64, z: i64) -> f64 {
    (draw(seed, x as u64, y as u64, z as u64) >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

/// Periodic value noise of period `n` cells, basic operations only.
fn noise(seed: u64, p: [f64; 3], n: i64) -> f64 {
    let fl = |v: f64| v.floor();
    let (x0, y0, z0) = (fl(p[0]), fl(p[1]), fl(p[2]));
    let (fx, fy, fz) = (smooth(p[0] - x0), smooth(p[1] - y0), smooth(p[2] - z0));
    let (ix, iy, iz) = (x0 as i64, y0 as i64, z0 as i64);
    let v = |dx: i64, dy: i64, dz: i64| lattice_value(seed, (ix + dx).rem_euclid(n), (iy + dy).rem_euclid(n), (iz + dz).rem_euclid(n));
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let x00 = lerp(v(0, 0, 0), v(1, 0, 0), fx);
    let x10 = lerp(v(0, 1, 0), v(1, 1, 0), fx);
    let x01 = lerp(v(0, 0, 1), v(1, 0, 1), fx);
    let x11 = lerp(v(0, 1, 1), v(1, 1, 1), fx);
    lerp(lerp(x00, x10, fy), lerp(x01, x11, fy), fz)
}

fn wrap(v: f64) -> f64 {
    if v < 0.0 {
        v + BOX
    } else if v >= BOX {
        v - BOX
    } else {
        v
    }
}

fn nearest(d: f64) -> f64 {
    if d > BOX / 2.0 {
        d - BOX
    } else if d < -BOX / 2.0 {
        d + BOX
    } else {
        d
    }
}

impl Web {
    /// The universe's first moment: matter on a lattice, displaced by its ripples.
    pub fn primordial(line: &CosmicLine) -> Web {
        let c = line.at(0);
        let spacing = BOX / SIDE as f64;
        let n = SIDE * SIDE * SIDE;
        let mut pos = Vec::with_capacity(n);
        let mut vel = Vec::with_capacity(n);
        for i in 0..n {
            let (x, y, z) = (i % SIDE, (i / SIDE) % SIDE, i / (SIDE * SIDE));
            let q = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
            let mut d = [0.0; 3];
            for (k, dk) in d.iter_mut().enumerate() {
                // two octaves of periodic ripples per axis
                let s = line.seed ^ (k as u64 + 1) * 0x9E37;
                // ripples on three scales, small ones strong: structure forms bottom-up
                let lo = noise(s, [q[0] / 3.0, q[1] / 3.0, q[2] / 3.0], (SIDE / 3) as i64);
                let mid = noise(s ^ 0x5A5A, [q[0] / 1.5, q[1] / 1.5, q[2] / 1.5], (SIDE * 2 / 3) as i64);
                let fine = noise(s ^ 0xA5A5, [q[0], q[1], q[2]], SIDE as i64);
                *dk = (lo * 0.3 + mid * 0.35 + fine * 0.35) * c.ripples * spacing;
            }
            pos.push([wrap(q[0] * spacing + d[0]), wrap(q[1] * spacing + d[1]), wrap(q[2] * spacing + d[2])]);
            vel.push([d[0] * 0.05, d[1] * 0.05, d[2] * 0.05]);
        }
        Web { step: 0, pos, vel, bound_since: vec![u32::MAX; n], g0: G0, soften2: SOFTEN2, freeze: FREEZE, catalog: Vec::new() }
    }

    /// One step of gravity against expansion (kick, then drift).
    pub fn advance(&mut self, line: &CosmicLine) {
        let c = line.at(self.step);
        // expansion dilutes gravity's reach over time (comoving gravity ~ 1/a), at the
        // universe's own rate: large scales freeze while small ones keep collapsing
        let g = self.g0 * c.gravity / (1.0 + c.expansion * self.step as f64 / self.freeze);
        let soften2 = self.soften2;
        let t = self.step as f64 + 16.0;
        let drag = 2.0 * c.expansion * (2.0 / 3.0) / t;
        let pos = &self.pos;
        let acc: Vec<[f64; 3]> = (0..pos.len())
            .into_par_iter()
            .map(|i| {
                let p = pos[i];
                let mut a = [0.0f64; 3];
                for (j, q) in pos.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let d = [nearest(q[0] - p[0]), nearest(q[1] - p[1]), nearest(q[2] - p[2])];
                    let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + soften2;
                    let inv = 1.0 / (r2 * r2.sqrt());
                    a[0] += d[0] * inv;
                    a[1] += d[1] * inv;
                    a[2] += d[2] * inv;
                }
                [a[0] * g, a[1] * g, a[2] * g]
            })
            .collect();
        for ((v, x), a) in self.vel.iter_mut().zip(self.pos.iter_mut()).zip(acc) {
            for k in 0..3 {
                v[k] += (a[k] - drag * v[k]) * DT;
                x[k] = wrap(x[k] + v[k] * DT);
            }
        }
        self.step += 1;
        if self.step % 16 == 0 {
            let step = self.step;
            for h in find_halos(self) {
                for &m in &h.members {
                    if self.bound_since[m] == u32::MAX {
                        self.bound_since[m] = step;
                    }
                }
            }
            self.track(step);
        }
    }

    /// Run until `step` (formation stops at FORMATION_STEPS).
    pub fn run_to(&mut self, line: &CosmicLine, step: u32) {
        while self.step < step.min(FORMATION_STEPS) {
            self.advance(line);
        }
    }

    /// Update the galaxy catalog: new cores are born, existing ones grow, cores that meet merge.
    fn track(&mut self, step: u32) {
        let peaks = find_galaxies(self);
        let mut member_of = vec![usize::MAX; self.pos.len()];
        for (p, h) in peaks.iter().enumerate() {
            for &m in &h.members {
                member_of[m] = p;
            }
        }
        // a peak with no living galaxy's core in it is a galaxy being born
        let mut cores_in: Vec<Vec<usize>> = vec![Vec::new(); peaks.len()];
        for (i, t) in self.catalog.iter().enumerate().filter(|(_, t)| t.merged_into.is_none()) {
            if member_of[t.core] != usize::MAX {
                cores_in[member_of[t.core]].push(i);
            }
        }
        for (p, h) in peaks.iter().enumerate() {
            if cores_in[p].is_empty() {
                cores_in[p].push(self.catalog.len());
                self.catalog.push(Tracked { core: peak_core(self, h), born: step, mass: 0, mergers: 0, merged_into: None, merged_at: 0 });
            }
        }
        // each particle of a peak belongs to the nearest living core in that peak; a galaxy
        // whose peak has dissolved keeps its last mass (its stars do not vanish)
        let mut owned = vec![0usize; self.catalog.len()];
        for (p, h) in peaks.iter().enumerate() {
            for &m in &h.members {
                let pm = self.pos[m];
                let best = cores_in[p].iter().copied().min_by(|&a, &b| {
                    let d = |i: usize| { let q = self.pos[self.catalog[i].core]; (0..3).map(|k| nearest(q[k] - pm[k]).powi(2)).sum::<f64>() };
                    d(a).partial_cmp(&d(b)).unwrap().then(a.cmp(&b))
                });
                if let Some(b) = best {
                    owned[b] += 1;
                }
            }
        }
        for (i, t) in self.catalog.iter_mut().enumerate() {
            if t.merged_into.is_none() && owned[i] > 0 {
                t.mass = owned[i];
            }
        }
        // cores closer than a seventh of the mean spacing have merged: the smaller joins the larger
        let merge2 = (BOX / SIDE as f64 / 7.0).powi(2);
        let alive: Vec<usize> = (0..self.catalog.len()).filter(|&i| self.catalog[i].merged_into.is_none()).collect();
        for (a_i, &a) in alive.iter().enumerate() {
            for &b in &alive[a_i + 1..] {
                if self.catalog[a].merged_into.is_some() || self.catalog[b].merged_into.is_some() {
                    continue;
                }
                let (pa, pb) = (self.pos[self.catalog[a].core], self.pos[self.catalog[b].core]);
                let d = [nearest(pb[0] - pa[0]), nearest(pb[1] - pa[1]), nearest(pb[2] - pa[2])];
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < merge2 {
                    let (big, small) = if (self.catalog[a].mass, std::cmp::Reverse(a)) >= (self.catalog[b].mass, std::cmp::Reverse(b)) { (a, b) } else { (b, a) };
                    let gained = self.catalog[small].mass;
                    self.catalog[small].merged_into = Some(big);
                    self.catalog[small].merged_at = step;
                    self.catalog[big].mass += gained;   // until the next census reassigns ownership
                    self.catalog[big].mergers += 1;
                }
            }
        }
    }

    pub fn digest(&self) -> u64 {
        let mut h = 0u64;
        for p in &self.pos {
            h = mix(h ^ p[0].to_bits() ^ p[1].to_bits().rotate_left(21) ^ p[2].to_bits().rotate_left(42));
        }
        h
    }
}

/* ------------------------------------------------------------------ galaxies */

#[derive(Clone, Debug)]
pub struct Halo {
    pub members: Vec<usize>,
}

/// Friends-of-friends: particles closer than a fifth of the mean spacing are linked; linked
/// groups of MIN_GALAXY or more are halos.
pub fn find_halos(web: &Web) -> Vec<Halo> {
    find_halos_linked(web, LINK)
}

/// Linking length as a fraction of the mean spacing of matter.
pub const LINK: f64 = 0.2;

pub fn find_halos_linked(web: &Web, b: f64) -> Vec<Halo> {
    let link = b * BOX / SIDE as f64;
    let cells = (BOX / link) as i64;
    let cell = |p: &[f64; 3]| -> (i64, i64, i64) {
        ((p[0] / link) as i64 % cells, (p[1] / link) as i64 % cells, (p[2] / link) as i64 % cells)
    };
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in web.pos.iter().enumerate() {
        grid.entry(cell(p)).or_default().push(i);
    }
    let n = web.pos.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let l2 = link * link;
    for i in 0..n {
        let (cx, cy, cz) = cell(&web.pos[i]);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let key = ((cx + dx).rem_euclid(cells), (cy + dy).rem_euclid(cells), (cz + dz).rem_euclid(cells));
                    if let Some(list) = grid.get(&key) {
                        for &j in list {
                            if j <= i {
                                continue;
                            }
                            let d = [nearest(web.pos[j][0] - web.pos[i][0]), nearest(web.pos[j][1] - web.pos[i][1]), nearest(web.pos[j][2] - web.pos[i][2])];
                            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < l2 {
                                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                                if a != b {
                                    parent[a.max(b)] = a.min(b);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut halos: Vec<Halo> = groups.into_values().filter(|g| g.len() >= MIN_GALAXY).map(|members| Halo { members }).collect();
    halos.sort_by(|a, b| b.members.len().cmp(&a.members.len()).then(a.members[0].cmp(&b.members[0])));
    halos
}

/// Galaxies are the dense cores of the web: a particle whose neighbourhood (within a third
/// of the mean spacing) is the densest within 60% of the mean spacing, and holds at least
/// GALAXY_DENSITY neighbours, is a galaxy's core; nearby particles belong to the nearest core.
/// A friends-of-friends group (`find_halos`) that holds several cores is a cluster.
pub const GALAXY_DENSITY: usize = 6;

pub fn find_galaxies(web: &Web) -> Vec<Halo> {
    let spacing = BOX / SIDE as f64;
    let (rn, rp) = (spacing / 3.0, spacing * 0.6);
    let cells = (BOX / rp) as i64;
    let cell = |p: &[f64; 3]| ((p[0] / rp) as i64 % cells, (p[1] / rp) as i64 % cells, (p[2] / rp) as i64 % cells);
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in web.pos.iter().enumerate() {
        grid.entry(cell(p)).or_default().push(i);
    }
    let near = |i: usize, r: f64| -> Vec<(usize, f64)> {
        let (cx, cy, cz) = cell(&web.pos[i]);
        let mut out = Vec::new();
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if let Some(list) = grid.get(&((cx + dx).rem_euclid(cells), (cy + dy).rem_euclid(cells), (cz + dz).rem_euclid(cells))) {
                        for &j in list {
                            let d = [nearest(web.pos[j][0] - web.pos[i][0]), nearest(web.pos[j][1] - web.pos[i][1]), nearest(web.pos[j][2] - web.pos[i][2])];
                            let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                            if j != i && d2 < r * r {
                                out.push((j, d2));
                            }
                        }
                    }
                }
            }
        }
        out
    };
    let n = web.pos.len();
    let density: Vec<usize> = (0..n).map(|i| near(i, rn).len()).collect();
    let cores: Vec<usize> = (0..n)
        .filter(|&i| density[i] >= GALAXY_DENSITY && near(i, rp).iter().all(|&(j, _)| (density[j], std::cmp::Reverse(j)) < (density[i], std::cmp::Reverse(i))))
        .collect();
    let mut owner: Vec<Option<(usize, f64)>> = vec![None; n];
    for (g, &c) in cores.iter().enumerate() {
        owner[c] = Some((g, -1.0));
        for (j, d2) in near(c, rp) {
            if owner[j].map_or(true, |(_, best)| d2 < best && best >= 0.0) {
                owner[j] = Some((g, d2));
            }
        }
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); cores.len()];
    for (i, o) in owner.iter().enumerate() {
        if let Some((g, _)) = o {
            members[*g].push(i);
        }
    }
    let mut gals: Vec<Halo> = members.into_iter().filter(|m| m.len() >= MIN_GALAXY).map(|members| Halo { members }).collect();
    gals.sort_by(|a, b| b.members.len().cmp(&a.members.len()).then(a.members[0].cmp(&b.members[0])));
    gals
}

/// The member nearest the centre of mass of a peak (its core).
fn peak_core(web: &Web, h: &Halo) -> usize {
    let r0 = web.pos[h.members[0]];
    let n = h.members.len() as f64;
    let mut c = [0.0; 3];
    for &m in &h.members {
        for k in 0..3 {
            c[k] += nearest(web.pos[m][k] - r0[k]) / n;
        }
    }
    *h.members.iter().min_by(|&&a, &&b| {
        let da: f64 = (0..3).map(|k| (nearest(web.pos[a][k] - r0[k]) - c[k]).powi(2)).sum();
        let db: f64 = (0..3).map(|k| (nearest(web.pos[b][k] - r0[k]) - c[k]).powi(2)).sum();
        da.partial_cmp(&db).unwrap().then(a.cmp(&b))
    }).unwrap()
}

/* ------------------------------------------------------------------ stars (derived) */

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Population {
    pub stellar_mass: f64,
    pub gas_left: f64,
    pub stars_alive: f64,
    pub by_class: Vec<(String, f64)>,
    pub white_dwarfs: f64,
    pub neutron_stars: f64,
    pub pulsars: f64,
    pub black_holes: f64,
    pub metallicity: f64,
    /// Stars formed per 8-step bin since the galaxy formed (its star-formation history).
    pub history: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Galaxy {
    pub id: u32,
    /// The cluster (friends-of-friends group) it sits in; u32::MAX if it stands alone.
    pub cluster: u32,
    pub particles: usize,
    pub centre: [f64; 3],
    pub radius: f64,
    pub dispersion: f64,
    pub spin: f64,
    pub formed: u32,
    /// Galaxies it has swallowed.
    pub mergers: u32,
    pub morphology: String,
    pub arms: u32,
    pub central_black_hole: f64,
    pub population: Population,
}

/// Stars per unit of stellar mass (a notional scale for counts shown to people).
pub const STARS_PER_MASS: f64 = 1.0e9;
const BARYONS: f64 = 0.16;
const BIN: u32 = 8;

/// Mass bins of the IMF: (lower, upper, share of stars by number, share of mass).
fn imf(c: &Cosmic) -> Vec<(f64, f64, f64, f64)> {
    let (lo, hi, nb) = (0.1f64, c.max_star_mass, 40);
    let r = (hi / lo).ln() / nb as f64;
    let mut out = Vec::with_capacity(nb);
    let (mut tn, mut tm) = (0.0, 0.0);
    for b in 0..nb {
        let a = lo * (r * b as f64).exp();
        let z = lo * (r * (b + 1) as f64).exp();
        let mid = (a * z).sqrt();
        let n = mid.powf(-c.imf_slope) * (z - a);
        out.push((a, z, n, n * mid));
        tn += n;
        tm += n * mid;
    }
    out.iter().map(|&(a, z, n, m)| (a, z, n / tn, m / tm)).collect()
}

pub fn lifetime(c: &Cosmic, mass: f64) -> f64 {
    c.star_burn * mass.powf(-2.5)
}

pub fn spectral_class(mass: f64) -> &'static str {
    if mass >= 16.0 { "O" } else if mass >= 2.1 { "B" } else if mass >= 1.4 { "A" } else if mass >= 1.04 { "F" } else if mass >= 0.8 { "G" } else if mass >= 0.45 { "K" } else { "M" }
}

/// What a galaxy of `mass` (particles) that formed at step `formed` has become by `step`.
pub fn population(line: &CosmicLine, mass: f64, formed: u32, step: u32) -> Population {
    let mut gas = BARYONS * mass;
    let mut history = Vec::new();
    let mut s = formed;
    let tdyn = 20.0;
    while s < step {
        let c = line.at(s);
        let made = gas * c.star_efficiency * BIN as f64 / tdyn;
        gas -= made;
        history.push(made);
        s += BIN;
    }
    let c = line.at(step);
    let bins = imf(c);
    let (mut alive, mut wd, mut ns, mut psr, mut bh, mut dead_mass) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut classes: Vec<(String, f64)> = ["O", "B", "A", "F", "G", "K", "M"].iter().map(|k| (k.to_string(), 0.0)).collect();
    let stellar: f64 = history.iter().sum();
    let mean_mass: f64 = bins.iter().map(|b| b.2 * (b.0 * b.1).sqrt()).sum();
    for (k, &made) in history.iter().enumerate() {
        let age = step.saturating_sub(formed + k as u32 * BIN) as f64;
        let stars = made * STARS_PER_MASS / mean_mass;
        for &(a, z, share, mshare) in &bins {
            let m = (a * z).sqrt();
            let count = stars * share;
            let life = lifetime(c, m);
            if age < life {
                alive += count;
                let cls = spectral_class(m);
                if let Some(e) = classes.iter_mut().find(|e| e.0 == cls) {
                    e.1 += count;
                }
            } else {
                dead_mass += made * mshare;
                if m >= c.collapse_mass {
                    bh += count;
                } else if m >= 8.0 {
                    ns += count;
                    if age - life < c.pulsar_life {
                        psr += count;
                    }
                } else {
                    wd += count;
                }
            }
        }
    }
    Population {
        stellar_mass: stellar,
        gas_left: gas,
        stars_alive: alive,
        by_class: classes,
        white_dwarfs: wd,
        neutron_stars: ns,
        pulsars: psr,
        black_holes: bh,
        // what dead stars returned, mixed into the gas later generations form from
        metallicity: if stellar > 0.0 { 0.1 * dead_mass / stellar } else { 0.0 },
        history,
    }
}

/// The galaxies of a web (every tracked galaxy that has not merged away), with what their
/// matter has become by `star_step`.
pub fn galaxies(line: &CosmicLine, web: &Web, star_step: u32) -> Vec<Galaxy> {
    let mut cluster_of = vec![u32::MAX; web.pos.len()];
    for c in find_halos(web) {
        if c.members.len() >= 60 {
            let cid = c.members[0] as u32;
            for &m in &c.members {
                cluster_of[m] = cid;
            }
        }
    }
    let reach2 = (BOX / SIDE as f64 * 0.6).powi(2);
    let alive: Vec<(usize, &Tracked)> = web.catalog.iter().enumerate().filter(|(_, t)| t.merged_into.is_none()).collect();
    let shapes: Vec<([f64; 3], f64, f64, f64)> = alive
        .iter()
        .map(|(_, t)| {
            let c = web.pos[t.core];
            let mut members = vec![t.core];
            members.extend((0..web.pos.len()).filter(|&j| j != t.core && (0..3).map(|k| nearest(web.pos[j][k] - c[k]).powi(2)).sum::<f64>() < reach2));
            shape(web, &Halo { members })
        })
        .collect();
    let mut spins: Vec<f64> = shapes.iter().map(|s| s.3).collect();
    spins.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_spin = spins.get(spins.len() / 2).copied().unwrap_or(0.0);
    let mut out: Vec<Galaxy> = alive
        .iter()
        .zip(shapes)
        .map(|(&(i, t), (_, radius, dispersion, spin))| {
            // repeated mergers scramble orbits into an elliptical; a quiet, spinning galaxy keeps a disk
            let morphology = if t.mass < 25 { "dwarf" } else if t.mergers >= 2 || spin < median_spin * 0.7 { "elliptical" } else { "spiral" };
            let pop = population(line, t.mass as f64, t.born, star_step);
            Galaxy {
                id: i as u32,
                cluster: cluster_of[t.core],
                particles: t.mass,
                centre: web.pos[t.core],
                radius,
                dispersion,
                spin,
                formed: t.born,
                mergers: t.mergers,
                morphology: morphology.into(),
                arms: 2 + (mix(line.seed ^ i as u64) % 3) as u32,
                central_black_hole: if t.mass >= 40 { 0.002 * pop.stellar_mass * STARS_PER_MASS } else { 0.0 },
                population: pop,
            }
        })
        .collect();
    out.sort_by(|a, b| b.particles.cmp(&a.particles).then(a.id.cmp(&b.id)));
    out
}

/// Centre (periodic), rms radius, velocity dispersion and a dimensionless spin.
fn shape(web: &Web, h: &Halo) -> ([f64; 3], f64, f64, f64) {
    let r0 = web.pos[h.members[0]];
    let n = h.members.len() as f64;
    let mut c = [0.0; 3];
    let mut v = [0.0; 3];
    for &m in &h.members {
        for k in 0..3 {
            c[k] += nearest(web.pos[m][k] - r0[k]);
            v[k] += web.vel[m][k];
        }
    }
    for k in 0..3 {
        c[k] /= n;
        v[k] /= n;
    }
    let (mut r2, mut s2, mut j) = (0.0, 0.0, [0.0; 3]);
    for &m in &h.members {
        let d = [nearest(web.pos[m][0] - r0[0]) - c[0], nearest(web.pos[m][1] - r0[1]) - c[1], nearest(web.pos[m][2] - r0[2]) - c[2]];
        let u = [web.vel[m][0] - v[0], web.vel[m][1] - v[1], web.vel[m][2] - v[2]];
        r2 += d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        s2 += u[0] * u[0] + u[1] * u[1] + u[2] * u[2];
        j[0] += d[1] * u[2] - d[2] * u[1];
        j[1] += d[2] * u[0] - d[0] * u[2];
        j[2] += d[0] * u[1] - d[1] * u[0];
    }
    let rr = (r2 / n).sqrt();
    let ss = (s2 / n).sqrt();
    let jj = (j[0] * j[0] + j[1] * j[1] + j[2] * j[2]).sqrt() / n;
    let spin = if rr * ss > 0.0 { jj / (rr * ss) } else { 0.0 };
    ([wrap(r0[0] + c[0]), wrap(r0[1] + c[1]), wrap(r0[2] + c[2])], rr, ss, spin)
}

/* ------------------------------------------------------------------ a galaxy's stars (derived on look) */

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Star {
    pub index: u32,
    /// Position in the galaxy, in light-year-like units, centred on its core.
    pub pos: [f32; 3],
    pub mass: f64,
    pub born: u32,
    /// "star", "white dwarf", "neutron star", "pulsar", "black hole"
    pub state: String,
    pub class: String,
    pub temperature: f64,
}

pub const SAMPLED_STARS: u32 = 1400;

fn unit(seed: u64, a: u64, b: u64) -> f64 {
    (draw(seed, a, b, 0x5747) >> 11) as f64 / (1u64 << 53) as f64
}

/// A representative sample of a galaxy's stars, the same every time it is drawn.
pub fn stars(line: &CosmicLine, g: &Galaxy, step: u32) -> Vec<Star> {
    let ctx = StarCtx::new(line, g, step);
    (0..SAMPLED_STARS).map(|k| ctx.star(k, k)).collect()
}

/// Remnants are rare in any sample of stars, so they are sampled from the remnant population
/// itself: up to `per_kind` each of black holes, pulsars and neutron stars, drawn the same way
/// as stars (by the galaxy's history and the universe's mass function) and kept only if dead.
pub fn remnants(line: &CosmicLine, g: &Galaxy, step: u32, per_kind: usize) -> Vec<Star> {
    let ctx = StarCtx::new(line, g, step);
    let mut found: Vec<Star> = Vec::new();
    let mut counts = [0usize; 3];
    let c = line.at(step);
    // only stars above the neutron-star threshold can end as these: draw from that tail directly
    for k in 0..40_000u32 {
        let s = ctx.star_above(1_000_000 + k, 8.0, c.max_star_mass);
        let slot = match s.state.as_str() { "black hole" => 0, "pulsar" => 1, "neutron star" => 2, _ => continue };
        if counts[slot] < per_kind {
            counts[slot] += 1;
            found.push(Star { index: SAMPLED_STARS + found.len() as u32, ..s });
        }
        if counts.iter().all(|&n| n >= per_kind) {
            break;
        }
    }
    found
}

struct StarCtx<'a> {
    c: &'a Cosmic,
    g: &'a Galaxy,
    step: u32,
    bins: Vec<(f64, f64, f64, f64)>,
    total: f64,
    seed: u64,
    size: f64,
}

impl<'a> StarCtx<'a> {
    fn new(line: &'a CosmicLine, g: &'a Galaxy, step: u32) -> StarCtx<'a> {
        let c = line.at(step);
        StarCtx {
            c,
            g,
            step,
            bins: imf(c),
            total: g.population.history.iter().sum(),
            seed: line.seed ^ (g.id as u64).wrapping_mul(0x9E37_79B9),
            size: 40.0 + (g.particles as f64).sqrt() * 18.0,
        }
    }

    fn born(&self, k: u64) -> u32 {
        let mut pick = unit(self.seed, k, 1) * self.total;
        let mut bin = 0usize;
        for (i, &h) in self.g.population.history.iter().enumerate() {
            bin = i;
            if pick < h {
                break;
            }
            pick -= h;
        }
        self.g.formed + bin as u32 * BIN
    }

    fn mass(&self, k: u64) -> f64 {
        let mut m_pick = unit(self.seed, k, 2);
        for &(a, z, share, _) in &self.bins {
            if m_pick < share {
                return a + (z - a) * (m_pick / share);
            }
            m_pick -= share;
        }
        0.1
    }

    fn star(&self, index: u32, k: u32) -> Star {
        let k64 = k as u64;
        self.finish(index, k64, self.born(k64), self.mass(k64))
    }

    /// A star drawn from the mass function's tail between `lo` and `hi` (for remnants).
    fn star_above(&self, k: u32, lo: f64, hi: f64) -> Star {
        let k64 = k as u64;
        let a = 1.0 - self.c.imf_slope;
        let u = unit(self.seed, k64, 7);
        let mass = (lo.powf(a) + u * (hi.powf(a) - lo.powf(a))).powf(1.0 / a);
        self.finish(k, k64, self.born(k64), mass)
    }

    fn finish(&self, index: u32, k64: u64, born: u32, mass: f64) -> Star {
        let (c, g, seed, size) = (self.c, self.g, self.seed, self.size);
        let age = self.step.saturating_sub(born) as f64;
        let life = lifetime(c, mass);
        let state = if age < life {
            "star"
        } else if mass >= c.collapse_mass {
            "black hole"
        } else if mass >= 8.0 {
            if age - life < c.pulsar_life { "pulsar" } else { "neutron star" }
        } else {
            "white dwarf"
        };
        // where it is: by the galaxy's shape (a model, said so in the view)
        let (u1, u2, u3) = (unit(seed, k64, 3), unit(seed, k64, 4), unit(seed, k64, 5));
        let pos = match g.morphology.as_str() {
            "spiral" => {
                let r = -size * 0.35 * (1.0 - u1 * 0.995).ln();
                let arm = (u2 * g.arms as f64).floor();
                let twist = (r / size + 0.1).ln() * 1.6;
                let theta = arm / g.arms as f64 * std::f64::consts::TAU + twist + (u3 - 0.5) * 0.55;
                let h = (unit(seed, k64, 6) - 0.5) * size * 0.05 * (1.0 + 2.0 / (1.0 + r / 10.0));
                [r * theta.cos(), h, r * theta.sin()]
            }
            "elliptical" => {
                let r = size * 0.5 * u1.powf(0.6);
                let ct = 2.0 * u2 - 1.0;
                let st = (1.0 - ct * ct).sqrt();
                let ph = u3 * std::f64::consts::TAU;
                [r * st * ph.cos(), r * ct * 0.7, r * st * ph.sin()]
            }
            _ => {
                let r = size * 0.4 * u1.sqrt();
                let ph = u3 * std::f64::consts::TAU;
                [r * ph.cos() + (u2 - 0.5) * size * 0.3, (u2 - 0.5) * size * 0.2, r * ph.sin() * 0.7]
            }
        };
        Star {
            index,
            pos: [pos[0] as f32, pos[1] as f32, pos[2] as f32],
            mass,
            born,
            state: state.into(),
            class: if state == "star" { spectral_class(mass).into() } else { String::new() },
            temperature: if state == "star" { 5800.0 * mass.powf(0.55) } else { 0.0 },
        }
    }
}

/* ------------------------------------------------------------------ a star's planets (derived on look) */

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Planet {
    pub index: u32,
    /// Orbit radius, in units where a mass-1 star's habitable zone is near 1.
    pub orbit: f64,
    /// Mass, in units of a rocky world like the one minds might stand on.
    pub mass: f64,
    pub radius: f64,
    pub temperature: f64,
    /// "lava", "rocky", "ocean", "ice", "gas giant", "ice giant"
    pub kind: String,
    /// Share of the surface under liquid (0-1) and under ice (0-1).
    pub water: f64,
    pub ice: f64,
    pub atmosphere: f64,
    pub habitable: bool,
    pub seed: u64,
    pub period: f64,
}

pub fn planets(line: &CosmicLine, g: &Galaxy, star: &Star) -> Vec<Planet> {
    let seed = line.seed ^ (g.id as u64).wrapping_mul(0x51ED) ^ (star.index as u64).wrapping_mul(0x2545_F491);
    let z = (g.population.metallicity / 0.02).clamp(0.05, 3.0);
    let base = (unit(seed, 0, 1) * 7.0 * z.sqrt()).floor() as u32;
    let count = if star.state == "star" { base.min(10) } else if star.state == "pulsar" || star.state == "neutron star" { (base / 3).min(3) } else { (base / 2).min(4) };
    let lum = if star.state == "star" { star.mass.powf(3.5) } else { 1e-3 };
    let snow = 2.7 * lum.sqrt();
    let mut orbit = 0.18 + unit(seed, 0, 2) * 0.25;
    (0..count)
        .map(|i| {
            let i64_ = i as u64;
            orbit *= 1.45 + unit(seed, i64_, 3) * 0.6;
            let cold = orbit > snow;
            let mass = if cold && unit(seed, i64_, 4) < 0.55 {
                10.0 * (30.0f64).powf(unit(seed, i64_, 5))
            } else {
                0.05 * (60.0f64).powf(unit(seed, i64_, 6))
            };
            let temperature = 278.0 * lum.powf(0.25) / orbit.sqrt();
            let atmosphere = if mass < 0.15 { 0.0 } else { (mass / 1.5).min(1.0) * (1.0 - (temperature / 1500.0).min(0.9)) };
            let wet = (z * 0.6 + unit(seed, i64_, 7) * 0.6 + if cold { 0.5 } else { 0.0 }).min(1.0);
            let (kind, water, ice) = if mass >= 10.0 {
                (if temperature < 120.0 { "ice giant" } else { "gas giant" }, 0.0, 0.0)
            } else if temperature > 700.0 {
                ("lava", 0.0, 0.0)
            } else if temperature < 200.0 {
                ("ice", 0.0, (0.4 + wet * 0.6).min(1.0))
            } else if temperature > 380.0 || atmosphere < 0.05 {
                ("rocky", 0.0, 0.0)
            } else if wet > 0.85 {
                ("ocean", 0.97, if temperature < 260.0 { 0.3 } else { 0.05 })
            } else {
                ("rocky", wet * 0.8, if temperature < 260.0 { 0.35 } else { 0.08 })
            };
            let habitable = matches!(kind, "rocky" | "ocean") && (255.0..=330.0).contains(&temperature) && atmosphere > 0.1 && water > 0.1;
            Planet {
                index: i,
                orbit,
                mass,
                radius: if mass >= 10.0 { 4.0 + mass.powf(0.25) * 1.5 } else { mass.powf(0.28) },
                temperature,
                kind: kind.into(),
                water,
                ice,
                atmosphere,
                habitable,
                seed: draw(seed, i64_, 8, 0x50),
                period: orbit.powf(1.5) / star.mass.max(0.1).sqrt(),
            }
        })
        .collect()
}

/// The world whose chemistry the universe simulates: the most habitable planet found among
/// the first stars of its largest galaxies. Always the same world for the same cosmos.
pub fn cradle(line: &CosmicLine, gals: &[Galaxy], step: u32) -> Option<(u32, u32, u32)> {
    let mut best: Option<(f64, (u32, u32, u32))> = None;
    for g in gals.iter().take(3) {
        let ss = stars(line, g, step);
        for s in ss.iter().take(240).filter(|s| s.state == "star" && s.mass > 0.5 && s.mass < 1.6) {
            for p in planets(line, g, s) {
                let score = if p.habitable { 1000.0 } else { 0.0 } - (p.temperature - 290.0).abs() + p.water * 50.0 + p.atmosphere * 20.0
                    - if matches!(p.kind.as_str(), "rocky" | "ocean") { 0.0 } else { 500.0 };
                if best.map_or(true, |(b, _)| score > b) {
                    best = Some((score, (g.id, s.index, p.index)));
                }
            }
        }
    }
    best.map(|(_, k)| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(seed: u64) -> CosmicLine {
        CosmicLine::big_bang(seed)
    }

    #[test]
    fn the_web_is_identical_on_any_number_of_threads() {
        let l = line(3);
        let run = |threads| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = Web::primordial(&l);
                w.run_to(&l, 48);
                w.digest()
            })
        };
        assert_eq!(run(1), run(6));
    }

    #[test]
    fn gravity_makes_galaxies_and_its_strength_matters() {
        let run = |g: f64, e: f64| {
            let mut l = line(5);
            l.eras[0].c.gravity = g;
            l.eras[0].c.expansion = e;
            let mut w = Web::primordial(&l);
            w.run_to(&l, FORMATION_STEPS);
            let gals = galaxies(&l, &w, FORMATION_STEPS);
            let mass: usize = gals.iter().map(|g| g.particles).sum();
            (gals.len(), mass, w.pos.len())
        };
        let (dark_n, dark_mass, _) = run(0.5, 1.6);
        let (n, mass, total) = run(1.0, 1.0);
        assert!(n >= 15, "an ordinary universe forms many galaxies, got {n}");
        assert!(mass <= total, "no matter is counted twice: {mass} of {total}");
        assert!(dark_mass * 4 < mass, "weak gravity and strong expansion leave a universe nearly dark: {dark_n} galaxies, {dark_mass} vs {mass}");
    }

    #[test]
    fn an_era_changes_only_what_comes_after_it() {
        let a = line(7);
        let mut b = a.clone();
        let mut c2 = a.eras[0].c.clone();
        c2.gravity *= 1.5;
        b.eras.push(Era { from_step: 40, c: c2 });
        let at = |l: &CosmicLine, s| { let mut w = Web::primordial(l); w.run_to(l, s); w.digest() };
        assert_eq!(at(&a, 40), at(&b, 40), "identical before the branch");
        assert_ne!(at(&a, 80), at(&b, 80), "different after it");
    }

    #[test]
    fn stars_die_into_the_right_remnants() {
        let l = line(9);
        let c = l.at(0);
        let p = population(&l, 100.0, 0, 3000);
        assert!(p.stars_alive > 0.0 && p.white_dwarfs > 0.0);
        assert!(p.black_holes > 0.0, "massive stars collapsed (threshold {:.0})", c.collapse_mass);
        assert!(p.pulsars <= p.neutron_stars);
        let young = population(&l, 100.0, 2990, 3000);
        assert!(young.black_holes <= p.black_holes);
    }

    #[test]
    fn a_galaxy_shows_its_remnants() {
        let l = line(13);
        let g = Galaxy { id: 2, cluster: u32::MAX, particles: 90, centre: [0.0; 3], radius: 10.0, dispersion: 1.0, spin: 0.1, formed: 20, mergers: 0, morphology: "elliptical".into(), arms: 2, central_black_hole: 0.0, population: population(&l, 90.0, 20, 2000) };
        let r = remnants(&l, &g, 2000, 5);
        assert!(r.iter().any(|s| s.state == "black hole"), "an old galaxy holds black holes");
        assert!(r.iter().all(|s| s.state != "star" && s.mass >= 8.0));
        assert!(population(&l, 90.0, 20, 2000).metallicity > 0.002, "dead stars enrich the gas");
    }

    #[test]
    fn a_galaxy_is_drawn_the_same_every_time() {
        let l = line(11);
        let g = Galaxy { id: 4, cluster: u32::MAX, particles: 60, centre: [0.0; 3], radius: 10.0, dispersion: 1.0, spin: 0.1, formed: 30, mergers: 0, morphology: "spiral".into(), arms: 2, central_black_hole: 0.0, population: population(&l, 60.0, 30, 400) };
        let a = stars(&l, &g, 400);
        let b = stars(&l, &g, 400);
        assert_eq!(a.len(), SAMPLED_STARS as usize);
        assert_eq!(format!("{:?}", a[17]), format!("{:?}", b[17]));
        let sun = a.iter().find(|s| s.state == "star" && s.mass > 0.8 && s.mass < 1.2).expect("a sun-like star");
        assert_eq!(format!("{:?}", planets(&l, &g, sun)), format!("{:?}", planets(&l, &g, sun)));
    }
}
