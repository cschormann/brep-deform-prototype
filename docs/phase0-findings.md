# Phase 0 — SolidCore audit for Lattice Deform

*2026-12-14 · source: `tangency-labs/solidcore` mirror @ `6e0d70f` (shallow clone in `vendor/solidcore`), SolidCraft.app 0.64.0*

## TL;DR

SolidCore **already contains the hard half** of the planned pipeline. `solidcore-deform` provides a
generic, topology-preserving `deform_brep(k, &Brep, &dyn SpaceMap, &DeformOptions)` that does
almost exactly the *revised* pipeline from the review: keep each face's UV domain (trims reused),
refit surfaces and edges, certify every fit with interval arithmetic, grow edge tolerances only to
proved bounds, and reject inverted solids. It is shipped today behind SolidCraft's `surface.morph`
command (via `solidcore-ops::morph`).

**Lattice Deform therefore reduces to: implement one new `SpaceMap` (a trivariate B-spline lattice)
with certified interval enclosures, plus an ops wrapper and a SolidCraft feature** — modelled on
`SurfaceToSurfaceMap` / `morph_by_surface` / `surface.morph`.

## 1. Surface representation — answered

Neither "all NURBS" nor "analytic only": **analytic classes that each carry a NURBS**.
`SurfaceKind` (`solidcore-kernel/src/surface/surface/p2.rs:396`) has `Plane`, `Cone` (incl.
cylinder), `Sphere`, `Torus`, `SurfOfRevolution`, `SurfOfExtrusion`, `OffsetSurface`, `BSpline`, …
The doc comments follow SMLib: "`SmPlane` (an `SmBSplineSurface`)". The README: "shells, faces,
loops, edges and vertices bound to analytic and NURBS curves and surfaces";
`docs/definitions-and-certificates.md`: "a surface is its definition and its B-spline a certified
approximation". This matches what SolidCraft reports (`surface_type: cylinder`, `exact: true`).

Consequence: after a non-rigid deform every touched face becomes `BSpline` (loses
cylinder/plane identity). `deform_brep_by_surface` already has the fast path that keeps analytics
exact for rigid maps (`exact_rigid_matrix` → `transform_matrix`); a lattice map needs the same
(detect an affine lattice → apply the matrix).

## 2. What `deform_brep` does (`solidcore-deform/src/deform/brep.rs`)

| Step | Implementation | vs. the notes / review |
|---|---|---|
| Vertices | `map.map_point` | same |
| Face surfaces | sample Φ∘S on a uniform `nu×nv` grid over the face's **trim-derived UV domain**, cubic interpolation (`srf_fit::interp_given_knots`), certify, double the grid where it fails | review point 1+2: domain kept → trims reused; fit, not CV mapping; no degree elevation needed |
| Edge curves | same idea in 1D, endpoints pinned to mapped vertices | same |
| Certification | per UV cell / span: interval Mean-Value-Form bound using `SpaceMap::enclose_box` + `enclose_jet`, falling back to a 2nd-order Taylor bound via `enclose_second_jet` | stronger than "midpoint error" in the notes — a *proof*, not a sample |
| Tolerance budget | surface and edge each fitted to `tol/4`; trim/vertex gaps enclosed and tolerances raised only to the proved gap | review point 3 (tolerant edges) — done |
| Partial selection | `options.faces`; proves shared boundary edges stay fixed | bonus |
| Validity | closed manifold in ⇒ requires `volume_sign == Positive` out | **weaker** than review point 4 (see gaps) |
| Default tolerance | `1e-2` mm | notes asked for `1e-3` |

## 3. Building blocks — inventory

