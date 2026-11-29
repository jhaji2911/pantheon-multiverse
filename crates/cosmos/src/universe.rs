//! One universe: a torus of tapes under one set of laws.
//!
//! An epoch pairs every tape with a neighbour in disjoint pairs (so pairs can be computed
//! in any order, on any device, with the same result), lets each pair touch with the
//! law's probability, runs the contact, then lets light strike random bytes. Nothing
//! is told to copy itself. A census, taken every few epochs, notices what recurs.

use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::laws::{Laws, Op};
use crate::rng::{draw, hash_bytes};
use crate::vm;

/// A tape value seen at least this many times at once is a recurring form.
pub const MIN_COPIES: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Barren,
    Alive,
    Complex,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sample {
    pub epoch: u64,
    /// Shannon entropy of all bytes, bits per byte.
    pub entropy: f32,
    /// Compressed size, bits per byte (a Kolmogorov-complexity estimate).
    pub kolmogorov: f32,
    /// entropy − kolmogorov: structure beyond the byte frequencies.
    pub hoe: f32,
    pub distinct: u32,
    /// Non-trivial recurring forms alive now.
    pub forms: u32,
    pub top_share: f32,
    /// Mean instructions executed per contact since the previous census.
    pub steps: f32,
    /// Fraction of all bytes that are instructions under this universe's laws.
    pub code: f32,
    pub score: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Species {
    pub id: u64,
    pub tape: Vec<u8>,
    pub first: u64,
    pub last: u64,
    pub count: u32,
    pub peak: u32,
    pub parent: Option<u64>,
    /// A cell where it lived at the last census.
    pub home: u32,
    pub trivial: bool,
    pub extinct: bool,
    pub dominion: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub epoch: u64,
    pub kind: String,
    pub text: String,
    pub species: Option<u64>,
}

/// Something a resident did to its world. Acts are part of a universe's history: replaying
/// physics plus the act log, each at its recorded epoch, reproduces the universe exactly.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Act {
    pub id: u64,
    /// Applied before this epoch's contacts.
    pub epoch: u64,
    pub kind: String,
    pub author: String,
    pub x: u32,
    pub y: u32,
    pub tape: Vec<u8>,
    /// Cells actually written.
    pub cells: Vec<u32>,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Universe {
    pub laws: Laws,
    pub w: usize,
    pub h: usize,
    pub epoch: u64,
    #[serde(skip)]
    pub tapes: Vec<u8>,
    pub status: Status,
    pub complex_streak: u32,
    pub ever_alive: bool,
    pub species: BTreeMap<u64, Species>,
    pub samples: Vec<Sample>,
    pub events: Vec<Event>,
    /// Turning points (life, complexity, collapse, branching, dominion), never trimmed.
    #[serde(default)]
    pub milestones: Vec<Event>,
    /// Everything residents have done to this world, in order.
    #[serde(default)]
    pub acts: Vec<Act>,
    /// The cosmos this chemistry belongs to: its primordial seed and its eras of constants.
    #[serde(default)]
    pub cosmic: Option<crate::cosmology::CosmicLine>,
    pub steps_acc: u64,
    pub contacts_acc: u64,
    /// Tape hash per cell at the last census (for frames and perception).
    #[serde(skip)]
    pub cells: Vec<u64>,
}

const OFFSETS_1: [(i8, i8); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
const OFFSETS_2: [(i8, i8); 12] = [
    (1, 0), (0, 1), (1, 1), (1, -1), (2, 0), (0, 2), (2, 1), (2, -1), (1, 2), (1, -2), (2, 2), (2, -2),
];

impl Universe {
    /// A universe at epoch zero: every tape uniformly random. `w` and `h` must be multiples of 4.
    pub fn big_bang(laws: Laws, w: usize, h: usize) -> Universe {
        assert!(w % 4 == 0 && h % 4 == 0, "grid must be a multiple of 4");
        let len = laws.tape_len;
        let seed = laws.seed;
        let mut tapes = vec![0u8; w * h * len];
        tapes.par_chunks_mut(len).enumerate().for_each(|(c, t)| {
            for (i, b) in t.iter_mut().enumerate() {
                *b = (draw(seed, c as u64, (i / 8) as u64, 3) >> ((i % 8) * 8)) as u8;
            }
        });
        let mut u = Universe {
            laws,
            w,
            h,
            epoch: 0,
            tapes,
            status: Status::Barren,
            complex_streak: 0,
            ever_alive: false,
            species: BTreeMap::new(),
            samples: Vec::new(),
            events: Vec::new(),
            milestones: Vec::new(),
            acts: Vec::new(),
            cosmic: None,
            steps_acc: 0,
            contacts_acc: 0,
            cells: Vec::new(),
        };
        u.census();
        u
    }

    pub fn len(&self) -> usize {
        self.laws.tape_len
    }

    pub fn tape(&self, cell: usize) -> &[u8] {
        let len = self.len();
        &self.tapes[cell * len..(cell + 1) * len]
    }

    /// One epoch of contact and radiation.
    pub fn step(&mut self) {
        let (w, h, len, e) = (self.w, self.h, self.len(), self.epoch);
        let laws = &self.laws;
        let offs: &[(i8, i8)] = if laws.radius >= 2 { &OFFSETS_2 } else { &OFFSETS_1 };
        let k = draw(laws.seed, e, 0, 11);
        let (dx, dy) = offs[(k % offs.len() as u64) as usize];
        let along_x = dx != 0;
        let span = 2 * if along_x { dx.unsigned_abs() } else { dy.unsigned_abs() } as usize;
        let shift = ((k >> 20) % span as u64) as usize;

        let tapes = &self.tapes;
        let touched: Vec<(usize, usize, Vec<u8>, u32)> = (0..w * h)
            .into_par_iter()
            .filter_map(|c| {
                let (x, y) = (c % w, c / w);
                let coord = if along_x { x } else { y };
                if (coord + shift) % span >= span / 2 {
                    return None; // this cell is someone's partner this epoch, not a first
                }
                let r = draw(laws.seed, e, c as u64, 13);
                if r % 1000 >= laws.contact_permille as u64 {
                    return None;
                }
                let px = (x as isize + dx as isize).rem_euclid(w as isize) as usize;
                let py = (y as isize + dy as isize).rem_euclid(h as isize) as usize;
                let p = py * w + px;
                let (first, second) = if (r >> 32) & 1 == 1 { (p, c) } else { (c, p) };
                let mut joint = Vec::with_capacity(2 * len);
                joint.extend_from_slice(&tapes[first * len..(first + 1) * len]);
                joint.extend_from_slice(&tapes[second * len..(second + 1) * len]);
                let steps = vm::run(laws, &mut joint, laws.steps_at(laws.light(x, y, w, h, e)));
                Some((first, second, joint, steps))
            })
            .collect();

        let mut steps = 0u64;
        for (a, b, joint, s) in &touched {
            self.tapes[a * len..(a + 1) * len].copy_from_slice(&joint[..len]);
            self.tapes[b * len..(b + 1) * len].copy_from_slice(&joint[len..]);
            steps += *s as u64;
        }
        self.steps_acc += steps;
        self.contacts_acc += touched.len() as u64;

        let laws = &self.laws;
        let seed = laws.seed;
        self.tapes.par_chunks_mut(len).enumerate().for_each(|(c, t)| {
            let r = draw(seed, e, c as u64, 17);
            let light = laws.light(c % w, c / w, w, h, e);
            if r % 1_000_000 < laws.mutation_at(light) as u64 {
                t[((r >> 20) % len as u64) as usize] = (r >> 44) as u8;
            }
        });
        self.epoch += 1;
    }

    /// Run `n` epochs then take a census. Returns the events the census raised.
    pub fn advance(&mut self, n: u64) -> Vec<Event> {
        for _ in 0..n {
            self.step();
        }
        self.census()
    }

    /// A resident plants `copies` (1-9) copies of a pattern at (x, y) and the places around it,
    /// centre first. Returns the act as recorded. The tape must be exactly one body long.
    pub fn plant(&mut self, author: &str, x: u32, y: u32, tape: &[u8], copies: u32, note: &str) -> Result<Act, String> {
        let len = self.len();
        if tape.len() != len {
            return Err(format!("a pattern here has exactly {len} values"));
        }
        if self.tapes.is_empty() {
            return Err("this universe holds no matter".into());
        }
        let (w, h) = (self.w as i64, self.h as i64);
        const RING: [(i64, i64); 9] = [(0, 0), (0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
        let cells: Vec<u32> = RING
            .iter()
            .take(copies.clamp(1, 9) as usize)
            .map(|(dx, dy)| ((y as i64 + dy).rem_euclid(h) * w + (x as i64 + dx).rem_euclid(w)) as u32)
            .collect();
        for &c in &cells {
            let c = c as usize;
            self.tapes[c * len..(c + 1) * len].copy_from_slice(tape);
        }
        let act = Act {
            id: self.acts.len() as u64 + 1,
            epoch: self.epoch,
            kind: "plant".into(),
            author: author.chars().take(60).collect(),
            x: x % self.w as u32,
            y: y % self.h as u32,
            tape: tape.to_vec(),
            cells,
            note: note.chars().take(300).collect(),
        };
        self.record(&[Event {
            epoch: self.epoch,
            kind: "plant".into(),
            text: format!("{} planted {} copies of a designed pattern at ({}, {})", act.author, act.cells.len(), act.x, act.y),
            species: None,
        }]);
        self.acts.push(act.clone());
        Ok(act)
    }

    /// Recompute the per-cell form index after loading tapes from disk (no census side effects).
    pub fn rehash(&mut self) {
        let len = self.len();
        self.cells = self.tapes.par_chunks(len).map(hash_bytes).collect();
    }

    /// Hash of the full state of matter (for determinism checks and work receipts).
    pub fn digest(&self) -> u64 {
        hash_bytes(&self.tapes) ^ self.epoch.wrapping_mul(0x9E37_79B9)
    }

    fn is_code(&self, b: u8) -> bool {
        self.laws.table[b as usize] != Op::Nop
    }

    fn trivial(&self, tape: &[u8]) -> bool {
        let mut seen = [false; 256];
        let mut distinct = 0;
        for &b in tape {
            if !seen[b as usize] {
                seen[b as usize] = true;
                distinct += 1;
            }
        }
        distinct <= 2 || !tape.iter().any(|&b| self.is_code(b))
    }

    /// Count what recurs, register new forms, measure complexity, update status.
    pub fn census(&mut self) -> Vec<Event> {
        let (n, len, epoch) = (self.w * self.h, self.len(), self.epoch);
        let hashes: Vec<u64> = self.tapes.par_chunks(len).map(hash_bytes).collect();
        let mut counts: HashMap<u64, (u32, u32)> = HashMap::with_capacity(n);
        for (c, &hsh) in hashes.iter().enumerate() {
            counts.entry(hsh).or_insert((0, c as u32)).0 += 1;
        }
        let distinct = counts.len() as u32;
        let mut raised = Vec::new();

        let prev: HashMap<u64, u32> = self.species.iter().map(|(&k, s)| (k, s.count)).collect();
        // parents are chosen only among forms known before this census, so the result
        // does not depend on the order new forms are registered in
        let mut candidates: Vec<(u64, u32, Vec<u8>)> = self
            .species
            .values()
            .filter(|s| !s.trivial && (s.count > 0 || epoch.saturating_sub(s.last) < 1024))
            .map(|s| (s.id, s.count.max(1), s.tape.clone()))
            .collect();
        candidates.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        candidates.truncate(256);
        // a form worth narrating: big enough that its rise or fall changes the world
        let notable = (n as u32 / 256).max(64);
        let mut told: HashMap<&'static str, u32> = HashMap::new();
        let mut tell = |kind: &'static str| {
            let k = told.entry(kind).or_default();
            *k += 1;
            *k <= 5
        };

        for s in self.species.values_mut() {
            s.count = 0;
        }
        let mut recurring: Vec<(u64, u32, u32)> = counts
            .iter()
            .filter(|(_, v)| v.0 >= MIN_COPIES)
            .map(|(&k, &(c, home))| (k, c, home))
            .collect();
        recurring.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

        let had_life = self.species.values().any(|s| !s.trivial);
        for &(id, count, home) in &recurring {
            if let Some(s) = self.species.get_mut(&id) {
                if s.extinct && !s.trivial && s.peak >= notable && tell("return") {
                    raised.push(event(epoch, "return", format!("form {} reappeared after vanishing", short(id)), Some(id)));
                }
                s.count = count;
                s.last = epoch;
                s.peak = s.peak.max(count);
                s.home = home;
                s.extinct = false;
                continue;
            }
            let tape = self.tape(home as usize).to_vec();
            let trivial = self.trivial(&tape);
            let parent = if trivial {
                None
            } else {
                candidates
                    .iter()
                    .map(|(cid, _, t)| (distance(t, &tape), *cid))
                    .min()
                    .filter(|(d, _)| *d <= len / 2)
                    .map(|(_, cid)| cid)
            };
            if !trivial {
                if !had_life && !raised.iter().any(|e: &Event| e.kind == "first_recurrence") {
                    raised.push(event(
                        epoch,
                        "first_recurrence",
                        format!("for the first time a form recurs: {} ({} copies)", short(id), count),
                        Some(id),
                    ));
                } else if parent.is_none() && count >= notable / 4 && tell("origin") {
                    raised.push(event(epoch, "origin", format!("form {} arose with no close relative", short(id)), Some(id)));
                }
            }
            self.species.insert(
                id,
                Species { id, tape, first: epoch, last: epoch, count, peak: count, parent, home, trivial, extinct: false, dominion: false },
            );
        }

        for s in self.species.values_mut() {
            let before = prev.get(&s.id).copied().unwrap_or(0);
            if s.count == 0 && before > 0 {
                s.extinct = true;
                if !s.trivial && s.peak >= notable && tell("extinction") {
                    raised.push(event(epoch, "extinction", format!("form {}, once {} strong, is gone", short(s.id), s.peak), Some(s.id)));
                }
            }
            if !s.trivial && !s.dominion && s.count as usize * 2 > n {
                s.dominion = true;
                raised.push(event(epoch, "dominion", format!("form {} now fills over half the world", short(s.id)), Some(s.id)));
            }
        }
        self.prune();

        // complexity
        let mut hist = [0u64; 256];
        for &b in &self.tapes {
            hist[b as usize] += 1;
        }
        let total = self.tapes.len() as f64;
        let entropy = hist.iter().filter(|&&c| c > 0).map(|&c| {
            let p = c as f64 / total;
            -p * p.log2()
        }).sum::<f64>();
        let packed = miniz_oxide::deflate::compress_to_vec(&self.tapes, 1).len() as f64;
        let kolmogorov = (8.0 * packed / total).min(8.0);
        let hoe = (entropy - kolmogorov).max(0.0);
        let code_bytes: u64 = hist.iter().enumerate().filter(|(b, _)| self.is_code(*b as u8)).map(|(_, &c)| c).sum();
        let live: Vec<&Species> = self.species.values().filter(|s| !s.trivial && s.count > 0).collect();
        let forms = live.len() as u32;
        let big = live.iter().filter(|s| s.count >= 8).count();
        let top = live.iter().map(|s| s.count).max().unwrap_or(0);
        // alive: recurring forms (things that copy, or get copied) cover a twentieth of the world
        let covered: u64 = live.iter().map(|s| s.count as u64).sum();
        let alive = covered * 20 >= n as u64;
        let score = hoe as f32 + 0.5 * (1.0 + forms as f32).log2() * if alive { 1.0 } else { 0.2 };
        let steps = if self.contacts_acc > 0 { self.steps_acc as f32 / self.contacts_acc as f32 } else { 0.0 };
        self.steps_acc = 0;
        self.contacts_acc = 0;
        self.push_sample(Sample {
            epoch,
            entropy: entropy as f32,
            kolmogorov: kolmogorov as f32,
            hoe: hoe as f32,
            distinct,
            forms,
            top_share: top as f32 / n as f32,
            steps,
            code: (code_bytes as f64 / total) as f32,
            score,
        });

        let complex_now = alive && big >= 3 && hoe >= 1.0;
        self.complex_streak = if complex_now { self.complex_streak + 1 } else { 0 };
        let before = self.status;
        self.status = match (before, alive) {
            (_, false) => Status::Barren,
            (Status::Complex, true) if big >= 2 && hoe >= 0.7 => Status::Complex,
            (_, true) if self.complex_streak >= 16 => Status::Complex,
            (_, true) => Status::Alive,
        };
        let first_life = alive && !self.ever_alive;
        if alive {
            self.ever_alive = true;
        }
        let shift = match (before, self.status) {
            (Status::Barren, Status::Alive) if first_life => {
                Some(("abiogenesis", "life: for the first time a form holds a lasting population"))
            }
            (Status::Barren, Status::Alive) => Some(("life", "a form again holds a lasting population")),
            (Status::Alive, Status::Complex) => Some(("complexity", "several lineages coexist with deep structure: this universe is complex")),
            (Status::Complex, Status::Alive) => Some(("simplification", "diversity collapsed: the universe is alive but no longer complex")),
            (Status::Alive | Status::Complex, Status::Barren) => Some(("collapse", "every lasting population is gone")),
            _ => None,
        };
        if let Some((kind, text)) = shift {
            raised.push(event(epoch, kind, text.to_string(), None));
        }

        self.cells = hashes;
        self.record(&raised);
        raised
    }

    pub fn is_milestone(kind: &str) -> bool {
        matches!(kind, "abiogenesis" | "life" | "complexity" | "simplification" | "collapse" | "branch" | "bud" | "dominion" | "plant")
    }

    /// Append events to the rolling history, and turning points to the permanent record.
    pub fn record(&mut self, events: &[Event]) {
        self.milestones.extend(events.iter().filter(|e| Self::is_milestone(&e.kind)).cloned());
        self.events.extend(events.iter().cloned());
        if self.events.len() > 4000 {
            self.events.drain(..1000);
        }
    }

    /// Rebuild the permanent record from the rolling history (state saved before milestones existed).
    pub fn backfill_milestones(&mut self) {
        if self.milestones.is_empty() {
            self.milestones = self.events.iter().filter(|e| Self::is_milestone(&e.kind)).cloned().collect();
        }
    }

    fn push_sample(&mut self, s: Sample) {
        self.samples.push(s);
        if self.samples.len() > 3000 {
            // keep the recent half at full resolution, thin the older half
            let half = self.samples.len() / 2;
            let mut kept: Vec<Sample> = self.samples[..half].iter().step_by(2).cloned().collect();
            kept.extend_from_slice(&self.samples[half..]);
            self.samples = kept;
        }
    }

    fn prune(&mut self) {
        if self.species.len() <= 3000 {
            return;
        }
        let mut gone: Vec<(u64, u64)> = self
            .species
            .values()
            .filter(|s| s.extinct && s.peak < 32)
            .map(|s| (s.last, s.id))
            .collect();
        gone.sort();
        let excess = self.species.len() - 2500;
        for (_, id) in gone.into_iter().take(excess) {
            self.species.remove(&id);
        }
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.last()
    }

    /// RGB frame of the last census: recurring forms in their colour, unformed matter
    /// grey by how much of it is instruction, all of it lit by the sky.
    pub fn frame(&self) -> Vec<u8> {
        let (w, h) = (self.w, self.h);
        let mut out = vec![0u8; w * h * 3];
        if self.cells.len() != w * h {
            return out;
        }
        out.par_chunks_mut(3).enumerate().for_each(|(c, px)| {
            let id = self.cells[c];
            let rgb = match self.species.get(&id) {
                Some(s) if !s.trivial => color(id),
                Some(_) => [70, 82, 104],
                None => {
                    let code = self.tape(c).iter().filter(|&&b| self.is_code(b)).count() as u32;
                    let g = (14 + code * 3).min(80) as u8;
                    [g, g, g.saturating_add(8)]
                }
            };
            let light = self.laws.light(c % w, c / w, w, h, self.epoch);
            let f = 140 + light * 115 / 255;
            for i in 0..3 {
                px[i] = (rgb[i] as u32 * f / 255) as u8;
            }
        });
        out
    }

    /// Where a form lives: its census count per region of a coarse grid.
    pub fn range_of(&self, id: u64, cells_per_side: usize) -> Vec<u32> {
        let k = cells_per_side.max(1);
        let mut grid = vec![0u32; k * k];
        for (c, &hsh) in self.cells.iter().enumerate() {
            if hsh == id {
                let (x, y) = (c % self.w, c / self.w);
                grid[(y * k / self.h) * k + x * k / self.w] += 1;
            }
        }
        grid
    }
}

/// Mismatches between two tapes, allowing either to be shifted by up to 4 positions
/// (copies are often offset); bytes left uncompared count as mismatches.
pub fn distance(a: &[u8], b: &[u8]) -> usize {
    let n = a.len().min(b.len());
    (-4i32..=4)
        .map(|k| {
            let k = k as isize;
            let mut d = k.unsigned_abs();
            for i in 0..n {
                let j = i as isize + k;
                if j >= 0 && (j as usize) < n && a[i] != b[j as usize] {
                    d += 1;
                }
            }
            d
        })
        .min()
        .unwrap_or(n)
}

fn event(epoch: u64, kind: &str, text: String, species: Option<u64>) -> Event {
    Event { epoch, kind: kind.to_string(), text, species }
}

/// Short public name of a form.
pub fn short(id: u64) -> String {
    format!("{:06x}", id >> 40)
}

/// Stable display colour of a form.
pub fn color(id: u64) -> [u8; 3] {
    let hue = (id % 360) as f32;
    let (s, l) = (0.72f32, 0.56f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = hue / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with_threads(threads: usize, epochs: u64) -> (u64, usize) {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| {
            let mut u = Universe::big_bang(Laws::generate(42), 32, 32);
            for _ in 0..epochs / 16 {
                u.advance(16);
            }
            (u.digest(), u.species.len())
        })
    }

    #[test]
    fn history_does_not_depend_on_how_many_threads_compute_it() {
        let one = run_with_threads(1, 64);
        let many = run_with_threads(8, 64);
        assert_eq!(one, many);
    }

    #[test]
    fn pairs_are_disjoint_for_every_offset() {
        for &(dx, dy) in OFFSETS_2.iter() {
            let (w, h) = (16usize, 16usize);
            let along_x = dx != 0;
            let span = 2 * if along_x { dx.unsigned_abs() } else { dy.unsigned_abs() } as usize;
            for shift in 0..span {
                let mut used = vec![0u8; w * h];
                for c in 0..w * h {
                    let (x, y) = (c % w, c / w);
                    let coord = if along_x { x } else { y };
                    if (coord + shift) % span >= span / 2 {
                        continue;
                    }
                    let px = (x as isize + dx as isize).rem_euclid(w as isize) as usize;
                    let py = (y as isize + dy as isize).rem_euclid(h as isize) as usize;
                    used[c] += 1;
                    used[py * w + px] += 1;
                }
                assert!(used.iter().all(|&u| u == 1), "offset ({dx},{dy}) shift {shift} overlaps");
            }
        }
    }

    #[test]
    fn plantings_are_logged_and_replay_exactly() {
        let laws = Laws::generate(11);
        let run = |plant: bool| {
            let mut u = Universe::big_bang(laws.clone(), 32, 32);
            u.advance(32);
            if plant {
                let act = u.plant("Vesper", 31, 0, &[7u8; 64], 5, "a test").unwrap();
                assert_eq!(act.cells.len(), 5);
                assert_eq!(act.cells[0], 31, "centre first");
                assert!(act.cells.contains(&(31 * 32 + 31)), "wraps across the edge");
            }
            u.advance(32);
            (u.digest(), u.acts.len())
        };
        assert_eq!(run(true), run(true), "physics + act log is deterministic");
        assert_ne!(run(true).0, run(false).0, "a planting changes what happens");
        let mut u = Universe::big_bang(laws, 32, 32);
        assert!(u.plant("x", 0, 0, &[1, 2, 3], 1, "").is_err());
    }

    #[test]
    fn random_soup_is_barren_and_unstructured() {
        let u = Universe::big_bang(Laws::generate(7), 64, 64);
        let s = u.latest().unwrap();
        assert_eq!(u.status, Status::Barren);
        assert!(s.hoe < 0.1, "random matter should have no deep structure: {}", s.hoe);
        assert!(s.entropy > 7.9);
    }
}
