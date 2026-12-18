| tol | body | map | route | result | ms | faces after | vol before→after | max edge tol | vertex dev | validity | boolean after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1e-2 | block | shear(affine) | affine | ok | 4 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-2 | block | bend38 | refit | ok | 9439 | BSpline×6 | 16000.00→15726.74 | 3.91e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block | twist90 | refit | ok | 12894 | BSpline×6 | 16000.00→14543.91 | 4.33e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | shear(affine) | affine | ok | 811 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-2 | cylinder | bend38 | refit | ok | 15087 | BSpline×3 | 12566.37→12351.75 | 3.57e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cylinder | twist90 | refit | ok | 18237 | BSpline×3 | 12566.37→11422.76 | 3.55e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | shear(affine) | affine | ok | 18 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-2 | sphere | bend38 | refit | ok | 47306 | BSpline×1 | 4188.79→4098.48 | 2.95e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 60235 | | | | | | |
| 1e-2 | block+varfillet | shear(affine) | affine | ok | 8 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-2 | block+varfillet | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 8773 | | | | | | |
| 1e-2 | block+varfillet | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 11887 | | | | | | |
| 1e-2 | cyl+round | shear(affine) | affine | ok | 343 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-2 | cyl+round | bend38 | refit | ok | 27531 | BSpline×4 | 12453.15→12239.18 | 3.85e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | cyl+round | twist90 | refit | ok | 30504 | BSpline×4 | 12453.15→11311.30 | 4.72e-3 | 0.0e0 | valid,outward | ok |
| 1e-2 | block-hole | shear(affine) | affine | ok | 8 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-2 | block-hole | bend38 | refit | ok | 15941 | BSpline×7 | 13989.38→13750.32 | 4.71e-3 | 0.0e0 | INVALID(Some(false)),NOT-OUTWARD(Invalid) | ok |
| 1e-2 | block-hole | twist90 | refit | ok | 18407 | BSpline×7 | 13989.38→12716.13 | 4.69e-3 | 0.0e0 | INVALID(Some(false)),NOT-OUTWARD(Invalid) | ok |
| 1e-3 | block | shear(affine) | affine | ok | 3 | BSpline×2 Plane×4 | 16000.00→16000.00 | 1.13e-5 | 1.7e-14 | valid,outward | ok |
| 1e-3 | block | bend38 | refit | ok | 83041 | BSpline×6 | 16000.00→15726.74 | 9.80e-4 | 0.0e0 | valid,outward | ok |
| 1e-3 | block | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 49233 | | | | | | |
| 1e-3 | cylinder | shear(affine) | affine | ok | 813 | Plane×2 SurfOfExtrusion×1 | 12566.37→12566.37 | 2.02e-5 | 1.6e-14 | valid,outward | ok |
| 1e-3 | cylinder | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 73361 | | | | | | |
| 1e-3 | cylinder | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 70711 | | | | | | |
| 1e-3 | sphere | shear(affine) | affine | ok | 18 | BSpline×1 | 4188.79→4188.79 | 1.13e-5 | 1.5e-14 | valid,outward | ok |
| 1e-3 | sphere | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 47045 | | | | | | |
| 1e-3 | sphere | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 44749 | | | | | | |
| 1e-3 | block+varfillet | shear(affine) | affine | ok | 8 | BSpline×3 Plane×4 | 15888.61→15888.61 | 4.53e-5 | 2.1e-14 | valid,outward | ok |
| 1e-3 | block+varfillet | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit could not be certified over its UV cells" } | 79502 | | | | | | |
| 1e-3 | block+varfillet | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 90575 | | | | | | |
| 1e-3 | cyl+round | shear(affine) | affine | ok | 345 | BSpline×1 Plane×2 SurfOfExtrusion×1 | 12453.15→12453.15 | 4.53e-5 | 1.8e-14 | valid,outward | ok |
| 1e-3 | cyl+round | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 70951 | | | | | | |
| 1e-3 | cyl+round | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 72826 | | | | | | |
| 1e-3 | block-hole | shear(affine) | affine | ok | 9 | BSpline×2 Plane×4 SurfOfExtrusion×1 | 13989.38→13989.38 | 1.13e-5 | 2.4e-14 | valid,outward | ok |
| 1e-3 | block-hole | bend38 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 154432 | | | | | | |
| 1e-3 | block-hole | twist90 | – | REFUSED: InvalidInput { operation: "deform::brep::deform_brep", reason: "surface deformation fit exceeded sample budget before reaching certified tolerance" } | 31589 | | | | | | |
