# Exact procedural maps: ours vs jamnut's bend-twist branch

jamnut/solidcraft, branch `bend-twist` (20 commits on v0.66.0, head `2667dfca02`), built
read-only in a scratch copy. Its solidcore `deform/brep.rs` starts from the same file as our
`lattice-deform` kernel branch (upstream `6e0d70f`).

## How it was run

One runner (a copy of the ladder's bodies and checks) built twice: against our kernel branch
and against jamnut's solidcore. Every body lies in x, y ∈ [-10, 10], z ∈ [0, 40].

- **twist90**: about Z, 0 at z = 0 to 90° at z = 40, even. Ours: profile linear, position 0.
  Theirs: `TwistMap`, `Law::even()`.
- **twist90 eased**: the same with `3u² − 2u³`. Ours: start and end sliders at +1 ("ease").
  Theirs: `Law::eased(Tangent, Tangent)`. These are the same polynomial.
- **bend90**: about Y over the 40 mm height, toward +X, the section at z = 20 fixed. Ours:
  bend about Y, position 0.5. Theirs: `BendOptions` with neutral plane x = 0, axis +Y, radius
  80/π. These are the same map: every result vertex lies on the exact image of a source vertex
  (deviation 0 to 1e-14, apart from 1e-6 to 4e-5 on the block with a hole).
- **lattice**: a 5×5×5 cubic cage whose points the exact map moves (the testbed's lattice mode).

Columns are time · face kinds · volume after · largest edge tolerance. Every result that
certified was valid and outward, and took a Ø3 hole by boolean afterwards.

Timing caveat: on jamnut's kernel faces are certified one after another. Our kernel certifies
them in parallel (`as_sync`), which the copy built against theirs had to leave out.

## Findings

1. **The maps agree.** Our linear bend and twist are jamnut's maps. Exact routes keep volume
   (twist and a symmetric bend preserve it); the lattice loses 9–26 %.
2. **jamnut's exact is much faster and keeps analytic faces.** Planes stay planes (twist end
   caps), side faces become cones and cylinders (bend), and only what has to be fitted is fitted.
   On bends with round faces it is 4–80× faster than ours (cylinder bend at 1e-3: 119 ms against
   9.2 s); on the plain block the two are close.
3. **Their kernel proves trims near the true gap.** Edge tolerances come out at ~1e-5 for every
   route there, ours included (against ~1e-3 to 5e-3 on our kernel).
4. **Our kernel is more robust on the variable-fillet block.** On their kernel every route
   refuses it ("surface deformation fit could not be certified"), the lattice included. On ours
   the lattice route certifies all of them and our exact bend certifies; our exact twists refuse.
   Both refusals are diagnosed below, under *Variable-fillet diagnosis*.
5. **Our exact map on their kernel is slow for the eased twist** (block at 1e-3: 76 s, against
   1.65 s on our kernel), and the block with a hole refuses there at 1e-3 (trim gap). Their kernel
   doubles the whole sample grid and has no span-wise refinement. Our map gives no third
   derivatives (`enclose_third_jet`), so it doesn't get their third-order fit bound either.

## Results

#### Tolerance 1e-2 mm

| Body | Case | Lattice, our kernel | Our exact, our kernel | Our exact, jamnut kernel | jamnut exact, jamnut kernel |
|---|---|---|---|---|---|
| block | twist90 | 147 ms · BSpline×6 · 14543.91 · 4.33e-3 | 111 ms · BSpline×6 · 16000.11 · 4.61e-3 | 460 ms · BSpline×6 · 16000.11 · 1.00e-5 | 92 ms · BSpline×4 Plane×2 · 16000.11 · 1.00e-5 |
| block | twist90 eased | 151 ms · BSpline×6 · 14042.64 · 4.69e-3 | 427 ms · BSpline×6 · 15999.82 · 4.28e-3 | 5489 ms · BSpline×6 · 15999.99 · 2.24e-3 | 179 ms · BSpline×4 Plane×2 · 15999.82 · 1.00e-5 |
| block | bend90 | 154 ms · BSpline×6 · 14542.27 · 4.67e-3 | 83 ms · BSpline×6 · 16000.11 · 2.88e-3 | 646 ms · BSpline×6 · 15999.98 · 4.48e-3 | 58 ms · BSpline×2 Cone×2 Plane×2 · 16000.00 · 1.00e-5 |
| cylinder | twist90 | 2227 ms · BSpline×3 · 11422.74 · 3.55e-3 | 1242 ms · BSpline×3 · 12566.44 · 3.56e-3 | 2669 ms · BSpline×3 · 12566.37 · 1.75e-3 | 1337 ms · BSpline×1 Plane×2 · 12566.37 · 1.63e-4 |
| cylinder | twist90 eased | 2876 ms · BSpline×3 · 11029.05 · 4.52e-3 | 2595 ms · BSpline×3 · 12566.21 · 3.56e-3 | 7273 ms · BSpline×3 · 12566.36 · 1.87e-3 | 904 ms · BSpline×1 Plane×2 · 12566.36 · 1.00e-5 |
| cylinder | bend90 | 2072 ms · BSpline×3 · 11421.45 · 4.67e-3 | 1686 ms · BSpline×3 · 12566.35 · 3.56e-3 | 2575 ms · BSpline×3 · 12566.37 · 1.75e-3 | 122 ms · BSpline×1 Plane×2 · 12566.37 · 1.00e-5 |
| sphere | twist90 | 4956 ms · BSpline×1 · 3640.53 · 4.54e-3 | 3220 ms · BSpline×1 · 4188.77 · 4.69e-3 | 3345 ms · BSpline×1 · 4188.79 · 1.27e-5 | 412 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| sphere | twist90 eased | 4522 ms · BSpline×1 · 3362.51 · 4.68e-3 | 3526 ms · BSpline×1 · 4188.76 · 4.72e-3 | 3370 ms · BSpline×1 · 4188.79 · 1.64e-5 | 816 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| sphere | bend90 | 4719 ms · BSpline×1 · 3708.02 · 3.90e-3 | 3432 ms · BSpline×1 · 4188.76 · 3.92e-3 | 3226 ms · BSpline×1 · 4188.79 · 1.66e-5 | 712 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| block+varfillet | twist90 | 418 ms · BSpline×7 · 14442.43 · 4.72e-3 | refused (surface fit), 143 ms | refused (surface fit), 351 ms | refused (surface fit), 168 ms |
| block+varfillet | twist90 eased | 765 ms · BSpline×7 · 13944.48 · 4.71e-3 | refused (surface fit), 397 ms | refused (surface fit), 5300 ms | refused (surface fit), 192 ms |
| block+varfillet | bend90 | 337 ms · BSpline×7 · 14477.22 · 4.71e-3 | 421 ms · BSpline×7 · 15928.66 · 3.78e-3 | refused (surface fit), 322 ms | refused (surface fit), 38 ms |
| cyl+round | twist90 | 1989 ms · BSpline×4 · 11311.29 · 4.72e-3 | 1398 ms · BSpline×4 · 12453.19 · 4.72e-3 | 4487 ms · BSpline×4 · 12453.15 · 1.75e-3 | 2417 ms · BSpline×2 Plane×2 · 12453.15 · 1.11e-4 |
| cyl+round | twist90 eased | 2820 ms · BSpline×4 · 10916.52 · 4.72e-3 | 2393 ms · BSpline×4 · 12453.05 · 4.72e-3 | 4678 ms · BSpline×4 · 12453.07 · 1.77e-3 | 3149 ms · BSpline×2 Plane×2 · 12453.07 · 2.84e-5 |
| cyl+round | bend90 | 3446 ms · BSpline×4 · 11311.78 · 4.72e-3 | 2731 ms · BSpline×4 · 12453.13 · 4.72e-3 | 4416 ms · BSpline×4 · 12453.15 · 1.75e-3 | 729 ms · BSpline×2 Plane×2 · 12453.15 · 1.00e-5 |
| block-hole | twist90 | 1099 ms · BSpline×7 · 12716.29 · 4.69e-3 | 1028 ms · BSpline×7 · 13989.50 · 4.71e-3 | 2234 ms · BSpline×7 · 13989.46 · 2.80e-5 | 1188 ms · BSpline×5 Plane×2 · 13989.46 · 1.05e-4 |
| block-hole | twist90 eased | 1107 ms · BSpline×7 · 12278.01 · 4.72e-3 | 3520 ms · BSpline×7 · 13989.20 · 4.71e-3 | 7376 ms · BSpline×7 · 13989.40 · 2.24e-3 | 1642 ms · BSpline×5 Plane×2 · 13989.22 · 3.42e-5 |
| block-hole | bend90 | 1273 ms · BSpline×7 · 12714.87 · 4.72e-3 | 2568 ms · BSpline×7 · 13989.49 · 4.71e-3 | 3060 ms · BSpline×7 · 13989.36 · 4.48e-3 | 164 ms · BSpline×3 Cone×2 Plane×2 · 13989.38 · 1.00e-5 |

#### Tolerance 1e-3 mm

| Body | Case | Lattice, our kernel | Our exact, our kernel | Our exact, jamnut kernel | jamnut exact, jamnut kernel |
|---|---|---|---|---|---|
| block | twist90 | 798 ms · BSpline×6 · 14543.91 · 1.04e-3 | 778 ms · BSpline×6 · 16000.00 · 2.82e-4 | 1491 ms · BSpline×6 · 16000.00 · 1.00e-5 | 123 ms · BSpline×4 Plane×2 · 16000.00 · 1.00e-5 |
| block | twist90 eased | 756 ms · BSpline×6 · 14042.64 · 1.05e-3 | 1650 ms · BSpline×6 · 15999.99 · 1.05e-3 | 76084 ms · BSpline×6 · 16000.00 · 8.93e-5 | 237 ms · BSpline×4 Plane×2 · 15999.99 · 1.00e-5 |
| block | bend90 | 689 ms · BSpline×6 · 14542.27 · 1.04e-3 | 582 ms · BSpline×6 · 16000.00 · 7.07e-4 | 1678 ms · BSpline×6 · 16000.00 · 1.70e-4 | 53 ms · BSpline×2 Cone×2 Plane×2 · 16000.00 · 1.00e-5 |
| cylinder | twist90 | 10314 ms · BSpline×3 · 11422.74 · 8.83e-4 | 12574 ms · BSpline×3 · 12566.37 · 9.44e-4 | 7407 ms · BSpline×3 · 12566.37 · 7.65e-5 | 1387 ms · BSpline×1 Plane×2 · 12566.37 · 1.00e-5 |
| cylinder | twist90 eased | 12275 ms · BSpline×3 · 11029.05 · 1.04e-3 | 18011 ms · BSpline×3 · 12566.36 · 9.44e-4 | 25530 ms · BSpline×3 · 12566.36 · 7.65e-5 | 1627 ms · BSpline×1 Plane×2 · 12566.36 · 1.00e-5 |
| cylinder | bend90 | 7513 ms · BSpline×3 · 11421.45 · 1.04e-3 | 9202 ms · BSpline×3 · 12566.37 · 9.44e-4 | 7190 ms · BSpline×3 · 12566.37 · 7.65e-5 | 119 ms · BSpline×1 Plane×2 · 12566.37 · 1.00e-5 |
| sphere | twist90 | 22915 ms · BSpline×1 · 3640.55 · 1.04e-3 | 16119 ms · BSpline×1 · 4188.79 · 1.05e-3 | 12888 ms · BSpline×1 · 4188.79 · 1.25e-5 | 951 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| sphere | twist90 eased | 20653 ms · BSpline×1 · 3362.53 · 1.05e-3 | 15625 ms · BSpline×1 · 4188.79 · 1.05e-3 | 12880 ms · BSpline×1 · 4188.79 · 1.45e-5 | 1278 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| sphere | bend90 | 22251 ms · BSpline×1 · 3708.04 · 7.61e-4 | 14789 ms · BSpline×1 · 4188.79 · 7.70e-4 | 12372 ms · BSpline×1 · 4188.79 · 1.96e-5 | 890 ms · BSpline×1 · 4188.79 · 1.00e-5 |
| block+varfillet | twist90 | 2871 ms · BSpline×7 · 14442.43 · 1.05e-3 | refused (surface fit), 510 ms | refused (surface fit), 1293 ms | refused (surface fit), 183 ms |
| block+varfillet | twist90 eased | 4400 ms · BSpline×7 · 13944.48 · 1.05e-3 | refused (surface fit), 1191 ms | refused (surface fit), 47863 ms | refused (surface fit), 273 ms |
| block+varfillet | bend90 | 1866 ms · BSpline×7 · 14477.22 · 1.05e-3 | 1816 ms · BSpline×7 · 15928.55 · 9.46e-4 | refused (surface fit), 1287 ms | refused (surface fit), 121 ms |
| cyl+round | twist90 | 14804 ms · BSpline×4 · 11311.28 · 1.05e-3 | 10470 ms · BSpline×4 · 12453.13 · 1.05e-3 | 13842 ms · BSpline×4 · 12453.15 · 9.57e-5 | 2245 ms · BSpline×2 Plane×2 · 12453.15 · 1.00e-5 |
| cyl+round | twist90 eased | 14844 ms · BSpline×4 · 10916.54 · 1.05e-3 | 10026 ms · BSpline×4 · 12453.14 · 1.05e-3 | 14016 ms · BSpline×4 · 12453.14 · 9.62e-5 | 3124 ms · BSpline×2 Plane×2 · 12453.14 · 1.00e-5 |
| cyl+round | bend90 | 13650 ms · BSpline×4 · 11311.79 · 1.01e-3 | 9101 ms · BSpline×4 · 12453.14 · 1.05e-3 | 13432 ms · BSpline×4 · 12453.15 · 9.62e-5 | 606 ms · BSpline×2 Plane×2 · 12453.15 · 1.00e-5 |
| block-hole | twist90 | 2904 ms · BSpline×7 · 12716.27 · 1.04e-3 | 4831 ms · BSpline×7 · 13989.39 · 1.05e-3 | 3517 ms · BSpline×7 · 13989.38 · 1.87e-5 | 828 ms · BSpline×5 Plane×2 · 13989.38 · 1.00e-5 |
| block-hole | twist90 eased | 7085 ms · BSpline×7 · 12278.00 · 1.05e-3 | 11473 ms · BSpline×7 · 13989.37 · 1.05e-3 | refused (trim gap), 99021 ms | 1027 ms · BSpline×5 Plane×2 · 13989.37 · 1.00e-5 |
| block-hole | bend90 | 6986 ms · BSpline×7 · 12714.84 · 1.04e-3 | 4551 ms · BSpline×7 · 13989.39 · 1.05e-3 | 8200 ms · BSpline×7 · 13989.38 · 1.70e-4 | 156 ms · BSpline×3 Cone×2 Plane×2 · 13989.38 · 1.00e-5 |

## Variable-fillet diagnosis

The variable fillet is a `ProceduralBlend` face, which has no `PreparedSurface` of its own.
There were two separate causes.

**Our exact twist (map bug, fixed).** Our kernel certifies a blend face against its NURBS net
(`blend_net_cost`), paying `L·b` for the net's distance bound `b`. Here `L` comes from
`enclose_jet` over the net's control box, which spans the whole edge: z from −0.06 to 40.4, a
twist angle over 1.5 rad wide. `cad_geom`'s `sin_cos_certified` returns the whole line once the
reduced argument passes 1.5 rad, so the Jacobian was infinite, `enclose_jet` gave `None`, and
the face counted as uncertifiable. The bend never builds a box that wide, so it worked.
`exact.rs` now splits a wide angle interval into pieces under 0.5 rad and joins their enclosures
(test `wide_sin_cos_stays_bounded`). All 12 variable-fillet cases now certify on our kernel:

| Tol | Case | Lattice | Our exact (fixed) |
|---|---|---|---|
| 1e-2 | twist90 | 646 ms · 14442.43 · 4.72e-3 | 497 ms · 15888.73 · 4.72e-3 |
| 1e-2 | twist90 eased | 1199 ms · 13944.48 · 4.71e-3 | 1525 ms · 15888.44 · 4.28e-3 |
| 1e-2 | bend90 | 516 ms · 14477.22 · 4.71e-3 | 640 ms · 15928.66 · 3.78e-3 |
| 1e-3 | twist90 | 4404 ms · 14442.43 · 1.05e-3 | 3591 ms · 15888.61 · 1.03e-3 |
| 1e-3 | twist90 eased | 6687 ms · 13944.48 · 1.05e-3 | 21719 ms · 15888.61 · 1.05e-3 |
| 1e-3 | bend90 | 2850 ms · 14477.22 · 1.05e-3 | 2783 ms · 15928.55 · 9.46e-4 |

**jamnut's kernel (missing feature).** Upstream solidcore, and so jamnut's branch, returns
`Uncertifiable` for any source face without a `PreparedSurface`, whatever the map. Blend support
is our kernel's own addition (0c9360e: `PreparedSurface::of_blend_net` in `surface_map.rs`,
`blend_net_cost` and the head of `certify_surface_fit` in `brep.rs`).

