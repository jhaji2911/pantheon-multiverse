//! The cosmos of each universe, served to the explorer.
//!
//!   GET /api/universe/{id}/cosmos              the web, its galaxies and clusters, totals, the cradle
//!   GET /api/universe/{id}/galaxy/{g}          a galaxy and a sample of its stars and remnants
//!   GET /api/universe/{id}/star/{g}/{s}        one star and its planets
//!
//! The web is SIMULATED; it is computed the first time someone looks and then advanced as
//! the universe ages (a cosmic step is 1,024 epochs), cached per universe. Everything else
//! is DERIVED from it on request, the same every time.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use cosmos::cosmology::{self, cosmic_step, CosmicLine, Galaxy, Web, BOX, FORMATION_STEPS};
use serde_json::{json, Value};

use crate::view::USnap;

#[derive(Default)]
pub struct Cache {
    /// Webs by (history key, step): branches that share a cosmic history share one web.
    shared: Mutex<HashMap<(u64, u32), Arc<Web>>>,
    /// The last web computed for each universe, to continue from as it ages.
    last: Mutex<HashMap<u32, ((u64, u32), Arc<Web>)>>,
}

type Reply = (u16, String, &'static str);

fn ok(v: Value) -> Reply {
    (200, v.to_string(), "application/json")
}

fn err(code: u16, msg: &str) -> Reply {
    (code, json!({ "error": msg }).to_string(), "application/json")
}

impl Cache {
    /// The web of a universe at its current cosmic step (formation stops at FORMATION_STEPS).
    pub fn web(&self, u: &USnap) -> Option<(Arc<Web>, CosmicLine, u32)> {
        let line = u.cosmic.clone()?;
        let step = cosmic_step(u.epoch);
        let target = step.min(FORMATION_STEPS);
        let key = (line.key(target), target);
        if let Some(w) = self.shared.lock().unwrap().get(&key).cloned() {
            self.last.lock().unwrap().insert(u.id, (key, Arc::clone(&w)));
            return Some((w, line, step));
        }
        let previous = self.last.lock().unwrap().get(&u.id).cloned();
        let web = match previous {
            Some(((k, s), w)) if s <= target && k == line.key(s) => {
                let mut w = (*w).clone();
                w.run_to(&line, target);
                Arc::new(w)
            }
            _ => {
                let mut w = Web::primordial(&line);
                w.run_to(&line, target);
                Arc::new(w)
            }
        };
        self.shared.lock().unwrap().insert(key, Arc::clone(&web));
        self.last.lock().unwrap().insert(u.id, (key, Arc::clone(&web)));
        Some((web, line, step))
    }
}

fn constants(line: &CosmicLine) -> Value {
    json!(line.eras.iter().map(|e| json!({
        "from_step": e.from_step,
        "gravity": e.c.gravity, "expansion": e.c.expansion, "ripples": e.c.ripples,
        "star_efficiency": e.c.star_efficiency, "imf_slope": e.c.imf_slope, "max_star_mass": e.c.max_star_mass,
        "star_burn": e.c.star_burn, "collapse_mass": e.c.collapse_mass, "pulsar_life": e.c.pulsar_life,
    })).collect::<Vec<_>>())
}

fn galaxy_json(g: &Galaxy) -> Value {
    let p = &g.population;
    json!({
        "id": g.id, "cluster": if g.cluster == u32::MAX { Value::Null } else { json!(g.cluster) },
        "centre": g.centre, "mass": g.particles, "radius": g.radius, "dispersion": g.dispersion, "spin": g.spin,
        "formed": g.formed, "mergers": g.mergers, "morphology": g.morphology, "arms": g.arms,
        "central_black_hole": g.central_black_hole,
        "stellar_mass": p.stellar_mass, "gas_left": p.gas_left, "stars_alive": p.stars_alive,
        "white_dwarfs": p.white_dwarfs, "neutron_stars": p.neutron_stars, "pulsars": p.pulsars,
        "black_holes": p.black_holes, "metallicity": p.metallicity,
        "by_class": p.by_class.iter().map(|(k, v)| json!({"class": k, "count": v})).collect::<Vec<_>>(),
    })
}

pub fn cosmos(cache: &Cache, u: &USnap) -> Reply {
    let Some((web, line, step)) = cache.web(u) else { return err(404, "this universe has no cosmos") };
    let gals = cosmology::galaxies(&line, &web, step);
    let mut q = Vec::with_capacity(web.pos.len() * 6);
    for p in &web.pos {
        for k in 0..3 {
            q.extend_from_slice(&(((p[k] / BOX) * 65535.0) as u16).to_le_bytes());
        }
    }
    let clusters: std::collections::BTreeSet<u32> = gals.iter().filter(|g| g.cluster != u32::MAX).map(|g| g.cluster).collect();
    let sum = |f: fn(&Galaxy) -> f64| gals.iter().map(f).sum::<f64>();
    let mergers: Vec<Value> = web.catalog.iter().enumerate().filter_map(|(i, t)| t.merged_into.map(|into| json!({"galaxy": i, "into": into, "step": t.merged_at}))).collect();
    let cradle = cosmology::cradle(&line, &gals, step).map(|(g, s, p)| json!({"galaxy": g, "star": s, "planet": p}));
    ok(json!({
        "universe": u.id, "epoch": u.epoch, "step": step, "formation_steps": FORMATION_STEPS,
        "forming": step < FORMATION_STEPS, "epochs_per_step": cosmology::EPOCHS_PER_STEP,
        "eras": constants(&line), "box": BOX,
        "particles": base64::engine::general_purpose::STANDARD.encode(&q),
        "galaxies": gals.iter().map(galaxy_json).collect::<Vec<_>>(),
        "clusters": clusters.len(),
        "totals": {
            "galaxies": gals.len(), "galaxies_ever": web.catalog.len(), "mergers": mergers.len(),
            "stars": sum(|g| g.population.stars_alive), "black_holes": sum(|g| g.population.black_holes),
            "pulsars": sum(|g| g.population.pulsars), "neutron_stars": sum(|g| g.population.neutron_stars),
            "white_dwarfs": sum(|g| g.population.white_dwarfs),
            "matter_in_galaxies": gals.iter().map(|g| g.particles).sum::<usize>() as f64 / web.pos.len() as f64,
        },
        "mergers": mergers, "cradle": cradle,
    }))
}

fn find_galaxy(cache: &Cache, u: &USnap, gid: &str) -> Result<(Galaxy, CosmicLine, u32, Vec<Galaxy>), Reply> {
    let Some((web, line, step)) = cache.web(u) else { return Err(err(404, "this universe has no cosmos")) };
    let gid: u32 = gid.parse().map_err(|_| err(400, "bad galaxy id"))?;
    let gals = cosmology::galaxies(&line, &web, step);
    let g = gals.iter().find(|g| g.id == gid).cloned().ok_or_else(|| err(404, "no such galaxy (it may have merged)"))?;
    Ok((g, line, step, gals))
}

pub fn galaxy(cache: &Cache, u: &USnap, gid: &str) -> Reply {
    let (g, line, step, gals) = match find_galaxy(cache, u, gid) { Ok(x) => x, Err(r) => return r };
    let stars = cosmology::stars(&line, &g, step);
    let cradle = cosmology::cradle(&line, &gals, step);
    let mut v = galaxy_json(&g);
    let o = v.as_object_mut().unwrap();
    o.insert("history".into(), json!(g.population.history));
    o.insert("step".into(), json!(step));
    let rem = cosmology::remnants(&line, &g, step, 8);
    o.insert("stars".into(), json!(stars.iter().chain(rem.iter()).map(|s| json!([s.index, s.pos[0], s.pos[1], s.pos[2], s.mass, s.state, s.class, s.temperature])).collect::<Vec<_>>()));
    o.insert("cradle_star".into(), json!(cradle.filter(|c| c.0 == g.id).map(|c| c.1)));
    ok(v)
}

pub fn star(cache: &Cache, u: &USnap, gid: &str, sid: &str) -> Reply {
    let (g, line, step, gals) = match find_galaxy(cache, u, gid) { Ok(x) => x, Err(r) => return r };
    let Ok(sid) = sid.parse::<u32>() else { return err(400, "bad star index") };
    let mut stars = cosmology::stars(&line, &g, step);
    stars.extend(cosmology::remnants(&line, &g, step, 8));
    let Some(s) = stars.get(sid as usize) else { return err(404, "no such star") };
    let planets = cosmology::planets(&line, &g, s);
    let cradle = cosmology::cradle(&line, &gals, step).filter(|c| c.0 == g.id && c.1 == sid).map(|c| c.2);
    ok(json!({
        "galaxy": g.id, "index": s.index, "mass": s.mass, "state": s.state, "class": s.class,
        "temperature": s.temperature, "born": s.born, "age": step.saturating_sub(s.born),
        "lifetime": cosmology::lifetime(line.at(step), s.mass), "metallicity": g.population.metallicity,
        "planets": planets, "cradle_planet": cradle,
    }))
}
