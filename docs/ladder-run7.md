| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 5 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-2 | block | bend38 | refit | ok | 3807 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block | twist90 | refit | ok | 5023 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | shear(affine) | affine | ok | 601 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-2 | cylinder | bend38 | refit | ok | 6243 | BSpline×3 | 12566.37→12351.73 | 3.56e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | twist90 | refit | ok | 6733 | BSpline×3 | 12566.37→11422.74 | 3.55e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | shear(affine) | affine | ok | 12 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-2 | sphere | bend38 | refit | ok | 7233 | BSpline×1 | 4188.79→4098.46 | 4.01e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | twist90 | refit | ok | 7331 | BSpline×1 | 4188.79→3640.53 | 4.54e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-2 | block+varfillet | bend38 | refit | ok | 4982 | BSpline×7 | 15888.61→15633.89 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block+varfillet | twist90 | refit | ok | 6513 | BSpline×7 | 15888.61→14442.43 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | shear(affine) | affine | ok | 252 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-2 | cyl+round | bend38 | refit | ok | 9466 | BSpline×4 | 12453.15→12239.16 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | twist90 | refit | ok | 9611 | BSpline×4 | 12453.15→11311.28 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | shear(affine) | affine | ok | 5 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-2 | block-hole | bend38 | refit | ok | 7338 | BSpline×7 | 13989.38→13750.49 | 4.70e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | twist90 | refit | ok | 8571 | BSpline×7 | 13989.38→12716.29 | 4.69e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | block | shear(affine) | affine | ok | 2 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-3 | block | bend38 | refit | ok | 11257 | BSpline×6 | 16000.00→15726.74 | 9.80e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | block | twist90 | refit | ok | 13563 | BSpline×6 | 16000.00→14543.91 | 1.04e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | cylinder | shear(affine) | affine | ok | 593 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-3 | cylinder | bend38 | refit | ok | 36997 | BSpline×3 | 12566.37→12351.75 | 9.44e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | cylinder | twist90 | refit | ok | 35464 | BSpline×3 | 12566.37→11422.76 | 9.40e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | sphere | shear(affine) | affine | ok | 11 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-3 | sphere | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 51912 | | | | | | |
| 1e-3 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 48536 | | | | | | |
| 1e-3 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-3 | block+varfillet | bend38 | refit | ok | 15255 | BSpline×7 | 15888.61→15633.89 | 9.80e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | block+varfillet | twist90 | refit | ok | 18649 | BSpline×7 | 15888.61→14442.43 | 1.05e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | cyl+round | shear(affine) | affine | ok | 247 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-3 | cyl+round | bend38 | refit | ok | 56653 | BSpline×4 | 12453.15→12239.18 | 9.53e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | cyl+round | twist90 | refit | ok | 65136 | BSpline×4 | 12453.15→11311.29 | 1.05e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | block-hole | shear(affine) | affine | ok | 5 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-3 | block-hole | bend38 | refit | ok | 24869 | BSpline×7 | 13989.38→13750.46 | 1.05e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | block-hole | twist90 | refit | ok | 27975 | BSpline×7 | 13989.38→12716.27 | 1.04e-3 | 0.0e0 | valid,outward | ok |
