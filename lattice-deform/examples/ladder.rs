//! Phase 1 test ladder: deform a series of bodies with lattice twists and bends through
//! `lattice_deform` and report what happened.
//!
//! `cargo run --release --example ladder [-- <tolerance mm>...]`  (default: 1e-2 1e-3)

use std::time::Instant;

use lattice_deform::{lattice_deform, LatticeMap, Route};
use solidcore::deform::DeformOptions;
use solidcore::geom::vector3d::Point3;
use solidcore::kernel::{Kernel, KernelOptions};
use solidcore::mass::integrator::properties::brep_volume_default;
use solidcore::query::api_queries::{edge_closest_point, vertex_get_point};
use solidcore::topology::brep::validation::{check_brep, CheckLevel};
use solidcore::topology::brep::valid_and_outward_failure;
use solidcore::topology::edge as topo_edge;
use solidcore::topology::Brep;
use solidcore_ops::blend::{blend, fillet_variable, Blend, Corners};
use solidcore_ops::body::{make_box, make_cylinder, make_sphere, Body};
use solidcore_ops::boolean::{boolean, BooleanOp};

type Build = fn() -> Result<Body, String>;

fn edge_at(b: &Body, p: [f64; 3]) -> Result<usize, String> {
    let k = Kernel::default();
    let body = b.kernel();
    let p = Point3::new(p[0], p[1], p[2]);
    body.edge_list()
        .iter()
        .position(|&e| edge_closest_point(&k, &body, e, p).is_ok_and(|c| c.closest.distance < 1e-7))
        .ok_or_else(|| format!("no edge through {p:?}"))
}

fn vertex_at(b: &Body, q: [f64; 3]) -> Result<usize, String> {
    let body = b.kernel();
    let q = Point3::new(q[0], q[1], q[2]);
    body.vertex_list()
        .iter()
        .position(|&v| vertex_get_point(&body, v).is_ok_and(|x| x.distance(q) < 1e-7))
        .ok_or_else(|| format!("no vertex at {q:?}"))
}

fn e(x: impl std::fmt::Debug) -> String {
    let s = format!("{x:?}");
    s.chars().take(300).collect()
}

// ---- the bodies (all inside x,y ∈ [-10, 10], z ∈ [0, 40]) ----------------------------------

fn block() -> Result<Body, String> {
    make_box([-10.0, -10.0, 0.0], [20.0, 20.0, 40.0]).map_err(e)
}

fn cylinder() -> Result<Body, String> {
    make_cylinder([0.0, 0.0, 0.0], 10.0, 40.0).map_err(e)
}

fn sphere() -> Result<Body, String> {
    make_sphere([0.0, 0.0, 20.0], 10.0).map_err(e)
}

fn block_variable_fillet() -> Result<Body, String> {
    let b = block()?;
    let edge = edge_at(&b, [10.0, 10.0, 20.0])?;
    let start = vertex_at(&b, [10.0, 10.0, 0.0])?;
    fillet_variable(&b, edge, start, 1, &[0.0, 0.0, 1.0, 1.0], &[2.0, 5.0]).map_err(e)?;
    Ok(b)
}

fn cylinder_round_top() -> Result<Body, String> {
    let b = cylinder()?;
    let edge = edge_at(&b, [0.0, 10.0, 40.0]).or_else(|_| edge_at(&b, [0.0, -10.0, 40.0]))?;
    blend(&b, Blend::Round, &[edge], &[3.0], &[], Corners::Filled).map_err(e)?;
    Ok(b)
}

fn block_with_hole() -> Result<Body, String> {
    let tool = make_cylinder([0.0, 0.0, -1.0], 4.0, 42.0).map_err(e)?;
    boolean(block()?, tool, BooleanOp::Subtract)
        .map_err(e)?
        .ok_or_else(|| "boolean gave no body".into())
}

// ---- the deformations ------------------------------------------------------------------------

