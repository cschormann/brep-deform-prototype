# Phase 1 — LatticeMap prototype results

*2026-12-14 · solidcore mirror @ `6e0d70f`, toolchain 1.99.1, release build, Apple Silicon*

## What was built

- **`lattice-deform/`** — a crate outside the vendored tree (path deps on `solidcore`, `cad-geom`).
  - `LatticeMap`: trivariate clamped-uniform B-spline lattice, stored as identity + displacement
    (`Φ(P) = P + Σ N_i N_j N_k D_ijk`), implementing solidcore's `SpaceMap` with all three certified
    enclosures (`enclose_box`, `enclose_jet`, `enclose_second_jet`).
  - Enclosures: per-span basis polynomials, evaluated by an **interval Taylor shift about the box
    midpoint** (plain Horner in global `s` overestimated ~25×), and a **centred-form Jacobian**
    `J(m) + H(box)·(box−m)` intersected with the plain one (recovers partition-of-unity cancellation).
  - `certify_no_fold`: proves `det J > 0` over the cage by bisection, or finds a fold.
  - `affine_matrix` + exact-transform fast path (analytic surfaces stay analytic).
  - `lattice_deform(k, brep, lattice, opts)`: affine → transform; else fold proof → `deform_brep`.
- **Unit tests (7, all pass)**: identity, affine detection/linear precision, twist convergence,
  enclosures contain 36 000 sampled values/Jacobians and the mean-value-form statement,
  Hessian vs finite differences, fold proof (twist proved fold-free in 17 199 boxes; a 40 mm
  control-point push correctly reported as a fold; a 12 mm push correctly proved *not* to fold).
- **`examples/ladder.rs`** — the test ladder (table below), `docs/ladder-run1.md` (1e-2 + 1e-3),
  `docs/ladder-run2.md` (1e-2, after fixes).
- **`viewer/`** — dependency-free WebGL testbed (see bottom).

## Ladder (5×5×5 cubic lattice, tolerance 1e-2 mm, run 2)

| body | shear (affine) | bend 38° | twist 90° |
|---|---|---|---|
| block | ✅ exact, 4 ms | ✅ 9.3 s, edge tol 3.9e-3 | ✅ 12.7 s, edge tol 4.3e-3 |
| block − hole | ✅ exact, 9 ms | ✅ 17.5 s, 4.7e-3 | ✅ 19.9 s, 4.7e-3 |
| cylinder | ✅ exact, 0.8 s | ❌ sample budget | ❌ sample budget |
| sphere | ✅ exact, 18 ms | ❌ trim gap > certified bound | ❌ sample budget |
| block + variable fillet | ✅ exact, 8 ms | ❌ uncertifiable cells | ❌ uncertifiable cells |
| cylinder + round | ✅ exact, 0.35 s | ❌ sample budget | ❌ sample budget |

Every ✅ result: `check_brep` valid, outward, result vertices equal `Φ(source vertices)`
(deviation 0 / 2e-14), and a downstream boolean (Ø3 bail hole through z = 35) succeeds.
At **1e-3 mm every non-affine case is refused** (sample budget), 36–80 s each.

## Findings

1. **The architecture works end to end** for planar-faced bodies: certified refit, tolerant edges
   below the requested tolerance, valid closed solids, downstream booleans succeed.
2. **Curved faces fail on the refinement budget** (`MAX_SAMPLES = 65` per direction, global
   doubling). Cylinders/spheres fail even at 1e-2. Cause still to be pinned down: likely the
   certification of rational/analytic source surfaces (slack from `analytic_nurb_slack`) or the
   seam, rather than plain fit error — a 64-span cubic should fit these maps far below 1e-2.
   **Next investigation.**
3. **Procedural blends (fillets) are refused outright**: `PreparedSurface::of` returns `None` for a
   surface with a definition bound (`definition_bound > 0`), as predicted in Phase 0. Fix in
   `solidcore-deform`: certify against the blend's certified B-spline net and add its bound.
4. **Sphere bend**: one refusal is a trim-curve gap over the certified bound — a different code path
   (`certify_and_update_tolerances`), worth a separate look (pole?).
5. **Performance**: 6–20 s per body at 1e-2 for a few faces is too slow for interactive editing.
   Most time is interval certification. Options: local (per-cell) refinement instead of global
   doubling, Bernstein-form enclosures, parallel faces.
