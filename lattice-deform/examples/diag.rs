//! Runs single deform cases for diagnosis (set `SC_DEFORM_DIAG=1` for the kernel's trace).
//!
//! `cargo run --release --example diag -- <cylinder|sphere> <bend|twist|taper> [tol] [count]`

use lattice_deform::{lattice_deform, LatticeMap};
use solidcore::deform::DeformOptions;
use solidcore::kernel::{Kernel, KernelOptions};
use solidcore::topology::brep::validation::{check_brep, CheckLevel};
use solidcore::geom::vector3d::Point3;
use solidcore::query::api_queries::{edge_closest_point, vertex_get_point};
use solidcore_ops::blend::fillet_variable;
use solidcore_ops::body::{make_box, make_cylinder, make_sphere, Body};
use solidcore_ops::boolean::{boolean, BooleanOp};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let body = a.first().map_or("cylinder", String::as_str);
    let map = a.get(1).map_or("bend", String::as_str);
    let tol: f64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1e-2);
    let count: usize = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(5);

    let b = match body {
        "sphere" => make_sphere([0.0, 0.0, 20.0], 10.0).expect("body"),
        "blockhole" => boolean(
            make_box([-10.0, -10.0, 0.0], [20.0, 20.0, 40.0]).expect("box"),
            make_cylinder([0.0, 0.0, -1.0], 4.0, 42.0).expect("tool"),
            BooleanOp::Subtract,
        )
        .expect("boolean")
        .expect("body"),
        "varfillet" => varfillet(),
        _ => make_cylinder([0.0, 0.0, 0.0], 10.0, 40.0).expect("body"),
    };
    let mut k = Kernel::new(&KernelOptions::default());
    let src = {
        let g = b.kernel();
        solidcore::topology::brep::p3::brep_copy(&mut k, &g).expect("copy")
    };
    let mut l = LatticeMap::around([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0], 0.02, [3; 3], [count; 3])
        .expect("lattice");
    match map {
        "twist" => l.apply(|p| {
            let t = p[2] / 40.0 * std::f64::consts::FRAC_PI_2;
            let (s, c) = t.sin_cos();
            [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
        }),
        "taper" => l.apply(|p| {
            let s = 1.0 - 0.5 * p[2] / 40.0;
            [p[0] * s, p[1] * s, p[2]]
        }),
        _ => l.apply(|p| {
            let r = 60.0;
            let th = p[2] / r;
            let (s, c) = th.sin_cos();
            [r - (r - p[0]) * c, p[1], (r - p[0]) * s]
        }),
    }
    let t = std::time::Instant::now();
    let mut r = lattice_deform(&mut k, &src, &l, &DeformOptions { tolerance: tol, faces: None });
    if let Ok((out, _)) = &mut r {
        match check_brep(&mut k, out, CheckLevel::Level0) {
            Ok(c) => {
                println!("check_brep valid: {:?}", c.assert_valid);
                for rep in c.reports.reports().iter().take(8) {
                    println!("  report: {}", format!("{rep:?}").chars().take(300).collect::<String>());
                }
                for rep in c.pointer_reports.reports().iter().take(4) {
                    println!("  pointer: {}", format!("{rep:?}").chars().take(300).collect::<String>());
                }
            }
            Err(e) => println!("check_brep error {e:?}"),
        }
    }
    println!(
        "{body} {map} tol {tol:e} lattice {count}^3: {} in {} ms",
        match &r {
            Ok(_) => "OK".to_string(),
            Err(e) => format!("{e:?}"),
        },
        t.elapsed().as_millis()
    );
}

/// The ladder's block with a 2→5 mm variable fillet on its vertical edge at (10, 10).
fn varfillet() -> Body {
    let b = make_box([-10.0, -10.0, 0.0], [20.0, 20.0, 40.0]).expect("box");
    let k = Kernel::default();
    let (edge, start) = {
        let g = b.kernel();
        let p = Point3::new(10.0, 10.0, 20.0);
        let q = Point3::new(10.0, 10.0, 0.0);
        let e = g.edge_list().iter().position(|&e| {
            edge_closest_point(&k, &g, e, p).is_ok_and(|c| c.closest.distance < 1e-7)
        });
        let v = g.vertex_list().iter().position(|&v| vertex_get_point(&g, v).is_ok_and(|x| x.distance(q) < 1e-7));
        (e.expect("edge"), v.expect("vertex"))
    };
    fillet_variable(&b, edge, start, 1, &[0.0, 0.0, 1.0, 1.0], &[2.0, 5.0]).expect("fillet");
    b
}
