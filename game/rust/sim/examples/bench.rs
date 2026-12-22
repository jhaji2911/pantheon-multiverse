//! How long one step takes as the world fills up. Run with --release.
use sim::*;
use std::time::Instant;

fn main() {
    for (scale, n) in [(1, 0), (2, 0), (2, 1000), (2, 3000)] {
        let mut w = World::new((0, 0, 0), scale, 1);
        if n > 0 {
            w.crowd = 8.0;
            for s in 0..SPECIES { w.scatter(s, n * [30, 6, 14, 35, 15][s] / 100); }
        } else {
            for _ in 0..9000 { w.step(Steer::default()); }
        }
        let start = w.creatures.len();
        let mut worst = 0.0f64;
        let t = Instant::now();
        for _ in 0..600 {
            let s = Instant::now();
            w.step(Steer::default());
            worst = worst.max(s.elapsed().as_secs_f64() * 1e3);
        }
        println!("scale {scale}: {start} to {} creatures, {:.3} ms a step, worst {worst:.2} ms", w.creatures.len(), t.elapsed().as_secs_f64() * 1e3 / 600.0);
    }
}
