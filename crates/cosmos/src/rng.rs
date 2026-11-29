//! Counter-based randomness. Every draw is a pure function of (seed, counters), never of
//! call order, so a universe computes the same history on one thread, ten threads, or a
//! phone that picks up a chunk of it. Sequential `Stream`s are used only where order is
//! fixed by construction (generating a universe's laws).

#[inline]
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// One independent 64-bit draw keyed by a seed and three counters.
#[inline]
pub fn draw(seed: u64, a: u64, b: u64, c: u64) -> u64 {
    mix(seed ^ mix(a ^ mix(b.wrapping_add(0x51ED) ^ mix(c.wrapping_add(0xC0FF_EE)))))
}

/// 64-bit content hash of a byte string (FNV-1a, then mixed).
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    mix(h)
}

pub struct Stream {
    seed: u64,
    n: u64,
}

impl Stream {
    pub fn new(seed: u64) -> Self {
        Stream { seed, n: 0 }
    }

    pub fn next(&mut self) -> u64 {
        self.n += 1;
        draw(self.seed, self.n, 0x5157, 0)
    }

    /// Uniform in [0, n).
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }

    /// Uniform in [lo, hi].
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    pub fn chance(&mut self, permille: u64) -> bool {
        self.below(1000) < permille
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_are_order_free_and_spread() {
        assert_eq!(draw(7, 1, 2, 3), draw(7, 1, 2, 3));
        assert_ne!(draw(7, 1, 2, 3), draw(7, 1, 2, 4));
        let ones: u32 = (0..10_000u64).map(|i| (draw(1, i, 0, 0) & 1) as u32).sum();
        assert!((4_700..5_300).contains(&ones), "biased low bit: {ones}");
    }
}
