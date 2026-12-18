//! Probe the fold check for a programmed lattice (taper then bend, as the live viewer builds it).
//! `cargo run --release --example foldprobe -- <taper v> <bend deg> [count]`
use lattice_deform::{FoldCheck, LatticeMap};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--request") {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
        let count = v["count"].as_u64().unwrap() as usize;
        let pts: Vec<f64> = v["points"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        let mut l = LatticeMap::around([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0], 0.02, [3; 3], [count; 3]).unwrap();
        for i in 0..count {
            for j in 0..count {
                for k in 0..count {
                    let a = ((i * count + j) * count + k) * 3;
                    l.set_control_point(i, j, k, [pts[a], pts[a + 1], pts[a + 2]]);
                }
            }
        }
        return report(&l);
    }
    let a: Vec<f64> = args.iter().filter_map(|x| x.parse().ok()).collect();
    let (tv, bdeg) = (a.first().copied().unwrap_or(0.65), a.get(1).copied().unwrap_or(141.0));
    let count = a.get(2).map_or(5, |&c| c as usize);
    let mut l = LatticeMap::around([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0], 0.02, [3; 3], [count; 3]).unwrap();
    let (z0, h) = (0.0, 40.0);
    l.apply(|p| {
        let t = (p[2] - z0) / h;
        let s = 1.0 - tv * t;
        let q = [p[0] * s, p[1] * s, p[2]];
        let th = bdeg.to_radians();
        if th.abs() < 1e-9 {
            return q;
        }
        let r = h / th;
        let an = (q[2] - z0) / r;
        let d = q[0];
        [r - (r - d) * an.cos(), q[1], z0 + (r - d) * an.sin()]
    });
    report(&l);
}

fn report(l: &LatticeMap) {
    let b = l.bounds();
    // Sampled min det over the cage and over the body box.
    for (name, bx) in [("cage", b), ("body", [(-10.0, 10.0), (-10.0, 10.0), (0.0, 40.0)])] {
        let mut mn = (f64::INFINITY, [0.0; 3]);
        let n = 60;
        for i in 0..=n {
            for j in 0..=n {
                for k in 0..=n {
                    let p = [
                        bx[0].0 + (bx[0].1 - bx[0].0) * i as f64 / n as f64,
                        bx[1].0 + (bx[1].1 - bx[1].0) * j as f64 / n as f64,
                        bx[2].0 + (bx[2].1 - bx[2].0) * k as f64 / n as f64,
                    ];
                    let d = l.det_at(p);
                    if d < mn.0 {
                        mn = (d, p);
                    }
                }
            }
        }
        let t = std::time::Instant::now();
        let r = l.certify_no_fold(bx, 200_000);
        println!("{name}: sampled min det {:.4e} at {:?}; check {:?} in {} ms", mn.0, mn.1, r, t.elapsed().as_millis());
        if let FoldCheck::Undecided { at } = r {
            let m = [0.5 * (at[0].0 + at[0].1), 0.5 * (at[1].0 + at[1].1), 0.5 * (at[2].0 + at[2].1)];
            println!("  det at undecided box mid {:.4e}", l.det_at(m));
        }
    }
}