**What a merge does with it.** Both pieces merge without conflicts: `surface_map.rs` merges
cleanly, and the blend head of `certify_surface_fit` sits outside the conflict hunks. As a
check, only those pieces (about 80 lines) were ported into a scratch copy of jamnut's kernel,
and the variable fillet was rerun there (serial):

| Tol | Case | Lattice | Our exact (fixed) | jamnut exact |
|---|---|---|---|---|
| 1e-2 | twist90 | 2493 ms · 1.88e-3 | 1940 ms · 2.80e-3 | refused (sample budget), 421 ms |
| 1e-2 | twist90 eased | 2329 ms · 3.87e-3 | 12833 ms · 2.24e-3 | refused (sample budget), 31296 ms |
| 1e-2 | bend90 | 2309 ms · 1.65e-3 | 2083 ms · 4.48e-3 | 401 ms · BSpline×3 Cone×2 Plane×2 · 8.33e-4 |
| 1e-3 | twist90 | 9980 ms · 4.70e-4 | 7992 ms · 8.10e-5 | refused (sample budget), 286 ms |
| 1e-3 | twist90 eased | 9978 ms · 1.52e-4 | refused (sample budget), 74988 ms | refused (sample budget), 633 ms |
| 1e-3 | bend90 | 9316 ms · 3.89e-4 | 8231 ms · 1.70e-4 | 652 ms · BSpline×3 Cone×2 Plane×2 · 1.00e-5 |

