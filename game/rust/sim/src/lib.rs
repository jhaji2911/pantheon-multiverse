//! A living world: five species, inherited genes, climate, plants and disease.
//!
//! Deterministic: the same seed and the same inputs give the same world, step for step.

pub mod multiverse;
pub mod noise;
pub mod terrain;

use noise::{hash, value, Rng};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use terrain::{latitude, Terrain, CELL, SEA};

pub const DT: f32 = 1.0 / 30.0;
pub const DAY: f32 = 12.0;
pub const YEAR: f32 = 96.0;
pub const SPECIES: usize = 5;
pub const GLIDER: usize = 0;
pub const FANG: usize = 1;
pub const ECHO: usize = 2;
pub const MOTE: usize = 3;
pub const BLOOM: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Diet { Plants, Meat, Both, Light }

pub struct Kind { pub name: &'static str, pub size: f32, pub speed: f32, pub diet: Diet, pub flock: f32, pub burn: f32, start: usize, limit: usize }

pub const KINDS: [Kind; SPECIES] = [
    Kind { name: "Glider", size: 11.0, speed: 46.0, diet: Diet::Plants, flock: 0.5, burn: 2.6, start: 26, limit: 110 },
    Kind { name: "Fang", size: 14.0, speed: 60.0, diet: Diet::Meat, flock: 0.0, burn: 2.3, start: 8, limit: 44 },
    Kind { name: "Echo", size: 13.0, speed: 36.0, diet: Diet::Both, flock: 0.1, burn: 2.0, start: 10, limit: 60 },
    Kind { name: "Mote", size: 6.0, speed: 54.0, diet: Diet::Plants, flock: 1.4, burn: 1.9, start: 36, limit: 150 },
    Kind { name: "Bloom", size: 13.0, speed: 0.0, diet: Diet::Light, flock: 0.0, burn: 1.6, start: 18, limit: 90 },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laws { pub gravity: f32, pub heat: f32, pub light: f32, pub warp: f32, pub mutation: f32, pub seasons: f32, pub slice: f32 }

impl Default for Laws {
    fn default() -> Self { Laws { gravity: 1.0, heat: 1.0, light: 1.0, warp: 0.0, mutation: 1.0, seasons: 1.0, slice: 0.0 } }
}

impl Laws {
    /// The laws of the universe at a place in the multiverse. The origin is Home.
    pub fn of(i: i32, j: i32, k: i32) -> Self {
        if (i, j, k) == (0, 0, 0) { return Laws::default(); }
        let f = |c: i32| ((value(i as f32 * 0.45 + c as f32 * 37.3, j as f32 * 0.45, k as f32 * 0.6, 90 + c) - 0.5) * 2.3 + 1.0).clamp(0.0, 2.0);
        let q = f(3);
        Laws { gravity: f(0), heat: f(1), light: f(2), warp: if q > 1.15 { (q - 1.15) * 2.3 } else { 0.0 }, mutation: f(4), seasons: f(6), slice: hash(i, j, k, 77) }
    }
}

/// Heritable traits, as multipliers. `climate` is the temperature a body prefers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genes { pub size: f32, pub speed: f32, pub senses: f32, pub climate: f32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Creature {
    pub id: u32, pub kind: u8,
    pub x: f32, pub y: f32, pub angle: f32,
    /// Position before the last step, for smooth drawing between steps.
    pub px: f32, pub py: f32, pub pa: f32,
    pub energy: f32, pub age: f32, pub genes: Genes, pub generation: u32,
    pub sick: f32, pub immune: bool, pub asleep: bool, pub you: bool,
    pub drive: f32, pub phase: f32,
    want: f32, mate: Option<Genes>, dead: Option<Cause>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause { Starved, Climate, Disease, Age, Eaten }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Died { id: u32, kind: u8, cause: Cause, x: f32, y: f32, you: bool },
    Born { id: u32, kind: u8 },
    Extinct { kind: u8 },
    /// The body you are in ate: a mouthful of plants, or a whole creature.
    Ate { prey: bool },
}

/// What the player asks of the body they are in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steer { pub on: bool, pub angle: f32 }

#[derive(Clone)]
pub struct World {
    pub seed: i32, pub scale: usize, pub laws: Laws, pub terrain: Arc<Terrain>,
    pub plants: Vec<f32>, pub creatures: Vec<Creature>, pub counts: [usize; SPECIES], pub sick: usize,
    /// Deaths so far by cause, in the order of `Cause`.
    pub deaths: [u32; 5],
    /// Seconds since the world began.
    pub time: f32, pub season: f32, pub sun: f32, pub rain: f32, pub tick: u32,
    pub events: Vec<Event>,
    /// Lifts every population ceiling. 1 is normal, the stress test uses more.
    pub crowd: f32,
    /// Energy from plants since you last noticed eating.
    fed: f32,
    rng: Rng, next_id: u32, grid: Grid,
}

/// Creatures bucketed by place, rebuilt each step, so neighbours are cheap to find.
#[derive(Clone, Default)]
struct Grid { side: usize, cell: f32, start: Vec<u32>, items: Vec<u32> }

impl Grid {
    fn build(&mut self, size: f32, cs: &[Creature]) {
        self.side = (size / 64.0) as usize;
        self.cell = size / self.side as f32;
        self.start.clear();
        self.start.resize(self.side * self.side + 1, 0);
        for c in cs { let k = self.key(c.x, c.y); self.start[k + 1] += 1; }
        for i in 1..self.start.len() { self.start[i] += self.start[i - 1]; }
        let mut at = self.start.clone();
        self.items.clear();
        self.items.resize(cs.len(), 0);
        for (i, c) in cs.iter().enumerate() {
            let k = self.key(c.x, c.y);
            self.items[at[k] as usize] = i as u32;
            at[k] += 1;
        }
    }
    fn key(&self, x: f32, y: f32) -> usize {
        let i = |v: f32| ((v / self.cell) as usize).min(self.side - 1);
        i(y) * self.side + i(x)
    }
    fn near(&self, x: f32, y: f32, r: f32, mut f: impl FnMut(usize)) {
        let reach = (libm::ceilf(r / self.cell) as i32).min(self.side as i32 / 2 - 1);
        let (cx, cy) = ((x / self.cell) as i32, (y / self.cell) as i32);
        let n = self.side as i32;
        for j in cy - reach..=cy + reach {
            for i in cx - reach..=cx + reach {
                let k = (j.rem_euclid(n) * n + i.rem_euclid(n)) as usize;
                for &o in &self.items[self.start[k] as usize..self.start[k + 1] as usize] { f(o as usize); }
            }
        }
    }
}

fn turn(d: f32) -> f32 { (d + PI).rem_euclid(TAU) - PI }

/// Shortest way from one coordinate to another in a world that wraps.
pub fn wrap(d: f32, size: f32) -> f32 {
    if d > size / 2.0 { d - size } else if d < -size / 2.0 { d + size } else { d }
}

impl World {
    pub fn new(place: (i32, i32, i32), scale: usize, rng_seed: u64) -> Self {
        let (i, j, k) = place;
        let seed = (hash(i, j, k, 3) as f64 * 1e6) as i32;
        let laws = Laws::of(i, j, k);
        let terrain = Arc::new(Terrain::new(seed, laws.slice, scale));
        let plants = (0..terrain.cells * terrain.cells).map(|q| 0.35 + 0.5 * hash(q as i32, seed, 1, 1)).collect();
        let mut w = World {
            seed, scale, laws, terrain, plants, creatures: vec![], counts: [0; SPECIES], sick: 0, deaths: [0; 5],
            time: 0.0, season: 0.0, sun: 1.0, rain: 0.0, tick: 0, events: vec![], crowd: 1.0, fed: 0.0,
            rng: Rng::new(rng_seed), next_id: 1, grid: Grid::default(),
        };
        for s in 0..SPECIES { w.scatter(s, KINDS[s].start * scale * scale); }
        w.sky();
        w
    }

