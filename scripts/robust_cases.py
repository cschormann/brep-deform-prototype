"""The robustness bodies through our exact maps, jamnut's ops and the lattice.

Start a testbed server (`cargo run --release --example serve -- 8783` in lattice-deform), then
`python3 scripts/robust_cases.py [body filter]`. SC_PORT picks another port. Writes
robust_cases.json beside this script (ignored by git) and prints one line a case.
"""
import json, math, os, sys, urllib.request

URL = f"http://localhost:{os.environ.get('SC_PORT', '8783')}"
BOD = {b["name"]: b for b in json.load(urllib.request.urlopen(URL + "/api/bodies"))["bodies"]}
ALL = json.load(urllib.request.urlopen(URL + "/api/bodies"))


def lattice_points(body, lean=0.0):
    box = BOD[body].get("box") or ALL["box"]
    pad = ALL["box"]["pad"]
    lo = [box["min"][a] - (box["max"][a] - box["min"][a]) * pad for a in range(3)]
    hi = [box["max"][a] + (box["max"][a] - box["min"][a]) * pad for a in range(3)]
    g = [0, 1 / 3, 2 / 3, 1]
    pts = []
    for i in range(4):
        for j in range(4):
            for k in range(4):
                # lean: the top layers shift along X by `lean` of the X extent, growing with k
                pts += [lo[0] + g[i] * (hi[0] - lo[0]) + lean * (hi[0] - lo[0]) * g[k] ** 2,
                        lo[1] + g[j] * (hi[1] - lo[1]), lo[2] + g[k] * (hi[2] - lo[2])]
    return box, pts


def req(body, ex=None, jam=None, lean=0.0, tol=None):
    box, pts = lattice_points(body, lean)
    size = max(box["max"][a] - box["min"][a] for a in range(3))
    d = {"body": body, "tol": tol or 0.01 * size / 40, "counts": [4, 4, 4], "knots": "clamped", "exact": ex,
         "points": pts, "latticeBox": {"min": box["min"], "max": box["max"]}}
    if jam:
        d["jamnut"] = {"ops": jam}
    r = urllib.request.Request(URL + "/api/deform", json.dumps(d).encode(), {"Content-Type": "application/json"})
    try:
        i = json.load(urllib.request.urlopen(r, timeout=600))["info"]
    except Exception as x:
        return {"status": f"HTTP {x}"}
    return i


P = {"start": 0, "end": 0, "pos": 0.5}
F = lambda lo, hi, c: {"lo": lo, "hi": hi, "c": c}
ours = lambda ops, frame=None, prof=P: dict({"profile": prof, "ops": ops}, **({"frame": frame} if frame else {}))
jt = lambda axis, origin, start, length, angle: {"kind": "twist", "axis": axis, "origin": origin, "start": start,
                                                 "length": length, "angle": angle, "cont": ["g0", "g0"], "formula": ""}
jp = lambda axis, origin, start, length, scale: {"kind": "taper", "axis": axis, "origin": origin, "start": start,
                                                 "length": length, "scale": scale, "direction": None, "cont": ["g0", "g0"], "formula": ""}
jb = lambda axis, origin, nn, np: {"kind": "bend", "axis": axis, "origin": origin, "neutralNormal": nn, "neutralPoint": np}
Z, X, Y = [0, 0, 1], [1, 0, 0], [0, 1, 0]
LC, SB, WE, TU, TB = "Lying cylinder", "Stepped block", "Wedge on the axis", "Tube", "Thick block"
thc = math.degrees(20 / 15)  # thick block, range z 10..30: the inner side reaches the centre here