6. **Lattice ≠ the analytic map**: a 5³ cubic lattice deviates up to 0.6 mm from an exact 90° twist
   (1.33 / 0.60 / 0.13 mm for 4³ / 6³ / 10³). Volume after "twist" drops 9 % because the *lattice*
   map is not volume-preserving — expected; the lattice *is* the user's deformation.
7. **Bug found and fixed**: solidcore 4×4 matrices are row-vector (`p' = p·A + t`, translation in
   row 3); the affine fast path first used column-vector. The ladder's new vertex-deviation column
   guards against this class of error.

## Viewer

```bash
cd lattice-deform && cargo run --release --example export_viewer -- 0.01   # → viewer/data.js (~4 min)
```

Serve `viewer/` (`python3 -m http.server 8765 --directory viewer`, also in `.claude/launch.json`)
and open `http://localhost:8765`. Pick a body and a programmed deformation; **D** toggles the
deformation, **L** lattice, **E** edges, **G** ghost of the original, **P** FFD mesh preview
(the original mesh pushed through the lattice — shown automatically when the B-rep deform was
refused, with the refusal reason in the panel), **F** fit.

## Next steps (Phase 1b)

1. Diagnose the curved-face refusals (instrument `refit_surface`: per-face sample count reached,
   worst cell bound vs fit error).
2. Teach `deform_brep` to accept procedural blends (certify against net + bound).
3. Local refinement instead of global doubling; measure 1e-3.

## Curved-face diagnosis and fix (run 4)

**Root cause.** The kernel stores analytic cylinders, spheres and tori as rational quadratic arcs. These arcs are only C¹ at their knot lines (quarter arcs). `refit_surface` fitted one global not-a-knot cubic across those joins. The measured error then shrank as O(h²) instead of O(h⁴): 1.90 → 0.23 → 0.029 → 0.0066 → 0.0016 mm over grids 5–65. That ran into the 65-sample and 65 536-cell caps. The lattice was not the cause: 4³ and 5³ lattices gave the same errors.

**Fixes** (prototype changes to the vendored kernel, full diff in `solidcore-deform-prototype.patch`):
1. `refit_surface_spans`: fit between the source's knot lines (those with knot multiplicity ≥ p−1, i.e. at most C¹).
   - Samples are uniform within each span, and each span is refined by doubling.
   - Joints get a double knot (C¹, as smooth as the source).
   - The interpolation is solved with a dense collocation solve.
   - The total cap is 257 samples per direction.
   - A first try with C⁰ triple knots was rejected by `check_brep` ("Bad Surf Discontinuity").
   - `SC_DEFORM_SPANS=0` turns the fix off.
2. `enclose_edge_trim_gap`: the domain pad goes from 1e-10 to 1e-5 relative.
   - Cylinder rim pcurves sit about 1.7e-6 outside v = 0. Before this change the trim-gap proof gave up (gap = ∞), even though the sampled gap was 1e-4.
   - The overhang is still charged soundly via `clamp_slack`.
   - `SC_DEFORM_PAD=0` restores the old pad.

**Ladder at 1e-2 after the fix:** 15 of 18 cases pass. Every success is valid and outward, and a boolean works on the result. Cylinder, sphere bend and cyl+round are now ok (edge tol ≤ 4.7e-3). Still refused:
- **sphere twist90:** budget. It had not certified at 193×193 samples, likely because of the pole degeneracy combined with uniform refinement. Fix: adaptive refinement near the poles.
- **block+varfillet bend/twist/taper:** the procedural blend surface has no interval enclosure (`PreparedSurface::of` → None), so the fit cannot be certified at any grid size. Fix: convert or approximate the blend to NURBS before deforming, or add blend enclosures.
- At 1e-3, the run 3 table (C⁰ version) still refuses most non-affine cases on budget. Local refinement is the next lever there.

**Viewer:** a refused case shows the *FFD preview* (the original mesh pushed through Φ). A refused case can therefore look right. The badge reports that the B-rep could not be certified, not that the shape is wrong.

## Variable fillet: certified against the blend's net (run 5)

