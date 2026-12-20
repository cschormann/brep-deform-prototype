//! Live testbed server: serves `../viewer/` and runs the real B-rep deform on request.
//!
//! `cargo run --release --example serve [-- <port>]`  (default 8766), then open
//! `http://localhost:<port>/`.
//!
//! - `GET  /api/bodies` → every test body's tessellation and the cage box.
//! - `POST /api/deform` `{body, tol, counts | count, points}` (control points, flat, index
//!   `(i*ny + j)*nz + k`) → `{info, mesh}`; `mesh` is null when the deform is refused. A
//!   certified result is kept for export: `info.resultId`.
//!   With `exact` the programmed deformations run first as an exact map; with `jamnut`
//!   (`{ops}`, see `jamnut_deform`) jamnut's Twist, Taper and Bend Body operations run instead
//!   of both, with his parameters.
//! - `POST /api/import` `{name, text}` (a STEP file's text) → `{added, failures}`; each solid
//!   read becomes a body of `/api/bodies`, named `⇪ <file>` (`#n` when the file holds several).
//! - `POST /api/remove` `{name}` → `{removed}`: drops an imported body (built-in ones stay).
//! - `GET /api/export?result=<id>|body=<name>&format=step|stl[&chord=<mm>]` → the file: the
//!   certified result (or the undeformed body) as STEP (AP242, as SolidCraft writes it) with its exact geometry, or as
//!   binary STL from the watertight export mesher.
//!
//! Each connection runs on its own thread with its own kernel.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Instant;

use lattice_deform::exact::{exact_deform, ExactThenLattice, Profile, ProcMap};
use lattice_deform::{lattice_deform, Knots, LatticeMap, Route};
use solidcore::deform::Box3;
use serde_json::{json, Value};
use solidcore::deform::{Continuity, DeformOptions, Law};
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

/// The box the cage is built around (all test bodies lie inside), and its padding.
const BOX_MIN: [f64; 3] = [-10.0, -10.0, 0.0];
const BOX_MAX: [f64; 3] = [10.0, 10.0, 40.0];
const PAD: f64 = 0.02;
const DEGREE: usize = 3;

fn e(x: impl std::fmt::Debug) -> String {
    format!("{x:?}").chars().take(400).collect()
}

// ---- bodies (as in export_viewer) ---------------------------------------------------------------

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

/// Cylinder (r 6, z 0..40, both caps filleted r 2) with a flat "wing" plate through it along x
/// (span ±24, thickness 4, z 12..28): the plate's edges rounded r 1 and filleted r 2 to the
/// cylinder in one blend.
// ---- robustness bodies: each meets the maps where they are weakest ---------------------------------

fn one(b: Option<Body>, what: &str) -> Result<Body, String> {
    b.ok_or_else(|| format!("{what} gave no body"))
}
/// A cylinder lying along X (r 8, x −15…15, about the X axis): a range plane z = ±8 only
/// touches its side, along a line.
fn lying_cylinder() -> Result<Body, String> {
    let b = make_cylinder([0.0, 0.0, -15.0], 8.0, 30.0).map_err(e)?;
    b.transform(&[[0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]]).map_err(e)?;
    Ok(b)
}
/// The block with its +X half cut down to z = 20: a range plane at 20 lies on the step's face.
fn stepped_block() -> Result<Body, String> {
    let cut = make_box([0.0, -11.0, 20.0], [11.0, 22.0, 21.0]).map_err(e)?;
    one(boolean(block()?, cut, BooleanOp::Subtract).map_err(e)?, "step cut")
}
/// A quarter of a cylinder (r 12) with one edge on the Z axis: twisting about Z holds that edge.
fn wedge_on_axis() -> Result<Body, String> {
    let cyl = make_cylinder([0.0, 0.0, 0.0], 12.0, 40.0).map_err(e)?;
    let quad = make_box([0.0, 0.0, -1.0], [13.0, 13.0, 42.0]).map_err(e)?;
    one(boolean(cyl, quad, BooleanOp::Intersect).map_err(e)?, "wedge")
}
/// A tube about Z (r 10 outside, 4 inside): a twist about Z takes both sides onto themselves.
fn tube() -> Result<Body, String> {
    let hole = make_cylinder([0.0, 0.0, -1.0], 4.0, 42.0).map_err(e)?;
    one(boolean(cylinder()?, hole, BooleanOp::Subtract).map_err(e)?, "tube")
}
/// A block 30 thick along X, for bends near the fold: material reaches the bend's centre at r 15.
fn thick_block() -> Result<Body, String> {
    make_box([-15.0, -10.0, 0.0], [30.0, 20.0, 40.0]).map_err(e)
}
/// The block at 1/100 and 100 times its size: results should scale with it.
fn block_small() -> Result<Body, String> {
    make_box([-0.1, -0.1, 0.0], [0.2, 0.2, 0.4]).map_err(e)
}
fn block_large() -> Result<Body, String> {
    make_box([-1000.0, -1000.0, 0.0], [2000.0, 2000.0, 4000.0]).map_err(e)
}
fn cylinder_wings() -> Result<Body, String> {
    const R: f64 = 6.0;
    const SPAN: f64 = 24.0;
    const T: f64 = 2.0;
    const Z0: f64 = 12.0;
    const Z1: f64 = 28.0;
    let round_at = |b: &Body, ps: &[[f64; 3]], r: f64| -> Result<(), String> {
        let es = ps.iter().map(|&p| edge_at(b, p)).collect::<Result<Vec<_>, _>>()?;
        blend(b, Blend::Round, &es, &[r], &[], Corners::Filled).map_err(e)?;
        Ok(())
    };
    let cyl = make_cylinder([0.0, 0.0, 0.0], R, 40.0).map_err(e)?;
    let plate = make_box([-SPAN, -T, Z0], [2.0 * SPAN, 2.0 * T, Z1 - Z0]).map_err(e)?;
    let b = boolean(cyl, plate, BooleanOp::Union).map_err(e)?.ok_or("union gave no body")?;
    // One blend for the junction with the cylinder (r 2; the arcs picked off the cylinder's
    // seam at y = 0) and the plate's own edges (r 1, along the span and around the tips), so
    // the rounds run into the junction fillet smoothly (two passes leave a step where they meet).
    let (xj, xa) = ((R * R - T * T).sqrt(), (R * R - 1.0f64).sqrt());
    let mut picks: Vec<([f64; 3], f64)> = vec![];
    for s in [-1.0, 1.0] {
        for p in [[s * xj, T, 20.0], [s * xj, -T, 20.0], [s * xa, 1.0, Z0], [s * xa, 1.0, Z1]] {
            picks.push((p, 2.0));
        }
        let xm = s * (SPAN + R) / 2.0;
        for p in [[xm, T, Z0], [xm, -T, Z0], [xm, T, Z1], [xm, -T, Z1],
                  [s * SPAN, T, 20.0], [s * SPAN, -T, 20.0], [s * SPAN, 0.0, Z0], [s * SPAN, 0.0, Z1]] {
            picks.push((p, 1.0));
        }
    }
    let es = picks.iter().map(|&(p, _)| edge_at(&b, p)).collect::<Result<Vec<_>, _>>()?;
    let sizes: Vec<f64> = picks.iter().map(|&(_, r)| r).collect();
    blend(&b, Blend::Round, &es, &sizes, &[], Corners::Filled).map_err(e)?;
    for z in [0.0, 40.0] {
        let p = if edge_at(&b, [0.0, R, z]).is_ok() { [0.0, R, z] } else { [0.0, -R, z] };
        round_at(&b, &[p], 2.0)?;
    }
    Ok(b)
}

/// The bird slab's outline in the plane z = 0 (head at +y, wings along ±x): two clamped cubic
/// B-splines (control points), the right half from the beak to the tail notch and its mirror
/// back, meeting at real corners at both ends. (One smooth closed outline leaves a smooth seam
/// edge down the wall, which the fillet executive cannot take a corner over.)
fn bird_halves() -> [Vec<[f64; 2]>; 2] {
    let right: Vec<[f64; 2]> = vec![
        // (the tightest bend of this outline is r 4.0, above the round's 3)
        [0.0, 35.0], [5.0, 31.0], [8.0, 27.0], [7.0, 22.0], [10.0, 16.0], [24.0, 19.0], [40.0, 22.0],
        [52.0, 24.0], [61.0, 22.0], [64.0, 16.0], [59.0, 10.0], [44.0, 7.0], [28.0, 4.0], [15.0, 0.0],
        [9.0, -6.0], [8.0, -16.0], [13.0, -28.0], [10.0, -35.0], [4.0, -34.0], [0.0, -29.0],
    ];
    let left = right.iter().rev().map(|p| [-p[0], p[1]]).collect();
    [right, left]
}
const BIRD_T: f64 = 8.0;

fn clamped_knots(n: usize) -> Vec<f64> {
    let mut knots = vec![0.0; 4];
    knots.extend((1..n - 3).map(|i| i as f64 / (n - 3) as f64));
    knots.extend([1.0; 4]);
    knots
}