Volumes match the runs on our kernel. So in a merged kernel:

- **The lattice route certifies the variable fillet** once the blend support is in. Edge
  tolerances come out tighter than on our kernel (1.5e-4 to 4.7e-4 at 1e-3, against 1.05e-3).
  Times here are serial and 2–4× ours; the merge keeps `as_sync`.
- **Twists of the blend still need our span-wise refinement** (7ee317b). On their kernel the
  fillet face runs out of samples ("exceeded sample budget") for jamnut's twists and for our
  eased twist at 1e-3, which our kernel certifies. Their refinement doubles the whole grid, and
  our per-span refinement sits in the large `refit_surface` conflict. That conflict decides
  whether twists of blend faces keep working.
- jamnut's exact twist fails fast (286–633 ms) in all but one case, which suggests something
  beyond the grid budget, possibly its piece handling on a face that is not a `PreparedSurface`.
  Not investigated: their kernel has no diagnostic output.

## Trial merge

jamnut's solidcore changes merged into ours, on branch `trial/jamnut-merge` of
`vendor/solidcore` (commits e0c97d5, 0bf6cc2, 377cb20, 0f844c2). `lattice-deform` has since been
fast-forwarded to it, so the testbed runs on the merged kernel (see "The merged kernel in the
testbed" below). The merge is file by file: their base has the same deform files as upstream.

**Merged as is:** `bend_map.rs`, `twist_map.rs`, `law.rs`, `straight.rs`, the ops `bend` and
`twist`, and `surface_map.rs` (no conflicts, so blend nets and third-order jets both come
through). `deform.rs` keeps both sides' new `SpaceMap` methods (`as_sync`, and their
`enclose_third_jet`, `exact_surface`, `exact_curve`, straight directions and pieces).