A `ProceduralBlend` face carries a NURBS net together with a certified bound `b` (`|S − net| ≤ b`). The deform certifier used to refuse any surface with `b > 0`. Now, in `certify_surface_fit`, `blend_net_cost` does two things:
- it prepares the net exactly (no `form_slack`), and
- it charges `L·b`, where `L ≥ ‖J_Φ‖₂` (computed as √(‖J‖₁‖J‖∞)) over the net's control hull grown by `2b`.

The inner check runs at `tol − L·b`, and the reported bound is `worst + L·b`. This is sound because `|Φ(S) − Φ(N)| ≤ L·b` along the segment from N to S, which stays inside that convex box.

For this fillet, `b = 1.3e-6` and `L` = 21 (taper), 55 (bend) or 70 (twist), so the cost is at most 9e-5 against 2.5e-3. `L` is very loose (the true stretch is about 1–2), because `enclose_jet` is a hull over the whole fillet box. It doesn't matter here, but subdividing the box would tighten it if a blend ever has a larger `b`.

**Ladder at 1e-2: 17 of 18 cases pass**, all valid and outward, with a boolean working on every result. Only sphere twist90 is still refused (sample budget).

## Sphere twist: three fixes (run 6)

1. **Loose lattice Hessian** (in `lattice-deform/src/lib.rs`). Certifying the sphere twist used up the 65,536-cell cap on every grid size, even though the fit error was only 1e-6. The bound's quadratic term was the cause: on a 0.3 mm cell, the plain interval Hessian came out as H₀₀₀ ∈ (−0.057, 0.057), and |S_u|² ≈ 3,500 multiplies that width.
   - Fix: `jet2_tight` adds third-derivative enclosures of the cage and uses centred forms one order up, H(m) + T·d and J(m) + H(m)·d + ½T·d·d, each intersected with the plain enclosure (degree ≥ 3 only).
   - The sphere then certifies on a 49×25 grid. Every refit case got faster, from about 10–18 s to 4–10 s.
2. **Seam pcurves re-projected onto the wrong side** (kernel). `apply_deformed_geometry` re-projects every trim curve. On the twisted sphere it put both uses of the seam edge at u = 1, leaving zero trimmed area, so the volume enclosure was ±2e-9 ("collapsed or inverted").
   - Fix: `deform_brep` now puts the source pcurves back after the rebuild. The fit keeps the source's UV parameterization, so those pcurves are the right ones, and step 5 still proves each gap. `SC_DEFORM_REPROJECT=1` restores the old behaviour.
3. **Fitted domain = exact trim box** (kernel). With the source pcurves kept, a planar cap's circle pcurve has an interval enclosure that overhangs its exact box near the extreme points, so the trim-gap proof gave up.
   - Fix: each face is now fitted over its trim box grown by 2%, clipped to the source surface's natural domain. `SC_DEFORM_MARGIN=0` turns this off.

**Ladder (`ladder-run6.md`):**
- **1e-2: 18 of 18 pass.** Every result is valid and outward, and a boolean works on each one.
- **1e-3: 11 of 18 pass.** Block bend and twist and varfillet bend and twist now pass, along with all affine cases. Still refused: cylinder, cyl+round and block−hole bend and twist (*edge curve* sample budget; `refit_curve` is still a single span with 65 samples, so circle edges hit the same O(h²) limit the surfaces had), and sphere bend and twist (surface budget).

## Edge curves span-wise (run 7)

`refit_curve` now delegates to `refit_curve_spans` (unless `SC_DEFORM_SPANS=0`), which uses the same scheme as the surface fit:
- **Breaks:** `curve_breaks` reads the source curve's interior knots where it is at most C¹ (multiplicity ≥ degree − 1). For a circle edge, these are the quarter-arc joins.
- **Fit:** per-span uniform samples, C¹ double knots at the joints, and dense collocation (`basis_row` + `solve_dense`). The edge's start and end points are kept exactly.
- **Refinement:** per-span doubling up to `MAX_SPAN_SAMPLES = 257` in total (the old single-span cap was 65).

Circle edges now certify at 2.5e-4 with 49 samples (4 spans × 12).

**Ladder (`ladder-run7.md`):**
- **1e-2: 18 of 18 pass**, with the same results and timings as run 6.
- **1e-3: 16 of 18 pass**, all valid and outward, and a boolean works on each result. Cylinder, cyl+round and block−hole bend and twist now pass, in 25–65 s.
- **Still refused: sphere bend and twist** (surface sample budget). On grids of 97×49 and finer, the real fit error is only ≤3.3e-5 against a target of 2.5e-4, but the certifier reaches its 65,536-cell cap. The fix belongs in certification, near the poles where the parameterization degenerates, not in the fit.