/// A point of the clamped cubic B-spline with control points `pts` at `t` in [0, 1] (de Boor).
fn bspline_point(pts: &[[f64; 2]], t: f64) -> [f64; 2] {
    let (n, p) = (pts.len(), 3);
    let knots = clamped_knots(n);
    let t = t.clamp(0.0, 1.0 - 1e-12);
    let k = (p..n).rfind(|&i| knots[i] <= t).unwrap_or(p);
    let mut d: Vec<[f64; 2]> = (0..=p).map(|j| pts[j + k - p]).collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + k - p;
            let a = (t - knots[i]) / (knots[i + p + 1 - r] - knots[i]);
            d[j] = [(1.0 - a) * d[j - 1][0] + a * d[j][0], (1.0 - a) * d[j - 1][1] + a * d[j][1]];
        }
    }
    d[p]
}

/// A flat bird with spread wings: the outline extruded 8 mm (z -4..4, mid-plane z = 0) and
/// every edge rounded r 3 in one blend (the outline's top and bottom, and the two upright
/// edges at the beak and the tail notch).
fn bird_slab() -> Result<Body, String> {
    use solidcore_ops::sweep::{extrude, Curve as PCurve, DraftCorner};
    let halves = bird_halves();
    let z0 = -BIRD_T / 2.0;
    let profile: Vec<PCurve> = halves
        .iter()
        .map(|h| PCurve::Nurbs { degree: 3, points: h.iter().map(|p| [p[0], p[1], z0, 1.0]).collect(), knots: clamped_knots(h.len()) })
        .collect();
    let b = extrude(&profile, [0.0, 0.0, 1.0], BIRD_T, 0.0, DraftCorner::default(), true).map_err(e)?;
    let mut es: Vec<usize> = Vec::new();
    for h in &halves {
        let q = bspline_point(h, 0.37);
        for z in [z0, -z0] {
            es.push(edge_at(&b, [q[0], q[1], z])?);
        }
    }
    for (x, y) in [halves[0][0], *halves[0].last().expect("points")].map(|p| (p[0], p[1])) {
        es.push(edge_at(&b, [x, y, 0.0])?);
    }
    blend(&b, Blend::Round, &es, &[3.0], &[], Corners::Filled).map_err(e)?;
    Ok(b)
}

