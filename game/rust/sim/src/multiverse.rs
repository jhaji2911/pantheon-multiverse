//! Every possible universe, and the few that are awake.
//!
//! Universes sit on an endless 3D lattice. A place fixes a universe's name, laws and land, and
//! neighbours are alike. Nothing is stored until a universe is opened. After that it keeps living
//! in the background while you are elsewhere.

use crate::noise::hash;
use crate::{wrap, Creature, Laws, Steer, World};

pub type Place = (i32, i32, i32);

/// Universes kept awake at once, this one included. Each holds about 9 MB of land.
pub const AWAKE: usize = 6;

const SOUNDS: [&str; 18] = ["ka", "ve", "lu", "or", "mi", "tha", "zen", "ny", "sol", "ae", "ru", "dri", "qua", "ish", "om", "bel", "xi", "tor"];

pub fn name(p: Place) -> String {
    let (i, j, k) = p;
    if p == (0, 0, 0) { return "Home".into(); }
    let n = if hash(i, j, k, 5) > 0.55 { 3 } else { 2 };
    let s: String = (0..n).map(|a| SOUNDS[(hash(i, j, k, 20 + a) * SOUNDS.len() as f32) as usize]).collect();
    s[..1].to_uppercase() + &s[1..]
}

/// How far a universe's colours are turned from Home's, in radians.
pub fn hue(p: Place) -> f32 {
    if p == (0, 0, 0) { return 0.0; }
    (hash(p.0, p.1, p.2, 8) - 0.5) * 2.6
}

