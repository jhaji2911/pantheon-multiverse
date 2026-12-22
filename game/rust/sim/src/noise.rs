//! Seeded hashing and tiling value noise. Same formulas as the web prototype, so worlds match it.

pub fn hash(a: i32, b: i32, c: i32, d: i32) -> f32 {
    let mut h = (a.wrapping_mul(374761393)
        ^ b.wrapping_mul(668265263)
        ^ c.wrapping_mul(1274126177)
        ^ d.wrapping_mul(2147483629)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h = (h ^ (h >> 15)).wrapping_mul(2246822519);
    ((h ^ (h >> 16)) as f64 / 4294967296.0) as f32
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Value noise without tiling.
pub fn value(x: f32, y: f32, z: f32, s: i32) -> f32 {
    let (fx, fy, fz) = (libm::floorf(x), libm::floorf(y), libm::floorf(z));
    let (u, v, w) = (smooth(x - fx), smooth(y - fy), smooth(z - fz));
    let (i, j, k) = (fx as i32, fy as i32, fz as i32);
    let f = |a, b, c| hash(i + a, j + b, k + c, s);
    lerp(
        lerp(lerp(f(0, 0, 0), f(1, 0, 0), u), lerp(f(0, 1, 0), f(1, 1, 0), u), v),
        lerp(lerp(f(0, 0, 1), f(1, 0, 1), u), lerp(f(0, 1, 1), f(1, 1, 1), u), v),
        w,
    )
}

/// One octave over an n by n field that wraps. `z` slides through the fourth axis.
pub fn octave(n: usize, period: usize, z: f32, s: i32, mut put: impl FnMut(usize, f32)) {
    let zf = libm::floorf(z);
    let w = smooth(z - zf);
    let zi = zf as i32;
    let mut lat = vec![0.0; period * period];
    for j in 0..period {
        for i in 0..period {
            let (a, b) = (i as i32, j as i32);
            lat[j * period + i] = lerp(hash(a, b, zi, s), hash(a, b, zi + 1, s), w);
        }
    }
    let axis: Vec<(usize, usize, f32)> = (0..n)
        .map(|x| {
            let f = x as f32 * period as f32 / n as f32;
            let i = f as usize;
            (i, (i + 1) % period, smooth(f - i as f32))
        })
        .collect();
    for (y, &(a, b, v)) in axis.iter().enumerate() {
        for (x, &(i, k, u)) in axis.iter().enumerate() {
            let p = lerp(lat[a * period + i], lat[a * period + k], u);
            let q = lerp(lat[b * period + i], lat[b * period + k], u);
            put(y * n + x, lerp(p, q, v));
        }
    }
}

/// Small, fast generator held by each world. Never use a global one here.
#[derive(Clone, Debug, PartialEq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03)
    }
    /// Uniform in 0..1.
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    }
    /// Uniform in -0.5..0.5.
    pub fn c(&mut self) -> f32 {
        self.f() - 0.5
    }
}