/// Guide lines of a body (drawn in its sketch plane): `[from, to]` and the guide it branches
/// from (`None` for the root).
type Guide = (&'static str, [f64; 3], [f64; 3], Option<usize>);
const BIRD_GUIDES: [Guide; 3] = [
    ("Body", [0.0, -27.0, 0.0], [0.0, 30.0, 0.0], None),
    ("Right wing", [8.0, 12.0, 0.0], [60.0, 16.0, 0.0], Some(0)),
    ("Left wing", [-8.0, 12.0, 0.0], [-60.0, 16.0, 0.0], Some(0)),
];

type Builder = fn() -> Result<Body, String>;

/// Built bodies by name: the blended test bodies take seconds to build and never change
/// while the server runs, so each is built once and copied into every request's kernel.
static BUILT: std::sync::Mutex<Vec<(&'static str, Body)>> = std::sync::Mutex::new(Vec::new());

/// Runs `f` on the body `name`, built on first use.
fn with_body<R>(name: &str, build: Builder, f: impl FnOnce(&Body) -> Result<R, String>) -> Result<R, String> {
    let mut g = BUILT.lock().map_err(|_| "body cache poisoned".to_string())?;
    if !g.iter().any(|(n, _)| *n == name) {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        g.push((name, build()?));
    }
    f(&g.iter().find(|(n, _)| *n == name).expect("just built").1)
}

/// The body `name` copied into `k`, built on first use.
fn cached_body(k: &mut Kernel, name: &str, build: Builder) -> Result<Brep, String> {
    with_body(name, build, |body| solidcore::topology::brep::p3::brep_copy(k, &body.kernel()).map_err(e))
}
/// Name, builder and the box its cage is built around.
const BODIES: [(&str, Builder, [f64; 3], [f64; 3]); 15] = [
    ("Block", block, BOX_MIN, BOX_MAX),
    ("Cylinder", cylinder, BOX_MIN, BOX_MAX),
    ("Sphere", sphere, BOX_MIN, BOX_MAX),
    ("Block + variable fillet", block_variable_fillet, BOX_MIN, BOX_MAX),
    ("Cylinder + round", cylinder_round_top, BOX_MIN, BOX_MAX),
    ("Block − hole", block_with_hole, BOX_MIN, BOX_MAX),
    ("Cylinder + wings", cylinder_wings, [-24.0, -6.0, 0.0], [24.0, 6.0, 40.0]),
    ("Bird slab", bird_slab, [-63.0, -34.0, -4.0], [63.0, 35.0, 4.0]),
    ("Lying cylinder", lying_cylinder, [-15.0, -8.0, -8.0], [15.0, 8.0, 8.0]),
    ("Stepped block", stepped_block, BOX_MIN, BOX_MAX),
    ("Wedge on the axis", wedge_on_axis, [0.0, 0.0, 0.0], [12.0, 12.0, 40.0]),
    ("Tube", tube, BOX_MIN, BOX_MAX),
    ("Thick block", thick_block, [-15.0, -10.0, 0.0], [15.0, 10.0, 40.0]),
    ("Block ×0.01", block_small, [-0.1, -0.1, 0.0], [0.1, 0.1, 0.4]),
    ("Block ×100", block_large, [-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 4000.0]),
];

/// The lattice points per axis a body starts with: a thin slab wants many across its plane
/// and the fewest (degree + 1) through its thickness.
fn counts_of(name: &str) -> [usize; 3] {
    if name == "Bird slab" {
        return [11, 9, 4];
    }
    imported().into_iter().find(|b| b.0 == name).map_or([5; 3], |b| b.3)
}

/// Bodies read from STEP files: name, cage box and lattice points per axis. The bodies
/// themselves sit in [`BUILT`] under the same name.
type ImportedBody = (&'static str, [f64; 3], [f64; 3], [usize; 3]);
static IMPORTED: std::sync::Mutex<Vec<ImportedBody>> = std::sync::Mutex::new(Vec::new());

fn imported() -> Vec<ImportedBody> {
    IMPORTED.lock().map(|g| g.clone()).unwrap_or_default()
}

/// An imported body is never rebuilt: it is in [`BUILT`] from its import on.
fn not_rebuildable() -> Result<Body, String> {
    Err("imported body is gone (the server was restarted?)".into())
}

/// A body by name, test body or imported: its builder and cage box.
fn entry(name: &str) -> Option<(Builder, [f64; 3], [f64; 3])> {
    if let Some(&(_, b, min, max)) = BODIES.iter().find(|b| b.0 == name) {
        return Some((b, min, max));
    }
    imported().into_iter().find(|b| b.0 == name).map(|(_, min, max, _)| (not_rebuildable as Builder, min, max))
}

/// The guide lines of body `name` (none for most).
fn guides_of(name: &str) -> &'static [Guide] {
    if name == "Bird slab" { &BIRD_GUIDES } else { &[] }
}

// ---- output helpers -------------------------------------------------------------------------------

fn round(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

fn mesh_of(b: &Body) -> Result<Mesh, String> {
    let (rec, _) = b.to_record().map_err(e)?;
    let (p, _stats) = plan(&rec, &MeshTolerance::display(0.02), 50.0).map_err(e)?;
    Ok(p.evaluate().0)
}

fn mesh_json(m: &Mesh) -> Value {
    let pos: Vec<f64> = m.positions.iter().flat_map(|p| [round(p.x), round(p.y), round(p.z)]).collect();
    let tris: Vec<u32> = m.triangles.iter().flat_map(|t| t.iter().copied()).collect();
    let edges: Vec<Vec<f64>> = m
        .edges
        .iter()
        .enumerate()
        .filter(|(i, _)| !m.seams.get(*i).copied().unwrap_or(false))
        .map(|(_, poly)| poly.iter().flat_map(|p| [round(p.x), round(p.y), round(p.z)]).collect())
        .collect();
    json!({ "positions": pos, "triangles": tris, "triFace": m.tri_face, "edges": edges })
}

fn surface_kinds(b: &Brep) -> Value {
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for &f in b.face_list() {
        let name = match b.face(f).ok().and_then(|x| x.surface.as_ref()) {
            Some(s) => format!("{:?}", s.kind()).split(['(', ' ', '{']).next().unwrap_or("?").to_string(),
            None => "none".into(),
        };
        *counts.entry(name).or_default() += 1;
    }
    json!(counts)
}

// ---- API ------------------------------------------------------------------------------------------

fn api_bodies() -> Value {
    let mut out = Vec::new();
    for (name, build, min, max) in BODIES {
        match with_body(name, build, mesh_of) {
            Ok(m) => out.push(json!({ "name": name, "mesh": mesh_json(&m),
                "box": { "min": min, "max": max, "pad": PAD, "degree": DEGREE }, "counts": counts_of(name),
                "guides": guides_of(name).iter().map(|&(g, a, b, parent)| json!({ "name": g, "a": a, "b": b, "parent": parent })).collect::<Vec<_>>() })),
            Err(x) => eprintln!("{name}: {x}"),
        }
    }
    for (name, min, max, counts) in imported() {
        match with_body(name, not_rebuildable, mesh_of) {
            Ok(m) => out.push(json!({ "name": name, "imported": true, "mesh": mesh_json(&m),
                "box": { "min": min, "max": max, "pad": PAD, "degree": DEGREE }, "counts": counts, "guides": [] })),
            Err(x) => eprintln!("{name}: {x}"),
        }
    }
    json!({ "bodies": out, "box": { "min": BOX_MIN, "max": BOX_MAX, "pad": PAD, "degree": DEGREE } })
}

fn api_deform(req: &Value) -> Result<Value, String> {
    // Debug aid: keep the last request (`foldprobe --request <file>` replays its lattice).
    let _ = std::fs::write(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/solidcore/bin/last-deform-request.json"),
        req.to_string(),
    );
    let name = req["body"].as_str().ok_or("missing body")?;
    let tol = req["tol"].as_f64().unwrap_or(1e-2);
    // Points per axis: `counts` [nx, ny, nz], or one `count` for all three.
    let counts: [usize; 3] = match req["counts"].as_array() {
        Some(a) if a.len() == 3 => {
            let c: Vec<usize> = a.iter().map(|v| v.as_u64().unwrap_or(5) as usize).collect();
            [c[0], c[1], c[2]]
        }
        _ => [req["count"].as_u64().unwrap_or(5) as usize; 3],
    };
    let [nx, ny, nz] = counts;
    let pts: Vec<f64> = req["points"]
        .as_array()
        .ok_or("missing points")?
        .iter()
        .map(|v| v.as_f64().ok_or("bad point"))
        .collect::<Result<_, _>>()?;
    let (build, box_min, box_max) = entry(name).ok_or("unknown body")?;
    let knots = if req["knots"].as_str() == Some("uniform") { Knots::Uniform } else { Knots::Clamped };
    // `exact`: the programmed deformations as an exact map, applied first; the lattice then spans
    // `latticeBox` (the box of the body as those deform it) and holds the other edits.
    let exact = &req["exact"];
    let (lmin, lmax) = if exact.is_object() {
        let bx = |k: &str| -> Result<[f64; 3], String> {
            let a = req["latticeBox"][k].as_array().ok_or("missing latticeBox")?;
            if a.len() != 3 {
                return Err("bad latticeBox".into());
            }
            Ok([0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)))
        };
        (bx("min")?, bx("max")?)
    } else {
        (box_min, box_max)
    };
    let mut lattice = LatticeMap::around_with(lmin, lmax, PAD, [DEGREE; 3], counts, knots).map_err(e)?;
    if pts.len() != nx * ny * nz * 3 {
        return Err(format!("expected {} coordinates, got {}", nx * ny * nz * 3, pts.len()));
    }
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                let a = ((i * ny + j) * nz + k) * 3;
                lattice.set_control_point(i, j, k, [pts[a], pts[a + 1], pts[a + 2]]);
            }
        }
    }

    let t_all = Instant::now();
    let mut info_map = "lattice";
    let mut info_split = 0usize;
    let mut stages: Vec<(&str, u64)> = Vec::new();
    let mut lap = Instant::now();
    let mut stage = |name: &'static str, stages: &mut Vec<(&str, u64)>| { stages.push((name, lap.elapsed().as_millis() as u64)); lap = Instant::now(); };
    let mut k = Kernel::new(&KernelOptions::default());
    let src: Brep = cached_body(&mut k, name, build)?;
    stage("build (cached)", &mut stages);
    let mut src_v = solidcore::topology::brep::p3::brep_copy(&mut k, &src).map_err(e)?;
    let vol0 = brep_volume_default(&k, &mut src_v, 1e-6).unwrap_or(f64::NAN);
    stage("copy + volume", &mut stages);
    let t = Instant::now();
    let opts = DeformOptions { tolerance: tol, faces: None };
    let jam = &req["jamnut"];
    let res: Result<(Brep, &'static str), String> = if jam.is_object() {
        info_map = "jamnut's ops";
        jamnut_deform(&mut k, name, build, jam, tol).map(|b| (b, "jamnut's ops + certified"))
    } else if exact.is_object() {
        let pr = &exact["profile"];
        let prof = Profile::from_sliders(
            pr["start"].as_f64().unwrap_or(0.0),
            pr["end"].as_f64().unwrap_or(0.0),
            pr["pos"].as_f64().unwrap_or(0.5),
        );
        let ops: Vec<(String, usize, f64)> = exact["ops"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| Some((o[0].as_str()?.to_string(), o[1].as_u64()? as usize, o[2].as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        // `frame`: the range (`lo`..`hi`) and the axis lines' point `c`; the body's box by default.
        let fr = &exact["frame"];
        let v3 = |key: &str, d: [f64; 3]| -> [f64; 3] {
            match fr[key].as_array() {
                Some(a) if a.len() == 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(d[i])),
                _ => d,
            }
        };
        let centre = [0, 1, 2].map(|i| 0.5 * (box_min[i] + box_max[i]));
        let proc = ProcMap::with_range((box_min, box_max), v3("lo", box_min), v3("hi", box_max), v3("c", centre), prof, &ops).map_err(e)?;
        // Held past the ends, the map creases at the range's planes: split the faces there.
        let (blo, bhi) = with_body(name, build, |b| b.bounds().map_err(e))?;
        let size = (0..3).map(|a| bhi[a] - blo[a]).fold(1.0, f64::max);
        let planes = proc.crease_planes(blo, bhi, 1e-6 * size);
        let cut_src = if planes.is_empty() || proc.is_identity() {
            None
        } else if !proc.pieced() {
            return Ok(json!({ "info": { "status": "refused", "map": "exact", "error": "this chain cannot be held past a shortened range: a later step's axis is moved by an earlier step (bend, then twist about the bend's spine); keep the range over the whole body for it" }, "mesh": Value::Null }));
        } else {
            let cut = split_at_planes(name, build, &planes, blo, bhi)?;
            info_split = planes.len();
            let copied = solidcore::topology::brep::p3::brep_copy(&mut k, &cut.kernel()).map_err(e)?;
            Some(copied)
        };
        let src_exact = cut_src.as_ref().unwrap_or(&src);
        let size = lattice.bounds().iter().map(|b| b.1 - b.0).fold(0.0, f64::max);
        let identity_lattice = lattice.max_disp() <= 1e-9 * size;
        info_map = if proc.is_identity() { "lattice" } else if identity_lattice { "exact" } else { "exact, then lattice" };
        if proc.is_identity() {
            lattice_deform(&mut k, &src, &lattice, &opts)
        } else {
            // Folds matter only where the body is: its own box, a hair wider (the cage's padded
            // box refused bends whose fold lay in the padding, outside the body).
            let hair = 1e-3 * size.max(1e-3);
            let region: Box3 = std::array::from_fn(|a| (blo[a] - hair, bhi[a] + hair));
            let map = ExactThenLattice { proc, lattice: (!identity_lattice).then_some(lattice) };
            exact_deform(&mut k, src_exact, &map, region, &opts).map(|b| (b, Route::Refit))
        }
        .map(route_name)
        .map_err(e)
    } else {
        lattice_deform(&mut k, &src, &lattice, &opts).map(route_name).map_err(e)
    };
    let ms = t.elapsed().as_millis() as u64;
    stage("deform", &mut stages);
    let mut info = json!({ "tolerance": tol, "ms": ms, "volumeBefore": round(vol0), "facesBefore": surface_kinds(&src), "map": info_map });
    if info_split > 0 {
        info["splitAt"] = json!(info_split);
    }
    let mesh = match res {
        Err(x) => {
            info["status"] = json!("refused");
            info["error"] = json!(x);
            Value::Null
        }
        Ok((mut out, route)) => {
            info["status"] = json!("ok");
            info["route"] = json!(route);
            info["volumeAfter"] = json!(round(brep_volume_default(&k, &mut out, 1e-6).unwrap_or(f64::NAN)));
            stage("volume after", &mut stages);
            info["facesAfter"] = surface_kinds(&out);
            info["maxEdgeTolerance"] = json!(out
                .edge_list()
                .iter()
                .filter_map(|&ed| topo_edge::tolerance(&out, ed).ok())
                .fold(0.0, f64::max));
            stage("edge tol", &mut stages);
            info["valid"] = json!(match check_brep(&mut k, &mut out, CheckLevel::Level0) {
                Ok(c) => {
                    let mut tally = std::collections::BTreeMap::<String, usize>::new();
                    for r in c.failures() {
                        if std::env::var_os("SC_IMPORT_DIAG").is_some() {
                            eprintln!("deform assert report: {r:?}");
                        }
                        let what = format!("{}: {}{}", r.owner_type_string.unwrap_or("body"), r.name, r.message.as_deref().map(|m| format!(" ({m})")).unwrap_or_default());
                        *tally.entry(what).or_default() += 1;
                    }
                    let problems: Vec<String> = tally.into_iter().map(|(w, n)| if n > 1 { format!("{w} ×{n}") } else { w }).collect();
                    if !problems.is_empty() {
                        eprintln!("deform {name}: result fails {problems:?}");
                    }
                    info["problems"] = json!(problems);
                    c.assert_valid == Some(true)
                }
                Err(_) => false,
            });
            stage("check", &mut stages);
            info["outward"] = json!(matches!(valid_and_outward_failure(&mut k, &mut out), Ok(None)));
            stage("outward", &mut stages);
            let body = Body::from_kernel(out);
            let mesh = mesh_of(&body);
            info["resultId"] = json!(keep_result(name, body));
            match mesh {
                Ok(m) => mesh_json(&m),
                Err(x) => {
                    info["meshError"] = json!(x);
                    Value::Null
                }
            }
        }
    };
    stage("mesh", &mut stages);
    eprintln!("deform {name} tol {tol:e} counts {nx}×{ny}×{nz}: {} in {ms} ms (request {} ms: {stages:?})", info["status"], t_all.elapsed().as_millis());
    Ok(json!({ "info": info, "mesh": mesh }))
}

/// The body `name` with its faces split by the planes `(axis, coordinate)` (each square to its
/// axis), for a map that creases there.
fn split_at_planes(name: &str, build: Builder, planes: &[(usize, f64)], lo: [f64; 3], hi: [f64; 3]) -> Result<Body, String> {
    use solidcore_ops::split::{split_faces, Tool};
    use solidcore_record::brep::Surface as RecordSurface;
    let rec = with_body(name, build, |b| b.to_record().map(|(r, _)| r).map_err(e))?;
    let (body, order) = Body::from_record(&rec, true).map_err(e)?;
    let reach = (0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f64>().sqrt();
    let half = 2.0 * reach + 1.0;
    let unit = |a: usize| -> [f64; 3] { std::array::from_fn(|i| if i == a { 1.0 } else { 0.0 }) };
    let tools: Vec<Tool> = planes
        .iter()
        .map(|&(a, z)| {
            let mut origin: [f64; 3] = std::array::from_fn(|i| 0.5 * (lo[i] + hi[i]));
            origin[a] = z;
            Tool {
                surface: RecordSurface::Plane { origin, u_axis: unit((a + 1) % 3), v_axis: unit((a + 2) % 3) },
                domain: [[-half, half], [-half, half]],
            }
        })
        .collect();
    let faces: Vec<usize> = (0..rec.faces.len()).collect();
    match split_faces(&body, &order, &faces, &tools).map_err(|x| format!("splitting at the range's ends: {}", e(x)))? {
        Some((split, _)) => Ok(split),
        None => Ok(body),
    }
}

fn route_name((b, r): (Brep, Route)) -> (Brep, &'static str) {
    (b, match r {
        Route::Affine => "affine (exact transform)",
        Route::Refit => "refit + certified",
    })
}

// ---- jamnut's operations: Twist Body, Taper Body, Bend Body ------------------------------------

/// `body` run through jamnut's operations (`solidcore_ops::{twist, taper, bend}`) in the order
/// given, each as his SolidCraft feature calls it: `jam.ops` is a list of
/// - `{kind: "twist", axis, origin, start, length, angle (deg), cont: [g0|g1|g2; 2], formula}`
/// - `{kind: "taper", axis, origin, start, length, scale, direction (or null), cont, formula}`
/// - `{kind: "bend", axis, origin, neutralNormal, neutralPoint}`: the axis line through `origin`
///   along `axis`, and the neutral plane through `neutralPoint` square to `neutralNormal`.
///
/// For twist and taper the operation starts at `origin + start·axis`. A non-empty `formula` (in
/// `u`, 0 at the start, 1 at the end) sets aside `cont`, as in his feature.
fn jamnut_deform(k: &mut Kernel, name: &str, build: Builder, jam: &Value, tol: f64) -> Result<Brep, String> {
    use solidcore_ops::body::Contract;
    let ops = jam["ops"].as_array().ok_or("jamnut: missing ops")?;
    if ops.is_empty() {
        return Err("jamnut: no operation switched on".into());
    }
    let mut rec = with_body(name, build, |b| b.to_record().map(|(r, _)| r).map_err(e))?;
    for o in ops {
        let v3 = |key: &str| -> Result<[f64; 3], String> {
            let a = o[key].as_array().filter(|a| a.len() == 3).ok_or(format!("jamnut: bad {key}"))?;
            Ok([0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)))
        };
        let num = |key: &str| o[key].as_f64().ok_or(format!("jamnut: bad {key}"));
        let kind = o["kind"].as_str().unwrap_or("");
        let profile = || -> Result<Law, String> {
            match o["formula"].as_str().map(str::trim).filter(|f| !f.is_empty()) {
                Some(f) => law_of(f).map_err(|m| format!("{kind}: the formula `{f}`: {m}")),
                None => {
                    let c = |i: usize| match o["cont"][i].as_str() {
                        Some("g1") => Continuity::Tangent,
                        Some("g2") => Continuity::Curvature,
                        _ => Continuity::Position,
                    };
                    Ok(Law::eased(c(0), c(1)))
                }
            }
        };
        let start_point = || -> Result<[f64; 3], String> {
            let (ax, org, s) = (unit3(v3("axis")?).ok_or("jamnut: zero axis")?, v3("origin")?, num("start")?);
            Ok([0, 1, 2].map(|i| org[i] + s * ax[i]))
        };
        rec = match kind {
            "twist" => {
                use solidcore_ops::twist::{twist_body, TwistOptions};
                let opts = TwistOptions {
                    origin: start_point()?,
                    axis: v3("axis")?,
                    length: num("length")?,
                    angle: num("angle")?.to_radians(),
                    profile: profile()?,
                    tolerance: tol,
                };
                twist_body(&rec, &opts, Contract::Proved).map_err(|x| format!("twist: {}", e(x)))?
            }
            "taper" => {
                use solidcore_ops::taper::{taper_body, TaperOptions};
                let direction = if o["direction"].is_array() { Some(v3("direction")?) } else { None };
                let opts = TaperOptions {
                    origin: start_point()?,
                    axis: v3("axis")?,
                    direction,
                    length: num("length")?,
                    scale: num("scale")?,
                    profile: profile()?,
                    tolerance: tol,
                };
                taper_body(&rec, &opts, Contract::Proved).map_err(|x| format!("taper: {}", e(x)))?
            }
            "bend" => {
                use solidcore_ops::bend::{bend_body, BendOptions, Neutral};
                let neutral = Neutral::Plane { origin: v3("neutralPoint")?, normal: v3("neutralNormal")? };
                let opts = BendOptions::round_axis(v3("origin")?, v3("axis")?, neutral, tol).map_err(|x| format!("bend: {}", e(x)))?;
                bend_body(&rec, &opts, Contract::Proved).map_err(|x| format!("bend: {}", e(x)))?
            }
            other => return Err(format!("jamnut: unknown operation `{other}`")),
        };
    }
    let (body, _) = Body::from_record(&rec, true).map_err(e)?;
    let out = solidcore::topology::brep::p3::brep_copy(k, &body.kernel()).map_err(e);
    out
}

fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (l.is_finite() && l > 1e-12).then(|| v.map(|c| c / l))
}

