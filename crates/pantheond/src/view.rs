//! What observers (and the minds service) read. The simulation thread owns the
//! multiverse outright and publishes an immutable snapshot after every round, so reading
//! never slows the world down and the world never waits on a reader.

use std::collections::HashMap;
use std::sync::Arc;

use cosmos::laws::Laws;
use cosmos::multiverse::{Chronicle, Multiverse};
use cosmos::universe::{color, short, Event, Sample, Species, Status};
use serde_json::{json, Value};

pub struct USnap {
    pub id: u32,
    pub parent: Option<u32>,
    pub branch_epoch: u64,
    pub origin: String,
    pub active: bool,
    pub fate: Option<String>,
    pub children: Vec<u32>,
    pub pace: u32,
    pub epoch: u64,
    pub status: Status,
    pub ever_alive: bool,
    pub laws: Laws,
    pub w: usize,
    pub h: usize,
    pub samples: Vec<Sample>,
    pub events: Vec<Event>,
    pub milestones: Vec<Event>,
    pub acts: Vec<cosmos::universe::Act>,
    pub cosmic: Option<cosmos::cosmology::CosmicLine>,
    pub species: Vec<Species>,
    pub frame: Vec<u8>,
    /// Form id per cell at the last census.
    pub cells: Vec<u64>,
    /// All matter at the last census (for clade queries over unregistered variants too).
    pub tapes: Vec<u8>,
}

pub struct Snap {
    pub seed: u64,
    pub round: u64,
    pub epochs_per_sec: f64,
    pub threads: usize,
    pub chronicle: Vec<Chronicle>,
    pub universes: Vec<Arc<USnap>>,
}

impl Snap {
    pub fn empty() -> Snap {
        Snap { seed: 0, round: 0, epochs_per_sec: 0.0, threads: 0, chronicle: vec![], universes: vec![] }
    }

    pub fn build(m: &Multiverse, prev: &Snap, epochs_per_sec: f64, threads: usize) -> Snap {
        let old: HashMap<u32, &Arc<USnap>> = prev.universes.iter().map(|u| (u.id, u)).collect();
        let universes = m
            .entries
            .iter()
            .map(|e| {
                if let Some(o) = old.get(&e.id) {
                    if !e.active && !o.active && e.pace == o.pace {
                        return Arc::clone(o); // frozen: nothing changes any more
                    }
                }
                let u = &e.uni;
                Arc::new(USnap {
                    id: e.id,
                    parent: e.parent,
                    branch_epoch: e.branch_epoch,
                    origin: e.origin.clone(),
                    active: e.active,
                    fate: e.fate.clone(),
                    children: e.children.clone(),
                    pace: e.pace,
                    epoch: u.epoch,
                    status: u.status,
                    ever_alive: u.ever_alive,
                    laws: u.laws.clone(),
                    w: u.w,
                    h: u.h,
                    samples: u.samples.clone(),
                    events: u.events.iter().rev().take(400).rev().cloned().collect(),
                    milestones: u.milestones.clone(),
                    acts: u.acts.clone(),
                    cosmic: u.cosmic.clone(),
                    species: u.species.values().filter(|s| !s.trivial || s.count > 0).cloned().collect(),
                    frame: u.frame(),
                    cells: u.cells.clone(),
                    tapes: u.tapes.clone(),
                })
            })
            .collect();
        Snap {
            seed: m.seed,
            round: m.round,
            epochs_per_sec,
            threads,
            chronicle: m.chronicle.iter().rev().take(300).rev().cloned().collect(),
            universes,
        }
    }

    pub fn universe(&self, id: u32) -> Option<&Arc<USnap>> {
        self.universes.iter().find(|u| u.id == id)
    }
}

pub fn hex(id: u64) -> String {
    format!("{id:016x}")
}

pub fn status_str(s: Status) -> &'static str {
    match s {
        Status::Barren => "barren",
        Status::Alive => "alive",
        Status::Complex => "complex",
    }
}

fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn form_json(s: &Species) -> Value {
    json!({
        "id": hex(s.id), "name": short(s.id), "count": s.count, "peak": s.peak,
        "first": s.first, "last": s.last, "parent": s.parent.map(hex),
        "extinct": s.extinct, "dominion": s.dominion, "trivial": s.trivial,
        "color": rgb_hex(color(s.id)),
    })
}

pub fn event_json(e: &Event) -> Value {
    json!({ "epoch": e.epoch, "kind": e.kind, "text": e.text, "form": e.species.map(hex) })
}

pub fn summary_json(u: &USnap) -> Value {
    let s = u.samples.last();
    json!({
        "id": u.id, "parent": u.parent, "branch_epoch": u.branch_epoch, "origin": u.origin,
        "active": u.active, "fate": u.fate, "children": u.children, "epoch": u.epoch, "pace": u.pace.max(1),
        "status": status_str(u.status), "ever_alive": u.ever_alive,
        "score": s.map(|s| s.score), "hoe": s.map(|s| s.hoe), "forms": s.map(|s| s.forms),
        "top_share": s.map(|s| s.top_share),
        "firsts": u.milestones.iter().filter(|e| matches!(e.kind.as_str(), "abiogenesis" | "life" | "complexity"))
            .map(|e| json!({"kind": e.kind, "epoch": e.epoch})).collect::<Vec<_>>(),
    })
}

pub fn laws_json(l: &Laws) -> Value {
    json!({
        "seed": hex(l.seed), "tape_len": l.tape_len, "step_limit": l.step_limit, "radius": l.radius,
        "contact_permille": l.contact_permille, "mutation_ppm": l.mutation_ppm, "null": l.null,
        "heads_from_tape": l.heads_from_tape, "ambient": l.ambient,
        "suns": l.suns.iter().map(|s| json!({"x": s.x, "y": s.y, "radius": s.radius, "power": s.power})).collect::<Vec<_>>(),
        "season": l.season, "drift": l.drift,
        "symbols": l.symbols().iter().map(|(op, bytes)| json!({
            "op": op.mnemonic(), "meaning": op.meaning(), "bytes": bytes,
        })).collect::<Vec<_>>(),
    })
}

pub fn sample_json(s: &Sample) -> Value {
    json!({
        "epoch": s.epoch, "entropy": s.entropy, "kolmogorov": s.kolmogorov, "hoe": s.hoe,
        "distinct": s.distinct, "forms": s.forms, "top_share": s.top_share, "steps": s.steps,
        "code": s.code, "score": s.score,
    })
}
