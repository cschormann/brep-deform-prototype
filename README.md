# B-rep deform prototype

A prototype of free-form deformation for B-rep solids: lattice (cage) deforms, and exact
procedural deforms (taper, twist, shear, bend) that can be followed by a lattice. The output is a
certified B-rep solid, not a mesh: every refitted face and edge is proved to lie within the
chosen tolerance of the deformed original.

It is built on the [solidcore](https://github.com/tangency-labs/solidcore) geometry kernel and
its `deform_brep`, the same refit-and-certify path SolidCraft's Morph uses. The work is meant to
become a deform feature for SolidCraft.

## Layout

| Path | What it is |
|---|---|
| `lattice-deform/` | The space maps (cubic B-spline lattice; exact procedural map), the deform entry points, tests and examples |
| `lattice-deform/examples/serve.rs` | The live testbed server: serves `viewer/` and runs the real deform on request |
| `viewer/` | The browser testbed (lattice editing with gizmos, soft selection, bones, procedural deforms with a draggable range (held past its ends, as jamnut's are), jamnut's Twist, Taper and Bend Body with his parameters for comparison, STEP import and export) |
| `scripts/robust_cases.py` | The robustness cases (tangent and coincident range planes, an edge on the axis, a coaxial tube, bends at the fold, one block at three scales) against a running testbed |
| `vendor/solidcore/` | Git submodule: a fork of solidcore with the deform changes on branch `lattice-deform` |
| `docs/` | Findings, results, test ladders and the comparison with jamnut's bend-twist branch |

## Build and run

You need [rustup](https://rustup.rs); the pinned toolchain installs itself on first build.

```bash
git clone --recurse-submodules https://github.com/cschormann/brep-deform-prototype.git
cd brep-deform-prototype/lattice-deform
cargo build --release --example serve
../vendor/solidcore/bin/release/examples/serve 8766
```

Then open <http://localhost:8766/>. Build output goes to `vendor/solidcore/bin`, shared with the
kernel so it is compiled once.

Tests: `cargo test --release --lib` in `lattice-deform/`; the kernel's deform tests with
`cargo test --release -p solidcore-deform --lib` in `vendor/solidcore/`.

Kernel switches for diagnosis (environment variables): `SC_DEFORM_DIAG=1` prints the refit and
certification steps; `SC_DEFORM_HOOKS=0` turns off the exact map's kernel hooks (exact images,
kept-straight directions, third derivatives) to compare; `docs/jamnut-comparison.md` lists the
others.

## The kernel changes

`vendor/solidcore` tracks branch `lattice-deform` of the fork. On top of upstream solidcore it
adds span-wise refitting, procedural-blend support, parallel face fits and certification fixes in
`solidcore-deform`, and a trial merge of the solidcore changes from
[jamnut/solidcraft, branch bend-twist](https://github.com/jamnut/solidcraft/tree/bend-twist)
(exact bend and twist maps, third-order bounds, map pieces) and of his taper (branch `taper`),
with fixes found by comparing the two. See `docs/jamnut-comparison.md`.

## Licence

This project's own code and documents are under the [Apache License 2.0](LICENSE).

The solidcore submodule is under its own Apache 2.0 licence (copyright NVIDIA Corporation and
affiliates). The code merged from jamnut's branch is under MIT or Apache 2.0, as SolidCraft is.
SolidCraft's name and branding are covered by SolidCraft's brand licence; this project is not
part of SolidCraft and is not endorsed by its maintainers.