    pub fn size(&self) -> f32 { self.terrain.size }

    /// Add `n` founders of a species at random places on land.
    pub fn scatter(&mut self, kind: usize, n: usize) {
        let size = self.size();
        for _ in 0..n {
            let (x, y) = (self.rng.f() * size, self.rng.f() * size);
            let Some((x, y)) = self.land_near(x, y, 500.0) else { continue };
            let genes = Genes { size: 1.0 + self.rng.c() * 0.24, speed: 1.0 + self.rng.c() * 0.24, senses: 1.0 + self.rng.c() * 0.24, climate: 1.0 + self.rng.c() * 0.3 };
            let age = self.rng.f() * 40.0;
            self.spawn(kind, x, y, 60.0, age, genes, 1);
        }
        self.recount();
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn(&mut self, kind: usize, x: f32, y: f32, energy: f32, age: f32, genes: Genes, generation: u32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let size = self.size();
        let (x, y, a) = (x.rem_euclid(size), y.rem_euclid(size), self.rng.f() * TAU);
        let phase = self.rng.f() * 9.0;
        self.creatures.push(Creature {
            id, kind: kind as u8, x, y, angle: a, px: x, py: y, pa: a, energy, age, genes, generation,
            sick: 0.0, immune: false, asleep: false, you: false, drive: 1.0, phase, want: a, mate: None, dead: None,
        });
        id
    }

    pub fn land_near(&mut self, x: f32, y: f32, r: f32) -> Option<(f32, f32)> {
        for _ in 0..14 {
            let (a, b) = (x + self.rng.c() * r, y + self.rng.c() * r);
            if self.terrain.at(a, b) > SEA { return Some((a, b)); }
        }
        None
    }

    pub fn count_again(&mut self) { self.recount(); }

    /// A traveller from another universe, landing near a point.
    pub fn arrive(&mut self, c: &Creature, x: f32, y: f32) {
        let (x, y) = if c.you { (x, y) } else { self.land_near(x, y, 120.0).unwrap_or((x, y)) };
        self.spawn(c.kind as usize, x, y, c.energy.max(60.0), c.age.min(30.0), c.genes, c.generation);
        let n = self.creatures.last_mut().unwrap();
        (n.you, n.sick, n.immune) = (c.you, c.sick, c.immune);
    }

    /// 0 when nothing near can eat you, rising to 1 as a hunter reaches you.
    pub fn danger(&self) -> f32 {
        let Some(me) = self.you() else { return 0.0 };
        let size = self.size();
        self.creatures.iter().filter(|o| self.can_eat(o, me)).map(|o| {
            1.0 - libm::sqrtf(wrap(o.x - me.x, size).powi(2) + wrap(o.y - me.y, size).powi(2)) / 170.0
        }).fold(0.0, f32::max)
    }

    fn recount(&mut self) {
        self.counts = [0; SPECIES];
        for c in &self.creatures { self.counts[c.kind as usize] += 1; }
    }

    fn sky(&mut self) {
        self.season = self.laws.seasons * 0.2 * libm::sinf(TAU * self.time / YEAR);
        self.sun = (libm::sinf(TAU * (self.time / DAY + 0.08)) * 1.5 + 0.55).clamp(0.0, 1.0);
        self.rain = terrain::weather(self.time, self.seed);
    }

    pub fn season_name(&self) -> &'static str {
        ["Spring", "Summer", "Autumn", "Winter"][((self.time / YEAR + 0.125).rem_euclid(1.0) * 4.0) as usize % 4]
    }

