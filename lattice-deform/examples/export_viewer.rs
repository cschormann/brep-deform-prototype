//! Exports the viewer's test cases: for each body × programmed deformation, the tessellated
//! original, the deformed B-rep (or why it was refused), the lattice (rest and deformed control
//! points), and an FFD preview (the original mesh's vertices pushed through the lattice).
//!
//! `cargo run --release --example export_viewer [-- <tolerance mm>]`  → `../viewer/data.js`

use std::time::Instant;

use lattice_deform::{lattice_deform, LatticeMap, Route};
use serde_json::{json, Value};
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
use solidcore_tess::{plan, Mesh, MeshTolerance};

fn e(x: impl std::fmt::Debug) -> String {
    format!("{x:?}").chars().take(400).collect()
}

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

// ---- bodies: all inside x,y ∈ [-10, 10], z ∈ [0, 40] -----------------------------------------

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

// ---- deformations ----------------------------------------------------------------------------

fn twist90(p: [f64; 3]) -> [f64; 3] {
    let a = (p[2] / 40.0) * std::f64::consts::FRAC_PI_2;
    let (s, c) = a.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}
fn bend(p: [f64; 3]) -> [f64; 3] {
    let r = 60.0;
    let th = p[2] / r;
    let (s, c) = th.sin_cos();
    [r - (r - p[0]) * c, p[1], (r - p[0]) * s]
}
fn shear(p: [f64; 3]) -> [f64; 3] {
    [p[0] + 0.25 * p[2], p[1], p[2]]
}
fn taper(p: [f64; 3]) -> [f64; 3] {
    let s = 1.0 - 0.5 * (p[2] / 40.0);
    [p[0] * s, p[1] * s, p[2]]
}

// ---- output helpers --------------------------------------------------------------------------

fn round(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

fn mesh_of(b: &Body) -> Result<Mesh, String> {
    let (rec, _) = b.to_record().map_err(e)?;
    let (p, _stats) = plan(&rec, &MeshTolerance::display(0.02), 50.0).map_err(e)?;
    Ok(p.evaluate().0)
}

fn mesh_json(m: &Mesh, map: Option<&LatticeMap>) -> Value {
    let pos: Vec<f64> = m
        .positions
        .iter()
        .flat_map(|p| {
            let q = [p.x, p.y, p.z];
            let q = map.map_or(q, |l| l.eval(q));
            [round(q[0]), round(q[1]), round(q[2])]
        })
        .collect();
    let tris: Vec<u32> = m.triangles.iter().flat_map(|t| t.iter().copied()).collect();
    let tri_face: Vec<u32> = m.tri_face.clone();
    let edges: Vec<Vec<f64>> = m
        .edges
        .iter()
        .enumerate()
        .filter(|(i, _)| !m.seams.get(*i).copied().unwrap_or(false))
        .map(|(_, poly)| {
            poly.iter()
                .flat_map(|p| {
                    let q = [p.x, p.y, p.z];
                    let q = map.map_or(q, |l| l.eval(q));
                    [round(q[0]), round(q[1]), round(q[2])]
                })
                .collect()
        })
        .collect();
    json!({ "positions": pos, "triangles": tris, "triFace": tri_face, "edges": edges })
}

fn lattice_json(l: &LatticeMap) -> Value {
    let [nx, ny, nz] = l.count();
    let mut rest = Vec::new();
    let mut def = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                rest.extend(l.rest_point(i, j, k).map(round));
                def.extend(l.control_point(i, j, k).map(round));
            }
        }
    }
    json!({ "count": [nx, ny, nz], "rest": rest, "deformed": def })
}

fn surface_kinds(b: &Brep) -> Value {
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for &f in b.face_list() {
        let name = match b.face(f).ok().and_then(|x| x.surface.as_ref()) {
            Some(s) => format!("{:?}", s.kind())
                .split(['(', ' ', '{'])
                .next()
                .unwrap_or("?")
                .to_string(),
            None => "none".into(),
        };
        *counts.entry(name).or_default() += 1;
    }
    json!(counts)
}

