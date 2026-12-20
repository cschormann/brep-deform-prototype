# Robustness run 1: six bodies at the maps' weak points

20 December 2026. Testbed at the commit with this file, `scripts/robust_cases.py` against a trial
server. Tolerance 0.01 mm per 40 mm of the body's size. Volumes are the kernel's. In the face
counts the kernel calls a cylinder `Cone`.

The bodies (built in `serve.rs`):

| Body | What it is | What it goes after |
|---|---|---|
| Lying cylinder | r 8 along X, x −15…15 | A range plane at z = ±8 only touches its side, along a line; planes just inside cut caps 2.5 and 0.36 mm wide |
| Stepped block | The block with its +X half cut down to z = 20 | A range plane at 20 lies on the step's face |
| Wedge on the axis | A quarter cylinder (r 12) with one edge on the Z axis | Points held by the twist and taper; a line of them on the body |
| Tube | r 10 outside, 4 inside, about Z | A twist about Z takes both sides onto themselves |
| Thick block | 30 thick along X | Bends at the fold: over the range z 10…30 the inner side reaches the bend's centre at 76.4° (jamnut's at R 15) |
| Block ×0.01, Block ×100 | The block at 1/100 and 100 times its size | Whether results scale with the body |

## What it found

- **61 cases, 56 certified, all of them valid and outward.** Four were refused because the
  bend folds the body (ours past 76.4°, jamnut's below R 15), as they should be. One, our bend
  at 76° (r 15.08, det J down to 0.3 %), came back undecided after 3.4 s: an honest answer
  this close to the fold.
- **Fixed: our fold check was too strict.** It looked over the cage's box, padded by 2 %, so a
  bend whose fold lay in the padding, outside the body, was refused (75° on the thick block,
  r 15.3). It now looks over the body's own box, 0.1 % wider. 75° certifies.
- **Range planes that only touch a face, or lie on one, are fine.** A plane tangent to the
  lying cylinder at its top is left out (one split, not two); planes leaving caps 2.5 and
  0.36 mm wide split cleanly. A plane on the stepped block's step face splits the rest of the
  body and leaves the face whole. Ours and jamnut's give the same volumes and face kinds.
- **An edge on the twist axis is fine** for ours and jamnut's, twist and taper.
- **The tube's sides come back as B-splines**, ours and jamnut's alike, though a twist about
  their axis takes each of them onto itself: an exact-surface hook could keep them cylinders.
  The parts held rigid past a shortened range do stay cylinders.
- **Results scale with the body.** Volumes scale by exactly 10⁻⁶ and 10⁶ and the face kinds
  are the same at all three sizes. At 1/100 the edge tolerances stop at the kernel's floor
  (about 1.8·10⁻⁵ mm) instead of shrinking with the body: still inside the tolerance asked
  for (2.5·10⁻⁴ mm there), but a fifth of it.
- Our bend makes the bent side faces surfaces of revolution; jamnut's makes them cylinders.
- Not yet covered: the "lattice lean" cases are shears, which cannot fold, so the lattice's
  fold refusal still wants a case of its own.

## All cases

| Body | Case | Result | ms | Split | Volume before → after | Edge tol | Faces after |
|---|---|---|---|---|---|---|---|
| Lying cylinder | twist Z 90, full range (planes at the tangent lines) | ok | 2017 | – | 6031.8579 → 6031.862 | 0.0013 | BSpline 3 |
| Lying cylinder | twist Z 90, z -4..8 (end tangent at the top) | ok | 1875 | 1 | 6031.8579 → 6031.8689 | 0.0023 | BSpline 4, Cone 1, Plane 2 |
| Lying cylinder | twist Z 90, z -4..7.9 (cap 2.5 wide) | ok | 2547 | 2 | 6031.8579 → 6031.8682 | 0.0023 | BSpline 4, Cone 3, Plane 4 |
| Lying cylinder | twist Z 90, z -4..7.999 (cap 0.36 wide) | ok | 2915 | 2 | 6031.8579 → 6031.8688 | 0.0023 | BSpline 4, Cone 3, Plane 4 |
| Lying cylinder | twist X 90, x -5..5 (about its own axis) | ok | 2026 | 2 | 6031.8579 → 6031.8544 | 0.00054 | BSpline 1, Cone 2, Plane 2 |
| Lying cylinder | bend about Y 60, x -5..5 | ok | 4678 | 2 | 6031.8579 → 6031.8512 | 0.0011 | BSpline 4, SurfOfRevolution 1 |
| Lying cylinder | jamnut twist Z 90, z -4..8 | ok | 2119 | – | 6031.8579 → 6031.8689 | 0.0024 | BSpline 4, Cone 1, Plane 2 |
| Lying cylinder | jamnut twist Z 90, z -4..7.999 | ok | 2158 | – | 6031.8579 → 6031.8688 | 0.0024 | BSpline 4, Cone 3, Plane 4 |
| Lying cylinder | lattice lean 0.2 | ok | 1437 | – | 6031.8579 → 6031.8478 | 0.00035 | BSpline 3 |
| Stepped block | twist Z 90, z 20..40 (start on the step) | ok | 518 | 1 | 12000.0 → 12000.0275 | 6.4e-05 | BSpline 4, Plane 7 |
| Stepped block | twist Z 90, z 0..20 (end on the step) | ok | 644 | 1 | 12000.0 → 12000.055 | 7.3e-05 | BSpline 4, Plane 7 |
| Stepped block | twist Z 90, z 10..30 (across the step) | ok | 836 | 2 | 12000.0 → 12000.035 | 0.0017 | BSpline 5, Plane 11 |
| Stepped block | taper 0.5, z 20..40 | ok | 43 | 1 | 12000.0 → 18370.3704 | 1e-05 | BSpline 8, Plane 3 |
| Stepped block | bend about Y 60, z 20..40 | ok | 84 | 1 | 12000.0 → 13047.1976 | 2.1e-05 | BSpline 7, SurfOfRevolution 4 |
| Stepped block | jamnut twist Z 90, z 20..40 | ok | 681 | – | 12000.0 → 12000.0275 | 6.4e-05 | BSpline 4, Plane 7 |
| Stepped block | jamnut twist Z 90, z 0..20 | ok | 647 | – | 12000.0 → 12000.055 | 7.3e-05 | BSpline 4, Plane 7 |
| Stepped block | lattice lean 0.2 | ok | 68 | – | 12000.0 → 12000.0 | 1e-05 | BSpline 8 |
| Wedge on the axis | twist Z 90, axis on the edge, full | ok | 797 | – | 4523.8934 → 4523.8943 | 0.0019 | BSpline 3, Plane 2 |
| Wedge on the axis | twist Z 90, axis on the edge, z 10..30 | ok | 1144 | 2 | 4523.8934 → 4523.8935 | 0.002 | BSpline 3, Cone 2, Plane 6 |
| Wedge on the axis | taper 0.5, axis on the edge, full | ok | 362 | – | 4523.8934 → 4691.4455 | 0.00063 | BSpline 3, Plane 2 |
| Wedge on the axis | twist Z 90, axis at the box centre | ok | 953 | – | 4523.8934 → 4523.9251 | 0.00079 | BSpline 3, Plane 2 |
| Wedge on the axis | jamnut twist Z 90 on the edge | ok | 457 | – | 4523.8934 → 4523.8943 | 0.0018 | BSpline 3, Plane 2 |
| Wedge on the axis | jamnut taper 0.5 on the edge | ok | 166 | – | 4523.8934 → 2638.9381 | 0.00069 | BSpline 3, Plane 2 |
| Wedge on the axis | lattice lean 0.2 | ok | 354 | – | 4523.8934 → 4523.8939 | 0.00048 | BSpline 5 |
| Tube | twist Z 90, full | ok | 1634 | – | 10555.7513 → 10555.82 | 0.00035 | BSpline 2, Plane 2 |
| Tube | twist Z 90, z 10..30 | ok | 4340 | 2 | 10555.7513 → 10555.7422 | 0.001 | BSpline 2, Cone 4, Plane 2 |
| Tube | twist Z 90, eased, full | ok | 2016 | – | 10555.7513 → 10555.6952 | 0.00038 | BSpline 2, Plane 2 |
| Tube | taper 0.5, full | ok | 1110 | – | 10555.7513 → 10946.6868 | 4.8e-05 | BSpline 2, Plane 2 |
| Tube | jamnut twist Z 90 | ok | 1542 | – | 10555.7513 → 10555.82 | 0.00033 | BSpline 2, Plane 2 |
| Tube | jamnut taper 0.5 | ok | 951 | – | 10555.7513 → 6157.5113 | 0.00033 | BSpline 2, Plane 2 |
| Thick block | bend about Y 70 (r 16.4) | ok | 94 | 2 | 24000.0 → 24000.0 | 2.1e-05 | BSpline 10, SurfOfRevolution 4 |
| Thick block | bend about Y 75 (r 15.3) | ok | 512 | 2 | 24000.0 → 24000.0 | 2.1e-05 | BSpline 10, SurfOfRevolution 4 |
| Thick block | bend about Y 76 (r 15.08) | refused: could not prove the deformation free of folds (det J > 0) | 3378 | 2 | – | – | – |
| Thick block | bend about Y 76.6 (r 14.96, folds) | refused: the deformation folds space (det J <= 0) | 3 | 2 | – | – | – |
| Thick block | bend about Y 78 (r 14.7, folds) | refused: the deformation folds space (det J <= 0) | 2 | 2 | – | – | – |
| Thick block | bend about Y 100 (r 11.5, folds) | refused: the deformation folds space (det J <= 0) | 2 | 2 | – | – | – |
| Thick block | jamnut bend R 16 | ok | 242 | – | 24000.0 → 24000.0 | 2.1e-05 | BSpline 2, Cone 2, Plane 2 |
| Thick block | jamnut bend R 15.2 | ok | 250 | – | 24000.0 → 24000.0 | 2.1e-05 | BSpline 2, Cone 2, Plane 2 |
| Thick block | jamnut bend R 14 (folds) | refused: the bend is tighter than the part: some of it lies on or past the bend axis; use a larger radius, or a neutral plane nearer that side of the part | 4 | – | – | – | – |
| Thick block | lattice lean 0.9 (a shear: cannot fold) | ok | 71 | – | 24000.0 → 24000.0 | 1e-05 | BSpline 6 |
| Block ×0.01 | twist Z 90, full | ok | 56 | – | 0.016 → 0.016 | 1.8e-05 | BSpline 4, Plane 2 |
| Block ×0.01 | twist Z 90, z 10..30 | ok | 132 | 2 | 0.016 → 0.016 | 1.8e-05 | BSpline 4, Plane 10 |
| Block ×0.01 | bend about Y 60, z 10..30 | ok | 57 | 2 | 0.016 → 0.016 | 2.1e-05 | BSpline 10, SurfOfRevolution 4 |
| Block ×0.01 | taper 0.5, z 10..30, eased | ok | 67 | 2 | 0.016 → 0.0173 | 1.9e-05 | BSpline 12, Plane 2 |
| Block ×0.01 | jamnut twist Z 90, z 10..30 | ok | 166 | – | 0.016 → 0.016 | 1.8e-05 | BSpline 4, Plane 10 |
| Block ×0.01 | jamnut bend R 25.5 | ok | 43 | – | 0.016 → 0.016 | 1.9e-05 | BSpline 2, Cone 2, Plane 2 |
| Block ×0.01 | lattice lean 0.2 | ok | 48 | – | 0.016 → 0.016 | 1e-05 | BSpline 6 |
| Block | twist Z 90, full | ok | 92 | – | 16000.0 → 16000.1096 | 1e-05 | BSpline 4, Plane 2 |
| Block | twist Z 90, z 10..30 | ok | 692 | 2 | 16000.0 → 16000.0553 | 6.4e-05 | BSpline 4, Plane 10 |
| Block | bend about Y 60, z 10..30 | ok | 76 | 2 | 16000.0 → 16000.0 | 2.1e-05 | BSpline 10, SurfOfRevolution 4 |
| Block | taper 0.5, z 10..30, eased | ok | 97 | 2 | 16000.0 → 17262.3915 | 1.3e-05 | BSpline 12, Plane 2 |
| Block | jamnut twist Z 90, z 10..30 | ok | 724 | – | 16000.0 → 16000.0553 | 6.4e-05 | BSpline 4, Plane 10 |
| Block | jamnut bend R 25.5 | ok | 144 | – | 16000.0 → 16000.0 | 2.1e-05 | BSpline 2, Cone 2, Plane 2 |
| Block | lattice lean 0.2 | ok | 45 | – | 16000.0 → 16000.0 | 1e-05 | BSpline 6 |
| Block ×100 | twist Z 90, full | ok | 204 | – | 16000000000.0 → 16000109628.62 | 1e-05 | BSpline 4, Plane 2 |
| Block ×100 | twist Z 90, z 10..30 | ok | 593 | 2 | 16000000000.0 → 16000055326.9118 | 0.0064 | BSpline 4, Plane 10 |
| Block ×100 | bend about Y 60, z 10..30 | ok | 153 | 2 | 16000000000.0 → 16000000000.0 | 2.1e-05 | BSpline 10, SurfOfRevolution 4 |
| Block ×100 | taper 0.5, z 10..30, eased | ok | 201 | 2 | 16000000000.0 → 17262391534.3915 | 2e-05 | BSpline 12, Plane 2 |
| Block ×100 | jamnut twist Z 90, z 10..30 | ok | 574 | – | 16000000000.0 → 16000055326.9118 | 0.0064 | BSpline 4, Plane 10 |
| Block ×100 | jamnut bend R 25.5 | ok | 677 | – | 16000000000.0 → 16000000000.0 | 2.1e-05 | BSpline 2, Cone 2, Plane 2 |
| Block ×100 | lattice lean 0.2 | ok | 50 | – | 16000000000.0 → 16000000000.0 | 1e-05 | BSpline 6 |