    pub fn temperature(&self, x: f32, y: f32) -> f32 { self.laws.heat + self.season + self.terrain.cell_temp[self.terrain.cell(x, y)] }

    /// The 4th axis changes the land itself, so it rebuilds the terrain.
    pub fn set_slice(&mut self, slice: f32) {
        self.laws.slice = slice;
        self.terrain = Arc::new(Terrain::new(self.seed, slice, self.scale));
    }

    pub fn body(&self, c: &Creature) -> f32 {
        KINDS[c.kind as usize].size * c.genes.size * if c.age < 12.0 { 0.5 + c.age / 24.0 } else { 1.0 }
    }

    fn can_eat(&self, a: &Creature, b: &Creature) -> bool {
        let d = KINDS[a.kind as usize].diet;
        if a.kind == b.kind || !matches!(d, Diet::Meat | Diet::Both) { return false; }
        // The last few of a species are hard to find, which keeps one bad day from ending it.
        if self.counts[b.kind as usize] < 5 && !b.you { return false; }
        if d == Diet::Both && a.energy > 55.0 { return false; }
        if d == Diet::Meat && b.kind as usize == BLOOM { return false; }
        let (sa, sb) = (self.body(a), self.body(b));
        sa > sb * 1.15 || (d == Diet::Meat && KINDS[b.kind as usize].diet != Diet::Meat && sa > sb * 0.55)
    }

    pub fn become_creature(&mut self, id: u32) -> bool {
        self.leave();
        let Some(c) = self.creatures.iter_mut().find(|c| c.id == id) else { return false };
        c.you = true;
        c.age = c.age.min(20.0);
        c.energy = c.energy.max(65.0);
        true
    }

    pub fn leave(&mut self) { self.creatures.iter_mut().for_each(|c| c.you = false); }

    pub fn you(&self) -> Option<&Creature> { self.creatures.iter().find(|c| c.you) }

