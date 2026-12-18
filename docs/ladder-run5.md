| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 2 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-2 | block | bend38 | refit | ok | 6100 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block | twist90 | refit | ok | 8413 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | shear(affine) | affine | ok | 601 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-2 | cylinder | bend38 | refit | ok | 8828 | BSpline×3 | 12566.37→12351.73 | 3.57e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | twist90 | refit | ok | 11040 | BSpline×3 | 12566.37→11422.74 | 3.55e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | shear(affine) | affine | ok | 12 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-2 | sphere | bend38 | refit | ok | 31109 | BSpline×1 | 4188.79→4098.48 | 2.95e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 39897 | | | | | | |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-2 | block+varfillet | bend38 | refit | ok | 7750 | BSpline×7 | 15888.61→15633.89 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block+varfillet | twist90 | refit | ok | 10167 | BSpline×7 | 15888.61→14442.43 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | shear(affine) | affine | ok | 253 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-2 | cyl+round | bend38 | refit | ok | 17676 | BSpline×4 | 12453.15→12239.16 | 3.85e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | twist90 | refit | ok | 19430 | BSpline×4 | 12453.15→11311.28 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | shear(affine) | affine | ok | 6 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-2 | block-hole | bend38 | refit | ok | 10413 | BSpline×7 | 13989.38→13750.49 | 4.71e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | twist90 | refit | ok | 12034 | BSpline×7 | 13989.38→12716.29 | 4.69e-3 | 0.0e0 | valid,outward | ok |
