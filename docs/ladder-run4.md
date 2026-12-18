| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 3 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-2 | block | bend38 | refit | ok | 6168 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block | twist90 | refit | ok | 8482 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | shear(affine) | affine | ok | 605 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-2 | cylinder | bend38 | refit | ok | 8913 | BSpline×3 | 12566.37→12351.73 | 3.57e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | twist90 | refit | ok | 11056 | BSpline×3 | 12566.37→11422.74 | 3.55e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | shear(affine) | affine | ok | 12 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-2 | sphere | bend38 | refit | ok | 31477 | BSpline×1 | 4188.79→4098.48 | 2.95e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 40118 | | | | | | |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-2 | block+varfillet | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 5756 | | | | | | |
| 1e-2 | block+varfillet | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 7832 | | | | | | |
| 1e-2 | cyl+round | shear(affine) | affine | ok | 249 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-2 | cyl+round | bend38 | refit | ok | 17787 | BSpline×4 | 12453.15→12239.16 | 3.85e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | twist90 | refit | ok | 19499 | BSpline×4 | 12453.15→11311.28 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | shear(affine) | affine | ok | 6 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-2 | block-hole | bend38 | refit | ok | 10621 | BSpline×7 | 13989.38→13750.49 | 4.71e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | twist90 | refit | ok | 12155 | BSpline×7 | 13989.38→12716.29 | 4.69e-3 | 0.0e0 | valid,outward | ok |