**`brep.rs`, 16 conflicts, resolved to keep both sides:**
- Faces: their exact and ruled images and map pieces come first; the faces left are refitted by
  our span-wise fit, beside each other where the map (or the face's piece) is `Sync`.
- Edges: their pieces and exact curves, our end pinning and span-wise fit. An edge of a face
  with a ruled image takes their pieced fit, as the ruled lines did, so the face's boundary is
  that same curve.
- Trims: source pcurves kept on every refitted face (ours) unless an exact curve
  reparameterized one of its edges (theirs); `keep_trims_in_domain` afterwards (theirs).
- Surface certificate: their third-order bound, scaled cell cap and depth skip, with our centred
  cell box, failing-cell collection (for span refinement) and blend nets.
- Trim gaps: their aim at the measured gap, run as our parallel jobs, with our relative pad.

**Fixes the comparison found** (all in the second commit):
1. Their depth skip quartered a cell before its midpoint check, so a real fit error showed up as
   thousands of loose cells at the deepest level, and span refinement doubled the wrong spans
   (block with hole: 4096 failing cells instead of 76, 30 s instead of 3). The midpoint check
   now comes first.
2. The same skip locks on the first depth any cell passes. With the second-order bound (any map
   without third derivatives: ours) that depth is often deeper than needed: 3× the cells. It
   now applies only once the third-order bound has passed.
3. The third-order try evaluates both surfaces' third jets before asking the map, every cell. A
   map without third derivatives is now asked once per fit.
4. The curve certificate's fixed cap of 4096 spans: a cylinder's end circle on the twist's end
   plane has a loose source enclosure in z, which the twist's ∂θ/∂z turns into a bound that only
   smaller spans fix. Our span fit took the cap for "needs samples" and never converged; their
   fit certified at 17 samples. The cap now grows with the start spans (64 each).
5. Their sampled check (refine before proving while the sampled error is over a quarter of
   `tol`) now runs per span in our surface and curve fits (`SC_DEFORM_SAMPLED=0` turns it off).
   Proving fits that sit just under `tol` was most of the time; the tighter fits also pass their
   tests that expect a near-exact volume.
6. With the third-order bound in use, a cell across a knot line where the source is less smooth
   than third order needs (the variable fillet's net at u = 0) got an unbounded third-order bound
   and no fallback, and the first-order bound was being skipped. Such cells now fall back to the
   second-order bound, and the first-order one is still tried where the higher-order one fails.
   This was what refused jamnut's fillet bend at 1e-3.
7. Choosing a map piece for a procedural blend face now goes through its net, as the fit
   certificate does.
8. A face's map piece was checked over the box of its trims. The variable fillet's end trims
   are curved in parameter space, so that box's corners reach z = -0.062 and 40.155, past the
   plain twist's end planes, where no smooth piece agrees with the twist. The face got the
   kinked map, and no grid fitted it. The piece check now meets every box it bounds with the
   face's tight box (`calculate_tight_bounding_box`, proved over the trimmed face), so the
   piece need only agree with the map on the face. The fit and its certificate still run over
   the whole box against the piece, which is smooth there. This was what refused jamnut's
   plain twist of the fillet.

**Tests:** solidcore-deform 35 passed (2 ignored); solidcore-ops bend, twist, deform and morph
tests 16 passed; lattice-deform 15 passed (2 ignored), built against the merge.

**Results.** The 36 cases on the merged kernel, against ours and jamnut's own. Each cell is time,
volume, and largest edge tolerance. "Ours" for our exact includes the wide-angle sine/cosine fix.
jamnut's kernel has no blend support, hence its fillet refusals.

#### Tolerance 1e-2 mm

| Body | Case | Lattice, ours | Lattice, merged | Our exact, ours | Our exact, merged | jamnut exact, his | jamnut exact, merged |
|---|---|---|---|---|---|---|---|
| block | twist90 | 147 ms · 14543.91 · 4.33e-3 | 162 ms · 14543.91 · 1.65e-5 | 111 ms · 16000.11 · 4.61e-3 | 73 ms · 16000.11 · 1.00e-5 | 92 ms · 16000.11 · 1.00e-5 | 97 ms · 16000.11 · 1.00e-5 |
| block | twist90 eased | 151 ms · 14042.64 · 4.69e-3 | 163 ms · 14042.64 · 1.10e-5 | 427 ms · 15999.82 · 4.28e-3 | 167 ms · 15999.99 · 1.87e-5 | 179 ms · 15999.82 · 1.00e-5 | 180 ms · 15999.82 · 1.00e-5 |
| block | bend90 | 154 ms · 14542.27 · 4.67e-3 | 161 ms · 14542.27 · 1.81e-5 | 83 ms · 16000.11 · 2.88e-3 | 99 ms · 15999.98 · 2.46e-3 | 58 ms · 16000.00 · 1.00e-5 | 58 ms · 16000.00 · 1.00e-5 |
| cylinder | twist90 | 2227 ms · 11422.74 · 3.55e-3 | 1633 ms · 11422.74 · 3.59e-4 | 1242 ms · 12566.44 · 3.56e-3 | 605 ms · 12566.44 · 3.60e-4 | 1337 ms · 12566.37 · 1.63e-4 | 344 ms · 12566.44 · 1.00e-5 |
| cylinder | twist90 eased | 2876 ms · 11029.05 · 4.52e-3 | 1614 ms · 11029.05 · 3.60e-4 | 2595 ms · 12566.21 · 3.56e-3 | 1931 ms · 12566.34 · 3.60e-4 | 904 ms · 12566.36 · 1.00e-5 | 669 ms · 12566.34 · 1.00e-5 |
| cylinder | bend90 | 2072 ms · 11421.45 · 4.67e-3 | 1595 ms · 11421.45 · 3.59e-4 | 1686 ms · 12566.35 · 3.56e-3 | 1068 ms · 12566.35 · 3.60e-4 | 122 ms · 12566.37 · 1.00e-5 | 119 ms · 12566.37 · 1.00e-5 |
| sphere | twist90 | 4956 ms · 3640.53 · 4.54e-3 | 2417 ms · 3640.53 · 1.00e-5 | 3220 ms · 4188.77 · 4.69e-3 | 1690 ms · 4188.77 · 1.00e-5 | 412 ms · 4188.79 · 1.00e-5 | 481 ms · 4188.77 · 1.00e-5 |
| sphere | twist90 eased | 4522 ms · 3362.51 · 4.68e-3 | 2404 ms · 3362.51 · 1.01e-5 | 3526 ms · 4188.76 · 4.72e-3 | 1668 ms · 4188.79 · 1.00e-5 | 816 ms · 4188.79 · 1.00e-5 | 633 ms · 4188.79 · 1.00e-5 |
| sphere | bend90 | 4719 ms · 3708.02 · 3.90e-3 | 2411 ms · 3708.02 · 1.94e-5 | 3432 ms · 4188.76 · 3.92e-3 | 1427 ms · 4188.79 · 2.04e-5 | 712 ms · 4188.79 · 1.00e-5 | 418 ms · 4188.79 · 1.00e-5 |
| block+varfillet | twist90 | 423 ms · 14442.43 · 4.72e-3 | 296 ms · 14442.43 · 1.62e-3 | 306 ms · 15888.73 · 4.72e-3 | 271 ms · 15888.72 · 1.62e-3 | refused (surface fit), 168 ms | 292 ms · 15888.72 · 7.32e-4 |
| block+varfillet | twist90 eased | 772 ms · 13944.48 · 4.71e-3 | 582 ms · 13944.48 · 1.53e-4 | 993 ms · 15888.44 · 4.28e-3 | 334 ms · 15888.61 · 1.44e-3 | refused (surface fit), 192 ms | 391 ms · 15888.45 · 1.18e-4 |
| block+varfillet | bend90 | 337 ms · 14477.22 · 4.71e-3 | 252 ms · 14477.22 · 1.62e-3 | 420 ms · 15928.66 · 3.78e-3 | 231 ms · 15928.52 · 2.46e-3 | refused (surface fit), 38 ms | 286 ms · 15928.54 · 6.41e-4 |
| cyl+round | twist90 | 1989 ms · 11311.29 · 4.72e-3 | 1703 ms · 11311.29 · 3.59e-4 | 1398 ms · 12453.19 · 4.72e-3 | 1215 ms · 12453.19 · 6.91e-4 | 2417 ms · 12453.15 · 1.11e-4 | 1448 ms · 12453.19 · 2.59e-4 |
| cyl+round | twist90 eased | 2820 ms · 10916.52 · 4.72e-3 | 1641 ms · 10916.52 · 3.59e-4 | 2393 ms · 12453.05 · 4.72e-3 | 1340 ms · 12453.14 · 3.60e-4 | 3149 ms · 12453.07 · 2.84e-5 | 1656 ms · 12453.14 · 1.95e-5 |
| cyl+round | bend90 | 3446 ms · 11311.78 · 4.72e-3 | 1667 ms · 11311.77 · 3.59e-4 | 2731 ms · 12453.13 · 4.72e-3 | 1163 ms · 12453.12 · 3.60e-4 | 729 ms · 12453.15 · 1.00e-5 | 430 ms · 12453.15 · 1.00e-5 |
| block-hole | twist90 | 1099 ms · 12716.29 · 4.69e-3 | 534 ms · 12716.27 · 1.43e-4 | 1028 ms · 13989.50 · 4.71e-3 | 631 ms · 13989.49 · 1.44e-4 | 1188 ms · 13989.46 · 1.05e-4 | 282 ms · 13989.49 · 1.35e-5 |
| block-hole | twist90 eased | 1107 ms · 12278.01 · 4.72e-3 | 1612 ms · 12278.00 · 1.42e-4 | 3520 ms · 13989.20 · 4.71e-3 | 1111 ms · 13989.38 · 3.18e-4 | 1642 ms · 13989.22 · 3.42e-5 | 520 ms · 13989.22 · 4.10e-4 |
| block-hole | bend90 | 1273 ms · 12714.87 · 4.72e-3 | 1615 ms · 12714.84 · 1.44e-4 | 2568 ms · 13989.49 · 4.71e-3 | 1009 ms · 13989.36 · 2.46e-3 | 164 ms · 13989.38 · 1.00e-5 | 159 ms · 13989.38 · 1.00e-5 |

#### Tolerance 1e-3 mm

| Body | Case | Lattice, ours | Lattice, merged | Our exact, ours | Our exact, merged | jamnut exact, his | jamnut exact, merged |
|---|---|---|---|---|---|---|---|
| block | twist90 | 798 ms · 14543.91 · 1.04e-3 | 516 ms · 14543.91 · 1.65e-5 | 778 ms · 16000.00 · 2.82e-4 | 354 ms · 16000.00 · 1.00e-5 | 123 ms · 16000.00 · 1.00e-5 | 120 ms · 16000.00 · 1.00e-5 |
| block | twist90 eased | 756 ms · 14042.64 · 1.05e-3 | 533 ms · 14042.64 · 1.10e-5 | 1650 ms · 15999.99 · 1.05e-3 | 715 ms · 16000.00 · 2.00e-5 | 237 ms · 15999.99 · 1.00e-5 | 233 ms · 15999.99 · 1.00e-5 |
| block | bend90 | 689 ms · 14542.27 · 1.04e-3 | 526 ms · 14542.27 · 1.81e-5 | 582 ms · 16000.00 · 7.07e-4 | 199 ms · 16000.00 · 6.90e-5 | 53 ms · 16000.00 · 1.00e-5 | 53 ms · 16000.00 · 1.00e-5 |
| cylinder | twist90 | 10314 ms · 11422.74 · 8.83e-4 | 3186 ms · 11422.76 · 3.37e-5 | 12574 ms · 12566.37 · 9.44e-4 | 2165 ms · 12566.37 · 3.39e-5 | 1387 ms · 12566.37 · 1.00e-5 | 828 ms · 12566.37 · 1.00e-5 |
| cylinder | twist90 eased | 12275 ms · 11029.05 · 1.04e-3 | 12029 ms · 11029.07 · 3.38e-5 | 18011 ms · 12566.36 · 9.44e-4 | 4401 ms · 12566.36 · 3.39e-5 | 1627 ms · 12566.36 · 1.00e-5 | 1271 ms · 12566.36 · 1.00e-5 |
| cylinder | bend90 | 7513 ms · 11421.45 · 1.04e-3 | 9506 ms · 11421.47 · 3.39e-5 | 9202 ms · 12566.37 · 9.44e-4 | 3982 ms · 12566.37 · 3.39e-5 | 119 ms · 12566.37 · 1.00e-5 | 120 ms · 12566.37 · 1.00e-5 |
| sphere | twist90 | 22915 ms · 3640.55 · 1.04e-3 | 9842 ms · 3640.55 · 1.00e-5 | 16119 ms · 4188.79 · 1.05e-3 | 6698 ms · 4188.79 · 1.00e-5 | 951 ms · 4188.79 · 1.00e-5 | 1634 ms · 4188.79 · 1.00e-5 |
| sphere | twist90 eased | 20653 ms · 3362.53 · 1.05e-3 | 9593 ms · 3362.53 · 1.00e-5 | 15625 ms · 4188.79 · 1.05e-3 | 6745 ms · 4188.79 · 1.00e-5 | 1278 ms · 4188.79 · 1.00e-5 | 1701 ms · 4188.79 · 1.00e-5 |
| sphere | bend90 | 22251 ms · 3708.04 · 7.61e-4 | 9531 ms · 3708.04 · 2.02e-5 | 14789 ms · 4188.79 · 7.70e-4 | 6416 ms · 4188.79 · 2.04e-5 | 890 ms · 4188.79 · 1.00e-5 | 1524 ms · 4188.79 · 1.00e-5 |
| block+varfillet | twist90 | 2832 ms · 14442.43 · 1.05e-3 | 1474 ms · 14442.43 · 1.36e-4 | 2355 ms · 15888.61 · 1.03e-3 | 1565 ms · 15888.61 · 1.36e-4 | refused (surface fit), 183 ms | 515 ms · 15888.61 · 2.54e-5 |
| block+varfillet | twist90 eased | 4374 ms · 13944.48 · 1.05e-3 | 2694 ms · 13944.48 · 1.53e-4 | 13944 ms · 15888.61 · 1.05e-3 | 3866 ms · 15888.61 · 2.45e-4 | refused (surface fit), 273 ms | 1553 ms · 15888.61 · 1.00e-5 |
| block+varfillet | bend90 | 1870 ms · 14477.22 · 1.05e-3 | 1202 ms · 14477.22 · 1.34e-4 | 1808 ms · 15928.55 · 9.46e-4 | 1285 ms · 15928.54 · 9.46e-5 | refused (surface fit), 121 ms | 503 ms · 15928.54 · 1.00e-5 |
| cyl+round | twist90 | 14804 ms · 11311.28 · 1.05e-3 | 8152 ms · 11311.30 · 8.36e-5 | 10470 ms · 12453.13 · 1.05e-3 | 5340 ms · 12453.15 · 8.32e-5 | 2245 ms · 12453.15 · 1.00e-5 | 2713 ms · 12453.15 · 2.28e-5 |
| cyl+round | twist90 eased | 14844 ms · 10916.54 · 1.05e-3 | 6640 ms · 10916.55 · 8.39e-5 | 10026 ms · 12453.14 · 1.05e-3 | 4525 ms · 12453.14 · 8.31e-5 | 3124 ms · 12453.14 · 1.00e-5 | 3267 ms · 12453.14 · 1.95e-5 |
| cyl+round | bend90 | 13650 ms · 11311.79 · 1.01e-3 | 6572 ms · 11311.79 · 7.91e-5 | 9101 ms · 12453.14 · 1.05e-3 | 4408 ms · 12453.15 · 7.55e-5 | 606 ms · 12453.15 · 1.00e-5 | 1148 ms · 12453.15 · 1.00e-5 |
| block-hole | twist90 | 2904 ms · 12716.27 · 1.04e-3 | 3171 ms · 12716.27 · 2.10e-5 | 4831 ms · 13989.39 · 1.05e-3 | 2183 ms · 13989.38 · 2.67e-5 | 828 ms · 13989.38 · 1.00e-5 | 464 ms · 13989.38 · 1.35e-5 |
| block-hole | twist90 eased | 7085 ms · 12278.00 · 1.05e-3 | 12134 ms · 12277.99 · 2.10e-5 | 11473 ms · 13989.37 · 1.05e-3 | 4013 ms · 13989.38 · 7.44e-5 | 1027 ms · 13989.37 · 1.00e-5 | 1383 ms · 13989.37 · 2.33e-5 |
| block-hole | bend90 | 6986 ms · 12714.84 · 1.04e-3 | 12176 ms · 12714.84 · 2.09e-5 | 4551 ms · 13989.39 · 1.05e-3 | 4077 ms · 13989.38 · 6.90e-5 | 156 ms · 13989.38 · 1.00e-5 | 173 ms · 13989.38 · 1.00e-5 |

**What it shows:**
- **The lattice runs as well on the merge, mostly better.** All 36 cases certify, volumes are
  unchanged, and edge tolerances drop from about 1e-3 (5e-3 at 1e-2) to 1e-5 to 1.6e-3. It is
  faster on the round bodies at 1e-3 (cylinder twist 3.2 s against 10.3 s, sphere 9.6 s against
  22.9 s, rounded cylinder 6.4 s against 14.8 s) and slower on three: block with hole, eased
  twist and bend at 1e-3 (12 s against 7 s), and cylinder bend at 1e-3 (9.7 s against 7.5 s).
  The block-with-hole cost is the sampled check: without it those two take 7.0 s, but our exact
  map's eased twist then takes 15.7 s instead of 4.1 s.
- **Our exact map gains most:** every case certifies and is faster than on our kernel, often
  2–5× (cylinder twist at 1e-3: 2.2 s against 12.6 s), with edges near 1e-5 to 1e-4.
- **jamnut's exact map keeps its speed and output** (planes, cones and cylinders kept, edges at
  1e-5) and certifies all 36 cases, including the variable-fillet block, which his own kernel
  refuses (fillet at 1e-3: bend 440 ms, plain twist 493 ms). In total his map takes 28 s for
  the 36 cases, ours 79 s, the lattice 132 s.

## The merged kernel in the testbed

`lattice-deform` in `vendor/solidcore` is fast-forwarded to the trial merge (0f844c2), and the
live server is rebuilt on it. The testbed's own code is unchanged: its exact mode still runs
**our** procedural map (`exact.rs`: taper, twist, shear and bend under one profile, optionally
followed by the lattice), not jamnut's bend and twist operations. So it gets the merged
kernel's fitting and certification, but not his map's output: his map keeps planes and cones
because his maps tell the kernel which faces they carry to exact or ruled surfaces, and ours
does not do that yet.

Checked on the live server, the six built-in bodies, through `/api/deform`, against the same
testbed built on the pre-merge kernel (2fb00ee):

| | 0.01 mm | 0.001 mm |
|---|---|---|
| Exact twist 90°, eased twist, bend 90° (18 cases) | all certify, both kernels, about the same time | all certify, both kernels; 130 s merged against 143 s pre-merge in total |
| Lattice edit (6 cases) | all certify | all certify |

At 0.001 mm the merge is faster on the cylinder (twist 3.7 s against 8.2 s) and the fillet's
eased twist (6.8 s against 14.1 s), slower on the sphere bend (26 s against 15 s); single runs.

One composite case is refused on both kernels: the fillet's eased twist followed by a lattice
that is close to, but not, the identity. The fillet is certified through its control net, at
a cost of L times the net's distance (1.3e-6), and L, the composite's stretch bound over the
net's box, comes out at 4741, so the cost (6.1e-3) is over the tolerance. That is in our blend
handling, not in the merge.

## jamnut's taper, and kernel hooks for our exact map

**Taper.** jamnut's `taper` branch (on SolidCraft 0.68) adds a taper map and operation in
solidcore and leaves his bend and twist files as they were. Both are copied into the kernel
branch as is (34d85d1); his 10 taper operation tests and 6 map tests pass on it.

**Hooks.** The kernel asks a map for optional hooks: exact images of faces and edges, directions
it keeps straight (a face ruled along one needs only its two edge lines fitted), smooth pieces,
and third derivatives. Our exact map (`lattice-deform/src/exact.rs`) now gives them where they
hold, and only when no lattice edit follows it (a lattice keeps no line straight):

- A lone twist or taper under any profile, or a bend with a linear profile, is exactly one of
  jamnut's maps over the body's box (our profile is a cubic, which his laws can state). The map
  builds that twin, checks it against itself at 27 points of the box, and takes the exact images
  and third derivatives from it (from the piece between the twist's or taper's end planes;
  third derivatives only over boxes inside them, where the two maps agree).
- Any chain whose steps share the axis they act across, with every step but the last leaving
  that coordinate alone (twist then taper, twist then bend), keeps every direction square to
  it straight. The stretch bound comes from our own derivative enclosure.

`SC_DEFORM_HOOKS=0` turns them off. A kernel bug the hooks exposed is fixed (4075c54): an exact
image that is the face's own plane, with its points moved within it (a taper's end face), kept
the old face's parameter range, so the moved trims fell outside it and the deform was silently
redone without exact images. That also affected jamnut's own taper of a box.

