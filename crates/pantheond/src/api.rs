//! HTTP surface. Two audiences with different rights:
//!   observers   see everything, including each universe's laws (`/api/...`)
//!   residents   see only what a being inside a universe could sense (`/api/universe/{id}/perceive`)
//!               and can run experiments in a lab under their own universe's laws (`/api/lab`)
//! Nothing here changes what happens in a universe. The one write, `/api/pace`, changes how
//! fast a universe runs against the wall clock; determinism makes its history identical.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use base64::Engine;
use cosmos::rng::hash_bytes;
use cosmos::universe::{distance, short};
use rayon::prelude::*;
use cosmos::vm;
use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response};

use crate::view::{event_json, form_json, hex, laws_json, sample_json, summary_json, Snap, USnap};

pub struct ActRequest {
    pub universe: u32,
    pub author: String,
    pub x: u32,
    pub y: u32,
    pub tape: Vec<u8>,
    pub copies: u32,
    pub note: String,
}

pub struct Ctx {
    pub snap: Arc<RwLock<Arc<Snap>>>,
    /// Pace requests (universe → every n-th round), applied by the simulation thread.
    pub pace: Arc<Mutex<HashMap<u32, u32>>>,
    /// Resident acts waiting to be applied by the simulation thread, in arrival order.
    pub acts: Arc<Mutex<Vec<ActRequest>>>,
    pub sky: crate::sky::Cache,
    pub observatory: PathBuf,
}