/// A profile formula in `u` as a [`Law`], read as jamnut's Twist and Taper features read theirs
/// (`expr::twist_law` in his app), without parameters or units: numbers, `u`, `pi`, `+ - * / ^`,
/// brackets, and the smooth functions `sin cos tan` (of degrees, as a bare number is there),
/// `exp ln log10 sqrt sinh cosh tanh atan asinh` and `pow(a, b)`. `atan` gives radians.
fn law_of(s: &str) -> Result<Law, String> {
    #[derive(Clone, Debug, PartialEq)]
    enum T {
        Num(f64),
        Id(String),
        Op(char),
    }
    let mut toks = Vec::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let j = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.' || ((cs[i] == 'e' || cs[i] == 'E') && i + 1 < cs.len() && (cs[i + 1].is_ascii_digit() || cs[i + 1] == '-' || cs[i + 1] == '+')) || ((cs[i] == '-' || cs[i] == '+') && i > j && (cs[i - 1] == 'e' || cs[i - 1] == 'E'))) {
                i += 1;
            }
            let t: String = cs[j..i].iter().collect();
            toks.push(T::Num(t.parse().map_err(|_| format!("bad number `{t}`"))?));
        } else if c.is_alphabetic() || c == '_' {
            let j = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            toks.push(T::Id(cs[j..i].iter().collect()));
        } else if "+-*/^(),".contains(c) {
            toks.push(T::Op(c));
            i += 1;
        } else {
            return Err(format!("unexpected `{c}`"));
        }
    }
    struct P {
        t: Vec<T>,
        i: usize,
    }
    impl P {
        fn peek(&self) -> Option<&T> {
            self.t.get(self.i)
        }
        fn eat(&mut self, c: char) -> bool {
            if self.peek() == Some(&T::Op(c)) {
                self.i += 1;
                true
            } else {
                false
            }
        }
        fn expr(&mut self) -> Result<Law, String> {
            let mut a = self.term()?;
            loop {
                if self.eat('+') {
                    a = a.plus(self.term()?);
                } else if self.eat('-') {
                    a = a.minus(self.term()?);
                } else {
                    return Ok(a);
                }
            }
        }
        fn term(&mut self) -> Result<Law, String> {
            let mut a = self.unary()?;
            loop {
                if self.eat('*') {
                    a = a.times(self.unary()?);
                } else if self.eat('/') {
                    a = a.over(self.unary()?);
                } else {
                    return Ok(a);
                }
            }
        }
        fn unary(&mut self) -> Result<Law, String> {
            if self.eat('-') {
                return Ok(self.unary()?.negated());
            }
            if self.eat('+') {
                return self.unary();
            }
            let a = self.atom()?;
            if self.eat('^') {
                let b = self.unary()?;
                return power(a, b);
            }
            Ok(a)
        }
        fn atom(&mut self) -> Result<Law, String> {
            match self.peek().cloned() {
                Some(T::Num(x)) => {
                    self.i += 1;
                    Ok(Law::constant(x))
                }
                Some(T::Op('(')) => {
                    self.i += 1;
                    let a = self.expr()?;
                    if !self.eat(')') {
                        return Err("missing `)`".into());
                    }
                    Ok(a)
                }
                Some(T::Id(id)) => {
                    self.i += 1;
                    match id.as_str() {
                        "u" => return Ok(Law::var()),
                        "pi" | "PI" => return Ok(Law::constant(std::f64::consts::PI)),
                        _ => {}
                    }
                    if !self.eat('(') {
                        return Err(format!("unknown name `{id}` (only `u`, `pi` and functions)"));
                    }
                    let a = self.expr()?;
                    let b = if self.eat(',') { Some(self.expr()?) } else { None };
                    if !self.eat(')') {
                        return Err("missing `)`".into());
                    }
                    let deg = |a: Law| a.times(Law::constant(std::f64::consts::PI / 180.0));
                    let r = match (id.as_str(), b) {
                        ("pow", Some(b)) => return power(a, b),
                        ("sin" | "cos" | "tan", None) => deg(a).apply(&id),
                        ("log10", None) => Some(a.apply("ln").expect("ln").over(Law::constant(std::f64::consts::LN_10))),
                        ("exp" | "ln" | "sqrt" | "sinh" | "cosh" | "tanh" | "atan" | "asinh", None) => a.apply(&id),
                        _ => None,
                    };
                    r.ok_or(format!("unknown function `{id}`"))
                }
                other => Err(format!("unexpected {}", other.map_or("end".to_string(), |t| format!("{t:?}")))),
            }
        }
    }
    fn power(a: Law, b: Law) -> Result<Law, String> {
        let at = |u: f64| b.value(u).unwrap_or(f64::NAN);
        let c = at(0.0);
        if !(c.is_finite() && at(0.37) == c && at(1.0) == c) {
            return Err("an exponent must be a number".into());
        }
        Ok(if c.fract() == 0.0 && c.abs() < 64.0 { a.powi(c as i32) } else { a.powf(c) })
    }
    let mut p = P { t: toks, i: 0 };
    let law = p.expr()?;
    if p.i < p.t.len() {
        return Err("unexpected input after the formula".into());
    }
    if !law.is_shallow() {
        return Err("nested too deeply".into());
    }
    if let Some(u) = law.first_rough(0.0, 1.0) {
        return Err(format!("not defined or not smooth near u = {u:.3}: from u = 0 to 1 it needs a value and three derivatives"));
    }
    Ok(law)
}

