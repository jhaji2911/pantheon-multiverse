//! The multiverse and its one meta-law: universes bud in proportion to their complexity.
//!
//! Nobody judges a universe's contents. A living, complex universe simply has more
//! children, each inheriting its full state with one law nudged (cosmological natural
//! selection), and when the multiverse runs out of room the coldest universe freezes.
//! Barren universes eventually freeze as stillborn, and fresh big bangs keep the
//! multiverse exploring laws no lineage has tried. Observers watch; they do not steer.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::cosmology::{cosmic_step, CosmicLine, Era};
use crate::laws::Laws;
use crate::rng::draw;
use crate::universe::{Event, Status, Universe};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub w: usize,
    pub h: usize,
    /// Universes computed concurrently.
    pub max_active: usize,
    /// Fewer active than this and a new universe is born.
    pub min_active: usize,
    /// Epochs per round per active universe (and per census).
    pub census_every: u64,
    /// Epochs between budding chances.
    pub bud_every: u64,
    /// A universe never alive by this epoch is frozen as stillborn.
    pub stillborn_after: u64,
    /// A universe younger than this (since birth or branching) is never frozen for room.
    pub grace: u64,
    /// Universes kept searching fresh random physics for life, outside `max_active`: a new
    /// big bang replaces each one that comes alive or is stillborn, so the question "which
    /// physics allows life?" keeps being asked however crowded the living lineages are.
    #[serde(default = "default_searchers")]
    pub searchers: usize,
}

fn default_searchers() -> usize {
    2
}

impl Default for Config {
    fn default() -> Self {
        Config {
            w: 128,
            h: 128,
            max_active: 8,
            min_active: 4,
            census_every: 64,
            bud_every: 4096,
            stillborn_after: 120_000,
            grace: 16_384,
            searchers: default_searchers(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: u32,
    pub parent: Option<u32>,
    /// Epoch at which this universe split from its parent (0 for a big bang).
    pub branch_epoch: u64,
    pub origin: String,
    pub active: bool,
    pub fate: Option<String>,
    pub children: Vec<u32>,
    /// Advance only every `pace`-th round (0 or 1 = every round). Changes how fast the
    /// universe runs against the wall clock, never what happens in it.
    #[serde(default)]
    pub pace: u32,
    pub uni: Universe,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chronicle {
    pub round: u64,
    pub universe: u32,
    pub kind: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Multiverse {
    pub seed: u64,
    pub cfg: Config,
    pub entries: Vec<Entry>,
    pub next_id: u32,
    pub round: u64,
    pub chronicle: Vec<Chronicle>,
}

impl Multiverse {
    pub fn genesis(seed: u64, cfg: Config) -> Multiverse {
        let mut m = Multiverse { seed, cfg, entries: Vec::new(), next_id: 0, round: 0, chronicle: Vec::new() };
        while m.active_count() < m.cfg.min_active {
            m.big_bang();
        }
        m
    }

    /// Give every universe saved before the cosmos layer its cosmic line: a branch inherits
    /// its parent's (they share a past), a big bang starts its own from its seed.
    pub fn backfill_cosmic(&mut self) {
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by_key(|&i| self.entries[i].id);
        for i in order {
            if self.entries[i].uni.cosmic.is_some() {
                continue;
            }
            let inherited = self.entries[i]
                .parent
                .and_then(|p| self.entries.iter().find(|e| e.id == p))
                .and_then(|e| e.uni.cosmic.clone());
            let seed = self.entries[i].uni.laws.seed;
            self.entries[i].uni.cosmic = Some(inherited.unwrap_or_else(|| CosmicLine::big_bang(seed)));
        }
    }

    pub fn active_count(&self) -> usize {
        self.entries.iter().filter(|e| e.active).count()
    }

    /// Active universes still searching fresh physics for life (never alive, no parent).
    fn searching(e: &Entry) -> bool {
        e.active && e.parent.is_none() && !e.uni.ever_alive
    }

    /// Active universes that compete for room: everything but the searchers.
    pub fn settled_count(&self) -> usize {
        self.entries.iter().filter(|e| e.active && !Self::searching(e)).count()
    }

    pub fn set_pace(&mut self, id: u32, every: u32) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.pace = every.clamp(1, 1000);
                true
            }
            None => false,
        }
    }

    pub fn plant(&mut self, id: u32, author: &str, x: u32, y: u32, tape: &[u8], copies: u32, note: &str) -> Result<crate::universe::Act, String> {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) if e.active => e.uni.plant(author, x, y, tape, copies, note),
            Some(_) => Err("this universe is frozen".into()),
            None => Err("no such universe".into()),
        }
    }