    fn think(&mut self, i: usize) {
        let size = self.size();
        let c = &self.creatures[i];
        let kind = c.kind as usize;
        let k = &KINDS[kind];
        let see = (165.0 * c.genes.senses * if kind == ECHO { 1.0 } else { 0.55 + 0.45 * self.sun }).min(250.0);
        let r = self.body(c);
        let (mut flee, mut sum, mut align, mut apart) = ([0f32; 2], [0f32; 2], [0f32; 2], [0f32; 2]);
        let (mut best, mut prey, mut mates, mut mate_d, mut mate, mut caught) = (f32::MAX, None, 0, 130f32, None, false);
        self.grid.near(c.x, c.y, see, |j| {
            if j == i { return; }
            let o = &self.creatures[j];
            let (dx, dy) = (wrap(o.x - c.x, size), wrap(o.y - c.y, size));
            let d = (dx * dx + dy * dy).sqrt() + 0.1;
            if d > see { return; }
            if o.kind == c.kind {
                if d < mate_d && o.age > 10.0 { mate_d = d; mate = Some(o.genes); }
                if o.sick > 0.0 && !c.immune && c.sick <= 0.0 && d < 34.0 { caught = true; }
                if d < r * 2.6 { apart[0] -= dx / d; apart[1] -= dy / d; }
                if mates < 14 { sum[0] += dx; sum[1] += dy; align[0] += libm::cosf(o.angle); align[1] += libm::sinf(o.angle); mates += 1; }
            } else if self.can_eat(c, o) {
                if d < best { best = d; prey = Some((dx, dy)); }
            } else if d < 115.0 && KINDS[o.kind as usize].diet == Diet::Meat && self.can_eat(o, c) {
                flee[0] -= dx / d * (120.0 / d); flee[1] -= dy / d * (120.0 / d);
            }
        });
        let scared = flee != [0.0, 0.0];
        let sleepy = self.sun < 0.2 && (kind == GLIDER || kind == MOTE) && !scared && c.energy > 25.0;
        let mut go = 0.6;
        let mut v = [libm::cosf(c.want) * 0.5 + apart[0] * 1.2, libm::sinf(c.want) * 0.5 + apart[1] * 1.2];
        if scared {
            v[0] += flee[0] * 3.0; v[1] += flee[1] * 3.0; go = 1.15;
        } else if let (Some((dx, dy)), true) = (prey, c.energy < 82.0) {
            v[0] += dx / best * 3.0; v[1] += dy / best * 3.0; go = 1.1;
        } else if matches!(k.diet, Diet::Plants | Diet::Both) {
            let n = self.terrain.cells as i32;
            let (bx, by) = ((c.x / CELL) as i32, (c.y / CELL) as i32);
            let (mut top, mut g) = (0.0, (0, 0));
            for y in -2..=2i32 {
                for x in -2..=2i32 {
                    let p = self.plants[((by + y).rem_euclid(n) * n + (bx + x).rem_euclid(n)) as usize] / (1.0 + 0.35 * (x.abs() + y.abs()) as f32);
                    if p > top { top = p; g = (x, y); }
                }
            }
            if c.energy < 95.0 { v[0] += g.0 as f32 * 0.9; v[1] += g.1 as f32 * 0.9; }
            if g == (0, 0) && c.energy < 90.0 { go = 0.25; }
        }
        if mates > 0 && k.flock > 0.0 {
            let m = mates as f32;
            v[0] += (sum[0] / m / 60.0 + align[0] / m * 0.8) * k.flock;
            v[1] += (sum[1] / m / 60.0 + align[1] / m * 0.8) * k.flock;
        }
        let (wander, luck) = (self.rng.c(), self.rng.f());
        let c = &mut self.creatures[i];
        c.mate = mate;
        c.asleep = sleepy;
        if caught && luck < 0.3 { c.sick = 7.0; }
        if sleepy { c.drive = 0.12; c.want += wander * 0.2; } else { c.drive = go; c.want = libm::atan2f(v[1], v[0]) + wander * 0.7; }
    }