fn main() {
    let tol: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1e-2);
    let _ = solidcore_ops::session::set_thread_fixes(
        solidcore::kernel::UpstreamFixes::NAMES.iter().copied(),
    );

    let bodies: [(&str, fn() -> Result<Body, String>); 6] = [
        ("Block", block),
        ("Cylinder", cylinder),
        ("Sphere", sphere),
        ("Block + variable fillet", block_variable_fillet),
        ("Cylinder + round", cylinder_round_top),
        ("Block − hole", block_with_hole),
    ];
    let maps: [(&str, fn([f64; 3]) -> [f64; 3]); 4] = [
        ("Shear (affine)", shear),
        ("Taper", taper),
        ("Bend 38°", bend),
        ("Twist 90°", twist90),
    ];

    let mut cases = Vec::new();
    for (bname, build) in bodies {
        let body = match build() {
            Ok(b) => b,
            Err(x) => {
                eprintln!("{bname}: build failed: {x}");
                continue;
            }
        };
        let original = match mesh_of(&body) {
            Ok(m) => m,
            Err(x) => {
                eprintln!("{bname}: tessellation failed: {x}");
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
            let mut lattice =
                LatticeMap::around([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0], 0.02, [3; 3], [5; 3])
                    .expect("lattice");
            lattice.apply(f);

            let t = Instant::now();
            let res = lattice_deform(&mut k, &src, &lattice, &DeformOptions { tolerance: tol, faces: None });
            let ms = t.elapsed().as_millis() as u64;

            let mut info = json!({
                "tolerance": tol,
                "ms": ms,
                "volumeBefore": round(vol0),
                "facesBefore": surface_kinds(&src),
            });
            let deformed = match res {
                Err(x) => {
                    info["status"] = json!("refused");
                    info["error"] = json!(e(x));
                    Value::Null
                }
                Ok((mut out, route)) => {
                    info["status"] = json!("ok");
                    info["route"] = json!(match route {
                        Route::Affine => "affine (exact transform)",
                        Route::Refit => "refit + certified",
                    });
                    info["volumeAfter"] = json!(round(brep_volume_default(&k, &mut out, 1e-6).unwrap_or(f64::NAN)));
                    info["facesAfter"] = surface_kinds(&out);
                    info["maxEdgeTolerance"] = json!(out
                        .edge_list()
                        .iter()
                        .filter_map(|&ed| topo_edge::tolerance(&out, ed).ok())
                        .fold(0.0, f64::max));
                    info["valid"] = json!(match check_brep(&mut k, &mut out, CheckLevel::Level0) {
                        Ok(c) => c.assert_valid == Some(true),
                        Err(_) => false,
                    });
                    info["outward"] = json!(matches!(valid_and_outward_failure(&mut k, &mut out), Ok(None)));
                    match mesh_of(&Body::from_kernel(out)) {
                        Ok(m) => mesh_json(&m, None),
                        Err(x) => {
                            info["meshError"] = json!(x);
                            Value::Null
                        }
                    }
                }
            };
            eprintln!("{bname} / {mname}: {} ({ms} ms)", info["status"]);
            cases.push(json!({
                "body": bname,
                "map": mname,
                "info": info,
                "original": mesh_json(&original, None),
                "preview": mesh_json(&original, Some(&lattice)),
                "deformed": deformed,
                "lattice": lattice_json(&lattice),
            }));
        }
    }
    let out = format!(
        "// Generated by `cargo run --release --example export_viewer`.\nwindow.LATTICE_DATA = {};\n",
        json!({ "cases": cases })
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../viewer/data.js");
    std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
    std::fs::write(&path, out).expect("write data.js");
    eprintln!("wrote {}", path.display());
}