**Test setup note:** every example builds its cage from a hard-coded `[-10,10]² × [0,40]` box (`ladder.rs` `bbox()` ignores the body). That box fits the column bodies, but the sphere (z 10–30) only fills the middle half of its cage.

## Sphere at 1e-3: not the poles (run 8)

The diagnosis showed the refusal had nothing to do with the poles. Splits were spread evenly over v and across six of the eight u octants. The second-order term was dominated by `|e_uu|` ≈ 500 where the true value is small. Two sources of looseness, plus a budget that was too small:

1. **Lattice third partials** (`lattice-deform`). `enclose_third` sums interval basis derivatives times displacements, which loses the B-splines' cancellation. For a twist (linear in x), `∂³/∂x³` was enclosed as ±0.006–0.009 instead of 0. `third_net_hull` now differences the displacement net into the ten third-derivative nets (NURBS Book eq. 3.4, in interval arithmetic) and takes the hull of the entries whose support meets the box (convex hull property). The result is intersected with the old enclosure. The twist's `H[0][0][0]` over a cell drops from ±0.02 to ±1e-14. A new test checks containment on a random lattice and the exact zeros. `LATTICE_NET_HULL=0` turns it off.
2. **Cell boxes overhang the cage** (kernel). The sphere's plain rational enclosure of S over a 0.65 mm cell was a 1.0 × 0.6 × 1.6 mm box that reached x = 10.47, past the cage at 10.4. There the net hull cannot apply. `centred_cell_box` intersects the plain box with `S(m) + S_u(cell)·Δu + S_v(cell)·Δv`, which brings x to 9.94–10.05. It is used for both the first- and second-order lattice enclosures. `SC_DEFORM_CENTRED_BOX=0` turns it off.
3. **Budget.** Even with both fixes, the 97×49 grid needs every one of its 4,704 cells bisected twice: 96,768 cells, with or without (1) and (2). They tighten the bound (2.07e-4 → 1.74e-4) but don't remove a level. The cap is now `MAX_CERT_SURFACE_CELLS = 131,072` (was 65,536); `SC_DEFORM_MAX_CELLS` overrides it. What still limits the bound is the sphere's own rational `S_uu` enclosure, about 3× wider than its true variation per cell.

**Ladder (`ladder-run8.md`): 36 of 36 pass.** At both 1e-2 and 1e-3, every result is valid and outward, and a boolean works on each one.
- **Faster at 1e-2:** 0.7–8.9 s per refit case (was 3.8–9.6 s). For example, block bend 3.8 → 0.7 s and varfillet twist 6.5 → 2.7 s, from the tighter Hessian.
- **At 1e-3:** sphere bend and twist pass in about 25 s. Cylinder bend 37 → 19 s, block bend 11 → 1.8 s. cyl+round twist is slower (65 → 85 s), because a surface that used to fail at the cap now runs further.

## Fold check: preconditioned determinant

A user case, cylinder + round with taper ×0.35 then bend 141°, was refused with "could not prove the lattice free of folds". The lattice does not fold: sampled det J ≥ 0.078 over the whole cage. But the interval determinant of the interval Jacobian multiplies the entries' widths together, so 200,000 boxes (8.5 s) were not enough to prove it.

`certify_no_fold` now uses two things:
- **The tighter Jacobian** from `jet2_tight`, which falls back to `jac_tight`.
- **A preconditioned determinant** (`det_positive_lower_bound`): det M = det(C·M) / det C, where C ≈ mid(M)⁻¹ is computed in floats. C·M is close to the identity, so its interval determinant is tight. det C is computed in rounded intervals, so the sign stays rigorous. `LATTICE_DET_PRECOND=0` turns this off.

The same cage now proves in 31 boxes (19 ms), and the case certifies: valid and outward, 15 s at 0.01 mm. A new test checks the bound against sampled matrices, and the ladder at 1e-2 still passes 18 of 18.