type Reply = (u16, String, &'static str);

fn ok(v: Value) -> Reply {
    (200, v.to_string(), "application/json")
}

fn err(code: u16, msg: &str) -> Reply {
    (code, json!({ "error": msg }).to_string(), "application/json")
}

pub fn handle(ctx: &Ctx, mut req: Request) {
    let url = req.url().to_string();
    let path = url.split_once('?').map_or(url.as_str(), |(p, _)| p);
    let method = req.method().clone();
    let snap = ctx.snap.read().unwrap().clone();

    let reply: Option<Reply> = if path.starts_with("/api/") {
        Some(match (&method, path.trim_end_matches('/').split('/').skip(2).collect::<Vec<_>>().as_slice()) {
            (Method::Options, _) => (204, String::new(), "text/plain"),
            (Method::Get, ["health"]) => ok(json!({"ok": true, "round": snap.round})),
            (Method::Get, ["multiverse"]) => multiverse(&snap),
            (Method::Get, ["universe", id]) => with_universe(&snap, id, universe),
            (Method::Get, ["universe", id, "frame"]) => with_universe(&snap, id, frame),
            (Method::Get, ["universe", id, "tree"]) => with_universe(&snap, id, tree),
            (Method::Get, ["universe", id, "form", form]) => with_universe(&snap, id, |u| form_detail(u, form)),
            (Method::Get, ["universe", id, "lineage", form]) => with_universe(&snap, id, |u| lineage(u, form)),
            (Method::Post, ["perceive"]) | (Method::Post, ["clade"]) => {
                let mut body = String::new();
                if req.as_reader().take(1 << 16).read_to_string(&mut body).is_err() {
                    err(400, "unreadable body")
                } else {
                    resident(&snap, &body, path.ends_with("perceive"))
                }
            }
            (Method::Post, ["kin"]) => {
                let mut body = String::new();
                if req.as_reader().take(1 << 16).read_to_string(&mut body).is_err() {
                    err(400, "unreadable body")
                } else {
                    kin(&snap, &body)
                }
            }
            (Method::Post, ["pace"]) => {
                let mut body = String::new();
                let _ = req.as_reader().take(4096).read_to_string(&mut body);
                let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                match (v.get("universe").and_then(Value::as_u64), v.get("every").and_then(Value::as_u64)) {
                    (Some(id), Some(every)) if snap.universe(id as u32).is_some() => {
                        ctx.pace.lock().unwrap().insert(id as u32, every as u32);
                        ok(json!({"universe": id, "every": every.clamp(1, 1000)}))
                    }
                    _ => err(400, "need an existing 'universe' and 'every' (advance every n-th round)"),
                }
            }
            (Method::Post, ["act"]) => {
                let mut body = String::new();
                let _ = req.as_reader().take(1 << 16).read_to_string(&mut body);
                act(ctx, &snap, &body)
            }
            (Method::Get, ["universe", id, "map"]) => with_universe(&snap, id, map),
            (Method::Get, ["universe", id, "cosmos"]) => with_universe(&snap, id, |u| crate::sky::cosmos(&ctx.sky, u)),
            (Method::Get, ["universe", id, "galaxy", g]) => with_universe(&snap, id, |u| crate::sky::galaxy(&ctx.sky, u, g)),
            (Method::Get, ["universe", id, "star", g, s]) => with_universe(&snap, id, |u| crate::sky::star(&ctx.sky, u, g, s)),
            (Method::Post, ["lab"]) => {
                let mut body = String::new();
                if req.as_reader().take(1 << 20).read_to_string(&mut body).is_err() {
                    err(400, "unreadable body")
                } else {
                    lab(&snap, &body)
                }
            }
            (Method::Post, ["sample"]) => {
                let mut body = String::new();
                let _ = req.as_reader().take(1 << 16).read_to_string(&mut body);
                sample(&snap, &body)
            }
            (Method::Post, ["arena"]) => {
                let mut body = String::new();
                if req.as_reader().take(1 << 20).read_to_string(&mut body).is_err() {
                    err(400, "unreadable body")
                } else {
                    arena(&snap, &body)
                }
            }
            _ => err(404, "no such endpoint"),
        })
    } else if method == Method::Get {
        static_file(&ctx.observatory, path)
    } else {
        Some(err(405, "method not allowed"))
    };

    let (code, body, ctype) = reply.unwrap_or_else(|| (404, "not found".into(), "text/plain"));
    let resp = Response::from_string(body)
        .with_status_code(code)
        .with_header(Header::from_bytes("Content-Type", ctype).unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
        .with_header(Header::from_bytes("Access-Control-Allow-Origin", "*").unwrap())
        .with_header(Header::from_bytes("Access-Control-Allow-Headers", "content-type").unwrap());
    let _ = req.respond(resp);
}

fn with_universe(snap: &Snap, id: &str, f: impl FnOnce(&USnap) -> Reply) -> Reply {
    match id.parse::<u32>().ok().and_then(|id| snap.universe(id)) {
        Some(u) => f(u),
        None => err(404, "no such universe"),
    }
}

fn multiverse(snap: &Snap) -> Reply {
    let total: u64 = snap.universes.iter().map(|u| u.epoch.saturating_sub(u.branch_epoch)).sum();
    ok(json!({
        "seed": hex(snap.seed), "round": snap.round, "epochs_per_sec": snap.epochs_per_sec,
        "threads": snap.threads, "epochs_computed": total,
        "universes": snap.universes.iter().map(|u| summary_json(u)).collect::<Vec<_>>(),
        "chronicle": snap.chronicle.iter().rev().take(120).map(|c| json!({
            "round": c.round, "universe": c.universe, "kind": c.kind, "text": c.text,
        })).collect::<Vec<_>>(),
    }))
}

fn universe(u: &USnap) -> Reply {
    let mut live: Vec<_> = u.species.iter().filter(|s| !s.trivial && s.count > 0).collect();
    live.sort_by(|a, b| b.count.cmp(&a.count).then(a.id.cmp(&b.id)));
    let mut fallen: Vec<_> = u.species.iter().filter(|s| !s.trivial && s.extinct && s.peak >= 64).collect();
    fallen.sort_by(|a, b| b.last.cmp(&a.last));
    let mut v = summary_json(u);
    let o = v.as_object_mut().unwrap();
    o.insert("w".into(), json!(u.w));
    o.insert("h".into(), json!(u.h));
    o.insert("laws".into(), laws_json(&u.laws));
    o.insert("samples".into(), json!(u.samples.iter().map(sample_json).collect::<Vec<_>>()));
    o.insert("events".into(), json!(u.events.iter().rev().take(200).map(event_json).collect::<Vec<_>>()));
    o.insert("forms_alive".into(), json!(live.iter().take(60).map(|s| form_json(s)).collect::<Vec<_>>()));
    o.insert("forms_fallen".into(), json!(fallen.iter().take(30).map(|s| form_json(s)).collect::<Vec<_>>()));
    o.insert("milestones".into(), json!(u.milestones.iter().map(event_json).collect::<Vec<_>>()));
    o.insert("acts".into(), json!(u.acts.iter().rev().take(200).map(|a| json!({
        "id": a.id, "epoch": a.epoch, "kind": a.kind, "author": a.author, "x": a.x, "y": a.y,
        "tape": a.tape, "copies": a.cells.len(), "note": a.note,
    })).collect::<Vec<_>>()));
    o.insert("forms_known".into(), json!(u.species.iter().filter(|s| !s.trivial).count()));
    ok(v)
}

fn frame(u: &USnap) -> Reply {
    ok(json!({
        "w": u.w, "h": u.h, "epoch": u.epoch,
        "rgb": base64::engine::general_purpose::STANDARD.encode(&u.frame),
    }))
}

fn tree(u: &USnap) -> Reply {
    let mut nodes: Vec<_> = u.species.iter().filter(|s| !s.trivial && s.peak >= 16).collect();
    nodes.sort_by(|a, b| b.peak.cmp(&a.peak).then(a.id.cmp(&b.id)));
    nodes.truncate(500);
    ok(json!({ "epoch": u.epoch, "nodes": nodes.iter().map(|s| form_json(s)).collect::<Vec<_>>() }))
}

fn find<'a>(u: &'a USnap, form: &str) -> Option<&'a cosmos::universe::Species> {
    let id = u64::from_str_radix(form, 16).ok()?;
    u.species.iter().find(|s| s.id == id)
}

