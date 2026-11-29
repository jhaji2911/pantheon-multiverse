//! A universe's physics. Matter is tapes of bytes; what a byte *does* when executed is the
//! universe's law, drawn from its seed. No two universes need share an instruction set,
//! a constant, or a sky, and no model has ever read these laws: residents who want to know
//! them have to find them out.

use serde::{Deserialize, Serialize};

use crate::rng::Stream;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Op {
    Nop,
    H0Dec,
    H0Inc,
    H1Dec,
    H1Inc,
    Inc,
    Dec,
    Copy01,
    Copy10,
    Open,
    Close,
    Swap,
    Xor,
    Flip,
    Meet,
    Skip,
    Halt,
}

impl Op {
    pub const ACTIVE: [Op; 16] = [
        Op::H0Dec, Op::H0Inc, Op::H1Dec, Op::H1Inc, Op::Inc, Op::Dec, Op::Copy01, Op::Copy10,
        Op::Open, Op::Close, Op::Swap, Op::Xor, Op::Flip, Op::Meet, Op::Skip, Op::Halt,
    ];

    /// Mnemonic shown to observers (never to residents).
    pub fn mnemonic(self) -> &'static str {
        match self {
            Op::Nop => ".",
            Op::H0Dec => "r<",
            Op::H0Inc => "r>",
            Op::H1Dec => "w<",
            Op::H1Inc => "w>",
            Op::Inc => "+",
            Op::Dec => "-",
            Op::Copy01 => "r→w",
            Op::Copy10 => "w→r",
            Op::Open => "[",
            Op::Close => "]",
            Op::Swap => "swap",
            Op::Xor => "xor",
            Op::Flip => "flip",
            Op::Meet => "meet",
            Op::Skip => "skip",
            Op::Halt => "halt",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Op::Nop => "inert",
            Op::H0Dec => "read head steps back",
            Op::H0Inc => "read head steps forward",
            Op::H1Dec => "write head steps back",
            Op::H1Inc => "write head steps forward",
            Op::Inc => "byte under read head +1",
            Op::Dec => "byte under read head -1",
            Op::Copy01 => "copy byte under read head to write head",
            Op::Copy10 => "copy byte under write head to read head",
            Op::Open => "if byte under read head is null, jump past matching close",
            Op::Close => "if byte under read head is not null, jump back to matching open",
            Op::Swap => "swap the bytes under the two heads",
            Op::Xor => "write byte ^= read byte",
            Op::Flip => "invert the byte under the read head",
            Op::Meet => "read head jumps to the write head",
            Op::Skip => "skip next byte if read byte is even",
            Op::Halt => "stop",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sun {
    /// Position and radius in permille of the grid width/height.
    pub x: u16,
    pub y: u16,
    pub radius: u16,
    pub power: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Laws {
    pub seed: u64,
    /// What each of the 256 byte values does when executed.
    pub table: Vec<Op>,
    pub tape_len: usize,
    /// Most instructions one contact may execute, in full light.
    pub step_limit: u32,
    /// How far apart two tapes can be and still touch.
    pub radius: u8,
    /// Chance per epoch that an adjacent pair actually touches.
    pub contact_permille: u16,
    /// Chance per tape per epoch, in full light, that one byte is struck at random.
    pub mutation_ppm: u32,
    /// The byte value loops treat as empty.
    pub null: u8,
    /// Whether a contact's heads start where the first two bytes point (else at 0).
    pub heads_from_tape: bool,
    pub ambient: u16,
    pub suns: Vec<Sun>,
    /// Epochs per seasonal cycle; 0 = no seasons.
    pub season: u32,
    /// Epochs for the suns to drift one cell east; 0 = fixed sky.
    pub drift: u32,
}

impl Laws {
    pub fn generate(seed: u64) -> Laws {
        let mut s = Stream::new(seed ^ 0x1A55);
        let mut table = vec![Op::Nop; 256];
        let mut free: Vec<u8> = (0..=255u8).collect();
        for op in Op::ACTIVE {
            let core = !matches!(op, Op::Swap | Op::Xor | Op::Flip | Op::Meet | Op::Skip | Op::Halt);
            // the prior over physics: centred on the viable family (two heads, copy, loops),
            // with symbols, extensions, constants and sky left to chance
            let keep = match op {
                _ if core => 970,
                Op::Halt => 120,
                _ => 300,
            };
            if !s.chance(keep) {
                continue;
            }
            let copies = match s.below(100) { 0..=74 => 1, 75..=94 => 2, _ => 3 };
            for _ in 0..copies {
                let i = s.below(free.len() as u64) as usize;
                table[free.swap_remove(i) as usize] = op;
            }
        }
        let suns = (0..s.range(1, 3))
            .map(|_| Sun {
                x: s.below(1000) as u16,
                y: s.below(1000) as u16,
                radius: s.range(150, 600) as u16,
                power: s.range(100, 255) as u16,
            })
            .collect();
        Laws {
            seed,
            table,
            tape_len: 64,
            step_limit: 1 << s.range(12, 13),
            radius: if s.chance(700) { 1 } else { 2 },
            contact_permille: s.range(500, 1000) as u16,
            mutation_ppm: s.range(2_000, 30_000) as u32,
            null: if s.chance(700) { 0 } else { s.below(256) as u8 },
            heads_from_tape: s.chance(300),
            ambient: s.range(16, 96) as u16,
            suns,
            season: if s.chance(500) { 0 } else { s.range(2_000, 20_000) as u32 },
            drift: if s.chance(600) { 0 } else { s.range(50, 400) as u32 },
        }
    }

    /// Calibration physics: the published BFF instruction set (Agüera y Arcas et al. 2024,
    /// arXiv:2406.19108) under uniform full light, so results can be checked against the paper.
    pub fn bff(seed: u64) -> Laws {
        let mut l = Laws::generate(seed);
        l.table = vec![Op::Nop; 256];
        for (b, op) in [
            (b'<', Op::H0Dec), (b'>', Op::H0Inc), (b'{', Op::H1Dec), (b'}', Op::H1Inc), (b'+', Op::Inc),
            (b'-', Op::Dec), (b'.', Op::Copy01), (b',', Op::Copy10), (b'[', Op::Open), (b']', Op::Close),
        ] {
            l.table[b as usize] = op;
        }
        l.null = 0;
        l.heads_from_tape = false;
        l.step_limit = 8192;
        l.contact_permille = 1000;
        l.mutation_ppm = 15_000;
        l.suns.clear();
        l.ambient = 255;
        l.season = 0;
        l.drift = 0;
        l.radius = 2;
        l
    }

    /// The same laws under a different roll of chance: every law kept, only the stream of
    /// chance that decides which contacts happen and which bytes radiation strikes changes.
    pub fn reroll(&self, salt: u64) -> Laws {
        let mut l = self.clone();
        l.seed = crate::rng::mix(self.seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1C4);
        l
    }

    /// The law a child universe inherits: this one, with a single constant or symbol
    /// changed. Returns the new laws and a sentence saying what changed.
    pub fn perturb(&self, salt: u64) -> (Laws, String) {
        let mut s = Stream::new(self.seed ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D));
        let mut l = self.clone();
        l.seed = s.next();
        let what = match s.below(7) {
            0 => {
                let b = s.below(256) as usize;
                let before = l.table[b];
                let after = if before == Op::Nop || s.chance(500) {
                    Op::ACTIVE[s.below(Op::ACTIVE.len() as u64) as usize]
                } else {
                    Op::Nop
                };
                l.table[b] = after;
                format!("byte {b} now means '{}' (was '{}')", after.mnemonic(), before.mnemonic())
            }
            1 => {
                let before = l.step_limit;
                l.step_limit = if s.chance(500) { before * 3 / 4 } else { before * 4 / 3 }.clamp(1024, 32_768);
                format!("step limit {before} → {}", l.step_limit)
            }
            2 => {
                let before = l.mutation_ppm;
                l.mutation_ppm = if s.chance(500) { before / 2 } else { before * 2 }.clamp(200, 80_000);
                format!("mutation {before}ppm → {}ppm", l.mutation_ppm)
            }
            3 => {
                let i = s.below(l.suns.len() as u64) as usize;
                l.suns[i].x = s.below(1000) as u16;
                l.suns[i].y = s.below(1000) as u16;
                format!("sun {i} moved to ({}‰, {}‰)", l.suns[i].x, l.suns[i].y)
            }
            4 => {
                let before = l.contact_permille;
                l.contact_permille = if s.chance(500) { before.saturating_sub(150) } else { before + 150 }.clamp(200, 1000);
                format!("contact rate {before}‰ → {}‰", l.contact_permille)
            }
            5 => {
                let before = l.ambient;
                l.ambient = if s.chance(500) { before.saturating_sub(32) } else { before + 32 }.clamp(0, 200);
                format!("ambient light {before} → {}", l.ambient)
            }
            _ => {
                let before = l.season;
                l.season = if before == 0 { s.range(2_000, 20_000) as u32 } else if s.chance(400) { 0 } else { before / 2 + s.range(500, 5_000) as u32 };
                format!("season length {before} → {}", l.season)
            }
        };
        (l, what)
    }

    /// Light at a cell in a given epoch, 0..=255.
    pub fn light(&self, x: usize, y: usize, w: usize, h: usize, epoch: u64) -> u32 {
        let mut total = self.ambient as u64;
        let shift = if self.drift > 0 { (epoch / self.drift as u64) as usize % w } else { 0 };
        let season = if self.season > 0 {
            let p = self.season as u64;
            let phase = epoch % p;
            let tri = (2 * phase as i64 - p as i64).unsigned_abs() * 1000 / p; // 1000 at the solstices, 0 midway
            400 + 600 * tri / 1000
        } else {
            1000
        };
        for sun in &self.suns {
            let cx = (sun.x as usize * w / 1000 + shift) % w;
            let cy = sun.y as usize * h / 1000 % h;
            let dx = x.abs_diff(cx).min(w - x.abs_diff(cx)) as u64;
            let dy = y.abs_diff(cy).min(h - y.abs_diff(cy)) as u64;
            let r = (sun.radius as u64 * w as u64 / 1000).max(1);
            let d2 = dx * dx + dy * dy;
            if d2 < r * r {
                total += sun.power as u64 * (r * r - d2) / (r * r) * season / 1000;
            }
        }
        total.min(255) as u32
    }

    /// Instructions a contact may run at this light level (dark regions run ~20% as long).
    pub fn steps_at(&self, light: u32) -> u32 {
        (self.step_limit as u64 * (64 + light as u64) / 320) as u32
    }

    /// Per-tape mutation chance in ppm at this light level (light also brings radiation).
    pub fn mutation_at(&self, light: u32) -> u32 {
        (self.mutation_ppm as u64 * (32 + light as u64) / 288) as u32
    }

    /// The instruction set as observers see it: each active op and the bytes that carry it.
    pub fn symbols(&self) -> Vec<(Op, Vec<u8>)> {
        Op::ACTIVE
            .iter()
            .map(|&op| (op, (0..=255u8).filter(|&b| self.table[b as usize] == op).collect::<Vec<_>>()))
            .filter(|(_, bytes)| !bytes.is_empty())
            .collect()
    }

    pub fn disassemble(&self, tape: &[u8]) -> Vec<&'static str> {
        tape.iter().map(|&b| self.table[b as usize].mnemonic()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_and_varied() {
        assert_eq!(Laws::generate(3), Laws::generate(3));
        let a = Laws::generate(1);
        let b = Laws::generate(2);
        assert_ne!(a.table, b.table);
        let active = a.table.iter().filter(|&&o| o != Op::Nop).count();
        assert!((5..60).contains(&active), "{active} active bytes");
    }

    #[test]
    fn perturb_changes_one_thing() {
        let a = Laws::generate(9);
        let (b, what) = a.perturb(1);
        assert_ne!(a.seed, b.seed);
        assert!(!what.is_empty());
    }

    #[test]
    fn light_is_bounded() {
        let l = Laws::generate(5);
        for e in [0u64, 777, 12_345] {
            for (x, y) in [(0, 0), (64, 64), (127, 3)] {
                assert!(l.light(x, y, 128, 128, e) <= 255);
            }
        }
    }
}