| Need | Status | Where |
|---|---|---|
| Generic space-map deform of a B-rep | ✅ | `solidcore::deform::{deform_brep, SpaceMap, DeformOptions}` (re-exported from the facade, `solidcore/src/lib.rs:9`) |
| Certified fit of curves/surfaces | ✅ | inside `deform_brep` |
| Curve/surface interpolation, knot insertion, degree elevation | ✅ | `nurbs::crv_fit`, `nurbs::srf_fit`, `crv_tool::insert_knot`, `srf_tool::{insert_knot, elevate_degree}` |
| Interval arithmetic (`Ivl`, rounding) | ✅ (lives in `blend::fillet_section::interval`) | reuse for the lattice enclosures |
| Tolerant edges / validity model | ✅ | `docs/validity-and-tolerances.md` |
| STEP export | ✅ | `solidcore-step-export` |
| End-to-end consumer to copy | ✅ | `solidcore-ops/src/morph.rs` → SolidCraft `surface.morph` |
| **Trivariate B-spline volume evaluation** | ❌ **stubbed** | `surface/b_spline_volume.rs`: upstream's `USE_VOLUMES` code was never built, so `BSplineVolume` / `SrfInVolume` cannot evaluate. Don't build on them. |
| SMLib bend/twist volumes | ⚠️ exist (`VolumeKind::{Bend, Twist, Unbend}`), evaluable | not wired into `deform_brep`; could be future `SpaceMap`s |
| **Lattice `SpaceMap`** | ❌ to write | new |
| Local injectivity / self-intersection check | ❌ | only the global volume sign |

## 4. Gaps and risks for Lattice Deform

1. **Enclosures are mandatory.** If `enclose_box`/`enclose_jet` return `None`, certification fails
   → the op refuses. A lattice map must implement all three enclosure methods. A trivariate
   B-spline is piecewise polynomial, so this is tractable: Bernstein/de Boor control-hull bounds
   for `enclose_box`, derivative lattices (differences of `C_ijk`) for `J`, second differences for `H`.
   Handle knot-span boundaries inside a box (split or take the union over spans).
2. **Refinement is global and capped.** The grid doubles over the *whole* face (5→9→17→33→65 max
   samples per direction), not by local knot insertion. A strong twist on a large face, or
   `tol = 1e-3`, may hit `MAX_SAMPLES = 65` and refuse. Phase 1 must measure this; a local
   (per-span) refinement would be an upstream kernel improvement.
3. **Fold check is only global.** `volume_sign` catches a fully inverted body, not a local fold or
   self-intersection. Add a Jacobian-positivity test inside the lattice map (Bernstein bound on
   `det J` per cell) and refuse before refitting.
4. **Outside the cage.** `map_point` must be defined everywhere (identity outside, with the padded
   cage ensuring the body is strictly inside); enclosures over a box that straddles the cage
   boundary must cover both pieces.
5. **Seams / poles.** Handled generically because UV domains are kept; still to be exercised on a
   cylinder seam and a sphere pole in tests.
6. **Toolchain.** No Rust toolchain is installed on this machine (`cargo` not found). The repo
   pins its own (`rust-toolchain.toml`); `rustup` is needed to build anything.
7. **Upstream home.** The mirror is read-only; real development happens in
   `tangency-labs/solidcraft` under `solidcore/` (kernel work on the `kernel` branch). Phase 2
   needs that repo, not the mirror.

## 5. Revised Phase 1 plan

1. Install `rustup`; `cargo build -p solidcore` in the mirror to confirm the toolchain.
2. New crate (out-of-tree first, depending on `solidcore` by path):
   `LatticeMap { bbox, knots_uvw, degree_uvw, cps: Vec<Point3> }` implementing `SpaceMap`
   — `map_point`, `enclose_box`, `enclose_jet`, `enclose_second_jet`, plus an `affine_matrix()`
   fast path and a `det J > 0` certificate.
3. Unit tests for the map alone: identity lattice ⇒ identity; affine lattice ⇒ exact matrix;
   enclosures contain sampled values (property test); `det J` check rejects a folded lattice.
4. Test ladder through `deform_brep`: box (planes) → cylinder (seam) → sphere (poles) →
   cylinder + variable fillet → booleaned part. Deformations: bend, then twist.
5. Metrics per case: success/refusal reason, final grid size per face (hits of `MAX_SAMPLES`),
   max certified bound, max edge tolerance, `volume_sign`, boolean-after-deform success, STEP export.
6. Run the same ladder at `tol = 1e-2` and `1e-3` to size the refinement-budget problem (gap 2).

Phase 2 (SolidCraft feature) then mirrors `solidcore-ops::morph` + `surface.morph`.