    pub fn get(&self, id: u32) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn note(&mut self, universe: u32, kind: &str, text: String) {
        self.chronicle.push(Chronicle { round: self.round, universe, kind: kind.into(), text });
        if self.chronicle.len() > 2000 {
            self.chronicle.drain(..500);
        }
    }

    fn big_bang(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let laws = Laws::generate(draw(self.seed, id as u64, 0, 0xB16));
        let mut uni = Universe::big_bang(laws, self.cfg.w, self.cfg.h);
        uni.cosmic = Some(CosmicLine::big_bang(draw(self.seed, id as u64, 1, 0xC05)));
        self.entries.push(Entry {
            id,
            parent: None,
            branch_epoch: 0,
            origin: "big bang".into(),
            active: true,
            fate: None,
            children: Vec::new(),
            pace: 0,
            uni,
        });
        self.note(id, "big_bang", format!("universe {id} began from random matter under new laws"));
        id
    }

    /// One round: every active universe advances `census_every` epochs in parallel, then
    /// the multiverse applies its meta-law. Returns (universe id, event) pairs raised.
    pub fn round(&mut self) -> Vec<(u32, Event)> {
        let n = self.cfg.census_every;
        let round = self.round;
        let raised: Vec<(u32, Event)> = self
            .entries
            .par_iter_mut()
            .filter(|e| e.active && (e.pace <= 1 || round % e.pace as u64 == 0))
            .flat_map_iter(|e| {
                let id = e.id;
                e.uni.advance(n).into_iter().map(move |ev| (id, ev))
            })
            .collect();
        self.round += 1;
        for (id, ev) in &raised {
            if matches!(ev.kind.as_str(), "abiogenesis" | "life" | "complexity" | "collapse") {
                self.note(*id, &ev.kind, format!("universe {id}: {}", ev.text));
            }
        }
        self.meta_law();
        raised
    }

    fn meta_law(&mut self) {
        let cfg = self.cfg.clone();
        // budding: a chance at every bud_every boundary, proportional to complexity
        let mut buds = Vec::new();
        for e in self.entries.iter().filter(|e| e.active) {
            let epoch = e.uni.epoch;
            if epoch == 0 || epoch % cfg.bud_every >= cfg.census_every {
                continue;
            }
            if e.uni.status == Status::Barren {
                continue;
            }
            let score = e.uni.latest().map(|s| s.score).unwrap_or(0.0);
            let permille = ((score * 20.0) as u64).min(250);
            if draw(self.seed, e.id as u64, epoch, 0xB0D) % 1000 < permille {
                buds.push(e.id);
            }
        }
        for parent in buds {
            // a full multiverse has no room for children; budding waits rather than forcing a freeze
            if self.settled_count() < cfg.max_active {
                self.bud(parent);
            }
        }

        // stillborn universes freeze
        let stillborn: Vec<u32> = self
            .entries
            .iter()
            .filter(|e| e.active && !e.uni.ever_alive && e.uni.epoch >= cfg.stillborn_after)
            .map(|e| e.id)
            .collect();
        for id in stillborn {
            self.freeze(id, "stillborn: no lasting form arose");
        }

        // out of room: freeze a universe past its grace period that is clearly colder (a full
        // point below the warmest); near-equals are never culled on noise. Among the cold, the
        // youngest, with the least history behind it, goes first.
        while self.settled_count() > cfg.max_active {
            let score = |e: &Entry| e.uni.latest().map(|s| s.score).unwrap_or(0.0);
            let warmest = self.entries.iter().filter(|e| e.active).map(score).fold(0.0f32, f32::max);
            let coldest = self
                .entries
                .iter()
                .filter(|e| e.active && !Self::searching(e) && e.uni.epoch.saturating_sub(e.branch_epoch) >= cfg.grace && score(e) < warmest - 1.0)
                .min_by_key(|e| ((score(e) * 2.0).floor() as i64, std::cmp::Reverse(e.branch_epoch), e.id))
                .map(|e| e.id);
            match coldest {
                Some(id) => self.freeze(id, "went cold: far less complex than its neighbours when the multiverse ran out of room"),
                None => break,
            }
        }

        while self.active_count() < cfg.min_active {
            self.big_bang();
        }
        while self.entries.iter().filter(|e| Self::searching(e)).count() < cfg.searchers {
            self.big_bang();
        }
    }

