//! Replay a universe to an epoch and look inside: exact-copy counts, the most widespread
//! 16-byte motifs, and a few tapes disassembled.
//!   BFF=1 cargo run --release --example inspect -- <seed index> <epoch> [w]
use std::collections::HashMap;

use cosmos::{Laws, Universe};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let idx: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let until: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(64_000);
    let w: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(128);
    let mut laws = Laws::generate(cosmos::rng::draw(0xC0DE, idx, 0, 0xB16));
    if std::env::var("BFF").is_ok() {
        laws = Laws::bff(laws.seed);
    }
    let mut u = Universe::big_bang(laws, w, w);
    while u.epoch < until {
        u.advance(64);
    }
    let s = u.latest().unwrap();
    println!("epoch {} H {:.2} K {:.2} hoe {:.2} code {:.3} distinct {} forms {}", s.epoch, s.entropy, s.kolmogorov, s.hoe, s.code, s.distinct, s.forms);
    let len = u.len();
    let mut exact: HashMap<&[u8], u32> = HashMap::new();
    let mut motifs: HashMap<&[u8], u32> = HashMap::new();
    for c in 0..u.w * u.h {
        let t = u.tape(c);
        *exact.entry(t).or_default() += 1;
        let mut seen = std::collections::HashSet::new();
        for i in 0..=len - 16 {
            if seen.insert(&t[i..i + 16]) {
                *motifs.entry(&t[i..i + 16]).or_default() += 1;
            }
        }
    }
    let show = |t: &[u8]| t.iter().map(|&b| if u.laws.table[b as usize] != cosmos::Op::Nop { b as char } else { '·' }).collect::<String>();
    let mut ex: Vec<_> = exact.into_iter().collect();
    ex.sort_by(|a, b| b.1.cmp(&a.1));
    println!("top exact tapes:");
    for (t, n) in ex.iter().take(6) {
        println!("  {:>6}  {}", n, show(t));
    }
    let mut mo: Vec<_> = motifs.into_iter().collect();
    mo.sort_by(|a, b| b.1.cmp(&a.1));
    println!("top 16-byte motifs (tapes containing):");
    for (t, n) in mo.iter().take(10) {
        println!("  {:>6}  {}", n, show(t));
    }
    println!("sample tapes:");
    for c in [0usize, 1, 2, 777, 5000] {
        println!("  {}", show(u.tape(c % (u.w * u.h))));
    }
}