**Fold check, counterexample first.** A real fold (a partial-layer rotation, sampled det J down to −0.22) was reported as "could not prove" after 21 s. Bisection that tests only box midpoints closes in on the zero surface of det J and runs out of budget there. `certify_no_fold` now samples det J on a 17³ grid before bisecting and tests box corners while bisecting. Any sample with det J ≤ 0 proves a fold, so the same lattice is refused as "the lattice folds space" in 1 ms. (`foldprobe --request <file>` replays the live server's last request: `vendor/solidcore/bin/last-deform-request.json`.)

**Trim gap at a blend corner (Cylinder + wings, bend 34°).** The body blends its wing plate's edges and the plate-to-cylinder junction in one pass, so the kernel builds corner patches where they meet. Under a 34° bend one rebuilt edge's UV curve runs tangentially into its surface's domain boundary (v → 1). The interval enclosure of the UV curve then overshoots the domain by up to 6e-4, while the true curve stays inside. With the previous pad (1e-5 relative) the trim-gap enclosure gave up (infinite bound; the sampled gap was 8.8e-5). Two prototype changes in `brep.rs` fix it:
- The domain pad is now 1e-3 relative. The overhang was already paid for soundly by `clamp_slack`. `SC_DEFORM_PAD` = `0` restores 1e-10; any other value sets the relative pad.
- The trim-gap bisection may go to depth 16 (`MAX_TRIM_GAP_DEPTH`) instead of 10. Only failing spans subdivide further.

The bend now certifies: valid, outward, max edge tolerance 4.7e-3, 39 s. The ladder at 1e-2 is still 18/18 ok.

## Certification speed-up (lattice side, no kernel change)

Profile of Cylinder + wings, Taper along Z ×0.83 + Twist about Z 57° + Bend about Y 32°, 5³ clamped,
tol 0.01 (`sample` on the server, one core): all time in `certify_surface_fit`, 80 % of it in
`LatticeMap::jet2_tight` (interval multiplication), 19 % in the kernel's `PreparedSurface::jet_ivl`.

Changes in `lattice-deform/src/lib.rs`:
- `derivs(b, max_order)`: all partials up to order 3 in one pass, the tensor sum contracted one
  axis at a time (z, y, x) instead of expanded per control point. Never wider than the expanded
  sum (subdistributivity); test `contracted_derivs_enclose_and_are_no_wider` checks enclosure of
  point values and width against the expanded reference on random sparse lattices.
- `jet2_tight` uses one `derivs(·, 3)` pass for J, H and T (was three expanded passes) and a
  one-cell memo (`JetMemo`) shared by `enclose_jet` and `enclose_second_jet`.
- `third_net_hull`: array lookup instead of a `HashMap` per call; stack buffers in `horner_ivl`
  and `derivs`.

`serve` caches built test bodies (Cylinder + wings took 8.9 s to build per request) and logs
per-stage times.

Result: deform 68.4 s → 27.3 s, request 84 s → 27.7 s, output identical (volume 5377.98, max edge
tolerance 7.23e-3). Ladder at 0.01: 18/18 ok. After the change the lattice side is ~46 % and the
kernel's surface enclosure ~51 % of the deform; further gains need the kernel (parallel faces).

## Parallel deform (kernel prototype, opt-in)

- `SpaceMap::as_sync()` (default `None`): a map that is `Sync` returns `Some(self)` and
  `deform_brep` then refits the faces' surfaces and proves the trim gaps beside each other on
  the kernel's kept workers (`solidcore_kernel::work_out_beside`, at most 8 threads, one kernel
  view per worker). Answers are taken in item order, so results, the first error and the work
  counted match one-after-another. Maps that do not opt in (the kernel's own
  `SurfaceToSurfaceMap`) run exactly as before. `LatticeMap` opts in; its jet memo is now per
  thread, keyed by a lattice version number.
- With the source pcurves kept (the default), `apply_deformed_geometry_with` sets them inside
  the edit and skips both projections the old path made and then threw away (one in
  `replace_surface`, one after it). Those projections also raised edge tolerances to fit their
  own, discarded curves (`trim_raise_distance`), so the reported max edge tolerance is now the
  certified one: Cylinder + wings 7.23e-3 → 4.72e-3. `SC_DEFORM_PROJECT_ALL=1` restores the old
  path; with it the parallel result is bit-identical to the sequential one.
- `SC_DEFORM_DIAG=1` also logs phase times and per-face refit times.