fn region(u: &USnap, k: usize, id: u64) -> Vec<u32> {
    let mut grid = vec![0u32; k * k];
    for (c, &h) in u.cells.iter().enumerate() {
        if h == id {
            grid[((c / u.w) * k / u.h) * k + (c % u.w) * k / u.w] += 1;
        }
    }
    grid
}

fn form_detail(u: &USnap, form: &str) -> Reply {
    let Some(s) = find(u, form) else { return err(404, "no such form") };
    let mut ancestry = Vec::new();
    let mut cur = s.parent;
    while let Some(pid) = cur {
        match u.species.iter().find(|x| x.id == pid) {
            Some(p) if ancestry.len() < 16 => {
                ancestry.push(form_json(p));
                cur = p.parent;
            }
            _ => break,
        }
    }
    let mut v = form_json(s);
    let o = v.as_object_mut().unwrap();
    o.insert("tape".into(), json!(s.tape));
    o.insert("code".into(), json!(u.laws.disassemble(&s.tape)));
    o.insert("ancestry".into(), json!(ancestry));
    o.insert("range".into(), json!(region(u, 8, s.id)));
    ok(v)
}

/// The living continuation of a form: itself if alive, else its living descendants
/// (forms whose recorded ancestry passes through it), most numerous first.
fn lineage(u: &USnap, form: &str) -> Reply {
    let Some(root) = u64::from_str_radix(form, 16).ok() else { return err(400, "bad form id") };
    let parent: HashMap<u64, Option<u64>> = u.species.iter().map(|s| (s.id, s.parent)).collect();
    let mut living: Vec<(&cosmos::universe::Species, usize)> = u
        .species
        .iter()
        .filter(|s| !s.trivial && s.count > 0)
        .filter_map(|s| {
            let mut cur = Some(s.id);
            for depth in 0..256 {
                match cur {
                    Some(id) if id == root => return Some((s, depth)),
                    Some(id) => cur = parent.get(&id).copied().flatten(),
                    None => return None,
                }
            }
            None
        })
        .collect();
    living.sort_by(|a, b| b.0.count.cmp(&a.0.count).then(a.1.cmp(&b.1)).then(a.0.id.cmp(&b.0.id)));
    let mut out: Vec<Value> = living.iter().take(20).map(|(s, d)| {
        let mut v = form_json(s);
        let o = v.as_object_mut().unwrap();
        o.insert("generations".into(), json!(d));
        o.insert("relation".into(), json!(if *d == 0 { "self" } else { "descendant" }));
        v
    }).collect();
    // recorded ancestry is sparse in a churning soup; when it has no living descendant, the
    // line continues in its nearest living kin (within a third of a body, shifts allowed)
    if out.is_empty() {
        if let Some(r) = u.species.iter().find(|s| s.id == root) {
            let limit = u.laws.tape_len / 3;
            let mut kin: Vec<(&cosmos::universe::Species, usize)> = u
                .species
                .iter()
                .filter(|s| !s.trivial && s.count > 0)
                .map(|s| (s, distance(&s.tape, &r.tape)))
                .filter(|(_, d)| *d <= limit)
                .collect();
            kin.sort_by(|a, b| a.1.cmp(&b.1).then(b.0.count.cmp(&a.0.count)).then(a.0.id.cmp(&b.0.id)));
            out = kin.iter().take(20).map(|(s, d)| {
                let mut v = form_json(s);
                let o = v.as_object_mut().unwrap();
                o.insert("distance".into(), json!(d));
                o.insert("relation".into(), json!("kin"));
                v
            }).collect();
        }
    }
    ok(json!({ "form": hex(root), "known": parent.contains_key(&root), "living": out }))
}