fn twist90(p: [f64; 3]) -> [f64; 3] {
    let a = (p[2] / 40.0) * std::f64::consts::FRAC_PI_2;
    let (s, c) = a.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// Bend the z column into an arc of radius 60 in the xz plane (≈38° over the 40 mm height).
fn bend(p: [f64; 3]) -> [f64; 3] {
    let r = 60.0;
    let th = p[2] / r;
    let (s, c) = th.sin_cos();
    [r - (r - p[0]) * c, p[1], (r - p[0]) * s]
}

fn shear_affine(p: [f64; 3]) -> [f64; 3] {
    [p[0] + 0.25 * p[2], p[1], p[2]]
}

fn bbox(b: &Brep) -> ([f64; 3], [f64; 3]) {
    // Body extents from its vertices widened by a sampled pass over edges is overkill here:
    // the ladder bodies are known to lie in [-10,10]² × [0,40].
    let _ = b;
    ([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0])
}

fn surface_kinds(b: &Brep) -> String {
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for &f in b.face_list() {
        let name = match b.face(f).ok().and_then(|x| x.surface.as_ref()) {
            Some(s) => {
                let d = format!("{:?}", s.kind());
                d.split(['(', ' ', '{']).next().unwrap_or("?").to_string()
            }
            None => "none".into(),
        };
        *counts.entry(name).or_default() += 1;
    }
    counts.iter().map(|(k, v)| format!("{k}×{v}")).collect::<Vec<_>>().join(" ")
}

fn max_edge_tol(b: &Brep) -> f64 {
    b.edge_list()
        .iter()
        .filter_map(|&e| topo_edge::tolerance(b, e).ok())
        .fold(0.0, f64::max)
}

fn validity(k: &mut Kernel, b: &mut Brep) -> String {
    let lvl0 = match check_brep(k, b, CheckLevel::Level0) {
        Ok(c) if c.assert_valid == Some(true) => "valid".to_string(),
        Ok(c) => format!("INVALID({:?})", c.assert_valid),
        Err(x) => format!("check-err({})", e(x)),
    };
    let out = match valid_and_outward_failure(k, b) {
        Ok(None) => "outward".to_string(),
        Ok(Some(f)) => format!("NOT-OUTWARD({})", e(f)),
        Err(x) => format!("outward-err({})", e(x)),
    };
    format!("{lvl0},{out}")
}

fn main() {
    let tols: Vec<f64> = {
        let args: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
        if args.is_empty() { vec![1e-2, 1e-3] } else { args }
    };
    let _ = solidcore_ops::session::set_thread_fixes(solidcore::kernel::UpstreamFixes::NAMES.iter().copied());

    let bodies: [(&str, Build); 6] = [
        ("block", block),
        ("cylinder", cylinder),
        ("sphere", sphere),
        ("block+varfillet", block_variable_fillet),
        ("cyl+round", cylinder_round_top),
        ("block-hole", block_with_hole),
    ];
    let maps: [(&str, fn([f64; 3]) -> [f64; 3]); 3] =
        [("shear(affine)", shear_affine), ("bend38", bend), ("twist90", twist90)];

    println!("| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for &tol in &tols {
        for (bname, build) in bodies {
            let body = match build() {
                Ok(b) => b,
                Err(x) => {
                    println!("| {tol:e} | {bname} | – | – | BUILD FAILED: {x} | | | | | | | |");
                    continue;
                }
            };
            for (mname, f) in maps {
                let mut k = Kernel::new(&KernelOptions::default());
                let src: Brep = {
                    let g = body.kernel();
                    solidcore::topology::brep::p3::brep_copy(&mut k, &g).expect("copy")
                };
                let mut src_v = solidcore::topology::brep::p3::brep_copy(&mut k, &src).expect("copy");
                let vol0 = brep_volume_default(&k, &mut src_v, 1e-6).unwrap_or(f64::NAN);
                let (lo, hi) = bbox(&src);
                let mut lattice = LatticeMap::around(lo, hi, 0.02, [3; 3], [5; 3]).expect("lattice");
                lattice.apply(f);
                let opts = DeformOptions { tolerance: tol, faces: None };
                let t = Instant::now();
                let res = lattice_deform(&mut k, &src, &lattice, &opts);
                let ms = t.elapsed().as_millis();
                match res {
                    Err(x) => println!("| {tol:e} | {bname} | {mname} | – | REFUSED: {} | {ms} | | | | | | |", e(x)),
                    Ok((mut out, route)) => {
                        let vol1 = brep_volume_default(&k, &mut out, 1e-6).unwrap_or(f64::NAN);
                        // Sanity: result vertex i vs Φ(source vertex i) (topology is kept, so
                        // the vertex lists correspond).
                        let vdev = src
                            .vertex_list()
                            .iter()
                            .zip(out.vertex_list())
                            .filter_map(|(&a, &b)| {
                                let pa = src.vertex(a).ok()?.point;
                                let pb = out.vertex(b).ok()?.point;
                                let q = lattice.eval([pa.x, pa.y, pa.z]);
                                Some(((q[0] - pb.x).powi(2) + (q[1] - pb.y).powi(2) + (q[2] - pb.z).powi(2)).sqrt())
                            })
                            .fold(0.0, f64::max);
                        let kinds = surface_kinds(&out);
                        let etol = max_edge_tol(&out);
                        let valid = validity(&mut k, &mut out);
                        // Downstream: subtract a bail hole (Ø3 along x through z = 35).
                        let after = {
                            let tool = make_cylinder([0.0, 0.0, 0.0], 1.5, 40.0)
                                .and_then(|c| {
                                    // Lay the cylinder along x through (·, 0, 35).
                                    c.transform(&[
                                        // Row-vector convention: rows are the images of x, y, z; row 3 the translation.
                                        [0.0, 0.0, -1.0, 0.0],
                                        [0.0, 1.0, 0.0, 0.0],
                                        [1.0, 0.0, 0.0, 0.0],
                                        [-20.0, 0.0, 35.0, 1.0],
                                    ])?;
                                    Ok(c)
                                });
                            match tool {
                                Err(x) => format!("tool-err {}", e(x)),
                                Ok(tool) => match boolean(Body::from_kernel(solidcore::topology::brep::p3::brep_copy(&mut k, &out).expect("copy")), tool, BooleanOp::Subtract) {
                                    Ok(Some(_)) => "ok".to_string(),
                                    Ok(None) => "empty".to_string(),
                                    Err(x) => format!("FAILED {}", e(x)),
                                },
                            }
                        };
                        let r = match route { Route::Affine => "affine", Route::Refit => "refit" };
                        println!(
                            "| {tol:e} | {bname} | {mname} | {r} | ok | {ms} | {kinds} | {vol0:.2}→{vol1:.2} | {etol:.2e} | {vdev:.1e} | {valid} | {after} |"
                        );
                    }
                }
            }
        }
    }
}
