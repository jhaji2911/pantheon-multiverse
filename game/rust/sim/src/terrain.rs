//! Relief, rivers, rainfall and the climate of each plant cell.

use crate::noise::{octave, value};
use std::f32::consts::TAU;

pub const SEA: f32 = 0.44;
/// World units at scale 1.
pub const BASE_SIZE: f32 = 1280.0;
pub const CELL: f32 = 32.0;

/// Warmth added by latitude. The equator is half way down the map.
pub fn latitude(v: f32) -> f32 {
    0.2 * libm::cosf(TAU * (v - 0.5)) - 0.03
}

pub struct Terrain {
    pub n: usize,
    pub size: f32,
    pub height: Vec<f32>,
    pub rain: Vec<f32>,
    /// Plant cells along one side.
    pub cells: usize,
    pub cell_temp: Vec<f32>,
    pub cell_rain: Vec<f32>,
    pub cell_land: Vec<bool>,
}

impl Terrain {
    pub fn new(seed: i32, w: f32, scale: usize) -> Self {
        let n = 512 * scale;
        let z = w * 5.0;
        let mut h = vec![0.0f32; n * n];
        for (i, (p, a)) in [(4, 0.5), (9, 0.26), (21, 0.13), (47, 0.07), (110, 0.04)].into_iter().enumerate() {
            octave(n, p * scale, z * (1.0 + i as f32 * 0.2), seed + i as i32, |q, v| h[q] += v * a);
        }
        octave(n, 8 * scale, z, seed + 11, |q, v| {
            let r = 1.0 - (2.0 * v - 1.0).abs();
            h[q] += (r * r - 0.3) * 0.22 * ((h[q] - 0.5) * 7.0).clamp(0.0, 1.0);
        });
        octave(n, 4 * scale, z, seed + 12, |q, v| {
            let d = (v - 0.5).abs();
            if d < 0.013 && h[q] > SEA && h[q] < 0.68 {
                h[q] = SEA - 0.02 + d * 0.6;
            }
        });
        let mut rain = vec![0.0f32; n * n];
        octave(n, 5 * scale, z, seed + 20, |q, v| rain[q] += v * 0.7);
        octave(n, 14 * scale, z, seed + 21, |q, v| rain[q] += v * 0.3);
        rain.iter_mut().for_each(|m| *m = ((*m - 0.5) * 2.0 + 0.5).clamp(0.0, 1.0));

        let cells = 40 * scale;
        let mut t = Terrain {
            n, size: BASE_SIZE * scale as f32, height: h, rain, cells,
            cell_temp: vec![], cell_rain: vec![], cell_land: vec![],
        };
        for q in 0..cells * cells {
            let at = |c: usize| ((c as f32 + 0.5) * n as f32 / cells as f32) as usize;
            let (x, y) = (at(q % cells), at(q / cells));
            let v = t.height[y * n + x];
            t.cell_temp.push(latitude(y as f32 / n as f32) - (v - 0.5).max(0.0) * 1.1);
            t.cell_rain.push(t.rain[y * n + x]);
            t.cell_land.push(v > SEA);
        }
        t
    }

    pub fn at(&self, x: f32, y: f32) -> f32 {
        let k = self.n as f32 / self.size;
        let i = |v: f32| ((v.rem_euclid(self.size) * k) as usize).min(self.n - 1);
        self.height[i(y) * self.n + i(x)]
    }

    pub fn cell(&self, x: f32, y: f32) -> usize {
        let i = |v: f32| ((v.rem_euclid(self.size) / CELL) as usize).min(self.cells - 1);
        i(y) * self.cells + i(x)
    }
}

/// Height in world units for drawing.
pub fn lift(v: f32) -> f32 {
    if v < SEA {
        ((v - SEA) * 420.0).max(-70.0)
    } else {
        (v - SEA) * 165.0 + libm::powf((v - 0.6).max(0.0), 1.35) * 620.0
    }
}

/// Ground colours from temperature, rainfall and height. RGB, one pixel per height sample.
pub fn paint(t: &Terrain, heat: f32) -> Vec<u8> {
    let n = t.n;
    let mut out = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        let lat = latitude(y as f32 / n as f32);
        let up = ((y + n - 1) % n) * n;
        for x in 0..n {
            let i = y * n + x;
            let (v, w) = (t.height[i], t.rain[i]);
            let temp = heat + lat - (v - 0.5).max(0.0) * 1.1;
            let mut c;
            let mix = |c: &mut [f32; 3], to: [f32; 3], k: f32| {
                let k = k.clamp(0.0, 1.0);
                for e in 0..3 { c[e] += (to[e] - c[e]) * k; }
            };
            if v < SEA {
                let k = ((SEA - v) / 0.13).clamp(0.0, 1.0);
                let e = k.sqrt();
                c = [150.0 - 105.0 * e, 160.0 - 100.0 * e, 130.0 - 45.0 * e];
                mix(&mut c, [226.0, 238.0, 246.0], ((0.62 - temp) * 5.0).min(0.96));
                mix(&mut c, [190.0, 70.0, 22.0], (temp - 1.62) * 5.0);
            } else {
                let hot = ((temp - 0.75) * 1.6).clamp(0.0, 1.0);
                c = [150.0 + 55.0 * hot, 143.0 + 29.0 * hot, 104.0 + 12.0 * hot];
                let veg = ((w - 0.22) * 2.0).clamp(0.0, 1.0) * ((temp - 0.55) * 4.0).clamp(0.0, 1.0) * ((1.75 - temp) * 3.0).clamp(0.0, 1.0);
                mix(&mut c, [104.0 - 42.0 * w, 128.0 - 20.0 * w, 66.0 - 16.0 * w], veg);
                if v < SEA + 0.016 { mix(&mut c, [222.0, 206.0, 164.0], 1.0 - (v - SEA) / 0.016 * 0.7); }
                mix(&mut c, [124.0, 115.0, 106.0], ((v - 0.62) * 11.0).min(0.95));
                mix(&mut c, [58.0, 44.0, 42.0], ((temp - 1.62) * 4.0).min(0.9));
                mix(&mut c, [240.0, 245.0, 250.0], ((0.64 - temp) * 6.0 + (w - 0.5) * 0.6).min(0.96));
                let shade = 1.0 + ((v - t.height[up + (x + n - 1) % n]) * 14.0 * (n / 512) as f32).clamp(-0.35, 0.3);
                c.iter_mut().for_each(|k| *k *= shade);
            }
            out.extend(c.map(|k| k.clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// Rain or snow falling now, 0 to 1.
pub fn weather(time: f32, seed: i32) -> f32 {
    ((value(time / 9.0, seed as f32, 3.0, 5) - 0.6) * 5.0).clamp(0.0, 1.0)
}