Cylinder + wings, Taper Z ×0.83 + Twist Z 57° + Bend about Y 32°: deform 27.3 s → 5.2 s
(surfaces 4.4 s, bounded by the slowest faces at ~2 s; trim gaps 0.1 s; apply 0.02 s, was
5.4 s). Ladder at 0.01: 18/18, same volumes and tolerances, 35 s → 25 s.

## Guide curls on a bird slab (viewer)

Test body "Bird slab": a bird outline with spread wings (two clamped cubic halves meeting at the
beak and the tail notch; one smooth closed outline leaves a smooth seam edge down the wall that
the fillet executive cannot turn a corner over), extruded 8 mm about z = 0 and rounded r 3 on
all six edges in one blend (outline tightest bend r 4.0). Guide lines in the mid-plane: Body
(tail → head) and Right/Left wing branching from it at y = 12.

Viewer: click a guide (or pick it in the Guides panel); a pivot diamond slides along it. Curl
bends the part past the pivot out of the plane (+z for a positive angle): the centre line turns
by α(w) at distance w past the pivot (curl: linear to the full angle at the line's end; hinge:
smoothstep over a width), cross-sections turn rigidly with it; branches ride on their parent's
cross-section where they start; a point follows nearby guides by Gaussian weights of its
in-plane distance (σ 6 mm). The result sets the lattice control points (before programmed maps
and bones) and is certified as usual.

Kernel prototype: the span-wise edge-curve fit got its own budget (`MAX_CURVE_SPAN_SAMPLES` =
1025, was the surfaces' 257): the rounds along the 22-span outline needed 12 samples per span.

Results (7³ clamped, tol 0.01): Right wing curl 40° @30%: ok, 21.6 s. Body −20° toward the tail
@35% + both wings 30° @25%: ok, valid, outward, volume 21488 → 21170, 22.1 s. Ladder 18/18.

Per-axis lattice counts: viewer and server take `counts` [nx, ny, nz] (one `count` still works);
each body has a default (Bird slab 11×9×4, others 5³). Bird at 11×9×4, tol 0.01: Body −20° +
both wings 30° @25%: ok, 21.7 s (7³: 22.1 s). Right wing hinge 45° @55%, width 8: ok, 21.2 s.

Several pivots per guide: alt-click a guide adds a pivot there (Delete or "Delete pivot" removes
the selected one); each pivot has its own angle, mode, width and, on the root guide, the side it
moves. Turns on the same side add up; on the root the part between the last tail-ward and the
first head-ward pivot stays put (a tail-ward pivot past a head-ward one is ignored, drawn grey).
Each pivot shows a tick toward the side it moves. Bird 11×9×4: Body head hinge +25° @72% and
tail hinge −25° @30% (tail-ward), Right wing curl +40° @25% with tip hinge −70° @70%: ok,
valid, outward, 13.8 s (tail tip z −5.2, head +4.5, wing up to +4.0, tip back to +0.7).
Product UI idea (user): pick a set of sketch curves, all roots at first, drag them into a
hierarchy in a tree view; several roots give parallel deformers.

Viewer usability: programmed-map values are typed fields (taper as the scale factor; values may
go past the slider range). Gizmo: Move mode adds plane squares (free move in that plane,
coloured by the plane normal); Scale mode (S) has axis boxes, plane squares (both axes) and a
centre ring (uniform), scaling about the pivot by 1 + w(f − 1). Falloff measured in lattice
steps or mm (rest positions), and limited to everywhere, the selection's lattice face(s) (an
edge point: both faces; an inner point: free) or its layer across X/Y/Z. Bird belly bulge: two
bottom-layer points, 22 mm smooth, face limit → 13 points, all in the bottom layer; dragged
down: ok, valid, outward, 12.7 s, volume 21488 → 23582.

## SolidCraft source and its undo infrastructure

`vendor/solidcraft`: blobless clone of github.com/tangency-labs/solidcraft `main` (ac2d20f67d,
2026-12-17; installed app 0.64.0 = tag v0.64.0). SolidCore is developed in its `solidcore/`
folder; `vendor/solidcore` is the read-only mirror our kernel patch is against.

Undo, as found (crates/engine):
- Document history: `Session.undo/redo: Vec<Snapshot>` (lib.rs ~963): each step holds the whole
  design as `Arc<Document>` plus editor context (`active_sketch`, `sketch_entry`, …); limit
  `MAX_UNDO`; `coalesce_undo` folds a batch into one step.