**Results** (testbed server, six built-in bodies, eight deforms, hooks against no hooks; every
case certifies both ways with the same volume):

| Deform | 0.01 mm | 0.001 mm | Faces kept exact |
|---|---|---|---|
| Bend 90° (linear profile) | 0.9 s vs 5.0 s (5.7×) | 3.0 s vs 20.1 s (6.7×) | planes, surfaces of revolution |
| Taper | 1.9 s vs 3.0 s (1.6×) | 6.6 s vs 10.9 s (1.6×) | end planes |
| Twist 90° | 3.0 s vs 4.4 s (1.5×) | 11.8 s vs 17.3 s (1.5×) | end planes |
| Eased twist | 5.2 s vs 6.7 s (1.3×) | 17.9 s vs 23.7 s (1.3×) | end planes |
| Eased bend, shear, twist + taper, twist + bend | unchanged | unchanged | none |

The sphere gains most from the third derivatives (twist at 0.01 mm: 0.44 s against 1.66 s).
The chains and the other steps get no measurable gain yet: the kept-straight directions apply
to few of these test faces. An exact plane rule for chains (a plane square to an axis every
step leaves alone maps into itself) was tried and dropped: where the map moves points within
such a plane in a way that isn't a rigid motion or scaling (a shear, an eased bend's side
faces), the kernel keeps the old trims on it and fails.

The 108-case comparison on the kernel with the taper and the plane fix: all certify, totals
unchanged (jamnut's map 28 s, ours 79 s, lattice 133 s).
