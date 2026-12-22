//! Thin layer between Godot and the sim. Game rules belong in `sim`, not here.

use godot::classes::image::Format;
use godot::classes::Image;
use godot::prelude::*;
use sim::multiverse::{self as cosmos, Multiverse, Place, Wish};
use sim::noise::hash;
use sim::terrain::{lift, paint, Terrain, CELL};
use sim::{wrap, Creature, Event, Steer, World, BLOOM, ECHO, FANG, GLIDER, KINDS, MOTE, SPECIES};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

struct Extension;

#[gdextension]
unsafe impl ExtensionLibrary for Extension {}

/// Floats for one MultiMesh instance: 12 transform, 4 colour, 4 custom.
const STRIDE: usize = 20;

#[derive(GodotClass)]
#[class(base = RefCounted)]
struct SimWorld {
    base: Base<RefCounted>,
    mv: Multiverse,
    /// Land and worlds are built off the main thread, so nothing stutters.
    opening: Option<(Place, Receiver<World>)>,
    reshaping: Option<Receiver<Terrain>>,
    /// Drawn ground height, `grid` samples along a side.
    ground: Vec<f32>,
    grid: usize,
    news: Vec<Event>,
    feel: Vec<i32>,
    step_ms: f64,
}

#[godot_api]
impl IRefCounted for SimWorld {
    fn init(base: Base<RefCounted>) -> Self {
        let mut s = SimWorld { base, mv: Multiverse::new((0, 0, 0), 1), opening: None, reshaping: None, ground: vec![], grid: 0, news: vec![], feel: vec![], step_ms: 0.0 };
        s.rebuild_ground();
        s
    }
}

fn at(p: Vector3i) -> Place { (p.x, p.y, p.z) }

fn laws_at(p: Vector3i) -> sim::Laws { sim::Laws::of(p.x, p.y, p.z) }

