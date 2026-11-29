//! Calibrate the cosmic web: halos, bound fraction and speeds over gravity × expansion.
//!   cargo run --release --example cosmo -- <g0> <softening>
use cosmos::cosmology::*;
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let (g0, soft, link, freeze) = (a.first().copied().unwrap_or(G0), a.get(1).copied().unwrap_or(15.0), a.get(2).copied().unwrap_or(0.2), a.get(3).copied().unwrap_or(FREEZE));
    for (g, e) in [(0.5, 1.6), (0.8, 1.0), (1.2, 1.0), (1.8, 0.7)] {
        let mut l = CosmicLine::big_bang(5);
        l.eras[0].c.gravity = g;
        l.eras[0].c.expansion = e;
        let mut w = Web::primordial(&l);
        w.g0 = g0; w.soften2 = soft * soft; w.freeze = freeze;
        let mut line = String::new();
        for s in [64u32, 128, 256] {
            w.run_to(&l, s);
            let alive: Vec<&Tracked> = w.catalog.iter().filter(|t| t.merged_into.is_none()).collect();
            let merged = w.catalog.len() - alive.len();
            let bound: usize = alive.iter().map(|t| t.mass).sum();
            let big = alive.iter().map(|t| t.mass).max().unwrap_or(0);
            let h = &alive;
            let clusters = find_halos_linked(&w, link).iter().filter(|c| c.members.len() >= 60).count();
            let vrms = (w.vel.iter().map(|v| v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sum::<f64>() / w.vel.len() as f64).sqrt();
            line += &format!(" s{s}: {:>3} gal (big {:>3}, {} merged) {:>2.0}% mass, {} clusters |", h.len(), big, merged, 100.0 * bound as f64 / w.pos.len() as f64, clusters);
            let _ = vrms;
        }
        println!("g {g} e {e}:{line}");
    }
}