    fn bud(&mut self, parent: u32) {
        let id = self.next_id;
        let Some(p) = self.entries.iter_mut().find(|e| e.id == parent) else { return };
        self.next_id += 1;
        // three kinds of branch: the same laws under different luck (an alternate version),
        // one chemical law changed, or one cosmic constant changed from this moment on
        let salt = draw(self.seed, id as u64, parent as u64, 0xB1D);
        let mut uni = p.uni.clone();
        let what = match salt % 100 {
            0..=34 => {
                uni.laws = p.uni.laws.reroll(salt);
                "the same laws, a different roll of chance".to_string()
            }
            35..=59 if uni.cosmic.is_some() => {
                uni.laws = p.uni.laws.reroll(salt);
                let line = uni.cosmic.as_mut().unwrap();
                let step = cosmic_step(uni.epoch);
                let (c, what) = line.at(step).perturb(salt >> 8);
                line.eras.push(Era { from_step: step, c });
                format!("from cosmic step {step}, {what}")
            }
            _ => {
                let (laws, what) = p.uni.laws.perturb(salt);
                uni.laws = laws;
                what
            }
        };
        uni.record(&[Event {
            epoch: uni.epoch,
            kind: "branch".into(),
            text: format!("branched from universe {parent}: {what}"),
            species: None,
        }]);
        p.children.push(id);
        let epoch = p.uni.epoch;
        p.uni.record(&[Event { epoch, kind: "bud".into(), text: format!("budded universe {id} ({what})"), species: None }]);
        let branch_epoch = uni.epoch;
        self.entries.push(Entry {
            id,
            parent: Some(parent),
            branch_epoch,
            origin: what.clone(),
            active: true,
            fate: None,
            children: Vec::new(),
            pace: 0,
            uni,
        });
        self.note(id, "bud", format!("universe {parent} budded universe {id}: {what}"));
    }

    fn freeze(&mut self, id: u32, why: &str) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.active = false;
            e.fate = Some(why.to_string());
            if !e.uni.ever_alive {
                // nothing will ever be asked of a dead soup's matter
                e.uni.tapes = Vec::new();
                e.uni.cells = Vec::new();
            }
        }
        self.note(id, "freeze", format!("universe {id} froze — {why}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiverse_is_deterministic_and_keeps_its_floor() {
        let cfg = Config { w: 32, h: 32, max_active: 3, min_active: 2, census_every: 16, bud_every: 64, stillborn_after: 128, grace: 64, searchers: 1 };
        let mut a = Multiverse::genesis(1, cfg.clone());
        let mut b = Multiverse::genesis(1, cfg);
        for _ in 0..12 {
            a.round();
            b.round();
        }
        let da: Vec<u64> = a.entries.iter().filter(|e| e.active).map(|e| e.uni.digest()).collect();
        let db: Vec<u64> = b.entries.iter().filter(|e| e.active).map(|e| e.uni.digest()).collect();
        assert_eq!(da, db);
        assert!(a.active_count() >= 2);
        assert!(a.entries.iter().any(|e| e.fate.is_some()), "stillborn universes froze");
    }

    #[test]
    fn fresh_physics_keeps_being_searched_however_full_the_multiverse() {
        let cfg = Config { w: 32, h: 32, max_active: 2, min_active: 1, census_every: 16, bud_every: 64, stillborn_after: 128, grace: 64, searchers: 2 };
        let mut m = Multiverse::genesis(3, cfg);
        // pretend the settled slots are taken by living lineages
        for e in m.entries.iter_mut() {
            e.uni.ever_alive = true;
            e.parent = Some(999);
        }
        for _ in 0..20 {
            m.round();
            let searching = m.entries.iter().filter(|e| Multiverse::searching(e)).count();
            assert_eq!(searching, 2, "two searchers always run");
            assert!(m.settled_count() <= 2);
        }
        assert!(m.entries.iter().filter(|e| e.parent.is_none()).count() > 2, "stillborn searchers were replaced");
    }
}