// ---- STEP import, STEP / STL export ----------------------------------------------------------------

/// Certified results kept for export: id, source body name, body. The last few only.
static RESULTS: std::sync::Mutex<Vec<(u64, String, Body)>> = std::sync::Mutex::new(Vec::new());
static NEXT_RESULT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
const KEEP_RESULTS: usize = 16;

fn keep_result(name: &str, body: Body) -> u64 {
    let id = NEXT_RESULT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut g) = RESULTS.lock() {
        g.push((id, name.to_string(), body));
        let n = g.len();
        if n > KEEP_RESULTS {
            g.drain(..n - KEEP_RESULTS);
        }
    }
    id
}

/// The pcurves of a STEP face's edge uses. solidcore's record routine makes the exact ones
/// (`exact_pcurves`) and fits none: SolidCraft has its SMLib wrapper make the rest. Here a use with
/// no closed form (a spline edge on a spline surface) gets a polyline in (u, v) through its edge's
/// points projected onto the surface, doubled until each span's middle lifts within half the
/// tolerance of the edge; then `pcurves_within` closes the loops as usual.
struct KernelTrims;

/// Most samples of one fitted pcurve: 3 control points a span, and the schema takes 4096.
const MAX_FIT_SAMPLES: usize = 1365;

/// A pcurve for an edge with no closed form on `surface`: the edge sampled at `n` evenly spaced
/// parameters, each point projected onto the surface, and joined by cubic Hermite pieces whose
/// end tangents are the projected edge's own (a B-spline of triple interior knots, C1 across
/// them). `n` doubles until every piece's middle lifts within half `tol` of where the edge's own
/// point projects (an exported edge may lie off its face by up to its tolerance: that gap is the
/// edge's, not the pcurve's). Where the tangents misbehave (a fillet net collapsing at a corner),
/// a polyline through the same points is tried.
fn fit_pcurve(
    surface: &solidcore_record::brep::Surface,
    curve: &solidcore_record::brep::Curve,
    interval: [f64; 2],
    tol: f64,
) -> Result<solidcore_record::brep::Curve2, String> {
    fit_pcurve_with(surface, curve, interval, tol, true).or_else(|a| fit_pcurve_with(surface, curve, interval, tol, false).map_err(|b| format!("{a}; as a polyline: {b}")))
}

fn fit_pcurve_with(
    surface: &solidcore_record::brep::Surface,
    curve: &solidcore_record::brep::Curve,
    [t0, t1]: [f64; 2],
    tol: f64,
    cubic: bool,
) -> Result<solidcore_record::brep::Curve2, String> {
    use solidcore::eval::{CurveEval, SurfaceEval};
    let s = SurfaceEval::new(&solidcore_convert::surface(surface).map_err(e)?).map_err(e)?;
    let c = CurveEval::new(&solidcore_convert::curve(curve).map_err(e)?).map_err(e)?;
    let accept = (20.0 * tol).max(1e-4);
    let proj = |t: f64, near: Option<[f64; 2]>| -> Result<[f64; 2], String> {
        let p = c.point(t).ok_or("edge point")?;
        s.project(p, near, accept).ok_or_else(|| format!("edge point {p:?} is off its face's surface"))
    };
    // How far the lift of `m` is from the edge at `t`, beyond the edge's own distance from the
    // surface there.
    let excess = |m: [f64; 2], t: f64, near: [f64; 2]| -> Result<f64, String> {
        let b = c.point(t).ok_or("edge point")?;
        let own = s.point(proj(t, Some(near))?).ok_or("surface point")?;
        Ok((s.point(m).ok_or("surface point")? - b).length() - (own - b).length())
    };
    let max_n = if cubic { MAX_FIT_SAMPLES } else { 4097 };
    let mut n = 9;
    loop {
        let h = (t1 - t0) / (n - 1) as f64;
        let ts: Vec<f64> = (0..n).map(|i| if i + 1 == n { t1 } else { t0 + h * i as f64 }).collect();
        let mut uv: Vec<[f64; 2]> = Vec::with_capacity(n);
        for &t in &ts {
            uv.push(proj(t, uv.last().copied())?);
        }
        // At a pole (a side of the net collapsed to a point) the parameter along the collapsed
        // side is undefined and the projection returns any value: take it from the nearest sample
        // where it is defined, so the pcurve runs straight into the pole.
        let pole = |q: [f64; 2], a: usize| -> bool {
            let (Some(p), mut q2) = (s.point(q), q) else { return false };
            q2[a] += if q[a] > 0.5 { -0.05 } else { 0.05 };
            s.point(q2).is_some_and(|p2| (p2 - p).length() < 1e-9)
        };
        let mut at_pole: Vec<bool> = vec![false; n];
        for a in 0..2 {
            let flags: Vec<bool> = uv.iter().map(|&q| pole(q, a)).collect();
            if flags.iter().all(|&f| f) {
                continue;
            }
            for i in 0..n {
                if flags[i] {
                    at_pole[i] = true;
                    let near = (1..n).find_map(|d| {
                        [i.checked_sub(d), Some(i + d)].into_iter().flatten().find(|&j| j < n && !flags[j])
                    });
                    if let Some(j) = near {
                        uv[i][a] = uv[j][a];
                    }
                }
            }
        }
        if !cubic {
            let mut worst = 0.0f64;
            for i in 0..n - 1 {
                let m = [0.5 * (uv[i][0] + uv[i + 1][0]), 0.5 * (uv[i][1] + uv[i + 1][1])];
                worst = worst.max(excess(m, 0.5 * (ts[i] + ts[i + 1]), m)?);
            }
            if worst <= 0.5 * tol {
                let mut knots = vec![t0];
                knots.extend(&ts);
                knots.push(t1);
                return Ok(solidcore_record::brep::Curve2::Spline { knots, points: uv });
            }
            if 2 * n - 1 > max_n {
                return Err(format!("no pcurve within {tol:e} mm in {n} samples (off by {worst:e})"));
            }
            n = 2 * n - 1;
            continue;
        }
        // d(uv)/dt at each sample, from projections a small step either side (one-sided at the ends).
        let d = 1e-3 * h;
        let mut dv: Vec<[f64; 2]> = Vec::with_capacity(n);
        for (i, &t) in ts.iter().enumerate() {
            let (a, b) = (if i == 0 { t } else { t - d }, if i + 1 == n { t } else { t + d });
            let (pa, pb) = (proj(a, Some(uv[i]))?, proj(b, Some(uv[i]))?);
            dv.push([(pb[0] - pa[0]) / (b - a), (pb[1] - pa[1]) / (b - a)]);
        }
        // A pole's tangent: the chord to its neighbour (its own projections are arbitrary there).
        for i in 0..n {
            if at_pole[i] {
                let (a, b) = if i + 1 < n { (i, i + 1) } else { (i - 1, i) };
                let hh = ts[b] - ts[a];
                dv[i] = [(uv[b][0] - uv[a][0]) / hh, (uv[b][1] - uv[a][1]) / hh];
            }
        }
        let mut points = vec![uv[0]];
        let mut worst = 0.0f64;
        for i in 0..n - 1 {
            let hi = ts[i + 1] - ts[i];
            let p1 = [uv[i][0] + hi / 3.0 * dv[i][0], uv[i][1] + hi / 3.0 * dv[i][1]];
            let p2 = [uv[i + 1][0] - hi / 3.0 * dv[i + 1][0], uv[i + 1][1] - hi / 3.0 * dv[i + 1][1]];
            points.extend([p1, p2, uv[i + 1]]);
            let m = [
                (uv[i][0] + 3.0 * p1[0] + 3.0 * p2[0] + uv[i + 1][0]) / 8.0,
                (uv[i][1] + 3.0 * p1[1] + 3.0 * p2[1] + uv[i + 1][1]) / 8.0,
            ];
            worst = worst.max(excess(m, 0.5 * (ts[i] + ts[i + 1]), m)?);
        }
        if worst <= 0.5 * tol {
            let mut knots = vec![t0; 4];
            for &t in &ts[1..n - 1] {
                knots.extend([t; 3]);
            }
            knots.extend([t1; 4]);
            return Ok(solidcore_record::brep::Curve2::Spline { knots, points });
        }
        if 2 * n - 1 > max_n {
            return Err(format!("no pcurve within {tol:e} mm in {n} samples (off by {worst:e})"));
        }
        n = 2 * n - 1;
    }
}

