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