/// Living forms resembling a body (within a third of its length, shifts allowed), most
/// numerous first: how a line continues when its exact pattern and records are gone.
fn kin(snap: &Snap, body: &str) -> Reply {
    let Ok(req) = serde_json::from_str::<Value>(body) else { return err(400, "body must be JSON") };
    let Some(u) = req.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    let Some(tape) = req.get("tape").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u8)).collect::<Vec<u8>>()) else {
        return err(400, "'tape' must be a list of values");
    };
    if tape.len() != u.laws.tape_len {
        return err(400, &format!("'tape' must have exactly {} values", u.laws.tape_len));
    }
    let limit = u.laws.tape_len / 3;
    let mut kin: Vec<(&cosmos::universe::Species, usize)> = u
        .species
        .iter()
        .filter(|s| !s.trivial && s.count > 0)
        .map(|s| (s, distance(&s.tape, &tape)))
        .filter(|(_, d)| *d <= limit)
        .collect();
    kin.sort_by(|a, b| b.0.count.cmp(&a.0.count).then(a.1.cmp(&b.1)).then(a.0.id.cmp(&b.0.id)));
    ok(json!({ "living": kin.iter().take(20).map(|(s, d)| {
        let mut v = form_json(s);
        let o = v.as_object_mut().unwrap();
        o.insert("distance".into(), json!(d));
        o.insert("relation".into(), json!("kin"));
        v
    }).collect::<Vec<_>>() }))
}

/// A resident is carried by a population of similar patterns, not by one exact string: its
/// clade is the living tape nearest its last body (anywhere, registered or not) and every
/// tape within 8 values of that one. Its body drifts as the population evolves; when nothing
/// within a third of a body remains, its kind is gone.
struct Clade {
    rep: usize,
    drift: usize,
    members: Vec<usize>,
}

fn clade(u: &USnap, body: &[u8]) -> Option<Clade> {
    let len = u.laws.tape_len;
    let n = u.w * u.h;
    if u.tapes.len() != n * len || body.len() != len {
        return None;
    }
    let tape = |c: usize| &u.tapes[c * len..(c + 1) * len];
    let (mut drift, mut rep) = (0..n).into_par_iter().map(|c| (distance(tape(c), body), c)).min()?;
    if drift > len / 3 {
        // Nothing near this body lives. If its kind left descendants (census ancestry), it
        // passes into the most numerous of them, however far they have drifted.
        let heir = heir(u, body)?;
        (drift, rep) = (0..n).into_par_iter().map(|c| (distance(tape(c), &heir.tape), c)).min()?;
        if drift > 8 {
            return None;
        }
        drift = distance(tape(rep), body);
    }
    let r = tape(rep);
    let members = (0..n).into_par_iter().filter(|&c| distance(tape(c), r) <= 8).collect();
    Some(Clade { rep, drift, members })
}

