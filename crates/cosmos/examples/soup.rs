//! Headless abiogenesis experiment: run universes under random laws and report when (if
//! ever) a lasting form arises.  cargo run --release --example soup -- <seeds> <epochs> [w]
use std::time::Instant;

use cosmos::{Laws, Universe};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    let epochs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20_000);
    let w: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(128);
    let bff = std::env::var("BFF").is_ok();
    for seed in 0..seeds {
        let mut laws = Laws::generate(cosmos::rng::draw(0xC0DE, seed, 0, 0xB16));
        if bff {
            laws = Laws::bff(laws.seed);
        }
        let ops = laws.symbols().iter().map(|(o, b)| format!("{}x{}", o.mnemonic(), b.len())).collect::<Vec<_>>().join(" ");
        println!("== seed {seed}  steps {} r{} contact {}‰ mut {}ppm null {} heads_from_tape {}  ops: {ops}",
            laws.step_limit, laws.radius, laws.contact_permille, laws.mutation_ppm, laws.null, laws.heads_from_tape);
        let mut u = Universe::big_bang(laws, w, w);
        let t0 = Instant::now();
        let mut born = None;
        while u.epoch < epochs {
            for ev in u.advance(64) {
                if ev.kind != "extinction" || u.epoch % 4096 < 64 {
                    println!("   e{:>6} {:<12} {}", ev.epoch, ev.kind, ev.text);
                }
                if ev.kind == "abiogenesis" && born.is_none() { born = Some(ev.epoch); }
            }
            if u.epoch % 4096 < 64 {
                let s = u.latest().unwrap();
                println!("   e{:>6} H {:.2} K {:.2} hoe {:.2} forms {} top {:.3} steps {:.0} code {:.3} status {:?}  ({:.1} ms/epoch)",
                    s.epoch, s.entropy, s.kolmogorov, s.hoe, s.forms, s.top_share, s.steps, s.code, u.status,
                    t0.elapsed().as_secs_f64() * 1000.0 / u.epoch as f64);
            }
        }
        let s = u.latest().unwrap();
        println!("   END e{} status {:?} hoe {:.2} forms {} abiogenesis {:?}", u.epoch, u.status, s.hoe, s.forms, born);
    }
}
