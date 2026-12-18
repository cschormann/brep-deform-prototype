| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 3 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-2 | block | bend38 | refit | ok | 3829 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block | twist90 | refit | ok | 4956 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | shear(affine) | affine | ok | 595 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-2 | cylinder | bend38 | refit | ok | 6389 | BSpline×3 | 12566.37→12351.73 | 3.95e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | twist90 | refit | ok | 6874 | BSpline×3 | 12566.37→11422.74 | 3.93e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | shear(affine) | affine | ok | 12 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-2 | sphere | bend38 | refit | ok | 7020 | BSpline×1 | 4188.79→4098.46 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | twist90 | refit | ok | 6912 | BSpline×1 | 4188.79→3640.53 | 4.52e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-2 | block+varfillet | bend38 | refit | ok | 4832 | BSpline×7 | 15888.61→15633.89 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block+varfillet | twist90 | refit | ok | 6347 | BSpline×7 | 15888.61→14442.43 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | shear(affine) | affine | ok | 248 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-2 | cyl+round | bend38 | refit | ok | 9859 | BSpline×4 | 12453.15→12239.16 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | twist90 | refit | ok | 10041 | BSpline×4 | 12453.15→11311.28 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | shear(affine) | affine | ok | 6 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-2 | block-hole | bend38 | refit | ok | 7836 | BSpline×7 | 13989.38→13750.49 | 4.32e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | twist90 | refit | ok | 9420 | BSpline×7 | 13989.38→12716.29 | 4.65e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | block | shear(affine) | affine | ok | 2 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-3 | block | bend38 | refit | ok | 11215 | BSpline×6 | 16000.00→15726.74 | 9.80e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | block | twist90 | refit | ok | 13644 | BSpline×6 | 16000.00→14543.91 | 1.04e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | cylinder | shear(affine) | affine | ok | 596 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-3 | cylinder | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 34971 | | | | | | |
| 1e-3 | cylinder | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 33047 | | | | | | |
| 1e-3 | sphere | shear(affine) | affine | ok | 11 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-3 | sphere | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 50583 | | | | | | |
| 1e-3 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 47511 | | | | | | |
| 1e-3 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-3 | block+varfillet | bend38 | refit | ok | 15083 | BSpline×7 | 15888.61→15633.89 | 9.80e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | block+varfillet | twist90 | refit | ok | 18421 | BSpline×7 | 15888.61→14442.43 | 1.05e-3 | 0.0e0 | valid,outward | ok |
| 1e-3 | cyl+round | shear(affine) | affine | ok | 245 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-3 | cyl+round | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 53325 | | | | | | |
| 1e-3 | cyl+round | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 61896 | | | | | | |
| 1e-3 | block-hole | shear(affine) | affine | ok | 5 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-3 | block-hole | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 23839 | | | | | | |
| 1e-3 | block-hole | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "edge curve deformation fit exceeded sample budget before reaching certified tolerance" } | 27223 | | | | | | |