/// Turns every hue by the same angle and leaves grey alone.
fn turn_hue(a: f32) -> [[f32; 3]; 3] {
    let (c, s) = (a.cos(), a.sin());
    [[0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
     [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.14, 0.072 - c * 0.072 - s * 0.283],
     [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072]]
}

impl SimWorld {
    fn awake(&self, i: i32) -> &cosmos::Universe {
        if i <= 0 { &self.mv.here } else { &self.mv.away[(i as usize - 1).min(self.mv.away.len().saturating_sub(1))] }
    }

    /// After arriving somewhere: old news is stale and the ground is different.
    fn settle(&mut self) {
        self.news.clear();
        self.feel.clear();
        self.reshaping = None;
        self.rebuild_ground();
    }

    fn rebuild_ground(&mut self) {
        let t = &self.mv.here.world.terrain;
        self.grid = 128 * self.mv.here.world.scale;
        let k = t.n / self.grid;
        self.ground = (0..self.grid * self.grid).map(|q| lift(t.height[(q / self.grid) * k * t.n + (q % self.grid) * k])).collect();
    }

    fn sample(&self, i: i32, j: i32) -> f32 {
        let n = self.grid as i32;
        self.ground[(j.rem_euclid(n) * n + i.rem_euclid(n)) as usize]
    }

    fn elev(&self, x: f32, y: f32) -> f32 {
        let k = self.grid as f32 / self.mv.here.world.size();
        let (a, b) = (x * k, y * k);
        let (i, j) = (a.floor(), b.floor());
        let (u, v, i, j) = (a - i, b - j, i as i32, j as i32);
        let l = |p: f32, q: f32, t: f32| p + (q - p) * t;
        l(l(self.sample(i, j), self.sample(i + 1, j), u), l(self.sample(i, j + 1), self.sample(i + 1, j + 1), u), v)
    }

    /// Where a body stands, swims or flies.
    fn stand(&self, c: &Creature, x: f32, y: f32) -> f32 {
        let (g, r) = (self.elev(x, y), self.mv.here.world.body(c));
        match c.kind as usize {
            GLIDER | MOTE if !c.asleep => g.max(0.0) + r * if c.kind as usize == GLIDER { 2.1 } else { 3.4 },
            BLOOM => g.max(-2.0),
            _ => g.max(-r * 0.55),
        }
    }

    fn between(&self, c: &Creature, t: f32) -> (f32, f32, f32) {
        let s = self.mv.here.world.size();
        let turn = (c.angle - c.pa + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        (c.px + wrap(c.x - c.px, s) * t, c.py + wrap(c.y - c.py, s) * t, c.pa + turn * t)
    }
}

#[godot_api]
impl SimWorld {
    #[func]
    fn create(&mut self, place: Vector3i, scale: i32) {
        self.mv = Multiverse::new(at(place), scale.clamp(1, 4) as usize);
        self.settle();
    }

    #[func]
    fn step(&mut self, count: i32, steering: bool, angle: f32) {
        let t = Instant::now();
        for _ in 0..count {
            self.mv.step(Steer { on: steering, angle });
            for e in &self.mv.here.world.events {
                match e {
                    Event::Ate { prey } => self.feel.push(if *prey { 2 } else { 1 }),
                    Event::Died { you: true, .. } => { self.feel.push(3); self.news.push(*e); }
                    Event::Extinct { .. } => { self.feel.push(4); self.news.push(*e); }
                    _ => {}
                }
            }
        }
        if count > 0 { self.step_ms = self.step_ms * 0.95 + t.elapsed().as_secs_f64() * 1000.0 / count as f64 * 0.05; }
    }

    /// What the player should hear and feel: 1 a mouthful, 2 a kill, 3 their death, 4 an extinction.
    #[func]
    fn take_feel(&mut self) -> PackedInt32Array { PackedInt32Array::from(std::mem::take(&mut self.feel).as_slice()) }

    #[func] fn danger(&self) -> f32 { self.mv.here.world.danger() }

    // The multiverse.

    /// Start building a universe in the background. True if it is already awake.
    #[func]
    fn begin_open(&mut self, place: Vector3i) -> bool {
        let p = at(place);
        if self.mv.awake(p) { return true; }
        if self.opening.as_ref().is_some_and(|o| o.0 == p) { return false; }
        let (tx, rx) = channel();
        let scale = self.mv.here.world.scale;
        std::thread::spawn(move || { let _ = tx.send(cosmos::begin(p, scale)); });
        self.opening = Some((p, rx));
        false
    }

    /// True once the universe asked for is awake.
    #[func]
    fn is_open(&mut self, place: Vector3i) -> bool {
        if let Some((p, rx)) = &self.opening {
            if let Ok(w) = rx.try_recv() { self.mv.wake(*p, w); self.opening = None; }
        }
        self.mv.awake(at(place))
    }

    #[func]
    fn enter(&mut self, place: Vector3i, branch: i32) -> bool {
        let ok = self.mv.enter(at(place), branch as u32);
        if ok { self.settle(); }
        ok
    }

    /// Take your body and nearby kin along. Returns how many kin came, or -1 if you could not go.
    #[func]
    fn shift(&mut self, place: Vector3i) -> i32 {
        match self.mv.shift(at(place)) { Some(n) => { self.settle(); n as i32 } None => -1 }
    }

    #[func] fn split(&mut self) -> i32 { self.mv.split() as i32 }
    /// Let the awake universes live a little while the map is open.
    #[func] fn drift(&mut self, count: i32) { for _ in 0..count { self.mv.drift(); } }
    #[func] fn place(&self) -> Vector3i { let p = self.mv.here.place; Vector3i::new(p.0, p.1, p.2) }
    #[func] fn branch(&self) -> i32 { self.mv.here.branch as i32 }
    #[func] fn title(&self) -> GString { GString::from(self.mv.here.title().as_str()) }
    #[func] fn hue(&self) -> f32 { cosmos::hue(self.mv.here.place) }

    #[func] fn awake_count(&self) -> i32 { self.mv.away.len() as i32 + 1 }
    /// Place and branch of an awake universe. 0 is the one you are in.
    #[func]
    fn awake_place(&self, i: i32) -> Vector4i { let u = self.awake(i); Vector4i::new(u.place.0, u.place.1, u.place.2, u.branch as i32) }
    #[func] fn awake_title(&self, i: i32) -> GString { GString::from(self.awake(i).title().as_str()) }
    #[func] fn awake_life(&self, i: i32) -> i32 { self.awake(i).world.creatures.len() as i32 }

    /// A small live picture of an awake universe, seen from above.
    #[func]
    fn awake_picture(&self, i: i32, side: i32) -> Option<Gd<Image>> {
        let (u, n) = (self.awake(i), side as usize);
        let t = &u.world.terrain;
        let k = t.n / n;
        let pick = |v: &[f32]| {
            // Average each block, so the small picture is not speckled.
            (0..n * n).map(|q| {
                let (x, y) = ((q % n) * k, (q / n) * k);
                let of = |i: usize| (i % 4) * k / 4 + ((i / 4) * k / 4) * t.n;
                (0..16).map(|i| v[y * t.n + x + of(i)]).sum::<f32>() / 16.0
            }).collect()
        };
        let small = Terrain { n, size: t.size, height: pick(&t.height), rain: pick(&t.rain), cells: 0, cell_temp: vec![], cell_rain: vec![], cell_land: vec![] };
        let mut px = paint(&small, u.world.laws.heat + u.world.season);
        let m = turn_hue(cosmos::hue(u.place));
        for c in px.chunks_exact_mut(3) {
            let v = [c[0] as f32, c[1] as f32, c[2] as f32];
            for e in 0..3 { c[e] = (m[e][0] * v[0] + m[e][1] * v[1] + m[e][2] * v[2]).clamp(0.0, 255.0) as u8; }
        }
        for c in &u.world.creatures {
            let (x, y) = ((c.x / t.size * n as f32) as usize % n, (c.y / t.size * n as f32) as usize % n);
            let tone = [[255, 138, 107], [255, 243, 223], [207, 155, 230], [255, 209, 102], [255, 111, 156]][c.kind as usize];
            px[(y * n + x) * 3..][..3].copy_from_slice(&tone);
        }
        Image::create_from_data(side, side, false, Format::RGB8, &PackedByteArray::from(px.as_slice()))
    }

    // The map. These need no universe to be open.

    #[func] fn place_name(&self, p: Vector3i) -> GString { GString::from(cosmos::name(at(p)).as_str()) }
    #[func] fn place_story(&self, p: Vector3i) -> GString { GString::from(cosmos::describe(&laws_at(p)).as_str()) }
    #[func]
    fn place_laws(&self, p: Vector3i) -> PackedFloat32Array {
        let l = laws_at(p);
        PackedFloat32Array::from([l.gravity, l.heat, l.light, l.warp, l.mutation, l.seasons].as_slice())
    }
    /// Position of a planet on the map, and its radius in w.
    #[func]
    fn planet_spot(&self, p: Vector3i) -> Vector4 { let q = cosmos::planet(at(p)); Vector4::new(q.at[0], q.at[1], q.at[2], q.radius) }

    #[func]
    fn find_place(&self, wish: i32, corner: Vector3i) -> Vector3i {
        let w = [Wish::Frozen, Wish::Burning, Wish::Weightless, Wish::Crushing, Wish::Folded, Wish::Kind, Wish::Strange, Wish::Anywhere][wish.clamp(0, 7) as usize];
        let p = cosmos::find(w, at(corner));
        Vector3i::new(p.0, p.1, p.2)
    }

    /// Planets (or their rings) around a point. The first float is how many, then a MultiMesh buffer.
    #[func]
    fn planet_buffer(&self, eye: Vector3, across: i32, down: i32, deep: i32, rings: bool, room: i32) -> PackedFloat32Array {
        let mut out = vec![0.0f32; 1 + room as usize * STRIDE];
        let mut n = 0;
        for p in cosmos::planets(eye.x, eye.y, eye.z + cosmos::GAP * 1.6, across, down, deep) {
            if n >= room as usize || (rings && !p.ring) { continue; }
            // Shrink planets as you fly past them, so they do not pop.
            let near = 1.0 - ((p.at[2] - eye.z - 4.0) / 6.0).clamp(0.0, 1.0);
            let r = p.radius * near;
            if r < 0.01 { continue; }
            let (c, s) = (p.tilt.cos() * r, p.tilt.sin() * r);
            let o = 1 + n * STRIDE;
            out[o..o + STRIDE].copy_from_slice(&[
                c, -s, 0.0, p.at[0], s, c, 0.0, p.at[1], 0.0, 0.0, r, p.at[2],
                if rings { 1.0 } else { p.laws.light * 0.5 }, 1.0, if rings { 1.0 } else { p.laws.warp }, 1.0,
                p.seed, p.laws.heat, p.hue, 1.0,
            ]);
            n += 1;
        }
        out[0] = n as f32;
        PackedFloat32Array::from(out.as_slice())
    }

    /// The layer of planets in focus, for names and taps.
    #[func]
    fn near_planets(&self, eye: Vector3, across: i32, down: i32) -> Array<Vector3i> {
        cosmos::planets(eye.x, eye.y, eye.z, across, down, 1).map(|p| Vector3i::new(p.place.0, p.place.1, p.place.2)).collect()
    }

    // The laws of this universe.

    #[func]
    fn law(&self, name: GString) -> f32 {
        let l = &self.mv.here.world.laws;
        match name.to_string().as_str() { "gravity" => l.gravity, "heat" => l.heat, "light" => l.light, "warp" => l.warp, "mutation" => l.mutation, "seasons" => l.seasons, "slice" => l.slice, _ => 0.0 }
    }

    /// Slide along the 4th axis. The new land is built in the background.
    #[func]
    fn begin_slice(&mut self, value: f32) {
        let w = &mut self.mv.here.world;
        w.laws.slice = value;
        let (seed, scale) = (w.seed, w.scale);
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(Terrain::new(seed, value, scale)); });
        self.reshaping = Some(rx);
    }

    /// True once, when new land has arrived.
    #[func]
    fn land_changed(&mut self) -> bool {
        let Some(t) = self.reshaping.as_ref().and_then(|r| r.try_recv().ok()) else { return false };
        self.reshaping = None;
        self.mv.here.world.terrain = std::sync::Arc::new(t);
        self.rebuild_ground();
        true
    }

    /// Kind and position of a creature by its place in the list, for sounds. Empty if there is none.
    #[func]
    fn spot(&self, index: i32) -> PackedFloat32Array {
        let Some(c) = self.mv.here.world.creatures.get(index as usize) else { return PackedFloat32Array::new() };
        PackedFloat32Array::from([c.kind as f32, c.x, self.stand(c, c.x, c.y), c.y, c.genes.size, c.asleep as i32 as f32].as_slice())
    }

    #[func] fn step_ms(&self) -> f64 { self.step_ms }
    #[func] fn size(&self) -> f32 { self.mv.here.world.size() }
    #[func] fn total(&self) -> i32 { self.mv.here.world.creatures.len() as i32 }
    #[func] fn sick(&self) -> i32 { self.mv.here.world.sick as i32 }
    #[func] fn time(&self) -> f32 { self.mv.here.world.time }
    #[func] fn day_phase(&self) -> f32 { std::f32::consts::TAU * (self.mv.here.world.time / sim::DAY + 0.08) }
    #[func] fn sun(&self) -> f32 { self.mv.here.world.sun }
    #[func] fn rain(&self) -> f32 { self.mv.here.world.rain }
    #[func] fn year(&self) -> i32 { (self.mv.here.world.time / sim::YEAR) as i32 + 1 }
    #[func] fn season_name(&self) -> GString { GString::from(self.mv.here.world.season_name()) }
    /// Law heat plus the season, before latitude and height.
    #[func] fn heat(&self) -> f32 { self.mv.here.world.laws.heat + self.mv.here.world.season }
    #[func] fn celsius(&self, x: f32, y: f32) -> i32 { (15.0 + (self.mv.here.world.temperature(x, y) - 1.0) * 45.0).round() as i32 }
    #[func] fn height(&self, x: f32, y: f32) -> f32 { self.elev(x, y) }
    #[func] fn count(&self, kind: i32) -> i32 { self.mv.here.world.counts.get(kind as usize).map_or(0, |&n| n as i32) }
    #[func] fn kind_name(&self, kind: i32) -> GString { GString::from(KINDS[kind as usize % SPECIES].name) }

    #[func]
    fn set_law(&mut self, name: GString, value: f32) {
        let l = &mut self.mv.here.world.laws;
        match name.to_string().as_str() {
            "gravity" => l.gravity = value,
            "heat" => l.heat = value,
            "light" => l.light = value,
            "warp" => l.warp = value,
            "mutation" => l.mutation = value,
            "seasons" => l.seasons = value,
            other => godot_warn!("no law called {other}"),
        }
    }

    /// Raise the population to at least `target`, for the stress test.
    #[func]
    fn fill(&mut self, target: i32) {
        self.mv.here.world.crowd = 4.0;
        let missing = (target - self.total()).max(0) as usize;
        for (s, share) in [30, 6, 14, 35, 15].into_iter().enumerate() { self.mv.here.world.scatter(s, (missing * share).div_ceil(100)); }
    }

    #[func]
    fn end_fill(&mut self) { self.mv.here.world.crowd = 1.0; }

    /// Next piece of news as text, or an empty string.
    #[func]
    fn next_news(&mut self) -> GString {
        if self.news.is_empty() { return GString::new(); }
        let text = match self.news.remove(0) {
            Event::Extinct { kind } => format!("The last {} has died", KINDS[kind as usize].name),
            Event::Died { cause, .. } => match cause {
                sim::Cause::Starved => "Your body starved",
                sim::Cause::Climate => "Your body could not bear the climate",
                sim::Cause::Disease => "Your body died of disease",
                sim::Cause::Eaten => "You were eaten",
                sim::Cause::Age => "Your body died of old age",
            }.to_string(),
            _ => String::new(),
        };
        GString::from(text.as_str())
    }

    // Being a creature.

    #[func] fn become_id(&mut self, id: i32) -> bool { self.mv.here.world.become_creature(id as u32) }
    #[func] fn leave(&mut self) { self.mv.here.world.leave() }

    /// Nearest creature of a kind to a point, or of any kind when `kind` is -1. Returns 0 if there is none.
    #[func]
    fn nearest(&self, x: f32, y: f32, kind: i32) -> i32 {
        let s = self.mv.here.world.size();
        let d = |c: &Creature| wrap(c.x - x, s).powi(2) + wrap(c.y - y, s).powi(2);
        self.mv.here.world.creatures.iter().filter(|c| kind < 0 || c.kind as i32 == kind).min_by(|a, b| d(a).total_cmp(&d(b))).map_or(0, |c| c.id as i32)
    }

    /// Creature closest to a ray, within `spread` radians. Returns 0 if there is none.
    #[func]
    fn pick(&self, from: Vector3, dir: Vector3, spread: f32) -> i32 {
        let s = self.mv.here.world.size();
        let mut best = (spread, 0);
        for c in &self.mv.here.world.creatures {
            let at = Vector3::new(from.x + wrap((c.x - from.x).rem_euclid(s), s), self.stand(c, c.x, c.y) + self.mv.here.world.body(c), from.z + wrap((c.y - from.z).rem_euclid(s), s));
            let v = at - from;
            let along = v.dot(dir);
            if along < 5.0 || along > 1400.0 { continue; }
            let a = ((v - dir * along).length() - self.mv.here.world.body(c)).max(0.0) / along;
            if a < best.0 { best = (a, c.id as i32); }
        }
        best.1
    }

    /// [alive, kind, x, y, stand height, angle, body size, energy, age in days, generation, sick]
    #[func]
    fn you(&self, t: f32) -> PackedFloat32Array {
        let Some(c) = self.mv.here.world.you() else { return PackedFloat32Array::new() };
        let (x, y, a) = self.between(c, t);
        PackedFloat32Array::from([1.0, c.kind as f32, x, y, self.stand(c, x, y), a, self.mv.here.world.body(c), c.energy, c.age / sim::DAY, c.generation as f32, c.sick].as_slice())
    }

    // Drawing.

    /// Every creature of a kind as a MultiMesh buffer with room for `room` instances.
    #[func]
    fn creature_buffer(&self, kind: i32, cx: f32, cy: f32, t: f32, room: i32) -> PackedFloat32Array {
        let size = self.mv.here.world.size();
        let mut out = vec![0.0f32; room as usize * STRIDE];
        let mut slots = out.chunks_exact_mut(STRIDE);
        for c in self.mv.here.world.creatures.iter().filter(|c| c.kind as i32 == kind) {
            let Some(o) = slots.next() else { break };
            let (x, y, a) = self.between(c, t);
            let (ca, sa) = if kind as usize == BLOOM { (c.phase.cos(), c.phase.sin()) } else { (a.cos(), a.sin()) };
            let walks = matches!(kind as usize, FANG | ECHO);
            let p = if walks { ((self.elev(x + ca * 9.0, y + sa * 9.0) - self.elev(x - ca * 9.0, y - sa * 9.0)) / 18.0).atan() * 0.8 } else { 0.0 };
            let r = self.mv.here.world.body(c) * match kind as usize { BLOOM => 1.25, MOTE => 1.15, _ => 1.0 };
            let (cp, sp) = (p.cos(), p.sin());
            let (px, pz) = (cx + wrap((x - cx).rem_euclid(size), size), cy + wrap((y - cy).rem_euclid(size), size));
            let shade = (1.0 + (1.0 - c.genes.climate) * 0.55).clamp(0.6, 1.35);
            let tint = if c.sick > 0.0 { [0.55, 1.0, 0.45] } else { [shade; 3] };
            let moving = if c.asleep || c.drive < 0.2 { 0.12 } else { 1.0 };
            o.copy_from_slice(&[
                cp * ca * r, -sp * ca * r, -sa * r, px,
                sp * r, cp * r, 0.0, self.stand(c, x, y),
                cp * sa * r, -sp * sa * r, ca * r, pz,
                tint[0], tint[1], tint[2], 1.0,
                c.phase, moving, if c.asleep { 1.0 } else { 0.0 }, 0.0,
            ]);
        }
        PackedFloat32Array::from(out.as_slice())
    }

    /// Plants of a type (0 broadleaf, 1 conifer, 2 palm, 3 dry shrub) near a point.
    /// The first float is how many there are. The rest is the MultiMesh buffer.
    #[func]
    fn plant_buffer(&self, kind: i32, cx: f32, cy: f32, reach: f32, room: i32) -> PackedFloat32Array {
        let (w, t) = (&self.mv.here.world, &self.mv.here.world.terrain);
        let size = w.size();
        let heat = w.laws.heat + w.season;
        let season = ["Spring", "Summer", "Autumn", "Winter"].iter().position(|s| *s == w.season_name()).unwrap_or(0);
        let leaf = if w.laws.seasons <= 0.3 { [0.32, 0.56, 0.22] } else { [[0.46, 0.68, 0.27], [0.28, 0.54, 0.2], [0.86, 0.45, 0.13], [0.5, 0.42, 0.34]][season] };
        let mut out = vec![0.0f32; 1 + room as usize * STRIDE];
        let mut n = 0;
        for q in 0..t.cells * t.cells {
            let v = w.plants[q];
            if v < 0.1 || !t.cell_land[q] { continue; }
            let (temp, wet) = (heat + t.cell_temp[q], t.cell_rain[q]);
            let is = if wet < 0.3 { 3 } else if temp < 0.86 { 1 } else if temp > 1.24 { 2 } else { 0 };
            if is != kind { continue; }
            let i = q as i32;
            for k in 0..if wet < 0.34 { 1 } else if v > 0.55 { 2 } else { 1 } {
                let x = ((q % t.cells) as f32 + 0.15 + 0.7 * hash(i, 3 + k * 9, 1, 1)) * CELL;
                let y = ((q / t.cells) as f32 + 0.15 + 0.7 * hash(i, 4 + k * 9, 1, 1)) * CELL;
                let (dx, dy) = (wrap((x - cx).rem_euclid(size), size), wrap((y - cy).rem_euclid(size), size));
                if dx * dx + dy * dy > reach * reach || n >= room as usize { continue; }
                let e = self.elev(x, y);
                if e < 1.5 { continue; }
                let h = (5.0 + v * 11.0) * (0.75 + 0.5 * hash(i, k, 5, 1));
                let a = hash(i, k, 6, 1) * std::f32::consts::TAU;
                let tall = h * (0.9 + 0.3 * hash(i, k, 7, 1));
                let base = match kind { 0 => leaf, 1 => [0.2, 0.44, 0.3], 2 => [0.3, 0.6, 0.26], _ => [0.68, 0.62, 0.33] };
                let s = 0.8 + 0.4 * hash(i, k, 8, 1);
                let snow = ((0.66 - temp) * 4.0).clamp(0.0, 0.75);
                let c = [0, 1, 2].map(|e| base[e] * s + ([0.95, 0.98, 1.0][e] - base[e] * s) * snow);
                let o = 1 + n * STRIDE;
                out[o..o + STRIDE].copy_from_slice(&[
                    a.cos() * h, 0.0, a.sin() * h, cx + dx,
                    0.0, tall, 0.0, e - 1.0,
                    -a.sin() * h, 0.0, a.cos() * h, cy + dy,
                    c[0], c[1], c[2], 1.0, x * 0.02, 0.0, 0.0, 0.0,
                ]);
                n += 1;
            }
        }
        out[0] = n as f32;
        PackedFloat32Array::from(out.as_slice())
    }

    /// One square of ground: vertices then normals, `quads` + 1 along a side, relative to its corner.
    #[func]
    fn ground_chunk(&self, ci: i32, cj: i32, quads: i32) -> PackedVector3Array {
        let step = self.mv.here.world.size() / self.grid as f32;
        let (mut p, mut n) = (vec![], vec![]);
        for j in 0..=quads {
            for i in 0..=quads {
                let (a, b) = (ci * quads + i, cj * quads + j);
                p.push(Vector3::new(i as f32 * step, self.sample(a, b), j as f32 * step));
                n.push(Vector3::new(self.sample(a - 1, b) - self.sample(a + 1, b), step * 2.0, self.sample(a, b - 1) - self.sample(a, b + 1)).normalized());
            }
        }
        p.extend(n);
        PackedVector3Array::from(p.as_slice())
    }

    #[func] fn ground_samples(&self) -> i32 { self.grid as i32 }

    /// Height and rainfall for the ground shader, which works out the biome itself.
    #[func]
    fn land_image(&self) -> Option<Gd<Image>> {
        let t = &self.mv.here.world.terrain;
        let mut bytes = Vec::with_capacity(t.n * t.n * 8);
        for (h, r) in t.height.iter().zip(&t.rain) { bytes.extend(h.to_le_bytes()); bytes.extend(r.to_le_bytes()); }
        let mut img = Image::create_from_data(t.n as i32, t.n as i32, false, Format::RGF, &PackedByteArray::from(bytes.as_slice()))?;
        img.convert(Format::RGH);
        Some(img)
    }
}