/// The most numerous living descendant of the form nearest to `body` (within 8 values), by
/// the census's parent links, searched breadth-first up to 64 generations.
fn heir<'a>(u: &'a USnap, body: &[u8]) -> Option<&'a cosmos::universe::Species> {
    let (d, origin) = u.species.iter().map(|s| (distance(&s.tape, body), s)).min_by_key(|(d, s)| (*d, s.id))?;
    if d > 8 {
        return None;
    }
    let mut children: HashMap<u64, Vec<&cosmos::universe::Species>> = HashMap::new();
    for s in &u.species {
        if let Some(p) = s.parent {
            children.entry(p).or_default().push(s);
        }
    }
    let mut frontier = vec![origin];
    let mut seen = std::collections::HashSet::from([origin.id]);
    let mut best: Option<&cosmos::universe::Species> = None;
    for _ in 0..64 {
        let next: Vec<_> = frontier
            .iter()
            .flat_map(|s| children.get(&s.id).into_iter().flatten().copied())
            .filter(|s| seen.insert(s.id))
            .collect();
        for s in &next {
            if !s.trivial && s.count > 0 && best.is_none_or(|b| (s.count, std::cmp::Reverse(s.id)) > (b.count, std::cmp::Reverse(b.id))) {
                best = Some(s);
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    best
}

fn resident(snap: &Snap, body: &str, full: bool) -> Reply {
    let Ok(req) = serde_json::from_str::<Value>(body) else { return err(400, "body must be JSON") };
    let Some(u) = req.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    let Some(me) = req.get("body").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u8)).collect::<Vec<u8>>()) else {
        return err(400, "'body' must be a list of values");
    };
    let Some(cl) = clade(u, &me) else { return err(404, "nothing like this body lives") };
    let (w, h, len) = (u.w, u.h, u.laws.tape_len);
    let rep = u.tapes[cl.rep * len..(cl.rep + 1) * len].to_vec();
    let id = hash_bytes(&rep);
    let mut spread = vec![0u32; 16];
    for &c in &cl.members {
        spread[((c / w) * 4 / h) * 4 + (c % w) * 4 / w] += 1;
    }
    let (hx, hy) = (cl.rep % w, cl.rep / w);
    let me = json!({
        "form": hex(id), "name": short(id), "body": rep, "copies": cl.members.len(), "drift": cl.drift,
        "home": { "x": hx, "y": hy, "light": u.laws.light(hx, hy, w, h, u.epoch) }, "spread": spread,
    });
    if !full {
        return ok(json!({ "cycle": u.epoch, "self": me }));
    }
    perceive(u, me, hx, hy)
}

/// What a resident could sense. No laws, no instruction names, no other universes: its own
/// body and kind, its surroundings, the census of recurring forms, and the world's recent
/// history as anyone living there would have witnessed it.
fn perceive(u: &USnap, me: Value, hx: usize, hy: usize) -> Reply {
    let (w, h) = (u.w, u.h);
    let mut near: HashMap<u64, u32> = HashMap::new();
    let mut unformed = 0u32;
    let known: HashMap<u64, &cosmos::universe::Species> = u.species.iter().map(|s| (s.id, s)).collect();
    if u.cells.len() == w * h {
        for dy in -6i64..=6 {
            for dx in -6i64..=6 {
                let x = (hx as i64 + dx).rem_euclid(w as i64) as usize;
                let y = (hy as i64 + dy).rem_euclid(h as i64) as usize;
                let id = u.cells[y * w + x];
                match known.get(&id) {
                    Some(k) if !k.trivial => *near.entry(id).or_default() += 1,
                    _ => unformed += 1,
                }
            }
        }
    }
    let mut near: Vec<(u64, u32)> = near.into_iter().collect();
    near.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut census: Vec<_> = u.species.iter().filter(|s| !s.trivial && s.count > 0).collect();
    census.sort_by(|a, b| b.count.cmp(&a.count).then(a.id.cmp(&b.id)));
    let witnessed: Vec<Value> = u
        .events
        .iter()
        .rev()
        .filter(|e| matches!(e.kind.as_str(), "origin" | "extinction" | "dominion" | "return"))
        .take(12)
        .map(|e| json!({ "cycle": e.epoch, "what": e.text }))
        .collect();
    ok(json!({
        "cycle": u.epoch,
        "world": { "width": w, "height": h, "places": w * h, "values_per_form": u.laws.tape_len },
        "self": me,
        "surroundings": {
            "radius": 6, "unformed_places": unformed,
            "forms": near.iter().take(5).map(|(id, n)| json!({
                "form": hex(*id), "name": short(*id), "here": n,
                "body": known.get(id).map(|k| k.tape.clone()),
            })).collect::<Vec<_>>(),
        },
        "census": census.iter().take(10).map(|s| json!({
            "form": hex(s.id), "name": short(s.id), "copies": s.count,
        })).collect::<Vec<_>>(),
        "distinct_recurring_forms": census.len(),
        "witnessed": witnessed,
    }))
}

