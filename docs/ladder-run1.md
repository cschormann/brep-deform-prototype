| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 3 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-2 | block | bend38 | refit | ok | 6264 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | valid,outward | tool-err Argument |
| 1e-2 | block | twist90 | refit | ok | 8406 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | valid,outward | tool-err Argument |
| 1e-2 | cylinder | shear(affine) | affine | ok | 596 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | valid,outward | tool-err Argument |
| 1e-2 | cylinder | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 12971 | | | | | |
| 1e-2 | cylinder | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 13385 | | | | | |
| 1e-2 | sphere | shear(affine) | affine | ok | 12 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-2 | sphere | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "rebuilt UV trim curve gap exceeds certified deformation bound" } | 12657 | | | | | |
| 1e-2 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 12503 | | | | | |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 5 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | valid,outward | tool-err Argument |
| 1e-2 | block+varfillet | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 5713 | | | | | |
| 1e-2 | block+varfillet | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 7795 | | | | | |
| 1e-2 | cyl+round | – | – | BUILD FAILED: EdgeNotBlendable { edge: 0, reason: Smooth } | | | | | | |
| 1e-2 | block-hole | shear(affine) | affine | ok | 5 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-2 | block-hole | bend38 | refit | ok | 11452 | BSpline×7 | 13989.38→13750.46 | 4.71e-3 | valid,outward | tool-err Argument |
| 1e-2 | block-hole | twist90 | refit | ok | 17035 | BSpline×7 | 13989.38→12716.27 | 4.69e-3 | valid,outward | tool-err Argument |
| 1e-3 | block | shear(affine) | affine | ok | 3 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-3 | block | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 36351 | | | | | |
| 1e-3 | block | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 37869 | | | | | |
| 1e-3 | cylinder | shear(affine) | affine | ok | 819 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | valid,outward | tool-err Argument |
| 1e-3 | cylinder | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 15073 | | | | | |
| 1e-3 | cylinder | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 14833 | | | | | |
| 1e-3 | sphere | shear(affine) | affine | ok | 18 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-3 | sphere | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 1129 | | | | | |
| 1e-3 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 1365 | | | | | |
| 1e-3 | block+varfillet | shear(affine) | affine | ok | 8 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | valid,outward | tool-err Argument |
| 1e-3 | block+varfillet | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 69101 | | | | | |
| 1e-3 | block+varfillet | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 79304 | | | | | |
| 1e-3 | cyl+round | – | – | BUILD FAILED: EdgeNotBlendable { edge: 0, reason: Smooth } | | | | | | |
| 1e-3 | block-hole | shear(affine) | affine | ok | 9 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | valid,outward | tool-err Argument |
| 1e-3 | block-hole | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 36503 | | | | | |
| 1e-3 | block-hole | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 37630 | | | | | |