- Sketch editing: each sketch command is an ordinary document step tagged with
  `active_sketch`; `sketch.finish` → `finish_model_edit` → `finish_edit_history`
  (cmd/sketch.rs ~2048–2180) folds the steps since the edit began into one "Edit Sketch" step;
  Cancel and `restore_editor` (lib.rs ~7190) put the history back.
- Forms editor: its own transactional session (forms_prototype.rs) with a private
  `undo/redo: Vec<Arc<Snapshot>>` of editor state (cage, parameters, …), commands
  `form.prototype.undo/redo`, `tool.begin`/cancel; commit saves one feature.
- Dialogs: `ui-egui/src/dialog_drag_undo.rs`: Ctrl+Z takes back a dialog's handle drags and picks
  before it undoes the design.

## Could Cage Deform ship as a SolidCraft plugin? (checked 2026-12-17)

Plugins (docs/plugins.md, docs/plugin-runtime.md, RFC 0002, RFC 0015, crates/craft-plugin/wit/plugin.wit):
WebAssembly components, no WASI; they call SolidCraft's MCP command catalog as JSON (no kernel
API), ship no UI code (host-drawn forms from input schemas, docked panels via ui-v2, selection
fields), one run = one undo step, preview = the same run on a scratch design. Guest deadline 5 s
by default (raisable by the user), components ≤ 16 MiB input, no threads.

- No geometry hand-off except files: `file.export_step` into a granted folder, `files.read-file`,
  deform inside the plugin (solidcore compiled to wasm, with our patch), `files.write-file`,
  `file.insert_step`. Result is an imported, non-parametric body; STEP round trip.
- No parametric plugin features yet: RFC 0002 phase 3 (`FeatureKind::Plugin`, `evaluate`) is not
  built. Re-editing is possible through `forms@0.1` + `storage@0.1` (the plugin replaces its own
  stored operation), but the result does not follow upstream changes.
- No viewport content yet: RFC 0015 (overlays, picks) is a draft; the WIT has no viewport
  interface. So no lattice display, gizmo or draggable pivots; only form fields and panels.
- Speed: single-threaded wasm, 5 s default deadline, preview re-runs on each change.
- RFC 0002: "A plugin's output should come from native features … If a plugin cannot reach its goal
  that way, core is missing a building block."

## STEP import, STEP / STL export (testbed, 2026-12-18)

`serve.rs`: `POST /api/import {name, text}`, `GET /api/export?result=<id>|body=<name>&format=step|stl[&chord=]`;
each certified deform result is kept (last 16) and returns `info.resultId`. Viewer: "Import STEP…" (or drop
files on the view) under Body, "Export STEP" / "Export STL" under Result (enabled once certified).

- Import: `solidcore-step` p21 parse → `topology::read_solids_with` → `solidcore_ops::Body::from_record`. The
  record routine makes exact pcurves only (SolidCraft has SMLib fit the rest), so the testbed fits the missing
  ones itself (`KernelTrims`/`fit_pcurve`): edge sampled, projected, cubic Hermite pieces (C1), doubled until
  each piece's middle lifts within ½ tol beyond the edge's own offset from the surface; polyline fallback;
  at a pole the collapsed parameter is taken from the neighbouring sample. Cage box from the body's bounds,
  points per axis 4–11 by proportion.
- STEP export: `solidcore_step::write::product::solidcore_bodies` (the record writer SolidCraft uses; blends
  are written as exact cones/spheres/tori or nets). `solidcore-step-export::brep_to_model` refuses procedural
  blends, so it is not used. STL: `solidcore_tess::mesh_with_planar` (export mesher, chord 0.01 mm,
  watertight, welded) → binary STL.
- Checks: bird slab exported and re-imported: valid, outward, volume 21488.21 (unchanged). Deformed block:
  re-import valid, volume 3584.543 both ways. SolidCraft's `tests/step-conformance` (12) and first 20
  `step-regressions`: 29 of 32 import valid and outward; the 3 others are deliberately broken files.
  `grooved_shaft.step` (751 cones + 2 planes): twist 90° at 4×4×11 certified in 121 s (valid, outward, max
  edge tol 4.6e-3); its STEP export (61 MB, 753 B-spline faces) re-imports valid, volume 151654.57 both ways;
  STL 191,502 triangles.