/// A resident acts on its world: plant copies of a pattern at a place. Queued for the
/// simulation thread, which applies it before the universe's next epoch and logs it in the
/// universe's history (so the history stays exactly replayable).
fn act(ctx: &Ctx, snap: &Snap, body: &str) -> Reply {
    let Ok(v) = serde_json::from_str::<Value>(body) else { return err(400, "body must be JSON") };
    let Some(u) = v.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    if !u.active {
        return err(409, "this universe is frozen");
    }
    let tape: Vec<u8> = v.get("tape").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_u64().filter(|&n| n <= 255).map(|n| n as u8)).collect()).unwrap_or_default();
    if tape.len() != u.laws.tape_len {
        return err(400, &format!("'tape' must be exactly {} values 0-255", u.laws.tape_len));
    }
    let num = |k: &str| v.get(k).and_then(Value::as_u64);
    let (Some(x), Some(y)) = (num("x"), num("y")) else { return err(400, "need 'x' and 'y'") };
    let req = ActRequest {
        universe: u.id,
        author: v.get("author").and_then(Value::as_str).unwrap_or("someone").to_string(),
        x: (x % u.w as u64) as u32,
        y: (y % u.h as u64) as u32,
        tape,
        copies: num("copies").unwrap_or(1).clamp(1, 9) as u32,
        note: v.get("note").and_then(Value::as_str).unwrap_or("").to_string(),
    };
    let (x, y, copies) = (req.x, req.y, req.copies);
    ctx.acts.lock().unwrap().push(req);
    ok(json!({"queued": true, "universe": u.id, "x": x, "y": y, "copies": copies, "from_epoch": u.epoch}))
}

/// The inside of a universe for the observatory's map: which kind lives at every place
/// (indices into `kinds`, most numerous first; 0 = unformed matter, 255 = a rarer kind) and
/// the light falling on every place now.
fn map(u: &USnap) -> Reply {
    let (w, h) = (u.w, u.h);
    let mut kinds: Vec<&cosmos::universe::Species> = u.species.iter().filter(|s| !s.trivial && s.count > 0).collect();
    kinds.sort_by(|a, b| b.count.cmp(&a.count).then(a.id.cmp(&b.id)));
    kinds.truncate(254);
    let index: HashMap<u64, u8> = kinds.iter().enumerate().map(|(i, s)| (s.id, i as u8 + 1)).collect();
    let known: HashMap<u64, bool> = u.species.iter().map(|s| (s.id, s.trivial)).collect();
    let cells: Vec<u8> = if u.cells.len() == w * h {
        u.cells.iter().map(|id| match index.get(id) {
            Some(&i) => i,
            None if known.contains_key(id) => 255,
            None => 0,
        }).collect()
    } else {
        vec![0; w * h]
    };
    let light: Vec<u8> = (0..w * h).map(|c| u.laws.light(c % w, c / w, w, h, u.epoch) as u8).collect();
    let len = u.laws.tape_len;
    let code: Vec<u8> = if u.tapes.len() == w * h * len {
        (0..w * h).map(|c| u.tapes[c * len..(c + 1) * len].iter().filter(|&&b| u.laws.table[b as usize] != cosmos::Op::Nop).count() as u8).collect()
    } else {
        vec![0; w * h]
    };
    let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
    let shift = if u.laws.drift > 0 { (u.epoch / u.laws.drift as u64) as usize % w } else { 0 };
    ok(json!({
        "w": w, "h": h, "epoch": u.epoch, "tape_len": len,
        "kinds": kinds.iter().map(|s| { let mut v = form_json(s); v.as_object_mut().unwrap().insert("tape".into(), json!(s.tape)); v }).collect::<Vec<_>>(),
        "cells": b64(&cells), "light": b64(&light), "code": b64(&code),
        "suns": u.laws.suns.iter().map(|s| json!({
            "x": (s.x as usize * w / 1000 + shift) % w, "y": s.y as usize * h / 1000, "radius": s.radius as usize * w / 1000, "power": s.power,
        })).collect::<Vec<_>>(),
        "season": u.laws.season, "ambient": u.laws.ambient,
    }))
}