impl solidcore_ops::pcurve::Trims for KernelTrims {
    fn trims(&self, f: &solidcore_ops::pcurve::TrimFace<'_>) -> Result<Vec<Vec<solidcore_record::brep::Curve2>>, String> {
        let surface = f.nurbs.unwrap_or(f.surface);
        // Exact pcurves where they exist, fitted ones for the rest.
        let bare = |given: &dyn Fn(usize, usize) -> Option<solidcore_record::brep::Curve2>| -> Vec<Vec<(u32, bool, Option<solidcore_record::brep::Curve2>)>> {
            f.loops
                .iter()
                .enumerate()
                .map(|(li, l)| l.iter().enumerate().map(|(ui, u)| (u.edge, u.forward, u.pcurve.clone().or_else(|| given(li, ui)))).collect())
                .collect()
        };
        let uses = |list: &[Vec<(u32, bool, Option<solidcore_record::brep::Curve2>)>]| -> Result<Vec<Vec<solidcore_record::brep::Curve2>>, String> {
            let loops = list
                .iter()
                .map(|l| {
                    l.iter()
                        .map(|(edge, forward, pc)| {
                            let ed = f.edges.get(*edge as usize).ok_or("use of a missing edge")?;
                            Ok(solidcore_ops::pcurve::EdgeUse {
                                edge: *edge,
                                curve: ed.nurbs.unwrap_or(ed.curve),
                                interval: ed.interval,
                                forward: *forward,
                                tolerance: ed.tolerance,
                                given: pc.as_ref(),
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()
                })
                .collect::<Result<Vec<_>, String>>()?;
            solidcore_ops::pcurve::pcurves_within(surface, &loops, f.tolerance, Some(f.domain)).map_err(e)
        };
        let first = bare(&|_, _| None);
        let loops0 = first
            .iter()
            .map(|l| {
                l.iter()
                    .map(|(edge, forward, pc)| {
                        let ed = f.edges.get(*edge as usize).ok_or("use of a missing edge")?;
                        Ok(solidcore_ops::pcurve::EdgeUse {
                            edge: *edge,
                            curve: ed.nurbs.unwrap_or(ed.curve),
                            interval: ed.interval,
                            forward: *forward,
                            tolerance: ed.tolerance,
                            given: pc.as_ref(),
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()
            })
            .collect::<Result<Vec<_>, String>>()?;
        let exact = solidcore_ops::pcurve::exact_pcurves(surface, &loops0, f.tolerance, Some(f.domain)).map_err(e)?;
        let mut fitted: Vec<Vec<Option<solidcore_record::brep::Curve2>>> = Vec::with_capacity(exact.len());
        for (li, l) in exact.into_iter().enumerate() {
            let mut out = Vec::with_capacity(l.len());
            for (ui, pc) in l.into_iter().enumerate() {
                out.push(match pc {
                    Some(pc) => Some(pc),
                    None => {
                        let u = &f.loops[li][ui];
                        let ed = f.edges.get(u.edge as usize).ok_or("use of a missing edge")?;
                        Some(fit_pcurve(surface, ed.nurbs.unwrap_or(ed.curve), ed.interval, f.tolerance.max(ed.tolerance))?)
                    }
                });
            }
            fitted.push(out);
        }
        uses(&bare(&|li, ui| fitted.get(li).and_then(|l| l.get(ui)).cloned().flatten()))
    }
}

/// Clamps a B-spline (knots, control rows of any dimension, homogeneous for a rational one) to
/// `range`, or to its own domain `[knots[p], knots[n]]`, by knot insertion: both ends get knots of
/// multiplicity exactly degree + 1 and the knots and points outside are dropped. The curve is
/// unchanged over the range. End knots repeated more than degree + 1 times are reduced (their
/// extra basis function is zero over the whole domain). Returns whether anything changed.
///
/// Why: some exporters (Fusion 360) write unclamped splines, and the kernel's validity check wants
/// exactly degree + 1 end knots. And where an edge starts on an existing knot of its pcurve (a
/// quarter-arc joint), the kernel's own cut of the pcurve to the edge's interval adds a full set
/// of knots on top of the ones there (seen: 5 at the start of a quadratic); a pcurve already cut
/// to the interval leaves it nothing to insert.
fn clamp_spline<const D: usize>(knots: &mut Vec<f64>, pts: &mut Vec<[f64; D]>, range: Option<[f64; 2]>) -> bool {
    if pts.is_empty() || knots.len() <= pts.len() {
        return false;
    }
    let p = knots.len() - pts.len() - 1;
    if p == 0 || pts.len() <= p {
        return false;
    }
    let mut changed = false;
    while pts.len() > p + 1 && knots[p + 1] == knots[0] {
        knots.remove(0);
        pts.remove(0);
        changed = true;
    }
    while pts.len() > p + 1 && knots[knots.len() - p - 2] == knots[knots.len() - 1] {
        knots.pop();
        pts.pop();
        changed = true;
    }
    let n = pts.len();
    let (d0, d1) = (knots[p], knots[n]);
    let [lo, hi] = range.map_or([d0, d1], |[a, b]| [a.max(d0), b.min(d1)]);
    if !(lo < hi) {
        return changed;
    }
    let is_clamped_at = |k: &[f64], a: f64, b: f64| k[..=p].iter().all(|&x| x == a) && k[k.len() - p - 1..].iter().all(|&x| x == b);
    if is_clamped_at(knots, lo, hi) {
        return changed;
    }
    // Insert `a` until it has multiplicity p + 1, then drop the knots and points before it.
    fn clamp_start<const D: usize>(knots: &mut Vec<f64>, pts: &mut Vec<[f64; D]>, p: usize, a: f64) {
        loop {
            let s = knots.iter().filter(|&&x| x == a).count();
            if s >= p + 1 {
                break;
            }
            // Span k: knots[k] <= a < knots[k + 1] (the last of equal knots).
            let Some(k) = knots.iter().rposition(|&x| x <= a) else { return };
            let mut q = Vec::with_capacity(pts.len() + 1);
            for i in 0..=pts.len() {
                let v = if i + p <= k {
                    pts[i]
                } else if i + s > k {
                    pts[i - 1]
                } else {
                    let den = knots[i + p] - knots[i];
                    let al = if den > 0.0 { (a - knots[i]) / den } else { 0.0 };
                    std::array::from_fn(|d| al * pts[i][d] + (1.0 - al) * pts[i - 1][d])
                };
                q.push(v);
            }
            knots.insert(k + 1, a);
            *pts = q;
        }
        let f = knots.iter().position(|&x| x == a).unwrap_or(0);
        knots.drain(..f);
        pts.drain(..f);
    }
    clamp_start(knots, pts, p, lo);
    // The end, as the start of the reversed curve.
    let mut rk: Vec<f64> = knots.iter().rev().map(|x| -x).collect();
    let mut rp: Vec<[f64; D]> = pts.iter().rev().copied().collect();
    clamp_start(&mut rk, &mut rp, p, -hi);
    *knots = rk.iter().rev().map(|x| -x).collect();
    *pts = rp.into_iter().rev().collect();
    true
}

/// Clamps every spline of a record: edge curves and their NURBS forms to their own domains, each
/// use's pcurve to its edge's interval.
fn clamp_record(b: &mut solidcore_record::brep::Brep) -> usize {
    use solidcore_record::brep::{Curve, Curve2, Loop};
    let curve = |c: &mut Curve| match c {
        Curve::Spline { knots, points } => clamp_spline(knots, points, None),
        Curve::RationalSpline { knots, homogeneous } => clamp_spline(knots, homogeneous, None),
        _ => false,
    };
    let mut n = 0;
    // An edge end a rounding error off a knot of its curve (seen: 3.9999999999976 beside a circle's
    // quarter-arc joint at 4): snapped onto the knot, and its pcurves' ends with it. Else the kernel,
    // cutting a pcurve there, takes the new knot for the one beside it and repeats it too often.
    let mut snapped: Vec<Option<([f64; 2], [f64; 2])>> = vec![None; b.edges.len()];
    for (i, ed) in b.edges.iter_mut().enumerate() {
        let ks: Vec<f64> = match ed.nurbs.as_ref().unwrap_or(&ed.curve) {
            Curve::Spline { knots, .. } | Curve::RationalSpline { knots, .. } => knots.clone(),
            _ => continue,
        };
        let old = ed.interval;
        let mut new = old;
        for t in &mut new {
            let near = 1e-9 * t.abs().max(1.0);
            if let Some(&k) = ks.iter().find(|&&k| k != *t && (k - *t).abs() < near) {
                *t = k;
            }
        }
        if new != old && new[0] < new[1] {
            ed.interval = new;
            snapped[i] = Some((old, new));
            n += 1;
        }
    }
    for ed in &mut b.edges {
        n += usize::from(curve(&mut ed.curve));
        if let Some(c) = ed.nurbs.as_mut() {
            n += usize::from(curve(c));
        }
    }
    let intervals: Vec<[f64; 2]> = b.edges.iter().map(|e| e.interval).collect();
    for f in &mut b.faces {
        for l in &mut f.loops {
            if let Loop::Edges { edges } = l {
                for u in edges {
                    if let Some(Some((old, new))) = snapped.get(u.edge as usize) {
                        let ks = match &mut u.pcurve {
                            Curve2::Spline { knots, .. } | Curve2::RationalSpline { knots, .. } => knots,
                        };
                        for k in ks.iter_mut() {
                            for e in 0..2 {
                                if *k == old[e] {
                                    *k = new[e];
                                }
                            }
                        }
                    }
                    let range = intervals.get(u.edge as usize).copied();
                    n += usize::from(match &mut u.pcurve {
                        Curve2::Spline { knots, points } => clamp_spline(knots, points, range),
                        Curve2::RationalSpline { knots, homogeneous } => clamp_spline(knots, homogeneous, range),
                    });
                }
            }
        }
    }
    n
}

/// Diagnostic (`SC_IMPORT_DIAG`): every kernel B-spline curve of `b`, edge or trim, whose end
/// knots are not repeated exactly degree + 1 times.
fn unclamped_report(b: &Brep) {
    use solidcore::curve::curve::p2::CurveKind;
    let check = |what: String, c: &solidcore::curve::curve::Curve| {
        if let CurveKind::BSpline(s) = c.clone().into_kind() {
            if let (Ok(d), Ok((k, m))) = (s.degree(), s.knots(None)) {
                if m.first() != Some(&(d + 1)) || m.last() != Some(&(d + 1)) {
                    let show = |v: &[f64]| v.iter().take(6).map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(",");
                    eprintln!("unclamped {what}: degree {d} knots [{}…] mults {:?}…{:?} ({} knots)", show(&k), &m[..m.len().min(4)], &m[m.len().saturating_sub(3)..], k.len());
                }
            }
        }
    };
    for (i, &ed) in b.edge_list().iter().enumerate() {
        if let Ok(Some(c)) = topo_edge::curve(b, ed) {
            check(format!("edge {i} (3D)"), c);
        }
    }
    if let Ok(uses) = solidcore::topology::brep::p2::edgeuses(b, None) {
        for (j, &u) in uses.iter().enumerate() {
            if let Ok((Some(c), _)) = solidcore::topology::edgeuse::p1::uv_trim_curve(b, u) {
                check(format!("edge use {j} (UV trim)"), c);
            }
        }
    }
}

/// Lattice points per axis for a box: the longest side gets 11, the others in proportion,
/// never fewer than degree + 1 (a thin slab: 4 through its thickness).
fn counts_for(min: [f64; 3], max: [f64; 3]) -> [usize; 3] {
    let ext = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let long = ext.iter().copied().fold(0.0, f64::max).max(1e-9);
    ext.map(|x| ((4.0 + 7.0 * x / long).round() as usize).clamp(DEGREE + 1, 11))
}

fn api_import(req: &Value) -> Result<Value, String> {
    let text = req["text"].as_str().ok_or("missing text")?;
    let file = req["name"].as_str().unwrap_or("import");
    let stem = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = stem.rsplit_once('.').map_or(stem, |(a, _)| a).to_string();
    let t = Instant::now();
    let ex = solidcore_step::p21::parse(text).map_err(|x| format!("not a STEP file: {}", e(x)))?;
    let solids = solidcore_step::topology::read_solids_with(&ex, &KernelTrims);
    let mut failures: Vec<String> = solids.failures.iter().map(|f| format!("solid #{}: {}", f.item, f.message)).collect();
    let many = solids.solids.len() > 1;
    let mut added = Vec::new();
    for (n, s) in solids.solids.iter().enumerate() {
        let label = if many { format!("⇪ {stem} #{}", n + 1) } else { format!("⇪ {stem}") };
        let mut record = s.brep.clone();
        let clamped = clamp_record(&mut record);
        let (mut body, order) = match Body::from_record(&record, std::env::var_os("SC_IMPORT_TRUSTED").is_some()) {
            Ok(bo) => bo,
            Err(x) => {
                failures.push(format!("{label}: {}", e(x)));
                continue;
            }
        };
        // Tight curvature warnings on curves ("Bad CurveCusp", SmBSplineCurve tests 13/14): the
        // kernel heal SolidCraft's STEP import runs (curves trimmed, split or rebuilt within edge
        // tolerance; kept only when the check strictly improves). Nothing when the check passes.
        let mut healed_note = None;
        match solidcore_ops::heal::heal_curve_cusps(&body, &order) {
            Ok((Some(h), r)) => {
                healed_note = Some(format!(
                    "note: curvature cusps healed ({} trim(s) rebuilt, {} edge(s) trimmed, {} split, {} refit; largest gap {:.1e} mm)",
                    r.healed_trims, r.trimmed_edges, r.split_edges, r.refit_edges, r.largest_gap
                ));
                body = h.body;
            }
            Ok((None, r)) => {
                if r.why_not.is_some() || !r.refused.is_empty() {
                    eprintln!("import {label}: cusp heal not kept: {:?}; refused {:?}", r.why_not, r.refused);
                }
            }
            Err(x) => eprintln!("import {label}: cusp heal failed: {}", e(x)),
        }
        let mesh = match mesh_of(&body) {
            Ok(m) => m,
            Err(x) => {
                failures.push(format!("{label}: display mesh failed: {x}"));
                continue;
            }
        };
        let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &mesh.positions {
            for (a, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                min[a] = min[a].min(v);
                max[a] = max[a].max(v);
            }
        }
        if !min.iter().chain(&max).all(|v| v.is_finite()) {
            failures.push(format!("{label}: empty mesh"));
            continue;
        }
        for a in 0..3 {
            if max[a] - min[a] < 1e-3 {
                min[a] -= 0.5;
                max[a] += 0.5;
            }
        }
        let mut k = Kernel::new(&KernelOptions::default());
        let mut copy = solidcore::topology::brep::p3::brep_copy(&mut k, &body.kernel()).map_err(e)?;
        // Which checks fail, by name, grouped with a count: the kernel's AssertValid reports
        // (owner type, test name, message), then the outward test.
        let mut problems: Vec<String> = Vec::new();
        let valid = match check_brep(&mut k, &mut copy, CheckLevel::Level0) {
            Ok(c) => {
                let mut tally = std::collections::BTreeMap::<String, usize>::new();
                if std::env::var_os("SC_IMPORT_DIAG").is_some() {
                    unclamped_report(&copy);
                }
                for r in c.failures() {
                    if std::env::var_os("SC_IMPORT_DIAG").is_some() {
                        eprintln!("assert report: {r:?}");
                    }
                    let what = format!(
                        "{}: {}{}",
                        r.owner_type_string.unwrap_or("body"),
                        r.name,
                        r.message.as_deref().map(|m| format!(" ({m})")).unwrap_or_default()
                    );
                    *tally.entry(what).or_default() += 1;
                }
                problems.extend(tally.into_iter().map(|(w, n)| if n > 1 { format!("{w} ×{n}") } else { w }));
                if !c.pointers.is_passed() {
                    problems.push("topology pointers inconsistent".into());
                }
                c.assert_valid == Some(true)
            }
            Err(x) => {
                problems.push(format!("validity check failed to run: {}", e(x)));
                false
            }
        };
        let outward = match valid_and_outward_failure(&mut k, &mut copy) {
            Ok(None) => true,
            Ok(Some(t)) => {
                problems.push(format!("solid test: {t:?}"));
                false
            }
            Err(x) => {
                problems.push(format!("solid test failed to run: {}", e(x)));
                false
            }
        };
        let volume = brep_volume_default(&k, &mut copy, 1e-6).unwrap_or(f64::NAN);
        let faces = surface_kinds(&copy);
        // A name not taken yet (importing the same file again adds a second copy).
        let mut name = label.clone();
        let mut i = 2;
        while entry(&name).is_some() {
            name = format!("{label} ({i})");
            i += 1;
        }
        let name: &'static str = Box::leak(name.into_boxed_str());
        let counts = counts_for(min, max);
        BUILT.lock().map_err(|_| "body cache poisoned")?.push((name, body));
        IMPORTED.lock().map_err(|_| "import list poisoned")?.push((name, min, max, counts));
        eprintln!("import {name}: valid {valid} outward {outward} volume {volume:.3} faces {faces}");
        if let Some(n) = healed_note {
            problems.insert(0, n);
        }
        if clamped > 0 {
            problems.insert(0, format!("note: {clamped} spline(s) clamped to their ranges on import (shape unchanged)"));
        }
        for p in &problems {
            eprintln!("import {name}: {p}");
        }
        added.push(json!({ "name": name, "valid": valid, "outward": outward, "problems": problems, "volume": round(volume), "faces": faces,
            "box": { "min": min.map(round), "max": max.map(round) }, "counts": counts }));
    }
    for f in &failures {
        eprintln!("import {file}: {f}");
    }
    Ok(json!({ "added": added, "failures": failures, "ms": t.elapsed().as_millis() as u64 }))
}

/// Drops the imported body `name` from the list and the body cache. Its kept results stay
/// exportable until they age out.
fn api_remove(req: &Value) -> Result<Value, String> {
    let name = req["name"].as_str().ok_or("missing name")?;
    if BODIES.iter().any(|b| b.0 == name) {
        return Err("built-in bodies cannot be removed".into());
    }
    let mut list = IMPORTED.lock().map_err(|_| "import list poisoned")?;
    let before = list.len();
    list.retain(|b| b.0 != name);
    if list.len() == before {
        return Err(format!("no imported body {name}"));
    }
    BUILT.lock().map_err(|_| "body cache poisoned")?.retain(|b| b.0 != name);
    eprintln!("removed {name}");
    Ok(json!({ "removed": name }))
}

/// Binary STL of a triangle mesh (mm, as the body).
fn stl_binary(name: &str, pos: &[solidcore_record::Vec3], tris: &[[u32; 3]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + 50 * tris.len());
    let mut head = format!("lattice-deform {name}").into_bytes();
    head.resize(80, b' ');
    out.extend_from_slice(&head);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        let [a, b, c] = t.map(|i| pos.get(i as usize).copied().unwrap_or_default());
        let (u, v) = ([b.x - a.x, b.y - a.y, b.z - a.z], [c.x - a.x, c.y - a.y, c.z - a.z]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = if l > 0.0 { n.map(|x| x / l) } else { n };
        for q in [n, [a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]] {
            for x in q {
                out.extend_from_slice(&(x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}

/// A file name from a body name: letters, digits and `-` only.
fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "body".into() } else { s }
}

/// `(bytes, content type, file name)` for `GET /api/export`.
fn api_export(query: &str) -> Result<(Vec<u8>, &'static str, String), String> {
    let q: std::collections::HashMap<String, String> = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), percent_decode(v)))
        .collect();
    let format = q.get("format").map_or("step", String::as_str);
    let t = Instant::now();
    let out = if let Some(id) = q.get("result") {
        let id: u64 = id.parse().map_err(|_| "bad result id")?;
        let g = RESULTS.lock().map_err(|_| "results poisoned")?;
        let (_, name, b) = g.iter().find(|r| r.0 == id).ok_or("that result is no longer kept; certify again")?;
        export_as(b, format, &format!("{}-deformed-{id}", file_stem(name)), &q)?
    } else if let Some(name) = q.get("body") {
        let (build, _, _) = entry(name).ok_or("unknown body")?;
        with_body(name, build, |b| export_as(b, format, &file_stem(name), &q))?
    } else {
        return Err("give result= or body=".into());
    };
    eprintln!("export {} ({} bytes) in {} ms", out.2, out.0.len(), t.elapsed().as_millis());
    Ok(out)
}

/// `body` as a STEP or STL file named `stem`.
fn export_as(
    body: &Body,
    format: &str,
    stem: &str,
    q: &std::collections::HashMap<String, String>,
) -> Result<(Vec<u8>, &'static str, String), String> {
    let stem = stem.to_string();
    Ok(match format {
        "step" | "stp" => {
            // From the body's record, as SolidCraft exports (blend faces written as their exact nets).
            let header = solidcore_step::write::product::Header {
                file_name: format!("{stem}.step"),
                preprocessor_version: "lattice-deform testbed".into(),
                originating_system: "solidcore".into(),
                ..Default::default()
            };
            let text = solidcore_step::write::product::solidcore_bodies(&[(stem.as_str(), body)], &header).map_err(e)?;
            (text.into_bytes(), "application/step", format!("{stem}.step"))
        }
        "stl" => {
            let chord: f64 = q.get("chord").and_then(|c| c.parse().ok()).filter(|c: &f64| *c > 0.0).unwrap_or(0.01);
            let (rec, _) = body.to_record().map_err(e)?;
            let m = mesh_of(&body)?;
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for p in &m.positions {
                for (a, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    lo[a] = lo[a].min(v);
                    hi[a] = hi[a].max(v);
                }
            }
            let size = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt();
            let modes = solidcore_tess::FaceModes { planar: solidcore_tess::PlanarFaces::Compact, curved: solidcore_tess::CurvedFaces::Chord };
            let (plan, _) = solidcore_tess::mesh_with_planar(&rec, &solidcore_tess::MeshSpec::chord(chord), modes, size, None).map_err(e)?;
            let (w, refused) = plan.welded().map_err(e)?;
            if !refused.is_empty() {
                return Err(format!("{} faces could not be meshed: {}", refused.len(), e(&refused)));
            }
            (stl_binary(&stem, &w.positions, &w.triangles), "model/stl", format!("{stem}.stl"))
        }
        _ => return Err("format must be step or stl".into()),
    })
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(x) => {
                        out.push(x);
                        i += 3;
                        continue;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- HTTP -----------------------------------------------------------------------------------------

fn respond(s: &mut TcpStream, code: &str, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {code}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

fn handle(mut s: TcpStream) {
    let _ = solidcore_ops::session::set_thread_fixes(solidcore::kernel::UpstreamFixes::NAMES.iter().copied());
    let mut r = BufReader::new(s.try_clone().expect("clone"));
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let (path, query) = (path.to_string(), query.to_string());
    let method = method.to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).is_err() || h == "\r\n" || h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; len];
    if len > 0 && r.read_exact(&mut body).is_err() {
        return;
    }

    match (method.as_str(), path.as_str()) {
        ("GET", "/api/bodies") => respond(&mut s, "200 OK", "application/json", api_bodies().to_string().as_bytes()),
        ("POST", "/api/deform") => {
            let out = serde_json::from_slice::<Value>(&body)
                .map_err(e)
                .and_then(|v| api_deform(&v))
                .unwrap_or_else(|x| json!({ "error": x }));
            respond(&mut s, "200 OK", "application/json", out.to_string().as_bytes());
        }
        ("POST", "/api/import") => {
            let out = serde_json::from_slice::<Value>(&body)
                .map_err(e)
                .and_then(|v| api_import(&v))
                .unwrap_or_else(|x| json!({ "error": x }));
            respond(&mut s, "200 OK", "application/json", out.to_string().as_bytes());
        }
        ("POST", "/api/remove") => {
            let out = serde_json::from_slice::<Value>(&body)
                .map_err(e)
                .and_then(|v| api_remove(&v))
                .unwrap_or_else(|x| json!({ "error": x }));
            respond(&mut s, "200 OK", "application/json", out.to_string().as_bytes());
        }
        ("GET", "/api/export") => match api_export(&query) {
            Ok((bytes, ctype, file)) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Disposition: attachment; filename=\"{file}\"\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&bytes);
            }
            Err(x) => respond(&mut s, "400 Bad Request", "text/plain; charset=utf-8", x.as_bytes()),
        },
        ("GET", p) => {
            let rel = if p == "/" { "index.html" } else { p.trim_start_matches('/') };
            if rel.contains("..") {
                return respond(&mut s, "403 Forbidden", "text/plain", b"forbidden");
            }
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../viewer").join(rel);
            let ctype = match file.extension().and_then(|x| x.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css",
                _ => "application/octet-stream",
            };
            match std::fs::read(&file) {
                Ok(b) => respond(&mut s, "200 OK", ctype, &b),
                Err(_) => respond(&mut s, "404 Not Found", "text/plain", b"not found"),
            }
        }
        _ => respond(&mut s, "405 Method Not Allowed", "text/plain", b""),
    }
}

fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8766);
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    eprintln!("lattice-deform live testbed on http://localhost:{port}/");
    for s in listener.incoming().flatten() {
        std::thread::spawn(move || handle(s));
    }
}