cases = [
    # 1. a range plane only touching the side of a cylinder
    (LC, "twist Z 90, full range (planes at the tangent lines)", dict(ex=ours([["twist", 2, 90]]))),
    (LC, "twist Z 90, z -4..8 (end tangent at the top)", dict(ex=ours([["twist", 2, 90]], F([-15, -8, -4], [15, 8, 8], [0, 0, 2])))),
    (LC, "twist Z 90, z -4..7.9 (cap 2.5 wide)", dict(ex=ours([["twist", 2, 90]], F([-15, -8, -4], [15, 8, 7.9], [0, 0, 2])))),
    (LC, "twist Z 90, z -4..7.999 (cap 0.36 wide)", dict(ex=ours([["twist", 2, 90]], F([-15, -8, -4], [15, 8, 7.999], [0, 0, 2])))),
    (LC, "twist X 90, x -5..5 (about its own axis)", dict(ex=ours([["twist", 0, 90]], F([-5, -8, -8], [5, 8, 8], [0, 0, 0])))),
    (LC, "bend about Y 60, x -5..5", dict(ex=ours([["bend", 1, 60]], F([-5, -8, -8], [5, 8, 8], [0, 0, 0])))),
    (LC, "jamnut twist Z 90, z -4..8", dict(jam=[jt(Z, [0, 0, -4], 0, 12, 90)])),
    (LC, "jamnut twist Z 90, z -4..7.999", dict(jam=[jt(Z, [0, 0, -4], 0, 11.999, 90)])),
    (LC, "lattice lean 0.2", dict(lean=0.2)),
    # 2. a range plane lying on a face
    (SB, "twist Z 90, z 20..40 (start on the step)", dict(ex=ours([["twist", 2, 90]], F([-10, -10, 20], [10, 10, 40], [0, 0, 30])))),
    (SB, "twist Z 90, z 0..20 (end on the step)", dict(ex=ours([["twist", 2, 90]], F([-10, -10, 0], [10, 10, 20], [0, 0, 10])))),
    (SB, "twist Z 90, z 10..30 (across the step)", dict(ex=ours([["twist", 2, 90]], F([-10, -10, 10], [10, 10, 30], [0, 0, 20])))),
    (SB, "taper 0.5, z 20..40", dict(ex=ours([["taper", 2, 0.5]], F([-10, -10, 20], [10, 10, 40], [0, 0, 30])))),
    (SB, "bend about Y 60, z 20..40", dict(ex=ours([["bend", 1, 60]], F([-10, -10, 20], [10, 10, 40], [0, 0, 30])))),
    (SB, "jamnut twist Z 90, z 20..40", dict(jam=[jt(Z, [0, 0, 20], 0, 20, 90)])),
    (SB, "jamnut twist Z 90, z 0..20", dict(jam=[jt(Z, [0, 0, 0], 0, 20, 90)])),
    (SB, "lattice lean 0.2", dict(lean=0.2)),
    # 3. an edge on the twist axis
    (WE, "twist Z 90, axis on the edge, full", dict(ex=ours([["twist", 2, 90]], F([0, 0, 0], [12, 12, 40], [0, 0, 20])))),
    (WE, "twist Z 90, axis on the edge, z 10..30", dict(ex=ours([["twist", 2, 90]], F([0, 0, 10], [12, 12, 30], [0, 0, 20])))),
    (WE, "taper 0.5, axis on the edge, full", dict(ex=ours([["taper", 2, 0.5]], F([0, 0, 0], [12, 12, 40], [0, 0, 20])))),
    (WE, "twist Z 90, axis at the box centre", dict(ex=ours([["twist", 2, 90]]))),
    (WE, "jamnut twist Z 90 on the edge", dict(jam=[jt(Z, [0, 0, 0], 0, 40, 90)])),
    (WE, "jamnut taper 0.5 on the edge", dict(jam=[jp(Z, [0, 0, 0], 0, 40, 0.5)])),
    (WE, "lattice lean 0.2", dict(lean=0.2)),
    # 4. a coaxial tube: a twist about its axis takes both sides onto themselves
    (TU, "twist Z 90, full", dict(ex=ours([["twist", 2, 90]]))),
    (TU, "twist Z 90, z 10..30", dict(ex=ours([["twist", 2, 90]], F([-10, -10, 10], [10, 10, 30], [0, 0, 20])))),
    (TU, "twist Z 90, eased, full", dict(ex=ours([["twist", 2, 90]], prof={"start": 0.6, "end": 0.6, "pos": 0.5}))),
    (TU, "taper 0.5, full", dict(ex=ours([["taper", 2, 0.5]]))),
    (TU, "jamnut twist Z 90", dict(jam=[jt(Z, [0, 0, 0], 0, 40, 90)])),
    (TU, "jamnut taper 0.5", dict(jam=[jp(Z, [0, 0, 0], 0, 40, 0.5)])),
    # 5. bends at the fold (range z 10..30: the inner side reaches the centre at %.1f°)
    (TB, f"bend about Y 70 (r 16.4)", dict(ex=ours([["bend", 1, 70]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, f"bend about Y 75 (r 15.3)", dict(ex=ours([["bend", 1, 75]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, f"bend about Y 76 (r 15.08)", dict(ex=ours([["bend", 1, 76]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, f"bend about Y 76.6 (r 14.96, folds)", dict(ex=ours([["bend", 1, 76.6]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, f"bend about Y 78 (r 14.7, folds)", dict(ex=ours([["bend", 1, 78]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, f"bend about Y 100 (r 11.5, folds)", dict(ex=ours([["bend", 1, 100]], F([-15, -10, 10], [15, 10, 30], [0, 0, 20])))),
    (TB, "jamnut bend R 16", dict(jam=[jb(Y, [16, 0, 20], X, [0, 0, 20])])),
    (TB, "jamnut bend R 15.2", dict(jam=[jb(Y, [15.2, 0, 20], X, [0, 0, 20])])),
    (TB, "jamnut bend R 14 (folds)", dict(jam=[jb(Y, [14, 0, 20], X, [0, 0, 20])])),
    (TB, "lattice lean 0.9 (a shear: cannot fold)", dict(lean=0.9)),
]
# 6. one block at three scales: the same cases, scaled
for name, s in [("Block ×0.01", 0.01), ("Block", 1.0), ("Block ×100", 100.0)]:
    lo, hi, c = [-10 * s, -10 * s, 10 * s], [10 * s, 10 * s, 30 * s], [0, 0, 20 * s]
    cases += [
        (name, "twist Z 90, full", dict(ex=ours([["twist", 2, 90]]))),
        (name, "twist Z 90, z 10..30", dict(ex=ours([["twist", 2, 90]], F(lo, hi, c)))),
        (name, "bend about Y 60, z 10..30", dict(ex=ours([["bend", 1, 60]], F(lo, hi, c)))),
        (name, "taper 0.5, z 10..30, eased", dict(ex=ours([["taper", 2, 0.5]], F(lo, hi, c), {"start": 0.6, "end": 0.6, "pos": 0.5}))),
        (name, "jamnut twist Z 90, z 10..30", dict(jam=[jt(Z, [0, 0, 10 * s], 0, 20 * s, 90)])),
        (name, "jamnut bend R 25.5", dict(jam=[jb(Y, [25.5 * s, 0, 20 * s], X, [0, 0, 20 * s])])),
        (name, "lattice lean 0.2", dict(lean=0.2)),
    ]

only = sys.argv[1] if len(sys.argv) > 1 else None
out = []
for body, name, kw in cases:
    if only and only not in body:
        continue
    i = req(body, **kw)
    row = {"body": body, "case": name, **{k: i.get(k) for k in ["status", "map", "route", "ms", "splitAt", "facesBefore", "facesAfter",
                                                                  "volumeBefore", "volumeAfter", "valid", "outward", "maxEdgeTolerance", "problems", "error"]}}
    out.append(row)
    st = row["status"] if row["status"] != "ok" else ("ok" if row["valid"] is True and row["outward"] else f"ok BUT valid={row['valid']} outward={row['outward']}")
    print(f"{body:18} {name:48} {st:10} {row['ms']} ms split={row['splitAt']} vol {row['volumeBefore']}→{row['volumeAfter']} "
          f"etol {row['maxEdgeTolerance']} faces {row['facesAfter']}" + (f" ERR {str(row['error'])[:160]}" if row['error'] else "")
          + (f" PROBLEMS {row['problems']}" if row['problems'] else ""), flush=True)
json.dump(out, open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "robust_cases.json"), "w"), indent=1)