/// A body sent by a resident: exactly one tape long, values 0-255.
fn tape_of(v: Option<&Value>, key: &str, len: usize) -> Result<Vec<u8>, String> {
    let arr = v.and_then(Value::as_array).ok_or(format!("'{key}' must be a list of {len} values 0-255"))?;
    if arr.len() != len {
        return Err(format!("'{key}' has {} values; every form here has exactly {len}", arr.len()));
    }
    arr.iter()
        .map(|v| v.as_u64().filter(|&n| n <= 255).map(|n| n as u8).ok_or(format!("'{key}' values must be integers 0-255")))
        .collect()
}

/// A controlled experiment under a universe's laws: lay `a` then `b` together, let them
/// touch `contacts` times at the given light, report what they became. Pure and
/// deterministic; the universe itself is untouched. `cases: [{a, b, contacts, light}, ...]`
/// (up to 512) runs many at once and returns `results` in the same order.
fn lab(snap: &Snap, body: &str) -> Reply {
    let Ok(req) = serde_json::from_str::<Value>(body) else { return err(400, "body must be JSON") };
    let Some(u) = req.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    let len = u.laws.tape_len;
    let one = |c: &Value| -> Result<Value, String> {
        let (mut a, mut b) = (tape_of(c.get("a"), "a", len)?, tape_of(c.get("b"), "b", len)?);
        let contacts = c.get("contacts").and_then(Value::as_u64).unwrap_or(1).clamp(1, 16);
        let light = c.get("light").and_then(Value::as_u64).unwrap_or(255).min(255) as u32;
        let (a0, b0) = (a.clone(), b.clone());
        let steps: Vec<u32> = (0..contacts).map(|_| vm::contact(&u.laws, &mut a, &mut b, light)).collect();
        Ok(json!({
            "universe": u.id, "contacts": contacts, "light": light,
            "a_before": a0, "b_before": b0, "a_after": a, "b_after": b, "steps": steps,
        }))
    };
    match req.get("cases").and_then(Value::as_array) {
        Some(cases) if cases.len() > 512 => err(400, "at most 512 cases at once"),
        Some(cases) => match cases.par_iter().map(one).collect::<Result<Vec<_>, _>>() {
            Ok(results) => ok(json!({ "universe": u.id, "results": results })),
            Err(e) => err(400, &e),
        },
        None => match one(&req) {
            Ok(v) => ok(v),
            Err(e) => err(400, &e),
        },
    }
}

/// Specimens from a universe for a resident's experiments: `n` tapes of its matter drawn at
/// random (with a seed, so the draw repeats) and the living forms with their bodies.
fn sample(snap: &Snap, body: &str) -> Reply {
    let req: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(u) = req.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    let len = u.laws.tape_len;
    let cells = u.tapes.len() / len.max(1);
    let n = req.get("n").and_then(Value::as_u64).unwrap_or(64).min(512) as usize;
    let mut s = cosmos::rng::Stream::new(req.get("seed").and_then(Value::as_u64).unwrap_or(0) ^ 0x5A3E);
    let matter: Vec<&[u8]> = if cells == 0 {
        vec![]
    } else {
        (0..n).map(|_| { let c = s.below(cells as u64) as usize; &u.tapes[c * len..(c + 1) * len] }).collect()
    };
    let mut living: Vec<_> = u.species.iter().filter(|f| !f.trivial && f.count > 0).collect();
    living.sort_by(|a, b| b.count.cmp(&a.count).then(a.id.cmp(&b.id)));
    ok(json!({
        "universe": u.id, "cycle": u.epoch, "matter": matter,
        "living": living.iter().take(64).map(|f| json!({
            "form": hex(f.id), "name": short(f.id), "copies": f.count, "body": f.tape,
        })).collect::<Vec<_>>(),
    }))
}