    /// Advance the world by `DT`. Events from this step replace the last step's.
    pub fn step(&mut self, steer: Steer) {
        self.events.clear();
        self.tick = self.tick.wrapping_add(1);
        self.time += DT;
        self.sky();
        let terrain = self.terrain.clone();
        let (size, laws) = (self.size(), self.laws);
        let sunny = laws.light * (0.25 + self.sun * 1.25);

        // Plants: a quarter of the cells each step.
        let k = 0.062 * sunny * DT * 4.0 * (0.75 + self.rain * 1.2);
        for q in ((self.tick & 3) as usize..self.plants.len()).step_by(4) {
            let b = self.plants[q];
            self.plants[q] = if !terrain.cell_land[q] { b * 0.98 } else {
                let t = laws.heat + self.season + terrain.cell_temp[q] - 1.0;
                let fit = (1.2 - t * t * 2.0).clamp(0.0, 1.0);
                (b + k * fit * (0.25 + 1.3 * terrain.cell_rain[q]) * (b + 0.03) * (1.0 - b) - if fit < 0.12 { 0.004 } else { 0.0 }).clamp(0.0, 1.0)
            };
        }

        self.grid.build(size, &self.creatures);
        self.sick = 0;
        let area = (self.scale * self.scale) as f32 * self.crowd;
        let total_cap = (330.0 * area) as usize;
        let mut young: Vec<(usize, f32, f32, Genes, u32)> = vec![];

        for i in 0..self.creatures.len() {
            if self.creatures[i].dead.is_some() { continue; }
            let kind = self.creatures[i].kind as usize;
            let kd = &KINDS[kind];
            let you = self.creatures[i].you;
            if you {
                let c = &mut self.creatures[i];
                c.asleep = false;
                if steer.on { c.want = steer.angle; c.drive = 1.35 } else { c.drive = 0.0 }
            } else if (self.tick + self.creatures[i].id).is_multiple_of(9) {
                self.think(i);
            }
            let r = self.body(&self.creatures[i]);
            let few = if self.counts[kind] < 5 { 0.45 } else { 1.0 };
            let lonely = self.rng.f();
            let c = &mut self.creatures[i];
            (c.px, c.py, c.pa) = (c.x, c.y, c.angle);
            c.age += DT;
            let cell = terrain.cell(c.x, c.y);
            let temp = laws.heat + self.season + terrain.cell_temp[cell];
            let off = (temp - c.genes.climate).abs();
            let stress = 1.0 + (off - 0.28).max(0.0) * 2.4;
            if c.sick > 0.0 {
                self.sick += 1;
                c.sick -= DT;
                c.energy -= 4.2 * DT;
                if c.sick <= 0.0 { c.sick = 0.0; c.immune = true; }
            }
            c.angle += turn(c.want - c.angle) * (DT * 6.0).min(1.0) + if you { 0.0 } else { laws.warp * libm::sinf(c.x / 90.0 + c.y / 70.0) * DT * 2.2 };
            let wet = terrain.at(c.x, c.y) < SEA;
            let speed = kd.speed * c.genes.speed * if c.age < 12.0 { 0.75 } else { 1.0 } * c.drive / (0.55 + 0.45 * laws.gravity) * if wet && kind != MOTE { 0.6 } else { 1.0 };
            if speed > 0.0 {
                c.x = (c.x + libm::cosf(c.angle) * speed * DT).rem_euclid(size);
                c.y = (c.y + libm::sinf(c.angle) * speed * DT).rem_euclid(size);
                if c.x >= size { c.x = 0.0 }
                if c.y >= size { c.y = 0.0 }
            }
            c.energy -= kd.burn * (0.6 + 0.4 * laws.gravity) * stress * libm::powf(c.genes.size, 0.75)
                * (0.42 + 0.5 * c.drive * c.genes.speed * c.genes.speed + 0.08 * c.genes.senses) * few * if you { 0.7 } else { 1.0 } * DT;
            let cell = terrain.cell(c.x, c.y);
            if matches!(kd.diet, Diet::Plants | Diet::Both) && c.energy < 100.0 {
                let bite = self.plants[cell].min(0.34 * DT * (r / 11.0 + 0.4) / 1.4);
                if bite > 0.0005 { 
                    self.plants[cell] -= bite;
                    c.energy += bite * 62.0;
                    if you {
                        self.fed += bite * 62.0;
                        if self.fed > 5.0 { self.fed = 0.0; self.events.push(Event::Ate { prey: false }); }
                    }
                }
            }
            if kd.diet == Diet::Light {
                c.energy += 4.4 * sunny * (1.25 - off * off * 2.2).clamp(0.0, 1.0) * if wet { 0.3 } else { 1.0 } * (1.0 - self.counts[kind] as f32 / (110.0 * area)) * DT;
            }

            // Hunting.
            let hunts = kd.diet == Diet::Meat || (kd.diet == Diet::Both && c.energy < 55.0);
            if hunts && (self.tick + c.id).is_multiple_of(3) {
                let me = &self.creatures[i];
                let mut meal = None;
                self.grid.near(me.x, me.y, r + 40.0, |j| {
                    let o = &self.creatures[j];
                    if meal.is_some() || j == i || o.dead.is_some() || o.kind == me.kind { return; }
                    let (dx, dy) = (wrap(o.x - me.x, size), wrap(o.y - me.y, size));
                    let reach = r + self.body(o) * 0.7;
                    if dx * dx + dy * dy < reach * reach && self.can_eat(me, o) { meal = Some((j, self.body(o))); }
                });
                if let Some((j, b)) = meal {
                    self.creatures[j].dead = Some(Cause::Eaten);
                    let c = &mut self.creatures[i];
                    c.energy = (c.energy + 30.0 + b * 1.6).min(110.0);
                    if you { self.events.push(Event::Ate { prey: true }); }
                }
            }

            // Young.
            let c = &self.creatures[i];
            let limit = (kd.limit as f32 * area) as usize;
            if c.energy > 88.0 && c.age > 12.0 && c.sick <= 0.0 && self.counts[kind] < limit && self.creatures.len() + young.len() < total_cap
                && (c.mate.is_some() || kind == BLOOM || lonely < 0.25) && self.rng.f() < 0.35 * DT
            {
                let (a, b, gen) = (c.genes, c.mate.unwrap_or(c.genes), c.generation + 1);
                let (x, y) = (c.x, c.y);
                self.creatures[i].energy -= 42.0;
                let spot = if kind == BLOOM { self.land_near(x, y, 190.0) } else { Some((x + 8.0, y + 8.0)) };
                if let Some((x, y)) = spot {
                    let mut mix = |a: f32, b: f32, w: f32, lo: f32, hi: f32| {
                        let g = if self.rng.f() < 0.5 { a } else { b };
                        (g * (1.0 + self.rng.c() * w * laws.mutation)).clamp(lo, hi)
                    };
                    let g = Genes { size: mix(a.size, b.size, 0.2, 0.55, 1.9), speed: mix(a.speed, b.speed, 0.2, 0.5, 1.8), senses: mix(a.senses, b.senses, 0.2, 0.4, 1.9), climate: mix(a.climate, b.climate, 0.22, 0.0, 2.2) };
                    young.push((kind, x, y, g, gen));
                }
            }

            // Death by hunger or age, and new disease in crowds.
            let outbreak = self.counts[kind] as f32 > 62.0 * area && self.rng.f() < 0.00006 * DT * self.counts[kind] as f32 / (60.0 * area);
            let c = &mut self.creatures[i];
            if c.energy <= 0.0 {
                c.dead = Some(if c.sick > 0.0 { Cause::Disease } else if stress > 1.35 { Cause::Climate } else { Cause::Starved });
            } else if !you && c.age > 70.0 + (c.id % 34) as f32 {
                c.dead = Some(Cause::Age);
            } else if outbreak && c.sick <= 0.0 && !c.immune {
                c.sick = 7.0;
            }
            if matches!(c.dead, Some(k) if k != Cause::Eaten) { self.plants[cell] = (self.plants[cell] + 0.12).min(1.0); }
        }

        let before = self.counts;
        let (events, deaths) = (&mut self.events, &mut self.deaths);
        self.creatures.retain(|c| match c.dead {
            Some(cause) => {
                deaths[cause as usize] += 1;
                events.push(Event::Died { id: c.id, kind: c.kind, cause, x: c.x, y: c.y, you: c.you });
                false
            }
            None => true,
        });
        for (kind, x, y, g, gen) in young {
            let id = self.spawn(kind, x, y, 45.0, 0.0, g, gen);
            self.events.push(Event::Born { id, kind: kind as u8 });
        }
        self.recount();
        for s in 0..SPECIES {
            if before[s] > 0 && self.counts[s] == 0 { self.events.push(Event::Extinct { kind: s as u8 }); }
        }
    }

    /// A number that changes if anything in the living world does. Used to compare runs.
    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        let mut eat = |v: u32| h = (h ^ v as u64).wrapping_mul(0x100000001b3);
        for c in &self.creatures { for v in [c.x, c.y, c.energy, c.genes.speed, c.age] { eat(v.to_bits()); } eat(c.id); }
        for p in &self.plants { eat(p.to_bits()); }
        h
    }

    pub fn latitude_warmth(&self, y: f32) -> f32 { latitude(y / self.size()) }
}