pub fn describe(l: &Laws) -> String {
    let mut w = vec![];
    if l.heat < 0.5 { w.push("frozen") } else if l.heat > 1.5 { w.push("burning") }
    if l.gravity < 0.5 { w.push("nearly weightless") } else if l.gravity > 1.5 { w.push("crushingly heavy") }
    if l.light < 0.45 { w.push("dark") } else if l.light > 1.55 { w.push("blinding") }
    if l.warp > 0.5 { w.push("folded in space") }
    if l.mutation > 1.5 { w.push("wildly mutating") }
    let mut s = match w.split_last() {
        None => return "Mild and full of life.".into(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    };
    s[..1].make_ascii_uppercase();
    s + if (l.heat - 1.0).abs() > 0.65 || l.light < 0.2 { ". Life may not last." } else { "." }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish { Frozen, Burning, Weightless, Crushing, Folded, Kind, Strange, Anywhere }

/// Look around a far corner of the multiverse for the place that best fits a wish.
pub fn find(wish: Wish, corner: Place) -> Place {
    let score = |p: Place| {
        let l = Laws::of(p.0, p.1, p.2);
        let odd = (l.gravity - 1.0).abs() + (l.heat - 1.0).abs() + (l.light - 1.0).abs() + l.warp;
        match wish {
            Wish::Frozen => -l.heat,
            Wish::Burning => l.heat,
            Wish::Weightless => -l.gravity,
            Wish::Crushing => l.gravity,
            Wish::Folded => l.warp,
            Wish::Kind => -odd,
            Wish::Strange => odd + l.mutation / 2.0,
            Wish::Anywhere => hash(p.0, p.1, p.2, 99),
        }
    };
    (0..900)
        .map(|q| (corner.0 + q % 30, corner.1 + q / 30, corner.2))
        .filter(|&p| p != (0, 0, 0))
        .map(|p| (score(p), p))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(corner, |b| b.1)
}

#[derive(Clone)]
pub struct Universe { pub place: Place, /// 0 is the original. Split timelines count up from 1.
    pub branch: u32, pub world: World, used: u64 }

impl Universe {
    pub fn title(&self) -> String {
        if self.branch == 0 { name(self.place) } else { format!("{} {}", name(self.place), self.branch + 1) }
    }
}

/// The same place always starts the same way.
pub fn begin(place: Place, scale: usize) -> World {
    let (i, j, k) = place;
    let mut w = World::new(place, scale, (hash(i, j, k, 41) as f64 * 1e7) as u64 + 1);
    for _ in 0..60 { w.step(Steer::default()); }
    w
}

pub struct Multiverse { pub here: Universe, pub away: Vec<Universe>, clock: u64, turn: usize }

impl Multiverse {
    pub fn new(place: Place, scale: usize) -> Self {
        Multiverse { here: Universe { place, branch: 0, world: begin(place, scale), used: 0 }, away: vec![], clock: 0, turn: 0 }
    }

    pub fn awake(&self, place: Place) -> bool {
        self.here.place == place || self.away.iter().any(|u| u.place == place)
    }

    /// Add a universe that was built elsewhere, such as on another thread.
    pub fn wake(&mut self, place: Place, world: World) {
        if !self.awake(place) { self.keep(Universe { place, branch: 0, world, used: 0 }); }
    }

    fn keep(&mut self, mut u: Universe) {
        self.clock += 1;
        u.used = self.clock;
        self.away.push(u);
        while self.away.len() >= AWAKE {
            let old = (0..self.away.len()).min_by_key(|&i| self.away[i].used).unwrap();
            self.away.remove(old);
        }
    }

    /// Go to an awake universe. Whoever you were stays behind and lives on.
    pub fn enter(&mut self, place: Place, branch: u32) -> bool {
        if self.here.place == place && self.here.branch == branch { return true; }
        let Some(i) = self.away.iter().position(|u| u.place == place && u.branch == branch) else { return false };
        self.here.world.leave();
        self.clock += 1;
        self.here.used = self.clock;
        std::mem::swap(&mut self.here, &mut self.away[i]);
        true
    }

    /// Copy this universe as it is now and go on in the copy.
    pub fn split(&mut self) -> u32 {
        let place = self.here.place;
        let branch = 1 + self.away.iter().filter(|u| u.place == place).map(|u| u.branch).chain([self.here.branch]).max().unwrap();
        let copy = Universe { place, branch, world: self.here.world.clone(), used: 0 };
        let old = std::mem::replace(&mut self.here, copy);
        self.keep(old);
        branch
    }

    /// Carry your body and nearby kin into another awake universe. Returns how many kin came.
    pub fn shift(&mut self, place: Place) -> Option<usize> {
        let me = self.here.world.you()?.clone();
        if !self.away.iter().any(|u| u.place == place && u.branch == 0) { return None; }
        let size = self.here.world.size();
        let near = |c: &Creature| c.kind == me.kind && wrap(c.x - me.x, size).hypot(wrap(c.y - me.y, size)) < 260.0;
        let mut party = vec![];
        self.here.world.creatures.retain(|c| {
            let goes = c.you || (near(c) && party.len() < 9);
            if goes { party.push(c.clone()); }
            !goes
        });
        self.here.world.count_again();
        party.sort_by_key(|c| !c.you);
        self.enter(place, 0);
        let w = &mut self.here.world;
        let (x, y) = w.land_near(me.x, me.y, 600.0).unwrap_or((me.x, me.y));
        for c in &party { w.arrive(c, x, y); }
        w.count_again();
        Some(party.len() - 1)
    }

    /// Step this universe, then give one of the others a turn.
    pub fn step(&mut self, steer: Steer) {
        self.here.world.step(steer);
        if self.here.world.tick.is_multiple_of(2) && !self.away.is_empty() {
            self.turn = (self.turn + 1) % self.away.len();
            self.away[self.turn].world.step(Steer::default());
        }
    }

    /// Step only the universes you are not in, for the map.
    pub fn drift(&mut self) {
        if self.away.is_empty() { self.here.world.step(Steer::default()); return; }
        self.turn = (self.turn + 1) % (self.away.len() + 1);
        if self.turn == self.away.len() { self.here.world.step(Steer::default()) } else { self.away[self.turn].world.step(Steer::default()) }
    }
}

/// A planet on the map.
pub struct Planet { pub place: Place, pub at: [f32; 3], pub radius: f32, pub hue: f32, pub laws: Laws, pub ring: bool, pub tilt: f32, pub seed: f32 }

pub const GAP: f32 = 10.0;

pub fn planet(p: Place) -> Planet {
    let (i, j, k) = p;
    let laws = Laws::of(i, j, k);
    let off = |c: i32| (hash(i, j, k, 60 + c) - 0.5) * 3.6;
    let odd = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 } + if k.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
    let home = p == (0, 0, 0);
    Planet {
        place: p,
        at: [(i as f32 + odd) * GAP + if home { 0.0 } else { off(0) }, -(j as f32) * GAP * 0.9 + if home { 0.0 } else { off(1) }, -(k as f32) * GAP * 1.6 + if home { 0.0 } else { off(2) }],
        radius: 1.7 + laws.gravity * 0.75, hue: hue(p), laws, ring: !home && hash(i, j, k, 32) > 0.7, tilt: (hash(i, j, k, 31) - 0.5) * 0.9, seed: hash(i, j, k, 3) * 90.0,
    }
}

/// Planets around a point of the map, `across` places each way and `deep` layers ahead.
pub fn planets(x: f32, y: f32, z: f32, across: i32, down: i32, deep: i32) -> impl Iterator<Item = Planet> {
    let (ci, cj, ck) = ((x / GAP).round() as i32, (-y / GAP / 0.9).round() as i32, (-z / GAP / 1.6).ceil() as i32);
    (0..deep).flat_map(move |d| {
        let (a, b) = (across + d, down + d);
        (cj - b..=cj + b).flat_map(move |j| (ci - a..=ci + a).map(move |i| planet((i, j, ck + d))))
    })
}