/// A population experiment in a small pure copy of the universe's physics (see
/// `cosmos::arena`). `place: [{body, copies, at: [x, y] | null}]` (1-4 kinds), `ground`:
/// "matter" | "random" | "empty", `light`: 0-255 or null for the world's sky, `size` 16-32,
/// `epochs` up to 4096, `trials` 1-12, `seed`. Trials run in parallel.
fn arena(snap: &Snap, body: &str) -> Reply {
    use cosmos::arena::{Ground, Placement, Spec};
    let Ok(req) = serde_json::from_str::<Value>(body) else { return err(400, "body must be JSON") };
    let Some(u) = req.get("universe").and_then(Value::as_u64).and_then(|id| snap.universe(id as u32)) else {
        return err(404, "no such universe");
    };
    let len = u.laws.tape_len;
    let size = (req.get("size").and_then(Value::as_u64).unwrap_or(24).clamp(16, 32) as usize) / 4 * 4;
    let epochs = req.get("epochs").and_then(Value::as_u64).unwrap_or(1024).min(4096);
    let trials = req.get("trials").and_then(Value::as_u64).unwrap_or(1).clamp(1, 12);
    if (size * size) as u64 * epochs * trials > 24_000_000 {
        return err(400, "too large: places x epochs x trials must stay within 24 million");
    }
    let seed = req.get("seed").and_then(Value::as_u64).unwrap_or(0);
    let light = req.get("light").and_then(Value::as_u64).map(|l| l.min(255) as u32);
    let mut place = Vec::new();
    for (i, p) in req.get("place").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]).iter().enumerate().take(4) {
        let body = match tape_of(p.get("body"), &format!("place[{i}].body"), len) {
            Ok(b) => b,
            Err(e) => return err(400, &e),
        };
        let copies = p.get("copies").and_then(Value::as_u64).unwrap_or(9).clamp(1, 64) as u32;
        let at = p.get("at").and_then(Value::as_array).and_then(|xy| {
            Some(((xy.first()?.as_u64()? as usize) % size, (xy.get(1)?.as_u64()? as usize) % size))
        });
        place.push(Placement { body, copies, at });
    }
    if place.is_empty() {
        return err(400, "place at least one kind");
    }
    let cells = u.tapes.len() / len.max(1);
    let ground = match req.get("ground").and_then(Value::as_str).unwrap_or("matter") {
        "random" | "any" => Ground::Random,
        "empty" => Ground::Empty,
        _ if cells == 0 => Ground::Random,
        _ => {
            // every trial draws its patch from the same specimens of the world's matter
            let mut s = cosmos::rng::Stream::new(seed ^ 0x6A07);
            Ground::Matter((0..4096.min(cells * 4)).map(|_| {
                let c = s.below(cells as u64) as usize;
                u.tapes[c * len..(c + 1) * len].to_vec()
            }).collect())
        }
    };
    let every = (epochs / 16).max(16);
    let spec = Spec { size, epochs, light, ground, place, every };
    let runs: Vec<_> = (0..trials).into_par_iter().map(|t| cosmos::arena::run(&u.laws, &spec, mix_seed(seed, t))).collect();
    let checkpoints: Vec<u64> = (0..=epochs).filter(|e| *e == 0 || e % every == 0 || *e == epochs).collect();
    ok(json!({
        "universe": u.id, "size": size, "epochs": epochs, "light": light, "kin_within": cosmos::arena::KIN,
        "checkpoints": checkpoints,
        "trials": runs.iter().map(|r| json!({
            "trial": r.trial, "kin": r.series, "forms": r.forms, "steps": r.steps,
            "top": r.top.iter().map(|(t, n)| json!({"body": t, "copies": n})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    }))
}

fn mix_seed(seed: u64, t: u64) -> u64 {
    cosmos::rng::mix(seed.wrapping_mul(0x100) ^ t)
}

fn static_file(root: &Path, path: &str) -> Option<Reply> {
    let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    if rel.contains("..") {
        return Some(err(400, "bad path"));
    }
    let full = root.join(rel);
    let body = std::fs::read_to_string(&full).ok()?;
    let ctype = match full.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => "text/plain; charset=utf-8",
    };
    Some((200, body, ctype))
}