- Not covered: assembly placements (each solid in its own coordinates), units other than what the reader
  converts to mm, sheet bodies.

## Imported Fusion 360 part: import repair and span-wise refinement (2026-12-18)

**Import.** VoronoiTest (Fusion 360 STEP) imported as "not a valid outward solid", even though it showed correctly. An edge started at 3.9999999999976, beside a circle's quarter-arc joint at 4. When the kernel cut that edge's trim curves, it repeated the joint knot 5 times on a quadratic, and its validity check failed with "Bad Knot Count". The testbed import now:
- snaps an edge end that lies within 1e-9 of a knot of its curve onto that knot (and its trim curves with it);
- clamps every spline to its own range, and each trim curve to its edge's interval, with over-repeated end knots reduced.

Every repair is exact. VoronoiTest now imports valid and outward, volume 7972.67. The SolidCraft sample files are unchanged at 29/32.

**Bend refused.** Bending it (Bend about Y, 63° or 99°) was refused with "surface deformation fit exceeded sample budget". One ruled face has 9 spans across u, and its fit error sits in one span near an end. `refit_surface_spans` doubled every span in both directions until the shared 257-sample budget ran out: u stopped at 24 per span, and v was then doubled to 256 for nothing.

The kernel prototype now:
- collects the failing cells;
- checks each one midway between samples, along both directions;
- doubles only the failing spans, and only in the direction whose spacing misses (up to 256 per span, 1024 per direction, and the grid kept within 257 × 257 cells);
- factors the collocation matrix once per direction instead of once per row.

On that face, one span went to 192 samples and the others stayed at 3–6. The bend certifies: valid, outward, edge tolerance 4.7e-3, 4.7 s.

**Ladder (`ladder-run9.md`): 36 of 36 pass.** No case is slower than in run 8. The sphere twist at 1e-3 takes 21.7 s (25.1 s before).

`SC_DEFORM_SERIAL=1` certifies the faces one after another, so the diagnostic trace stays readable.

## Second Fusion 360 part: WingTest 05 (2026-12-18)

A wing (88 B-spline, 3 cone and 65 plane faces, 29873.96 mm³), more complex than VoronoiTest.

**Import.** It imported as invalid on 7 "Bad CurveCusp" warnings: trim curves with a radius of curvature just below the kernel's tolerance (1.2e-4 against 1.4e-4). The kernel counts these warnings as failures. SolidCraft's STEP import runs solidcore's `heal_curve_cusps` for them, and the testbed import now does the same. Here it rebuilt 5 trims and trimmed 2 edges, the largest gap is 3.0e-3 mm, and the result is valid and outward with the volume unchanged. VoronoiTest, the bird and the 29/32 sample files are unchanged.

**Deform.** Every deform was then refused, even a 0.0001° bend. Three kernel prototype fixes:
1. A trimmed edge ended 2.5e-3 mm from its vertex. The curve refit pinned that end to the moved vertex, so it could never come nearer the bent curve than the gap. Ends are now pinned only where the source curve meets its vertex (1e-7 mm); otherwise the vertex gap is certified with the others.
2. A healed trim curve lies 3e-3 mm off its edge, so after deformation the trim gap (4.53e-3) passed the shared 450× body-tolerance cap (4.5e-3). The kernel rejects tolerances over 1000×, and only vertex gaps get the 2.02× factor; edge gaps get 1.05×. Edges now have a 900× cap and vertices 490×. Each gap is certified against the old 450× target first and falls back only where that fails, so tolerances on ordinary parts are unchanged.
3. Two faces have a collapsed boundary (a pole). The source's collapsed row is only collapsed to within rounding, and the interpolated row came out slightly apart: "Bad Surf Pole Approximation", plus a folded net beside it. A boundary whose samples lie within 1e-6 mm of one point now gets exactly one control point.

Bends about Y of 0.0001°, 40° and 90° (11×4×7 lattice, tolerance 0.01 mm) certify valid and outward in about 5 s each. Volumes are 29873.86, 33650.23 and 38089.48. The maximum edge tolerance is 9.9e-3 mm, from the part's loose healed edges; it stays under the kernel's 1e-2 limit for this part.

**Ladder (`ladder-run10.md`):** 36/36, every status, edge tolerance and validity identical to run 9. Deform results now report their failing checks (`problems`) when they are invalid.
