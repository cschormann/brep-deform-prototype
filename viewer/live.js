// Lattice Deform live testbed. Dependency-free WebGL.
// - Programmed deformations (shear/taper/bend/twist) with parameter sliders set the lattice.
// - Lattice points can be picked and moved/rotated with a gizmo; an influence radius (in lattice
//   steps) with linear/smooth/step falloff spreads the transform to neighbours.
// - The body is shown as an instant FFD mesh preview (computed here, same cubic B-spline lattice
//   as the Rust LatticeMap) and, once the server returns it, as the certified deformed B-rep.
(function () {
  'use strict';
  const $ = (id) => document.getElementById(id);

  // ---------------- vector helpers ----------------
  const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  const scl = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const norm = (a) => { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
  function rotAbout(v, k, ang) { // Rodrigues, k a unit vector
    const c = Math.cos(ang), s = Math.sin(ang), kv = cross(k, v), kd = dot(k, v) * (1 - c);
    return [v[0] * c + kv[0] * s + k[0] * kd, v[1] * c + kv[1] * s + k[1] * kd, v[2] * c + kv[2] * s + k[2] * kd];
  }
  // Quaternions [w, x, y, z].
  const QI = [1, 0, 0, 0];
  const qmul = (a, b) => [a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3], a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
    a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1], a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0]];
  const qconj = (q) => [q[0], -q[1], -q[2], -q[3]];
  const qaxis = (k, ang) => { const s = Math.sin(ang / 2); return [Math.cos(ang / 2), k[0] * s, k[1] * s, k[2] * s]; };
  function qrot(q, v) { const u = [q[1], q[2], q[3]], t = scl(cross(u, v), 2); return add(add(v, scl(t, q[0])), cross(u, t)); }
  function qslerp(a, b, t) {
    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if (d < 0) { b = b.map((x) => -x); d = -d; }
    let wa = 1 - t, wb = t;
    if (d < 0.9995) { const th = Math.acos(d), sn = Math.sin(th); wa = Math.sin((1 - t) * th) / sn; wb = Math.sin(t * th) / sn; }
    const q = a.map((x, i) => wa * x + wb * b[i]), l = Math.hypot(...q);
    return q.map((x) => x / l);
  }
  const M = {
    persp(fovy, asp, n, f) {
      const t = 1 / Math.tan(fovy / 2), nf = 1 / (n - f);
      return [t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) * nf, -1, 0, 0, 2 * f * n * nf, 0];
    },
    lookAt(e, c, up) {
      const z = norm(sub(e, c)), x = norm(cross(up, z)), y = cross(z, x);
      return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, e), -dot(y, e), -dot(z, e), 1];
    },
    mul(a, b) {
      const o = new Array(16);
      for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s; }
      return o;
    },
  };

  // ---------------- GL ----------------
  const canvas = $('view'), overlay = $('overlay'), octx = overlay.getContext('2d');
  const gl = canvas.getContext('webgl', { antialias: true });
  if (!gl || !gl.getExtension('OES_element_index_uint')) { document.querySelector('main').innerHTML = '<div id="nodata">WebGL is not available.</div>'; return; }
  function prog(vs, fs) {
    const mk = (t, s) => { const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh)); return sh; };
    const p = gl.createProgram(); gl.attachShader(p, mk(gl.VERTEX_SHADER, vs)); gl.attachShader(p, mk(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p)); return p;
  }
  const litProg = prog(`
    attribute vec3 aPos; attribute vec3 aNor; attribute vec3 aCol;
    uniform mat4 uVP; varying vec3 vN; varying vec3 vC; varying vec3 vP;
    void main(){ vN=aNor; vC=aCol; vP=aPos; gl_Position=uVP*vec4(aPos,1.0); }`, `
    precision mediump float; varying vec3 vN; varying vec3 vC; varying vec3 vP;
    uniform vec3 uEye; uniform float uAlpha;
    void main(){
      vec3 n=normalize(vN); vec3 v=normalize(uEye-vP); if(dot(n,v)<0.0) n=-n;
      vec3 l1=normalize(vec3(0.5,-0.6,0.9)); vec3 l2=normalize(vec3(-0.7,0.5,0.3));
      float d=0.35+0.55*max(dot(n,l1),0.0)+0.25*max(dot(n,l2),0.0);
      float s=pow(max(dot(n,normalize(l1+v)),0.0),40.0)*0.25;
      gl_FragColor=vec4(vC*d+s,uAlpha); }`);
  const flatProg = prog(`
    attribute vec3 aPos; uniform mat4 uVP; uniform float uSize;
    void main(){ gl_Position=uVP*vec4(aPos,1.0); gl_PointSize=uSize; }`, `
    precision mediump float; uniform vec4 uCol; void main(){ gl_FragColor=uCol; }`);
  function buf(data, target = gl.ARRAY_BUFFER, usage = gl.STATIC_DRAW) {
    const b = gl.createBuffer(); gl.bindBuffer(target, b); gl.bufferData(target, data, usage); return b;
  }
  function upload(b, data) { gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW); }

  const FACE_COLORS = [[0.56, 0.70, 0.91], [0.91, 0.70, 0.56], [0.60, 0.82, 0.64], [0.85, 0.64, 0.82],
    [0.89, 0.82, 0.50], [0.56, 0.83, 0.84], [0.78, 0.71, 0.94], [0.94, 0.66, 0.66]];

  // A body mesh whose points can be re-positioned: faces (split per face for per-face smooth
  // normals) and B-rep edge polylines. `pts` = mesh positions followed by all edge points.
  function makeMesh(m, ghost) {
    const P = m.positions, T = m.triangles, F = m.triFace, nP = P.length / 3;
    const key = new Map(), src = [], cols = [];
    const tri = new Uint32Array(T.length);
    for (let t = 0; t < T.length / 3; t++) {
      const f = F[t] || 0;
      for (let j = 0; j < 3; j++) {
        const v = T[3 * t + j], k = f * 4194304 + v;
        let id = key.get(k);
        if (id === undefined) {
          id = src.length; key.set(k, id); src.push(v);
          cols.push(...(ghost ? [0.6, 0.6, 0.63] : FACE_COLORS[f % FACE_COLORS.length]));
        }
        tri[3 * t + j] = id;
      }
    }
    const edgePts = [], edgeIdx = [];
    let base = 0;
    for (const poly of m.edges) {
      const n = poly.length / 3;
      for (let i = 0; i < n; i++) { edgePts.push(poly[3 * i], poly[3 * i + 1], poly[3 * i + 2]); if (i + 1 < n) edgeIdx.push(base + i, base + i + 1); }
      base += n;
    }
    const pts = new Float64Array(P.length + edgePts.length);
    pts.set(P, 0); pts.set(edgePts, P.length);
    const nV = src.length;
    const me = {
      ghost, nP, nE: edgePts.length / 3, pts, src: Uint32Array.from(src), tri,
      pos: new Float32Array(nV * 3), nor: new Float32Array(nV * 3), epos: new Float32Array(edgePts.length),
      posBuf: gl.createBuffer(), norBuf: gl.createBuffer(), colBuf: buf(new Float32Array(cols)),
      idxBuf: buf(tri, gl.ELEMENT_ARRAY_BUFFER), eposBuf: gl.createBuffer(), eidxBuf: buf(new Uint32Array(edgeIdx), gl.ELEMENT_ARRAY_BUFFER),
      count: tri.length, ecount: edgeIdx.length, alpha: ghost ? 0.18 : 1,
    };
    me.set = (Q) => { // Q: all points (mesh then edges), flat
      const { pos, nor, src, tri } = me;
      for (let i = 0; i < src.length; i++) { const s = 3 * src[i]; pos[3 * i] = Q[s]; pos[3 * i + 1] = Q[s + 1]; pos[3 * i + 2] = Q[s + 2]; }
      nor.fill(0);
      for (let t = 0; t < tri.length; t += 3) {
        const a = 3 * tri[t], b = 3 * tri[t + 1], c = 3 * tri[t + 2];
        const ux = pos[b] - pos[a], uy = pos[b + 1] - pos[a + 1], uz = pos[b + 2] - pos[a + 2];
        const vx = pos[c] - pos[a], vy = pos[c + 1] - pos[a + 1], vz = pos[c + 2] - pos[a + 2];
        const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
        for (const o of [a, b, c]) { nor[o] += nx; nor[o + 1] += ny; nor[o + 2] += nz; }
      }
      for (let i = 0; i < nor.length; i += 3) { const l = Math.hypot(nor[i], nor[i + 1], nor[i + 2]) || 1; nor[i] /= l; nor[i + 1] /= l; nor[i + 2] /= l; }
      me.epos.set(Q.subarray ? Q.subarray(3 * me.nP) : Q.slice(3 * me.nP));
      upload(me.posBuf, pos); upload(me.norBuf, nor); upload(me.eposBuf, me.epos);
    };
    me.set(pts);
    return me;
  }

  // The tessellation only has the vertices its own geometry needs (a planar face may be two
  // triangles), so the FFD preview refines it first: every edge longer than `h` is split at its
  // midpoint (red–green refinement: decided per edge, so neighbouring triangles stay conforming;
  // vertices are merged by position so faces stay joined), and edge polylines likewise.
  function refineMesh(m, h) {
    const P = [], ids = new Map(), key = (x, y, z) => `${Math.round(x * 1e5)},${Math.round(y * 1e5)},${Math.round(z * 1e5)}`;
    const vid = (x, y, z) => { const k = key(x, y, z); let i = ids.get(k); if (i === undefined) { i = P.length / 3; ids.set(k, i); P.push(x, y, z); } return i; };
    const src = m.positions;
    let tris = [];
    for (let t = 0; t < m.triangles.length / 3; t++) {
      const v = [0, 1, 2].map((j) => { const s = 3 * m.triangles[3 * t + j]; return vid(src[s], src[s + 1], src[s + 2]); });
      tris.push([v[0], v[1], v[2], m.triFace[t] || 0]);
    }
    const len2 = (a, b) => (P[3 * a] - P[3 * b]) ** 2 + (P[3 * a + 1] - P[3 * b + 1]) ** 2 + (P[3 * a + 2] - P[3 * b + 2]) ** 2;
    for (let pass = 0; pass < 10; pass++) {
      const mids = new Map(), ek = (a, b) => (a < b ? a * 1e7 + b : b * 1e7 + a);
      for (const [a, b, c] of tris) for (const [u, w] of [[a, b], [b, c], [c, a]]) {
        const k = ek(u, w);
        if (!mids.has(k) && len2(u, w) > h * h) mids.set(k, vid((P[3 * u] + P[3 * w]) / 2, (P[3 * u + 1] + P[3 * w + 1]) / 2, (P[3 * u + 2] + P[3 * w + 2]) / 2));
      }
      if (!mids.size || tris.length > 400000) break;
      const out = [];
      for (const [a, b, c, f] of tris) {
        const ab = mids.get(ek(a, b)), bc = mids.get(ek(b, c)), ca = mids.get(ek(c, a));
        const n = (ab !== undefined) + (bc !== undefined) + (ca !== undefined);
        if (n === 0) out.push([a, b, c, f]);
        else if (n === 3) out.push([a, ab, ca, f], [ab, b, bc, f], [ca, bc, c, f], [ab, bc, ca, f]);
        else {
          // Rotate so the first split edge starts at `a`, then fan.
          let [x, y, z, xy, yz, zx] = [a, b, c, ab, bc, ca];
          while (xy === undefined) { [x, y, z, xy, yz, zx] = [y, z, x, yz, zx, xy]; }
          if (n === 1) out.push([x, xy, z, f], [xy, y, z, f]);
          else if (yz !== undefined) out.push([x, xy, z, f], [xy, y, yz, f], [xy, yz, z, f]);
          else out.push([x, xy, zx, f], [xy, y, z, f], [xy, z, zx, f]);
        }
      }
      tris = out;
    }
    const edges = m.edges.map((poly) => {
      const o = [];
      for (let i = 0; i + 3 < poly.length; i += 3) {
        const a = poly.slice(i, i + 3), b = poly.slice(i + 3, i + 6), n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / h));
        for (let s = 0; s < n; s++) o.push(a[0] + (b[0] - a[0]) * s / n, a[1] + (b[1] - a[1]) * s / n, a[2] + (b[2] - a[2]) * s / n);
      }
      o.push(...poly.slice(-3));
      return o;
    });
    return { positions: P, triangles: tris.flatMap((t) => t.slice(0, 3)), triFace: tris.map((t) => t[3]), edges };
  }

  // ---------------- lattice (matches lattice-deform's LatticeMap) ----------------
  function axisOf(lo, hi, n, p = 3, kind = 'clamped') {
    const ns = n - p, knots = [];
    if (kind === 'uniform') { // unclamped: same spans in [0,1], knots continued evenly
      for (let i = 0; i <= n + p; i++) knots.push((i - p) / ns);
    } else {
      for (let i = 0; i <= p; i++) knots.push(0);
      for (let i = 1; i < ns; i++) knots.push(i / ns);
      for (let i = 0; i <= p; i++) knots.push(1);
    }
    const rest = [];
    for (let i = 0; i < n; i++) { let g = 0; for (let j = i + 1; j <= i + p; j++) g += knots[j]; rest.push(lo + (hi - lo) * g / p); }
    // Basis at world x: [first index, values[p+1]] (Cox–de Boor, NURBS Book A2.2).
    function basis(x) {
      const s = Math.min(1, Math.max(0, (x - lo) / (hi - lo)));
      let span = Math.min(p + Math.floor(s * ns), n - 1);
      const N = [1], left = [0], right = [0];
      for (let j = 1; j <= p; j++) {
        left[j] = s - knots[span + 1 - j]; right[j] = knots[span + j] - s;
        let saved = 0;
        for (let r = 0; r < j; r++) { const tmp = N[r] / (right[r + 1] + left[j - r]); N[r] = saved + right[r + 1] * tmp; saved = left[j - r] * tmp; }
        N[j] = saved;
      }
      return [span - p, N];
    }
    return { lo, hi, n, rest, basis };
  }

  // ---------------- state ----------------
  const S = {
    bodies: [], box: null, body: 0, counts: [5, 5, 5], knots: 'clamped', bones: false, pose: [], joint: -1,
    guides: [], curls: [], guide: -1,
    maps: new Set(['twist']), params: { shear: 0.25, taper: [0, 0, 0.5], bend: [0, 38, 0], twist: [0, 0, 90] },
    // Shared by every programmed deformation: the profile's Start/End sliders (-1 steep, 0 linear,
    // 1 eases in) and the position (0 start … 1 end) of the section that stays put.
    profile: { start: 0, end: 0, pos: 0.5 },
    // Shared too: the range they act over (t = 0 at lo, 1 at hi along each axis; held past the
    // ends) and the point c their axis lines run through. The body's box by default.
    frame: null, frameBox: '',
    // Exact: the programmed deformations as an exact map applied first (server: lattice-deform's
    // exact::ProcMap), the lattice second, spanning the box of the body as they deform it.
    exact: false, cmp: null,
    // jamnut's operations (buildJamUI): on, and each op's parameters (reset when the box changes).
    jam: { on: false, ops: null, box: '' },
    offsets: null, sel: new Set(), influence: 0, falloff: 'smooth', metric: 'steps', limit: 'none', gmode: 'move',
    tol: 0.01, auto: true, lattice: true, edges: true, ghost: false, preview: false, axesShown: true,
    version: 0, result: null, resultVersion: -1, inFlight: null, pending: false,
  };
  let axes = null, rest = null, weights = null, preview = null, original = null, resultMesh = null;
  let previewW = null; // per mesh point: Uint16 idx[64], Float32 w[64]
  let cage = null, exactQ = null, procSig = ''; // the lattice's box; preview points by the exact map
  let dirty = true, previewDirty = true;

  // Listed in the order they are applied when combined: taper and twist act about their
  // spine axis, shear leans the Z column, bend comes last because it moves the spine coordinate,
  // which the others use. Taper and twist have one slider per spine axis (X, Y, Z), running from
  // the cage's low end (t = 0 there); bend has one per bend axis (see bendFrame). X, then Y, then Z.
  const AXN = ['X', 'Y', 'Z'];
  // Bend X/Y/Z bends ABOUT that axis (the arc lies in the plane of the other two). Its spine is
  // the longer of those two cage axes (ties prefer Z, then X); it bends toward the third. The
  // pivot is the cage centre on the spine, so both ends curl symmetrically, and the slider is the
  // total angle over the cage length. Putting the bend radius along the long axis keeps
  // r = L/θ well above the half-thickness, which is where a bend starts to fold.
  function bendFrame(k) {
    const b = S.box, ext = (i) => b.max[i] - b.min[i], o = [0, 1, 2].filter((i) => i !== k);
    const rank = (i) => ext(i) + (i === 2 ? 1e-6 : i === 0 ? 5e-7 : 0);
    const a = rank(o[0]) >= rank(o[1]) ? o[0] : o[1];
    return { a, e: o[0] === a ? o[1] : o[0] };
  }
  const MAPS = {
    // fmt: the shown value; parse: a typed number (the scale factor for taper) back to the parameter.
    taper: { label: 'Taper', axes: true, min: -1, max: 0.9, step: 0.01, fmt: (v) => `×${(1 - v).toFixed(2)}`, parse: (x) => (x > 0.01 ? 1 - x : null) },
    twist: { label: 'Twist', axes: true, min: -360, max: 360, step: 1, fmt: (v) => `${v}°` },
    shear: { label: 'Shear', min: -1, max: 1, step: 0.01, fmt: (v) => v.toFixed(2) },
    bend: { label: 'Bend', axes: true, min: -180, max: 180, step: 1, fmt: (v) => `${v}°` },
  };
  function programmed(p) {
    let q = p.slice();
    for (const [k, m] of Object.entries(MAPS)) {
      if (!S.maps.has(k)) continue;
      if (!m.axes) { q = applyMap(k, q, 2, S.params[k]); continue; }
      for (let a = 0; a < 3; a++) if (S.params[k][a]) q = applyMap(k, q, a, S.params[k][a]);
    }
    return q;
  }
  function mapSummary(k) {
    const m = MAPS[k], v = S.params[k];
    if (!m.axes) return `${m.label} ${m.fmt(v)}`;
    const parts = [0, 1, 2].filter((a) => v[a]).map((a) => `${k === 'taper' ? 'along' : 'about'} ${AXN[a]} ${m.fmt(v[a])}`);
    return parts.length ? `${m.label} ${parts.join(' ')}` : null;
  }
  // ---------------- profile ----------------
  // How a deformation grows along its axis: f(t) on t = 0 (the cage's low end) … 1, a cubic with
  // f(0) = 0, f(1) = 1 and end slopes from the Start/End sliders: -1 → 3 (steep), 0 → 1 (linear),
  // 1 → 0 (eases in). Slopes in [0, 3] keep the cubic monotone, so it never doubles back. Past the
  // range's ends it holds (0 before, 1 after), as jamnut's do: the server splits faces there.
  const slopeOf = (x) => (x < 0 ? 1 - 2 * x : 1 - x);
  function profile() {
    const P = S.profile, s0 = slopeOf(P.start), s1 = slopeOf(P.end);
    const linear = Math.abs(s0 - 1) < 1e-12 && Math.abs(s1 - 1) < 1e-12;
    const f = (t) => {
      if (t <= 0) return 0;
      if (t >= 1) return 1;
      const t2 = t * t, t3 = t2 * t;
      return (t3 - 2 * t2 + t) * s0 + (3 * t2 - 2 * t3) + (t3 - t2) * s1;
    };
    // The amount at t is value · g(t): zero at the section that stays put (the position).
    const pos = P.pos, fp = f(pos);
    return { f, linear, pos, g: (t) => f(t) - fp };
  }
  function frameDefault() { const b = S.box; return { lo: b.min.slice(), hi: b.max.slice(), c: [0, 1, 2].map((i) => (b.min[i] + b.max[i]) / 2) }; }
  function applyMap(kind, p, a, v) { // a = spine axis, v = amount
    const F = S.frame || frameDefault(), b = { min: F.lo, max: F.hi }, c = F.c, pr = profile();
    const lo = b.min[a], L = b.max[a] - lo, t = (p[a] - lo) / L;
    const u = (a + 1) % 3, w = (a + 2) % 3; // the other two axes, right-handed with a
    const q = p.slice();
    switch (kind) {
      case 'shear': { // leans the Z column: v is the lean over the cage height
        const lz = b.max[2] - b.min[2], tz = (p[2] - b.min[2]) / lz;
        q[0] = p[0] + v * lz * pr.g(tz); return q;
      }
      case 'taper': { // v: the end's scale is 1 - v times the start's; the position keeps its size
        const s = (1 - v * pr.f(t)) / (1 - v * pr.f(pr.pos));
        q[u] = c[u] + (p[u] - c[u]) * s; q[w] = c[w] + (p[w] - c[w]) * s; return q;
      }
      case 'bend': {
        // The tangent angle along the spine is φ(t) = θ·g(t), zero at the position, whose section
        // stays put; the spine is the integral of its tangent, each point offset along the normal.
        const th = v * Math.PI / 180; if (Math.abs(th) < 1e-9) return q;
        const f = bendFrame(a), s = f.a, e = f.e, Ls = b.max[s] - b.min[s], ts0 = (p[s] - b.min[s]) / Ls;
        // Past the range's ends the spine runs on straight along the end's tangent.
        const ts = Math.min(1, Math.max(0, ts0)), run = (ts0 - ts) * Ls;
        const sp = b.min[s] + pr.pos * Ls, d = p[e] - c[e], phi = th * pr.g(ts);
        let xs, xe;
        if (pr.linear) { // closed form: a circular arc of radius Ls/θ
          const r = Ls / th; xs = r * Math.sin(phi); xe = r * (1 - Math.cos(phi));
        } else { // Simpson's rule from the position to ts
          const n = 64, h = (ts - pr.pos) / n;
          xs = 0; xe = 0;
          for (let i = 0; i <= n; i++) {
            const wgt = i === 0 || i === n ? 1 : i % 2 ? 4 : 2, ph = th * pr.g(pr.pos + i * h);
            xs += wgt * Math.cos(ph); xe += wgt * Math.sin(ph);
          }
          xs *= Ls * h / 3; xe *= Ls * h / 3;
        }
        xs += run * Math.cos(phi); xe += run * Math.sin(phi);
        q[s] = sp + xs - d * Math.sin(phi); q[e] = c[e] + xe + d * Math.cos(phi); return q;
      }
      case 'twist': {
        const ang = pr.g(t) * v * Math.PI / 180, cs = Math.cos(ang), sn = Math.sin(ang), x = p[u] - c[u], y = p[w] - c[w];
        q[u] = c[u] + cs * x - sn * y; q[w] = c[w] + sn * x + cs * y; return q;
      }
      default: return q;
    }
  }
  // Points per axis S.counts = [nx, ny, nz]; point (i, j, k) is index (i·ny + j)·nz + k.
  const nPts = () => S.counts[0] * S.counts[1] * S.counts[2];
  const idx3 = (i, j, k) => (i * S.counts[1] + j) * S.counts[2] + k;
  const ijk = (n) => [Math.floor(n / (S.counts[1] * S.counts[2])), Math.floor(n / S.counts[2]) % S.counts[1], n % S.counts[2]];
  function restPt(n) { const [i, j, k] = ijk(n); return [axes[0].rest[i], axes[1].rest[j], axes[2].rest[k]]; }
  // ---------------- bones (FK) ----------------
  // A chain along the cage's long axis through the centre of the grid: one joint per lattice
  // layer, one bone between consecutive layers. The pose is a local rotation per bone; the
  // world rotation of bone b is W_b = W_(b-1) · L_b and it pivots about its (posed) start joint.
  // Lattice layer k sits on joint k and follows the halfway rotation (slerp ½) of the two bones
  // meeting there (the root's parent is the fixed world; the top layer is rigid with the last bone).
  const longAxis = () => [0, 1, 2].reduce((m, a) => (axes[a].hi - axes[a].lo > axes[m].hi - axes[m].lo ? a : m), 0);
  function restJoints() {
    const la = longAxis(), c = axes.map((x) => (x.lo + x.hi) / 2);
    return axes[la].rest.map((z) => { const p = c.slice(); p[la] = z; return p; });
  }
  function fk() {
    const R = restJoints(), J = [R[0]], W = [];
    let w = QI;
    for (let b = 0; b + 1 < R.length; b++) { w = qmul(w, S.pose[b]); W.push(w); J.push(add(J[b], qrot(w, sub(R[b + 1], R[b])))); }
    return { R, J, W };
  }
  function layerFrames() {
    const { R, J, W } = fk(), nb = W.length;
    return R.map((r, k) => ({ R: r, J: J[k], Q: k === nb ? W[nb - 1] : qslerp(k ? W[k - 1] : QI, W[k], 0.5) }));
  }
  function resetPose() { S.pose = Array.from({ length: S.counts[longAxis()] - 1 }, () => QI.slice()); }
  const posed = () => S.pose.some((q) => Math.abs(q[0] - 1) > 1e-12);

  // ---------------- guide curls ----------------
  // A body may carry guide lines in its sketch plane (z = 0 here, normal +z): a tree, each
  // line branching from its parent. A curl on a guide bends the part of it past a pivot out of
  // the plane (toward +z for a positive angle): its centre line turns by α(w) at distance w past
  // the pivot, and each cross-section turns with it, rigidly. Curl: α grows linearly to the
  // full angle at the line's end; hinge: α rises smoothly over a width and stays. The branches
  // of a guide ride rigidly on its cross-section where they start. A point follows the guides
  // near it: weights from its distance to each line in the plane (a soft nearest).
  // Several pivots per guide: each turns the part of the line on its moving side, and turns
  // along the same side add up (a wing curled up from one pivot, its tip back down from a
  // later one). On the root guide a pivot moves toward its end or its start; the part between
  // the last start-ward pivot and the first end-ward pivot stays put (a start-ward pivot past
  // the first end-ward one would contradict that and is ignored). A branch's pivots all move
  // toward its tip.
  const GN = [0, 0, 1], GUIDE_SIGMA = 6;
  const pivotDefault = (g, s) => ({ s: s ?? (g.parent == null ? 0.5 : 0.25), angle: 0, mode: 'curl', width: 12, toward: 'end' });
  const curlDefault = (g) => ({ pivots: [pivotDefault(g)], sel: 0 });
  const curled = () => S.curls.some((c) => c.pivots.some((p) => p.angle));
  // The pivots of guide i that count, each { p, j (index), sg, u0 } (L: the guide's length).
  function activePivots(i, L) {
    const root = S.guides[i].parent == null;
    const all = S.curls[i].pivots.map((p, j) => ({ p, j, sg: root && p.toward === 'start' ? -1 : 1, u0: p.s * L }));
    const firstEnd = Math.min(...all.filter((q) => q.sg > 0 && q.p.angle).map((q) => q.u0));
    return all.map((q) => ({ ...q, ignored: q.sg < 0 && q.u0 > firstEnd }));
  }
  function prepareGuides() {
    const G = S.guides.map((g, i) => {
      const a = g.a, d = sub(g.b, g.a), L = Math.hypot(d[0], d[1], d[2]), t = scl(d, 1 / L), lat = norm(cross(GN, t));
      // One chain per side: its pivots, the turn A(w) at distance w past the first of them, and
      // the centre line ∫ (cos A, sin A) dw from there along σt and n.
      const chain = (sg) => {
        const ps = activePivots(i, L).filter((q) => q.sg === sg && !q.ignored && q.p.angle);
        if (!ps.length) return null;
        const uC = sg > 0 ? Math.min(...ps.map((q) => q.u0)) : Math.max(...ps.map((q) => q.u0));
        const parts = ps.map((q) => ({ o: sg * (q.u0 - uC), th: q.p.angle * Math.PI / 180, mode: q.p.mode,
          width: Math.max(q.p.width, 1e-6), ell: Math.max(sg > 0 ? L - q.u0 : q.u0, 1e-6) }));
        const A = (w) => {
          let s = 0;
          for (const q of parts) {
            const x = w - q.o; if (x <= 0) continue;
            if (q.mode === 'hinge') { const r = Math.min(x / q.width, 1); s += q.th * r * r * (3 - 2 * r); } else s += q.th * Math.min(x / q.ell, 1);
          }
          return s;
        };
        const h = 0.25, wmax = (sg > 0 ? L - uC : uC) + 300, n = Math.ceil(wmax / h) + 1, cx = new Float64Array(n), cz = new Float64Array(n);
        for (let k = 1; k < n; k++) {
          const a0 = A((k - 1) * h), a1 = A(k * h);
          cx[k] = cx[k - 1] + 0.5 * h * (Math.cos(a0) + Math.cos(a1)); cz[k] = cz[k - 1] + 0.5 * h * (Math.sin(a0) + Math.sin(a1));
        }
        const centre = (w) => {
          const f = w / h, k = Math.min(Math.floor(f), n - 2), r = f - k;
          if (k >= n - 2) { const al = A(w), wl = (n - 1) * h; return [cx[n - 1] + (w - wl) * Math.cos(al), cz[n - 1] + (w - wl) * Math.sin(al)]; }
          return [cx[k] + r * (cx[k + 1] - cx[k]), cz[k] + r * (cz[k + 1] - cz[k])];
        };
        return { sg, uC, A, centre, axis: scl(lat, -sg) };
      };
      const chains = [chain(1), chain(-1)].filter(Boolean);
      // Where the rest point a + t·u goes and how its cross-section turns (null: it stays).
      const section = (u) => {
        for (const ch of chains) {
          const w = ch.sg * (u - ch.uC); if (w <= 0) continue;
          const [ct, cn] = ch.centre(w);
          return { c: add(add(a, scl(t, ch.uC)), add(scl(t, ch.sg * ct), scl(GN, cn))), ang: ch.A(w), axis: ch.axis };
        }
        return null;
      };
      return { a, t, L, section, parent: g.parent };
    });
    for (const g of G) if (g.parent != null) { const p = G[g.parent]; g.uAtt = dot(sub(g.a, p.a), p.t); }
    return G;
  }
  // Guide g's own curl of the rest point P, its cross-section at u = (P - a)·t.
  function curlAt(g, P, u) {
    const s = g.section(u);
    return s ? add(s.c, rotAbout(sub(P, add(g.a, scl(g.t, u))), s.axis, s.ang)) : P.slice();
  }
  function guideMove(G, i, P) { // guide i's curl, then its ancestors' cross-sections where it starts
    let X = curlAt(G[i], P, dot(sub(P, G[i].a), G[i].t));
    for (let g = G[i]; g.parent != null; g = G[g.parent]) {
      const p = G[g.parent], s = p.section(g.uAtt);
      if (s) X = add(s.c, rotAbout(sub(X, add(p.a, scl(p.t, g.uAtt))), s.axis, s.ang));
    }
    return X;
  }
  function guideMap(G, P) {
    const d = G.map((g) => { // distance in the plane to the line segment
      const q = sub(P, g.a), u = Math.max(0, Math.min(g.L, dot(q, g.t))), r = sub(q, scl(g.t, u));
      return Math.hypot(r[0] - GN[0] * dot(r, GN), r[1] - GN[1] * dot(r, GN), r[2] - GN[2] * dot(r, GN));
    });
    const dm = Math.min(...d), w = d.map((x) => Math.exp(-(x * x - dm * dm) / (GUIDE_SIGMA * GUIDE_SIGMA)));
    const ws = w.reduce((a, b) => a + b, 0);
    let out = [0, 0, 0];
    G.forEach((_, i) => { if (w[i] / ws > 1e-9) out = add(out, scl(guideMove(G, i, P), w[i] / ws)); });
    return out;
  }

  function basePts() { // control points before point edits: guide curls, programmed maps, then the skeleton
    const F = S.bones ? layerFrames() : null, la = F ? longAxis() : 0;
    const G = S.guides.length && curled() ? prepareGuides() : null;
    return rest.map((r, n) => {
      const g = G ? guideMap(G, r) : r, q = S.exact ? g : programmed(g);
      if (!F) return q;
      const f = F[ijk(n)[la]];
      return add(f.J, qrot(f.Q, sub(q, f.R)));
    });
  }
  function ctrl() { // current control points, flat
    const out = new Float64Array(nPts() * 3), B = basePts();
    for (let n = 0; n < nPts(); n++) for (let a = 0; a < 3; a++) out[3 * n + a] = B[n][a] + S.offsets[3 * n + a];
    return out;
  }

  // The padded axes of box b (as the server's LatticeMap::around_with).
  function axesOf(b, counts = S.counts) {
    const lo = [], hi = [];
    for (let a = 0; a < 3; a++) { const pad = Math.max((b.max[a] - b.min[a]) * b.pad, 1e-3); lo.push(b.min[a] - pad); hi.push(b.max[a] + pad); }
    return [0, 1, 2].map((a) => axisOf(lo[a], hi[a], counts[a], b.degree, S.knots));
  }
  function layAxes() {
    axes = axesOf(cage);
    rest = []; for (let n = 0; n < nPts(); n++) rest.push(restPt(n));
  }
  // Exact mode: the preview points through the exact map, and the cage around them.
  function procOps() {
    const ops = [];
    for (const [k, m] of Object.entries(MAPS)) {
      if (!S.maps.has(k)) continue;
      if (!m.axes) { if (S.params[k]) ops.push([k, 2, S.params[k]]); continue; }
      for (let a = 0; a < 3; a++) if (S.params[k][a]) ops.push([k, a, S.params[k][a]]);
    }
    return ops;
  }
  function computeExactQ() {
    if (!S.exact || !preview) { exactQ = null; return; }
    const P = preview.pts, Q = new Float64Array(P.length);
    for (let i = 0; i < P.length; i += 3) { const q = programmed([P[i], P[i + 1], P[i + 2]]); Q[i] = q[0]; Q[i + 1] = q[1]; Q[i + 2] = q[2]; }
    exactQ = Q;
  }
  function cageBox() {
    if (!S.exact || !exactQ || !procOps().length) return S.box;
    const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < exactQ.length; i += 3) for (let a = 0; a < 3; a++) { min[a] = Math.min(min[a], exactQ[i + a]); max[a] = Math.max(max[a], exactQ[i + a]); }
    return { min, max, pad: S.box.pad, degree: S.box.degree };
  }
  // How far the lattice version of the programmed deformations (the cage on the body's box, its
  // points moved by them) is from the exact map, over the preview points (up to 4000 of them).
  function compareLattice() {
    if (!S.exact || !exactQ || !procOps().length) { S.cmp = null; return; }
    const ax = axesOf(S.box), cnt = S.counts, id = (i, j, k) => (i * cnt[1] + j) * cnt[2] + k;
    const C = [];
    for (let i = 0; i < cnt[0]; i++) for (let j = 0; j < cnt[1]; j++) for (let k = 0; k < cnt[2]; k++) C[id(i, j, k)] = programmed([ax[0].rest[i], ax[1].rest[j], ax[2].rest[k]]);
    const P = preview.pts, n = P.length / 3, step = Math.max(1, Math.floor(n / 4000));
    let mx = 0, ss = 0, m = 0;
    for (let v = 0; v < n; v += step) {
      const p = [P[3 * v], P[3 * v + 1], P[3 * v + 2]];
      const [fi, bi] = ax[0].basis(p[0]), [fj, bj] = ax[1].basis(p[1]), [fk, bk] = ax[2].basis(p[2]);
      const q = [0, 0, 0];
      for (let a = 0; a < 4; a++) for (let b = 0; b < 4; b++) for (let c = 0; c < 4; c++) {
        const w = bi[a] * bj[b] * bk[c], o = C[id(fi + a, fj + b, fk + c)];
        q[0] += w * o[0]; q[1] += w * o[1]; q[2] += w * o[2];
      }
      const d = Math.hypot(q[0] - exactQ[3 * v], q[1] - exactQ[3 * v + 1], q[2] - exactQ[3 * v + 2]);
      mx = Math.max(mx, d); ss += d * d; m++;
    }
    S.cmp = { max: mx, rms: Math.sqrt(ss / m) };
  }
  // The cage follows the programmed deformations in exact mode; point edits are kept.
  function recage() {
    computeExactQ(); cage = cageBox(); layAxes();
    if (!S.offsets || S.offsets.length !== nPts() * 3) S.offsets = new Float64Array(nPts() * 3);
    computeWeights(); if (preview) computePreviewWeights(); compareLattice();
    procSig = JSON.stringify([[...S.maps].sort(), S.params, S.profile, S.frame, S.exact]);
  }
  function rebuildLattice() {
    computeExactQ(); cage = cageBox(); layAxes();
    S.offsets = new Float64Array(nPts() * 3);
    S.sel.clear(); S.joint = -1; resetPose(); computeWeights();
    if (original) computePreviewWeights();
    compareLattice();
  }
  function computePreviewWeights() {
    const Q = S.exact && exactQ ? exactQ : preview.pts, N = Q.length / 3, K = 64;
    const idx = new Uint16Array(N * K), w = new Float32Array(N * K);
    for (let v = 0; v < N; v++) {
      const [fi, bi] = axes[0].basis(Q[3 * v]), [fj, bj] = axes[1].basis(Q[3 * v + 1]), [fk, bk] = axes[2].basis(Q[3 * v + 2]);
      let o = v * K;
      for (let a = 0; a < 4; a++) for (let b = 0; b < 4; b++) for (let c = 0; c < 4; c++, o++) {
        idx[o] = idx3(fi + a, fj + b, fk + c); w[o] = bi[a] * bj[b] * bk[c];
      }
    }
    previewW = { idx, w, K, N };
    previewDirty = true;
  }
  function updatePreview() {
    if (jamActive()) {
      const P = preview.pts, Q = new Float64Array(P.length);
      for (let i = 0; i < P.length; i += 3) { const q = jamApply([P[i], P[i + 1], P[i + 2]]); Q[i] = q[0]; Q[i + 1] = q[1]; Q[i + 2] = q[2]; }
      preview.set(Q); return;
    }
    const C = ctrl(), { idx, w, K, N } = previewW, Q = new Float64Array(N * 3);
    for (let v = 0, o = 0; v < N; v++) {
      let x = 0, y = 0, z = 0;
      for (let t = 0; t < K; t++, o++) { const c = 3 * idx[o], ww = w[o]; x += ww * C[c]; y += ww * C[c + 1]; z += ww * C[c + 2]; }
      Q[3 * v] = x; Q[3 * v + 1] = y; Q[3 * v + 2] = z;
    }
    preview.set(Q);
  }

  // Influence weights from the distance to the nearest selected point the point may follow:
  // in lattice steps (index space) or in mm (rest positions). Limits: 'face' keeps the spread
  // on the lattice's outer faces a selected point lies on (two at an edge, three at a corner;
  // an inner point spreads freely), 'x'/'y'/'z' on its layer across that axis.
  function mayFollow(q, p) {
    if (S.limit === 'none') return true;
    if (S.limit === 'face') {
      let onFace = false;
      for (let a = 0; a < 3; a++) if (q[a] === 0 || q[a] === S.counts[a] - 1) { onFace = true; if (p[a] === q[a]) return true; }
      return !onFace;
    }
    const a = 'xyz'.indexOf(S.limit); return p[a] === q[a];
  }
  function computeWeights() {
    weights = new Float32Array(nPts());
    if (!S.sel.size) return;
    const selN = [...S.sel], sel = selN.map(ijk), r = S.influence, mm = S.metric === 'mm';
    for (let n = 0; n < nPts(); n++) {
      const p = ijk(n); let d = Infinity;
      sel.forEach((q, s) => {
        if (!mayFollow(q, p)) return;
        const e = mm ? Math.hypot(rest[n][0] - rest[selN[s]][0], rest[n][1] - rest[selN[s]][1], rest[n][2] - rest[selN[s]][2])
          : Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
        d = Math.min(d, e);
      });
      let w;
      if (d === 0) w = 1;
      else if (r === 0 || d === Infinity) w = 0;
      else if (S.falloff === 'step') w = d <= r + 1e-9 ? 1 : 0;
      else { const t = Math.max(0, 1 - d / (mm ? r : r + 1)); w = S.falloff === 'smooth' ? t * t * (3 - 2 * t) : t; }
      weights[n] = w;
    }
    dirty = true;
  }

  // ---------------- camera ----------------
  const cam = { target: [0, 0, 20], dist: 120, yaw: -0.95, pitch: 0.45 };
  function eye() { const cp = Math.cos(cam.pitch); return add(cam.target, scl([cp * Math.cos(cam.yaw), cp * Math.sin(cam.yaw), Math.sin(cam.pitch)], cam.dist)); }
  // The camera's up: the eye's direction of increasing pitch, so the orbit goes over the top and
  // underneath without a limit (the view turns upside down past the poles instead of stopping).
  function camUp() { const sp = Math.sin(cam.pitch), cp = Math.cos(cam.pitch); return [-sp * Math.cos(cam.yaw), -sp * Math.sin(cam.yaw), cp]; }
  let VP = null, CSS = { w: 1, h: 1 };
  function computeVP() {
    VP = M.mul(M.persp(0.6, CSS.w / CSS.h, cam.dist * 0.01, cam.dist * 20), M.lookAt(eye(), cam.target, camUp()));
  }
  function project(p) { // → CSS px [x, y, depth]
    const m = VP, x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
    const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    return [(x / w * 0.5 + 0.5) * CSS.w, (0.5 - y / w * 0.5) * CSS.h, w];
  }
  function fit() {
    const b = S.box; cam.target = [(b.min[0] + b.max[0]) / 2, (b.min[1] + b.max[1]) / 2, (b.min[2] + b.max[2]) / 2];
    cam.dist = Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]) * 2.4; dirty = true;
  }

  // ---------------- gizmo ----------------
  const AXC = ['#d23b3b', '#2f9a3a', '#2f5fd8'];
  const AXL = ['X', 'Y', 'Z'];
  function pivot() {
    if (S.joint >= 0) return fk().J[S.joint];
    const C = ctrl(); let p = [0, 0, 0];
    for (const n of S.sel) p = add(p, [C[3 * n], C[3 * n + 1], C[3 * n + 2]]);
    return scl(p, 1 / S.sel.size);
  }
  const gizmoLen = () => cam.dist * 0.065;
  const gizmoFrame = () => [[1, 0, 0], [0, 1, 0], [0, 0, 1]]; // world axes
  // Handles: screen polylines (`fill`: a closed polygon hit anywhere inside). Move mode: axis
  // arrows, plane squares (free move in that plane, coloured by its normal) and rotation arcs;
  // scale mode: axis lines with boxes, plane squares (scale in both axes) and a centre ring
  // (uniform). A joint only rotates.
  const PLANE = [[1, 2], [2, 0], [0, 1]]; // the plane normal to axis a, spanned by these two
  function gizmoHandles() {
    if (!S.sel.size && S.joint < 0) return [];
    const o = pivot(), L = gizmoLen(), F = gizmoFrame(), hs = [];
    if (S.joint < 0) {
      const lin = S.gmode === 'scale' ? 'scale' : 'move';
      for (let a = 0; a < 3; a++) hs.push({ type: lin, axis: a, dir: F[a], pts: [project(o), project(add(o, scl(F[a], L)))] });
      for (let a = 0; a < 3; a++) {
        const [i, j] = PLANE[a], q = (u, v) => project(add(o, add(scl(F[i], u * L), scl(F[j], v * L))));
        hs.push({ type: lin === 'scale' ? 'splane' : 'plane', axis: a, i, j, fill: true, pts: [q(0.22, 0.22), q(0.42, 0.22), q(0.42, 0.42), q(0.22, 0.42), q(0.22, 0.22)] });
      }
      if (lin === 'scale') {
        const so = project(o), pts = [];
        for (let s = 0; s <= 24; s++) { const t = s / 24 * 2 * Math.PI; pts.push([so[0] + 13 * Math.cos(t), so[1] + 13 * Math.sin(t)]); }
        hs.push({ type: 'suni', axis: 3, fill: true, pts });
        return hs;
      }
    }
    for (let a = 0; a < 3; a++) { // partial arc in the plane normal to frame axis a
      const [i, j] = [[1, 2], [2, 0], [0, 1]][a], R = L * 0.72, pts = [];
      for (let s = 0; s <= 16; s++) {
        const t = (12 + s * 66 / 16) * Math.PI / 180;
        pts.push(project(add(o, add(scl(F[i], R * Math.cos(t)), scl(F[j], R * Math.sin(t))))));
      }
      hs.push({ type: 'rot', axis: a, dir: F[a], pts });
    }
    return hs;
  }
  function distToPoly(m, pts) {
    let best = Infinity;
    for (let i = 0; i + 1 < pts.length; i++) {
      const a = pts[i], b = pts[i + 1], dx = b[0] - a[0], dy = b[1] - a[1], l2 = dx * dx + dy * dy || 1;
      const t = Math.max(0, Math.min(1, ((m[0] - a[0]) * dx + (m[1] - a[1]) * dy) / l2));
      best = Math.min(best, Math.hypot(m[0] - a[0] - t * dx, m[1] - a[1] - t * dy));
    }
    return best;
  }
  function inPoly(m, P) {
    let c = false;
    for (let i = 0, j = P.length - 1; i < P.length; j = i++) {
      if ((P[i][1] > m[1]) !== (P[j][1] > m[1]) && m[0] < (P[j][0] - P[i][0]) * (m[1] - P[i][1]) / (P[j][1] - P[i][1]) + P[i][0]) c = !c;
    }
    return c;
  }
  function hitGizmo(m) { // lines and arcs win over the squares they cross
    let best = null, bd = 9;
    for (const h of gizmoHandles()) {
      const d = h.fill ? (inPoly(m, h.pts) ? 4 : distToPoly(m, h.pts) + 4) : distToPoly(m, h.pts);
      if (d < bd) { bd = d; best = h; }
    }
    return best;
  }
  function hitJoint(m) { // a joint that starts a bone (the chain's end joint has nothing to rotate)
    if (!S.bones) return -1;
    const J = fk().J; let best = -1, bd = 10;
    for (let k = 0; k + 1 < J.length; k++) { const s = project(J[k]), d = Math.hypot(s[0] - m[0], s[1] - m[1]); if (d < bd) { bd = d; best = k; } }
    return best;
  }
  function hitPoint(m) {
    if (!S.lattice || jamActive()) return -1;
    const C = ctrl(); let best = -1, bd = 10, bz = Infinity;
    for (let n = 0; n < nPts(); n++) {
      const s = project([C[3 * n], C[3 * n + 1], C[3 * n + 2]]), d = Math.hypot(s[0] - m[0], s[1] - m[1]);
      if (d < bd - 2 || (d < bd + 2 && s[2] < bz)) { best = n; bd = Math.min(bd, d); bz = s[2]; }
    }
    return best;
  }

  // A point through the current lattice (as the preview mesh is).
  function ffd(C, p) {
    const [fi, bi] = axes[0].basis(p[0]), [fj, bj] = axes[1].basis(p[1]), [fk, bk] = axes[2].basis(p[2]);
    const q = [0, 0, 0];
    for (let a = 0; a < 4; a++) for (let b = 0; b < 4; b++) for (let c = 0; c < 4; c++) {
      const w = bi[a] * bj[b] * bk[c], o = 3 * idx3(fi + a, fj + b, fk + c);
      q[0] += w * C[o]; q[1] += w * C[o + 1]; q[2] += w * C[o + 2];
    }
    return q;
  }
  const GUIDE_SAMPLES = 48;
  function guidePolys() { // per guide: deformed sample points (through the lattice) and their parameters
    if (!S.guides.length) return [];
    const C = ctrl();
    return S.guides.map((g) => {
      const pts = [], ss = [];
      for (let k = 0; k <= GUIDE_SAMPLES; k++) { const s = k / GUIDE_SAMPLES; ss.push(s); pts.push(ffd(C, add(g.a, scl(sub(g.b, g.a), s)))); }
      return { pts, ss };
    });
  }
  const guideAt = (i, s) => { const g = S.guides[i]; return add(g.a, scl(sub(g.b, g.a), s)); };
  function pivotPoint(i, j) { return ffd(ctrl(), guideAt(i, S.curls[i].pivots[j].s)); }
  function hitPivot(m) { // index of the selected guide's pivot under the mouse, or -1
    if (S.guide < 0) return -1;
    let best = -1, bd = 10;
    S.curls[S.guide].pivots.forEach((_, j) => { const s = project(pivotPoint(S.guide, j)), d = Math.hypot(s[0] - m[0], s[1] - m[1]); if (d < bd) { bd = d; best = j; } });
    return best;
  }
  function guideParamAt(gp, m) { // the parameter of the screen point of polyline gp nearest to m
    const P = gp.pts.map(project);
    let best = 0, bd = Infinity;
    for (let k = 0; k + 1 < P.length; k++) {
      const a = P[k], b = P[k + 1], dx = b[0] - a[0], dy = b[1] - a[1], l2 = dx * dx + dy * dy || 1;
      const t = Math.max(0, Math.min(1, ((m[0] - a[0]) * dx + (m[1] - a[1]) * dy) / l2));
      const d = Math.hypot(m[0] - a[0] - t * dx, m[1] - a[1] - t * dy);
      if (d < bd) { bd = d; best = gp.ss[k] + t * (gp.ss[k + 1] - gp.ss[k]); }
    }
    return Math.max(0, Math.min(1, best));
  }
  function addPivot(i, s) { // a new pivot on guide i at s, like the selected one but flat
    const c = S.curls[i], cur = c.pivots[c.sel] || pivotDefault(S.guides[i]);
    c.pivots.push({ ...cur, s, angle: 0 }); c.sel = c.pivots.length - 1;
  }
  function removePivot(i) {
    const c = S.curls[i];
    if (c.pivots.length > 1) { c.pivots.splice(c.sel, 1); c.sel = Math.min(c.sel, c.pivots.length - 1); } else c.pivots[0].angle = 0;
  }
  function hitGuide(m) {
    let best = -1, bd = 7;
    guidePolys().forEach((gp, i) => { const d = distToPoly(m, gp.pts.map(project)); if (d < bd) { bd = d; best = i; } });
    return best;
  }
  function selectGuide(i) {
    S.guide = i; if (i >= 0) { S.sel.clear(); S.joint = -1; computeWeights(); }
    buildGuidesUI(); selInfo(); dirty = true;
  }

  // ---------------- pointer ----------------
  let drag = null, hover = null;
  const mouse = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('pointerdown', (e) => {
    if (!S.offsets || !previewW) return;
    const m = mouse(e); try { canvas.setPointerCapture(e.pointerId); } catch (_) { /* synthetic events */ }
    const jh = e.button === 0 && !e.shiftKey ? hitJam(m) : null;
    if (jh) { drag = startJamDrag(jh, m); canvas.style.cursor = 'grabbing'; dirty = true; return; }
    const h = e.button === 0 ? hitGizmo(m) : null;
    if (h) {
      const C0 = ctrl(), o = pivot();
      const d = { kind: 'gizmo', h, m0: m, C0, o, prog: basePts() };
      if (S.joint >= 0) { d.joint = S.joint; d.L0 = S.pose.map((q) => q.slice()); d.W = fk().W; }
      const L = gizmoLen(), so = project(o), sv = (v) => { const b = project(add(o, scl(v, L))); return [b[0] - so[0], b[1] - so[1]]; };
      if (h.type === 'move' || h.type === 'scale') { d.dir = sv(h.dir); d.L = L; }
      else if (h.type === 'plane' || h.type === 'splane') { const F = gizmoFrame(); d.ei = sv(F[h.i]); d.ej = sv(F[h.j]); d.L = L; }
      else if (h.type === 'suni') { d.so = so; d.r0 = Math.max(5, Math.hypot(m[0] - so[0], m[1] - so[1])); }
      else {
        const so = project(o); d.so = so; d.a0 = Math.atan2(-(m[1] - so[1]), m[0] - so[0]);
        d.sign = Math.sign(dot(h.dir, sub(eye(), o))) || 1; d.acc = 0; d.last = d.a0;
      }
      drag = d; return;
    }
    if (e.button === 0 && e.altKey) { // alt-click a guide: a new pivot there
      const gi = hitGuide(m);
      if (gi >= 0) {
        if (gi !== S.guide) selectGuide(gi);
        addPivot(gi, guideParamAt(guidePolys()[gi], m)); buildGuidesUI(); changed(true); return;
      }
    }
    const pj = e.button === 0 ? hitPivot(m) : -1;
    if (pj >= 0) { S.curls[S.guide].sel = pj; buildGuidesUI(); drag = { kind: 'pivot', guide: S.guide, pivot: pj, polys: guidePolys() }; return; }
    const multi = e.ctrlKey || e.metaKey;
    // Shift + left drag: box selection (with ctrl/cmd as well: added to the selection).
    if (e.button === 0 && e.shiftKey) { drag = { kind: 'box', m0: m, m, moved: false, multi, shift: true }; return; }
    drag = { kind: e.button === 2 ? 'pan' : 'orbit', x: e.clientX, y: e.clientY, m0: m, moved: false, multi };
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!S.offsets || !previewW) return;
    const m = mouse(e);
    if (!drag) {
      const jh = hitJam(m), h = jh ? null : hitGizmo(m), hv = jh ? jamKey(jh) : h ? `${h.type}${h.axis}` : null;
      if (hv !== hover) { hover = hv; dirty = true; }
      canvas.style.cursor = jh || h || hitPivot(m) >= 0 ? 'grab' : hitGuide(m) >= 0 || hitJoint(m) >= 0 || hitPoint(m) >= 0 ? 'pointer' : 'default';
      return;
    }
    if (drag.kind === 'jam') { moveJam(drag, m); return; }
    if (drag.kind === 'gizmo') { applyGizmo(drag, m); return; }
    if (drag.kind === 'pivot') { // slide along the guide as drawn when the drag began
      const p = S.curls[drag.guide].pivots[drag.pivot];
      p.s = guideParamAt(drag.polys[drag.guide], m);
      drag.label = `pivot ${drag.pivot + 1} at ${(p.s * 100).toFixed(0)}% along ${S.guides[drag.guide].name}`;
      buildGuidesUI(); changed(false); return;
    }
    if (drag.kind === 'box') {
      drag.m = m; if (Math.hypot(m[0] - drag.m0[0], m[1] - drag.m0[1]) > 3) drag.moved = true;
      dirty = true; return;
    }
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y; drag.x = e.clientX; drag.y = e.clientY;
    if (Math.hypot(m[0] - drag.m0[0], m[1] - drag.m0[1]) > 3) drag.moved = true;
    if (!drag.moved) return;
    if (drag.kind === 'pan') {
      const e0 = eye(), f = norm(sub(cam.target, e0)), r = norm(cross(f, camUp())), u = cross(r, f), k = cam.dist * 0.0015;
      cam.target = add(cam.target, add(scl(r, -dx * k), scl(u, dy * k)));
    } else {
      // Upside down (past a pole), a sideways drag turns the other way round Z to feel the same.
      cam.yaw -= dx * 0.008 * (Math.cos(cam.pitch) < 0 ? -1 : 1);
      cam.pitch += dy * 0.008;
      cam.pitch -= 2 * Math.PI * Math.round(cam.pitch / (2 * Math.PI)); // kept in [-π, π]
    }
    dirty = true;
  });
  canvas.addEventListener('pointerup', (e) => {
    if (!S.offsets || !previewW) return;
    const d = drag; drag = null;
    if (!d) return;
    if (d.kind === 'jam') { canvas.style.cursor = 'grab'; changed(true); return; }
    if (d.kind === 'gizmo' || d.kind === 'pivot') { changed(true); return; }
    if (d.kind === 'box' && d.moved) {
      S.joint = -1;
      if (!d.multi) S.sel.clear();
      const inside = boxPoints(d.m0, d.m);
      for (const n of inside) S.sel.add(n);
      if (!S.sel.has(S.primary)) S.primary = inside[0];
      computeWeights(); selInfo(); dirty = true;
    } else if (!d.moved && (d.kind === 'orbit' || d.kind === 'box')) {
      // Click: select one point; ctrl/cmd-click (or shift-click) toggles it in the selection.
      const j = hitJoint(mouse(e));
      if (j >= 0) { S.joint = j; S.sel.clear(); S.guide = -1; buildGuidesUI(); computeWeights(); selInfo(); dirty = true; return; }
      S.joint = -1;
      const gi = hitGuide(mouse(e));
      if (gi >= 0 && !d.multi && !d.shift) { selectGuide(gi); return; }
      if (S.guide >= 0) { S.guide = -1; buildGuidesUI(); }
      const n = hitPoint(mouse(e)), toggle = d.multi || d.shift;
      if (n >= 0) {
        if (toggle) { S.sel.has(n) ? S.sel.delete(n) : S.sel.add(n); } else { S.sel.clear(); S.sel.add(n); }
        if (S.sel.has(n)) S.primary = n; else if (!S.sel.has(S.primary)) S.primary = [...S.sel][0];
      } else if (!toggle) S.sel.clear();
      computeWeights(); selInfo(); dirty = true;
    }
  });
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); cam.dist *= Math.exp(e.deltaY * 0.0012); dirty = true; }, { passive: false });

  // Lattice points whose projection lies inside the screen rectangle (a, b), in front of the eye.
  function boxPoints(a, b) {
    if (!S.lattice || jamActive()) return [];
    const C = ctrl(), [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])], [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])], out = [];
    for (let n = 0; n < nPts(); n++) {
      const s = project([C[3 * n], C[3 * n + 1], C[3 * n + 2]]);
      if (s[2] > 0 && s[0] >= x0 && s[0] <= x1 && s[1] >= y0 && s[1] <= y1) out.push(n);
    }
    return out;
  }

  function applyGizmo(d, m) {
    const N = nPts(), t = d.h.type, F = gizmoFrame();
    const moveBy = (v) => { // translate each point by its weight × v
      for (let n = 0; n < N; n++) {
        const w = weights[n]; if (!w) continue;
        for (let c = 0; c < 3; c++) S.offsets[3 * n + c] = d.C0[3 * n + c] + w * v[c] - d.prog[n][c];
      }
    };
    const scaleBy = (f) => { // scale about the pivot along the world axes, by 1 + w (f - 1)
      for (let n = 0; n < N; n++) {
        const w = weights[n]; if (!w) continue;
        for (let c = 0; c < 3; c++) {
          const p0 = d.C0[3 * n + c];
          S.offsets[3 * n + c] = d.o[c] + (p0 - d.o[c]) * (1 + w * (f[c] - 1)) - d.prog[n][c];
        }
      }
    };
    const dm = [m[0] - d.m0[0], m[1] - d.m0[1]];
    if (t === 'plane' || t === 'splane') { // the drag in plane coordinates (units of L)
      const [a, b] = [d.ei, d.ej], det = a[0] * b[1] - a[1] * b[0];
      if (Math.abs(det) < 30) return; // plane seen edge-on
      const u = (dm[0] * b[1] - dm[1] * b[0]) / det, v = (a[0] * dm[1] - a[1] * dm[0]) / det;
      if (t === 'plane') {
        d.label = `${AXL[d.h.i]}${AXL[d.h.j]} ${(u * d.L).toFixed(2)}, ${(v * d.L).toFixed(2)} mm`;
        moveBy(add(scl(F[d.h.i], u * d.L), scl(F[d.h.j], v * d.L)));
      } else {
        const g = Math.max(0.01, 1 + (u + v) / 2), f = [1, 1, 1]; f[d.h.i] = g; f[d.h.j] = g;
        d.label = `scale ${AXL[d.h.i]}${AXL[d.h.j]} ×${g.toFixed(2)}`;
        scaleBy(f);
      }
      changed(false); return;
    }
    if (t === 'suni') {
      const g = Math.max(0.01, Math.hypot(m[0] - d.so[0], m[1] - d.so[1]) / d.r0);
      d.label = `scale ×${g.toFixed(2)}`; scaleBy([g, g, g]); changed(false); return;
    }
    if (t === 'scale') {
      const l2 = d.dir[0] ** 2 + d.dir[1] ** 2;
      if (l2 < 4) return;
      const g = Math.max(0.01, 1 + (dm[0] * d.dir[0] + dm[1] * d.dir[1]) / l2), f = [1, 1, 1]; f[d.h.axis] = g;
      d.label = `scale ${AXL[d.h.axis]} ×${g.toFixed(2)}`; scaleBy(f); changed(false); return;
    }
    if (t === 'move') {
      const l2 = d.dir[0] ** 2 + d.dir[1] ** 2;
      if (l2 < 4) return; // axis points at the viewer
      const t = ((m[0] - d.m0[0]) * d.dir[0] + (m[1] - d.m0[1]) * d.dir[1]) / l2 * d.L;
      d.label = `${AXL[d.h.axis]} ${t >= 0 ? '+' : ''}${t.toFixed(2)} mm`;
      for (let n = 0; n < N; n++) {
        const w = weights[n]; if (!w) continue;
        for (let c = 0; c < 3; c++) S.offsets[3 * n + c] = d.C0[3 * n + c] + w * t * d.h.dir[c] - d.prog[n][c];
      }
    } else {
      const a = Math.atan2(-(m[1] - d.so[1]), m[0] - d.so[0]);
      let da = a - d.last; if (da > Math.PI) da -= 2 * Math.PI; if (da < -Math.PI) da += 2 * Math.PI;
      d.acc += da; d.last = a;
      const ang = d.acc * d.sign;
      d.label = `rot ${AXL[d.h.axis]} ${(ang * 180 / Math.PI).toFixed(1)}°`;
      if (d.joint !== undefined) { // FK: rotate bone `joint` (and so its children) about its start joint
        const k = d.joint, P = k ? d.W[k - 1] : QI;
        S.pose[k] = qmul(qmul(qmul(qconj(P), qaxis(d.h.dir, ang)), P), d.L0[k]);
        changed(false); return;
      }
      for (let n = 0; n < N; n++) {
        const w = weights[n]; if (!w) continue;
        const p0 = [d.C0[3 * n], d.C0[3 * n + 1], d.C0[3 * n + 2]];
        const q = add(d.o, rotAbout(sub(p0, d.o), d.h.dir, w * ang));
        for (let c = 0; c < 3; c++) S.offsets[3 * n + c] = q[c] - d.prog[n][c];
      }
    }
    changed(false);
  }

  // ---------------- jamnut's operations ----------------
  // His Twist, Taper and Bend Body features, with his parameters (server: solidcore_ops::twist,
  // taper, bend). When on, they run instead of ours, the lattice and the bones, top to bottom.
  // The preview here is his maps applied to the mesh points; the server's result replaces it.
  const unitAx = (a) => [0, 1, 2].map((i) => (i === a ? 1 : 0));
  function jamDefaults() {
    const b = S.box, c = [0, 1, 2].map((i) => (b.min[i] + b.max[i]) / 2), ext = (i) => b.max[i] - b.min[i];
    const long = [2, 0, 1].reduce((m, i) => (ext(i) > ext(m) + 1e-9 ? i : m), 2); // ties prefer Z
    const ac = (a) => c.map((x, i) => (i === a ? b.min[a] : x)); // the axis through the box centre, from its low end
    // Bend: the neutral plane through the centre square to a short axis, the bend axis along the
    // third, R so the long side turns by 90°.
    const others = [0, 1, 2].filter((i) => i !== long), nn = others[0], ax = others[1], R = ext(long) / (Math.PI / 2);
    const bo = c.slice(); bo[nn] += R;
    return {
      twist: { on: true, axis: long, origin: ac(long), start: 0, length: ext(long), angle: 90, cont: ['g0', 'g0'], formula: '' },
      taper: { on: false, axis: long, origin: ac(long), start: 0, length: ext(long), scale: 0.5, dir: -1, cont: ['g0', 'g0'], formula: '' },
      bend: { on: false, axis: ax, origin: bo, nn, np: c[nn] },
    };
  }
  const JAM_KINDS = ['twist', 'taper', 'bend'];
  // A profile law as a JS function of u: his eased polynomials, or the formula (sin, cos, tan of
  // degrees, as in his feature). null if the formula does not read.
  const EASED = { g0g0: [0, 1], g1g0: [0, 0, 1], g0g1: [0, 2, -1], g1g1: [0, 0, 3, -2], g2g0: [0, 0, 0, 1], g0g2: [0, 3, -3, 1],
    g2g1: [0, 0, 0, 4, -3], g1g2: [0, 0, 6, -8, 3], g2g2: [0, 0, 0, 10, -15, 6] };
  function jamLaw(o) {
    const f = (o.formula || '').trim();
    if (!f) { const c = EASED[o.cont[0] + o.cont[1]]; return (u) => c.reduceRight((acc, ci) => acc * u + ci, 0); }
    if (!/^[\s\d.eE+\-*/^(),a-z0-9_]*$/i.test(f)) return null;
    const names = f.match(/[a-z_][a-z0-9_]*/gi) || [];
    const ok = new Set(['u', 'pi', 'sin', 'cos', 'tan', 'exp', 'ln', 'log10', 'sqrt', 'sinh', 'cosh', 'tanh', 'atan', 'asinh', 'pow']);
    if (names.some((n) => !ok.has(n) && !/^e\d*$/i.test(n))) return null;
    try {
      const D = Math.PI / 180;
      const fn = new Function('u', 'pi', 'sin', 'cos', 'tan', 'exp', 'ln', 'log10', 'sqrt', 'sinh', 'cosh', 'tanh', 'atan', 'asinh', 'pow',
        `return (${f.replace(/\^/g, '**')});`);
      const g = (u) => fn(u, Math.PI, (x) => Math.sin(x * D), (x) => Math.cos(x * D), (x) => Math.tan(x * D), Math.exp, Math.log, Math.log10,
        Math.sqrt, Math.sinh, Math.cosh, Math.tanh, Math.atan, Math.asinh, Math.pow);
      return Number.isFinite(g(0.5)) ? g : null;
    } catch (err) { return null; }
  }
  function jamApply(p) {
    let q = p.slice();
    for (const k of JAM_KINDS) {
      const o = S.jam.ops[k];
      if (!o.on) continue;
      if (k === 'bend') {
        const a = unitAx(o.axis), n0 = unitAx(o.nn);
        if (o.axis === o.nn) continue;
        const dAx = o.origin[o.nn] - o.np, R = Math.abs(dAx); if (R < 1e-9) continue;
        const n = scl(n0, Math.sign(dAx)), org = o.origin.slice(); org[o.nn] = o.np;
        const t = cross(n, a), r = sub(q, org), s = dot(t, r), d = dot(n, r), w = dot(a, r);
        const phi = s / R, rho = R - d;
        q = add(add(add(org, scl(t, rho * Math.sin(phi))), scl(n, R - rho * Math.cos(phi))), scl(a, w));
        continue;
      }
      const law = jamLaw(o); if (!law || !(o.length > 0)) continue;
      const a = o.axis, start = o.origin.slice(); start[a] += o.start;
      const u = Math.min(1, Math.max(0, (q[a] - start[a]) / o.length)), f = law(u);
      const i = (a + 1) % 3, j = (a + 2) % 3, x = q[i] - start[i], y = q[j] - start[j];
      if (k === 'twist') {
        const ang = o.angle * f * Math.PI / 180, cs = Math.cos(ang), sn = Math.sin(ang);
        q[i] = start[i] + cs * x - sn * y; q[j] = start[j] + sn * x + cs * y;
      } else {
        const s = 1 + (o.scale - 1) * f;
        if (o.dir < 0 || o.dir === i) q[i] = start[i] + s * x;
        if (o.dir < 0 || o.dir === j) q[j] = start[j] + s * y;
      }
    }
    return q;
  }
  const jamActive = () => S.jam.on && JAM_KINDS.some((k) => S.jam.ops[k].on);
  function jamOps() { // the request's ops
    return JAM_KINDS.filter((k) => S.jam.ops[k].on).map((k) => {
      const o = S.jam.ops[k];
      if (k === 'bend') return { kind: k, axis: unitAx(o.axis), origin: o.origin, neutralNormal: unitAx(o.nn), neutralPoint: o.origin.map((x, i) => (i === o.nn ? o.np : x)) };
      const r = { kind: k, axis: unitAx(o.axis), origin: o.origin, start: o.start, length: o.length, cont: o.cont, formula: o.formula };
      if (k === 'twist') r.angle = o.angle; else { r.scale = o.scale; r.direction = o.dir < 0 ? null : unitAx(o.dir); }
      return r;
    });
  }
  function jamSummary() {
    return JAM_KINDS.filter((k) => S.jam.ops[k].on).map((k) => {
      const o = S.jam.ops[k], prof = o.formula ? ` f=${o.formula}` : o.cont && o.cont.join('') !== 'g0g0' ? ` ${o.cont.join('/')}` : '';
      if (k === 'twist') return `twist about ${AXN[o.axis]} ${o.angle}°${prof}`;
      if (k === 'taper') return `taper along ${AXN[o.axis]} ×${o.scale}${o.dir >= 0 ? ` (${AXN[o.dir]} only)` : ''}${prof}`;
      return `bend about ${AXN[o.axis]} R ${Math.abs(o.origin[o.nn] - o.np).toFixed(1)}`;
    }).join(' + ');
  }
  // Drag handles for jamnut's operations, in the body's undeformed space. For a twist or taper:
  // the start and end (slide along the axis; dragging the start keeps the end where it is) and
  // the axis (its origin, or anywhere on the axis line: moves the line across itself). For a
  // bend: the axis (moves it across itself, so also changes the radius) and the neutral plane
  // (slides along its normal). Each: {op, what, p (world point), shape, line (for 'axis')}.
  function jamHandles() {
    if (!jamActive()) return [];
    const b = S.box, ext = (i) => b.max[i] - b.min[i], diag = Math.hypot(ext(0), ext(1), ext(2)), out = [];
    for (const k of JAM_KINDS) {
      const o = S.jam.ops[k];
      if (!o.on) continue;
      if (k === 'bend') {
        if (o.axis === o.nn) continue;
        const a = unitAx(o.axis), c = [0, 1, 2].map((i) => (b.min[i] + b.max[i]) / 2), pc = c.slice(); pc[o.nn] = o.np;
        const ax0 = add(o.origin, scl(a, dot(a, sub(pc, o.origin)))), foot = ax0.slice(); foot[o.nn] = o.np;
        out.push({ op: k, what: 'axis', p: ax0, shape: 'circle' }, { op: k, what: 'plane', p: foot, shape: 'diamond' });
        continue;
      }
      const a = o.axis, d = unitAx(a), s0 = add(o.origin, scl(d, o.start)), s1 = add(s0, scl(d, o.length));
      const lo = Math.min(b.min[a], o.origin[a], s0[a], s1[a]) - 0.12 * diag, hi = Math.max(b.max[a], o.origin[a], s0[a], s1[a]) + 0.12 * diag;
      const line = [add(o.origin, scl(d, lo - o.origin[a])), add(o.origin, scl(d, hi - o.origin[a]))];
      out.push({ op: k, what: 'start', p: s0, shape: 'square' }, { op: k, what: 'end', p: s1, shape: 'square' },
        { op: k, what: 'axis', p: o.origin, shape: 'circle', line });
    }
    return out;
  }
  const jamKey = (h) => `jam:${h.op}:${h.A == null ? '' : h.A}:${h.what}`;
  function hitJam(m) { // a handle within 10 px (the nearest), else an axis line within 5 px
    const H = [...jamHandles(), ...ourHandles()];
    let best = null, bd = 10;
    for (const h of H) { const q = project(h.p); if (q[2] <= 0) continue; const dd = Math.hypot(q[0] - m[0], q[1] - m[1]); if (dd < bd) { bd = dd; best = h; } }
    if (best) return best;
    for (const h of H) if (h.line && h.line.every((p) => project(p)[2] > 0) && distToPoly(m, h.line.map(project)) < 5) return h;
    return null;
  }
  const r01 = (x) => Math.round(x * 10) / 10;
  function startJamDrag(h, m) {
    if (h.op === 'ours') {
      const b = S.box, L = 0.25 * Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]);
      const sp = project(h.p), sv = (v) => { const q = project(add(h.p, scl(v, L))); return [q[0] - sp[0], q[1] - sp[1]]; };
      const d = { kind: 'jam', h, m0: m, f0: JSON.parse(JSON.stringify(S.frame)), pos0: S.profile.pos, L };
      if (h.what === 'axis') { d.dims = [0, 1, 2].filter((i) => i !== h.A); d.e = d.dims.map((i) => sv(unitAx(i))); } else d.dir = sv(unitAx(h.A));
      return d;
    }
    const o = S.jam.ops[h.op], b = S.box, L = 0.25 * Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]);
    const sp = project(h.p), sv = (v) => { const q = project(add(h.p, scl(v, L))); return [q[0] - sp[0], q[1] - sp[1]]; };
    const d = { kind: 'jam', h, m0: m, o0: JSON.parse(JSON.stringify(o)), L };
    if (h.what === 'axis') { // across the axis: its two square directions
      d.dims = [0, 1, 2].filter((i) => i !== o.axis); d.e = d.dims.map((i) => sv(unitAx(i)));
    } else d.dir = sv(unitAx(h.what === 'plane' ? o.nn : o.axis));
    return d;
  }
  function moveJam(d, m) {
    if (d.h.op === 'ours') { moveOurs(d, m); return; }
    const o = S.jam.ops[d.h.op], o0 = d.o0, dm = [m[0] - d.m0[0], m[1] - d.m0[1]];
    let lbl;
    if (d.h.what === 'axis') {
      const [ei, ej] = d.e, det = ei[0] * ej[1] - ei[1] * ej[0];
      if (Math.abs(det) < 1e-6) return; // the plane is seen edge on
      const u = (dm[0] * ej[1] - dm[1] * ej[0]) / det, v = (ei[0] * dm[1] - ei[1] * dm[0]) / det;
      o.origin = o0.origin.slice();
      o.origin[d.dims[0]] = r01(o0.origin[d.dims[0]] + u * d.L); o.origin[d.dims[1]] = r01(o0.origin[d.dims[1]] + v * d.L);
      if (d.h.op === 'bend' && Math.abs(o.origin[o.nn] - o.np) < 0.5) o.origin[o.nn] = o.np + (o0.origin[o.nn] >= o.np ? 0.5 : -0.5);
      lbl = d.h.op === 'bend' ? `bend axis through (${o.origin.map((x) => +x.toFixed(1)).join(', ')}) · R ${Math.abs(o.origin[o.nn] - o.np).toFixed(1)}`
        : `${d.h.op} axis origin (${o.origin.map((x) => +x.toFixed(1)).join(', ')})`;
    } else {
      const l2 = d.dir[0] ** 2 + d.dir[1] ** 2; if (l2 < 1) return; // the axis is seen end on
      const t = (dm[0] * d.dir[0] + dm[1] * d.dir[1]) / l2 * d.L;
      if (d.h.what === 'start') { const s = r01(Math.min(o0.start + t, o0.start + o0.length - 0.5)); o.length = r01(o0.length - (s - o0.start)); o.start = s; lbl = `${d.h.op} start ${o.start} mm · length ${o.length} mm`; }
      else if (d.h.what === 'end') { o.length = r01(Math.max(0.5, o0.length + t)); lbl = `${d.h.op} length ${o.length} mm`; }
      else { // the neutral plane, kept off the axis
        let np = r01(o0.np + t); if (Math.abs(o.origin[o.nn] - np) < 0.5) np = o.origin[o.nn] + (o.origin[o.nn] >= o0.np ? -0.5 : 0.5);
        o.np = np; lbl = `neutral plane at ${AXN[o.nn]} = ${o.np} · R ${Math.abs(o.origin[o.nn] - o.np).toFixed(1)}`;
      }
    }
    d.label = lbl; buildJamUI(); changed(false);
  }
  function buildJamUI() {
    const el = $('jam'), J = S.jam; el.innerHTML = '';
    const head = document.createElement('div');
    head.innerHTML = `<label class="row"><input type="checkbox" id="jamOn" ${J.on ? 'checked' : ''}> Run jamnut's operations</label>
      <div class="hint">Instead of ours, the lattice and the bones. Applied top to bottom. Lengths in mm, from the axis origin. The view draws each axis, its start and end, and the bend's neutral plane where they are on the undeformed body: drag a square along the axis, a circle or the axis line across it, the bend's diamond to move its neutral plane.</div>`;
    el.appendChild(head);
    head.querySelector('#jamOn').onchange = (e) => { J.on = e.target.checked; buildJamUI(); buildMapsUI(); changed(true); };
    const axSel = (v, opts = AXN.map((n, i) => [i, n])) => `<select>${opts.map(([i, n]) => `<option value="${i}" ${i === v ? 'selected' : ''}>${n}</option>`).join('')}</select>`;
    const contSel = (v) => `<select>${['g0', 'g1', 'g2'].map((g) => `<option ${g === v ? 'selected' : ''}>${g}</option>`).join('')}</select>`;
    const num = (v) => `<input type="number" step="any" value="${+Number(v).toFixed(4)}">`;
    for (const k of JAM_KINDS) {
      const o = J.ops[k], grp = document.createElement('div');
      grp.className = 'mapgrp jgrp' + (o.on && J.on ? '' : ' off');
      const rows = [`<div class="jrow jhead"><label><input type="checkbox" data-f="on" ${o.on ? 'checked' : ''}> <b>${k[0].toUpperCase() + k.slice(1)} Body</b></label></div>`];
      const row = (lbl, html, f, tip = '') => rows.push(`<div class="jrow" data-f="${f}" title="${tip}"><span>${lbl}</span><div class="jin">${html}</div></div>`);
      if (k === 'bend') {
        row('Axis along', axSel(o.axis), 'axis', 'The bend axis direction');
        row('Axis through', o.origin.map(num).join(''), 'origin', 'A point of the bend axis line (x, y, z)');
        row('Neutral ⟂', axSel(o.nn), 'nn', 'The neutral plane\'s normal: lengths on this plane are kept. It must be square to the axis.');
        row('Neutral at', num(o.np), 'np', 'Where the neutral plane crosses its normal axis');
        const R = Math.abs(o.origin[o.nn] - o.np);
        rows.push(`<div class="hint jhint">Radius ${R.toFixed(2)} mm (the axis's distance from the plane); it bends towards the axis. The line of the plane nearest the axis stays put.</div>`);
      } else {
        row('Axis along', axSel(o.axis), 'axis');
        row('Axis origin', o.origin.map(num).join(''), 'origin', 'The axis line\'s own origin (x, y, z)');
        row('Start', num(o.start), 'start', 'Where it starts, along the axis from its origin');
        row('Length', num(o.length), 'length', 'How far along the axis it runs');
        if (k === 'twist') row('Angle °', num(o.angle), 'angle', 'The angle the end turns by, right-handed about the axis');
        else {
          row('Scale', num(o.scale), 'scale', 'The end slice\'s size as a ratio of the start slice\'s');
          row('Direction', axSel(o.dir, [[-1, 'both ways'], ...AXN.map((n, i) => [i, `${n} only`])]), 'dir', 'Scale one way across the axis only, for a wedge');
        }
        row('Ends', contSel(o.cont[0]) + contSel(o.cont[1]), 'cont', 'How smoothly it starts and ends: g0 even (creases), g1 tangent, g2 curvature. A formula sets these aside.');
        const bad = o.formula && !jamLaw(o);
        row('Formula', `<input type="text" placeholder="in u, e.g. (2*u - 1)^3" value="${esc(o.formula)}"${bad ? ' style="border-color:var(--bad)"' : ''}>`, 'formula',
          `In u (0 at the start, 1 at the end): the share of the ${k === 'twist' ? 'angle' : 'change to the scale'}. sin, cos, tan take degrees.`);
      }
      grp.innerHTML = rows.join('');
      const set = (f, inputs) => {
        const v = inputs.map((x) => x.value);
        if (f === 'on') o.on = inputs[0].checked;
        else if (f === 'axis' || f === 'nn' || f === 'dir') o[f] = Number(v[0]);
        else if (f === 'origin') o.origin = v.map(Number);
        else if (f === 'cont') o.cont = v;
        else if (f === 'formula') o.formula = v[0].trim();
        else o[f] = Number(v[0]);
        if (f !== 'on' && !o.on) o.on = true;
        if (!J.on) J.on = true;
        buildJamUI(); buildMapsUI(); changed(true);
      };
      grp.querySelectorAll('[data-f]').forEach((r) => {
        const f = r.dataset.f, inputs = r.tagName === 'INPUT' ? [r] : [...r.querySelectorAll('input, select')];
        inputs.forEach((x) => { x.onchange = () => set(f, inputs); });
      });
      el.appendChild(grp);
    }
    const reset = document.createElement('div'); reset.className = 'btns';
    reset.innerHTML = '<button>Reset to this body</button>';
    reset.firstChild.onclick = () => { const on = S.jam.on; S.jam.ops = jamDefaults(); S.jam.on = on; buildJamUI(); changed(true); };
    el.appendChild(reset);
  }

  // ---------------- certification ----------------
  // `final`: the change is complete (slider released, drag ended) → certify if automatic.
  function changed(final) {
    if (S.exact && JSON.stringify([[...S.maps].sort(), S.params, S.profile, S.frame, S.exact]) !== procSig) recage();
    S.version++; previewDirty = true; dirty = true;
    if (final && S.auto) certify();
    status();
  }
  async function certify() {
    if (S.inFlight) { S.pending = true; status(); return; }
    const v = S.version, body = S.bodies[S.body];
    S.inFlight = { version: v, t0: performance.now() }; status();
    let res;
    try {
      const r = await fetch('/api/deform', { method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ body: body.name, tol: S.tol, counts: S.counts, knots: S.knots, points: Array.from(ctrl()),
          ...(jamActive() ? { jamnut: { ops: jamOps() } } : S.exact ? { exact: { ops: procOps(), profile: S.profile, frame: S.frame }, latticeBox: { min: cage.min, max: cage.max } } : {}) }) });
      res = await r.json();
    } catch (err) { res = { error: String(err) }; }
    S.inFlight = null;
    if (res.error) res = { info: { status: 'refused', error: res.error } };
    if (v === S.version && body === S.bodies[S.body]) {
      S.result = res; S.resultVersion = v;
      resultMesh = res.mesh ? makeMesh(res.mesh, false) : null;
    }
    if (S.pending) { S.pending = false; if (S.resultVersion !== S.version) { certify(); return; } }
    status(); dirty = true;
  }

  // ---------------- UI ----------------
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const kinds = (o) => (o ? Object.entries(o).map(([k, v]) => `${k}×${v}`).join(', ') : '–');
  const fmt = (x, d = 2) => (typeof x === 'number' ? x.toFixed(d) : '–');
  const current = () => S.resultVersion === S.version && S.result;

  function status() {
    const r = current(), b = S.bodies[S.body];
    let state;
    if (S.inFlight) state = `<span class="state" style="color:var(--warn)"><span class="spin"></span>certifying B-rep… showing FFD preview</span>`;
    else if (!r) state = `<span class="state" style="color:var(--muted)">FFD preview — not certified yet</span>`;
    else if (r.info.status === 'ok') state = S.preview ? `<span class="state">FFD preview (B-rep certified)</span>` : `<span class="state okc">certified B-rep · ${r.info.ms} ms</span>`;
    else state = `<span class="state err">B-rep refused — showing FFD preview</span>`;
    const lbl = drag && drag.label ? ` · ${drag.label}` : '';
    const on = Object.keys(MAPS).filter((k) => S.maps.has(k));
    const gl = S.curls.flatMap((c, i) => c.pivots.filter((p) => p.angle).map((p) => `${S.guides[i].name} ${p.mode} ${p.angle}° @${(p.s * 100).toFixed(0)}%${S.guides[i].parent == null && p.toward === 'start' ? '→tail' : ''}`));
    const progs = on.map(mapSummary).filter(Boolean), P = S.profile;
    const prof = progs.length && (P.start || P.end || P.pos !== 0.5)
      ? [`profile ${fmtSlope(P.start)}/${fmtSlope(P.end)} @${P.pos.toFixed(2)}`] : [];
    const parts = [...gl, ...progs, ...prof];
    const maps = parts.length ? parts.join(' + ') : 'no programmed deformation';
    const bones = S.bones ? (posed() ? ' + bone pose' : ' + bones (rest)') : '';
    if (jamActive()) { $('banner').innerHTML = `${esc(b.name)} · jamnut: ${esc(jamSummary())} — ${state}`; }
    else $('banner').innerHTML = `${esc(b.name)} · ${maps}${S.exact && progs.length ? ' (exact)' : ''}${bones}${lbl} — ${state}`;
    const rows = [];
    if (!r) rows.push(['Status', S.inFlight ? 'computing…' : '–']);
    else {
      const i = r.info;
      rows.push(['Status', i.status === 'ok' ? `<span class="okc">ok</span> — ${i.route}` : '<span class="err">refused</span>']);
      if (i.error) rows.push(['Reason', `<span class="err">${esc(i.error)}</span>`]);
      if (i.map) rows.push(['Map', esc(i.map)]);
      if (i.tolerance) rows.push(['Tolerance', `${i.tolerance} mm`]);
      if (i.ms != null) rows.push(['Time', `${i.ms} ms`]);
      if (i.status === 'ok') {
        rows.push(['Faces after', kinds(i.facesAfter)], ['Volume', `${fmt(i.volumeBefore)} → ${fmt(i.volumeAfter)}`],
          ['Max edge tol', `${Number(i.maxEdgeTolerance).toExponential(2)} mm`], ['Valid / outward', `${i.valid ? '✔' : '✘'} / ${i.outward ? '✔' : '✘'}`]);
        if (i.meshError) rows.push(['Mesh', `<span class="err">${esc(i.meshError)}</span>`]);
      }
    }
    rows.push(['Lattice', `${S.counts.join('×')} cubic, ${S.knots}`]);
    if (S.cmp) rows.push(['Lattice vs exact', `max ${S.cmp.max.toFixed(4)} mm · rms ${S.cmp.rms.toFixed(4)} mm <span class="hint">(the lattice version of these programmed deformations, on the preview points)</span>`]);
    $('info').innerHTML = rows.map(([a, b]) => `<tr><td>${a}</td><td>${b}</td></tr>`).join('');
    $('certify').disabled = !!S.inFlight;
    const exportable = !!(r && r.info.status === 'ok' && r.info.resultId);
    for (const id of ['exportStep', 'exportStl']) {
      $(id).disabled = !exportable;
      $(id).title = exportable ? '' : 'Certify first: only a certified B-rep is exported';
    }
    dirty = true;
  }
  function selInfo() {
    if (S.guide >= 0) { $('selInfo').textContent = `Guide “${S.guides[S.guide].name}” selected · drag a pivot ◆ along it · alt-click the line adds a pivot · Delete removes the selected one.`; return; }
    if (S.joint >= 0) { $('selInfo').textContent = `Joint ${S.joint} selected · drag an arc to rotate bone ${S.joint} and the bones above it.`; return; }
    const n = S.sel.size, aff = weights ? [...weights].filter((w) => w > 0).length : 0;
    $('selInfo').textContent = n ? `${n} selected · ${aff} point${aff === 1 ? '' : 's'} affected` : 'Click a lattice point to select it · ctrl/⌘-click toggles · shift-drag box-selects.';
  }

  function buildMapsUI() {
    const el = $('maps'); el.innerHTML = '';
    el.classList.toggle('jamoff', jamActive());
    for (const [k, m] of Object.entries(MAPS)) {
      const grp = document.createElement('div'); grp.className = 'mapgrp' + (S.maps.has(k) ? '' : ' off');
      const slider = (lbl, v) => `<div class="map"><span></span><span>${lbl}</span><input type="range" min="${m.min}" max="${m.max}" step="${m.step}" value="${v}"><input type="text" class="val" inputmode="decimal" value="${m.fmt(v)}" title="Type a value, Enter to apply"></div>`;
      const head = `<input type="checkbox" ${S.maps.has(k) ? 'checked' : ''}><span>${m.label}</span>`;
      const pre = k === 'taper' ? 'along ' : 'about ';
      grp.innerHTML = m.axes
        ? `<div class="map">${head}<span></span><span></span></div>` + [0, 1, 2].map((a) => slider(`<small>${pre}</small>${AXN[a]}`, S.params[k][a])).join('')
        : slider('', S.params[k]).replace('<span></span><span></span>', head);
      const box = grp.querySelector('input[type=checkbox]');
      box.onchange = () => { box.checked ? S.maps.add(k) : S.maps.delete(k); buildMapsUI(); changed(true); };
      grp.querySelectorAll('input[type=range]').forEach((range, a) => {
        const val = range.nextElementSibling;
        // Moving a slider switches its deformation on. Double-click resets it to 0.
        const cur = () => (m.axes ? S.params[k][a] : S.params[k]);
        const set = (x) => { if (m.axes) S.params[k][a] = x; else S.params[k] = x; val.value = m.fmt(x); if (!S.maps.has(k)) { S.maps.add(k); grp.classList.remove('off'); box.checked = true; } };
        range.oninput = () => { set(Number(range.value)); changed(false); };
        range.onchange = () => changed(true);
        range.ondblclick = () => { range.value = 0; set(0); changed(true); };
        // Typed values may go past the slider's range.
        val.onfocus = () => val.select();
        val.onkeydown = (e) => { if (e.key === 'Enter') val.blur(); else if (e.key === 'Escape') { val.value = m.fmt(cur()); val.blur(); } };
        val.onchange = () => {
          const x = parseFloat(val.value.replace(/[^0-9.eE+-]/g, ''));
          const v = Number.isFinite(x) ? (m.parse ? m.parse(x) : x) : null;
          if (v == null) { val.value = m.fmt(cur()); return; }
          range.value = v; set(v); changed(true);
        };
      });
      el.appendChild(grp);
    }
    // The profile and position, shared by every programmed deformation.
    const grp = document.createElement('div'); grp.className = 'mapgrp' + (S.maps.size ? '' : ' off');
    const row = (key, lbl, min, max, def, fmt, tip) => `<div class="map prof" title="${tip}"><span></span><span>${lbl}</span><input type="range" data-k="${key}" data-def="${def}" min="${min}" max="${max}" step="0.01" value="${S.profile[key]}"><span class="val">${fmt(S.profile[key])}</span></div>`;
    grp.innerHTML = `<div class="map prof"><span></span><span>Profile</span><span class="hint">shared · double-click resets</span><span></span></div>`
      + row('start', 'start', -1, 1, 0, fmtSlope, 'At the start: left steep, flattening towards the middle · centre linear · right eases in, steepening towards the middle')
      + row('end', 'end', -1, 1, 0, fmtSlope, 'At the end: left steep · centre linear · right eases in')
      + row('pos', 'position', 0, 1, 0.5, (x) => x.toFixed(2), 'The section that stays put: 0 the start of the shape, 1 its end')
      + `<div class="map prof" title="Off: the programmed deformations move the lattice's points (an approximation). On: they are an exact map applied first, and the lattice (point edits, bones) acts on their result."><input type="checkbox" id="exactMap" ${S.exact ? 'checked' : ''}><span>exact</span><span class="hint">procedural first, then lattice</span><span></span></div>`;
    grp.querySelectorAll('input[type=range]').forEach((range) => {
      const k = range.dataset.k, val = range.nextElementSibling, fmt = k === 'pos' ? (x) => x.toFixed(2) : fmtSlope;
      const set = (x) => { S.profile[k] = x; val.textContent = fmt(x); };
      range.oninput = () => { set(Number(range.value)); changed(false); };
      range.onchange = () => changed(true);
      range.ondblclick = () => { const d = Number(range.dataset.def); range.value = d; set(d); changed(true); };
    });
    const ex = grp.querySelector('#exactMap');
    ex.onchange = () => { S.exact = ex.checked; recage(); changed(true); };
    el.appendChild(grp);
    // The range, shared too: dragged in the view.
    const F = S.frame, rg = document.createElement('div'); rg.className = 'mapgrp' + (S.maps.size ? '' : ' off');
    const full = F && JSON.stringify(F) === JSON.stringify(frameDefault());
    const spans = F ? ourSpines().map((A) => `${AXN[A]} ${+F.lo[A].toFixed(1)}…${+F.hi[A].toFixed(1)}`).join(' · ') : '';
    rg.innerHTML = `<div class="map prof"><span></span><span>Range</span><span class="hint">${full ? 'the whole body' : esc(spans || 'moved')}</span><span></span></div>
      <div class="hint" style="margin-left:22px">Held past its ends. In the view: drag a square along the axis, the diamond (stays put), the circle or the dashed axis line across it.</div>
      <div class="btns" style="margin-left:22px"><button id="resetRange" ${full ? 'disabled' : ''}>Reset range to the body</button></div>`;
    rg.querySelector('#resetRange').onclick = () => { S.frame = frameDefault(); buildMapsUI(); changed(true); };
    el.appendChild(rg);
  }
  // A profile slider's value as shown: its end slope (1 is linear).
  function fmtSlope(x) { const s = slopeOf(x); return Math.abs(s - 1) < 1e-9 ? 'linear' : `${s < 1 ? 'ease' : 'steep'} ${s.toFixed(2)}`; }
  function buildGuidesUI() {
    const el = $('guides'), sec = $('guidesSec');
    sec.style.display = S.guides.length ? '' : 'none';
    if (!S.guides.length) { el.innerHTML = ''; return; }
    const i = S.guide;
    const sum = (c) => c.pivots.filter((p) => p.angle).map((p) => `${p.angle}°`).join(' ');
    let html = '<div class="list">' + S.guides.map((g, k) => `<button data-g="${k}" class="${k === i ? 'on' : ''}">${esc(g.name)}${sum(S.curls[k]) ? ` <span class="hint">· ${sum(S.curls[k])}</span>` : ''}</button>`).join('') + '</div>';
    if (i >= 0) {
      const C = S.curls[i], root = S.guides[i].parent == null, act = activePivots(i, 1), c = C.pivots[C.sel];
      html += `<div class="ctl"><span>Pivots</span><div class="pivs">` + C.pivots.map((p, j) =>
        `<button data-p="${j}" class="${j === C.sel ? 'on' : ''}" title="${act[j].ignored ? 'ignored: points toward the start past a pivot pointing to the end' : ''}" style="${act[j].ignored ? 'opacity:.45;text-decoration:line-through' : ''}">◆${j + 1} ${(p.s * 100).toFixed(0)}% ${p.angle}°</button>`).join('') + `</div><span></span></div>
        <div class="ctl"><span>Curl</span><input type="range" id="gAngle" min="-180" max="180" step="1" value="${c.angle}"><span class="val">${c.angle}°</span></div>
        <div class="ctl"><span>Position</span><input type="range" id="gPivot" min="0" max="1" step="0.005" value="${c.s}"><span class="val">${(c.s * 100).toFixed(0)}%</span></div>
        <div class="ctl"><span>Mode</span><select id="gMode"><option value="curl" ${c.mode === 'curl' ? 'selected' : ''}>Curl (grows to the end)</option><option value="hinge" ${c.mode === 'hinge' ? 'selected' : ''}>Hinge (bend over a width)</option></select><span></span></div>
        <div class="ctl" style="${c.mode === 'hinge' ? '' : 'opacity:.4'}"><span>Hinge width</span><input type="range" id="gWidth" min="2" max="60" step="1" value="${c.width}"><span class="val">${c.width} mm</span></div>` +
        (root ? `<div class="ctl"><span>Moves</span><select id="gToward"><option value="end" ${c.toward === 'end' ? 'selected' : ''}>toward the end (head)</option><option value="start" ${c.toward === 'start' ? 'selected' : ''}>toward the start (tail)</option></select><span></span></div>` : '') +
        `<div class="btns"><button id="gAdd">Add pivot</button><button id="gDel">Delete pivot</button></div>
        <div class="btns"><button id="gReset">Reset this guide</button><button id="gResetAll">Reset all guides</button></div>`;
    }
    el.innerHTML = html;
    el.querySelectorAll('button[data-g]').forEach((b) => { b.onclick = () => selectGuide(Number(b.dataset.g) === S.guide ? -1 : Number(b.dataset.g)); });
    if (i < 0) return;
    const C = S.curls[i], c = C.pivots[C.sel];
    el.querySelectorAll('button[data-p]').forEach((b) => { b.onclick = () => { C.sel = Number(b.dataset.p); buildGuidesUI(); dirty = true; }; });
    const slider = (id, key, fmt) => {
      const r = $(id), v = r.nextElementSibling;
      r.oninput = () => { c[key] = Number(r.value); v.textContent = fmt(c[key]); changed(false); };
      r.onchange = () => { buildGuidesUI(); changed(true); };
      r.ondblclick = () => { if (key === 'angle') { c.angle = 0; buildGuidesUI(); changed(true); } };
    };
    slider('gAngle', 'angle', (x) => `${x}°`);
    slider('gPivot', 's', (x) => `${(x * 100).toFixed(0)}%`);
    slider('gWidth', 'width', (x) => `${x} mm`);
    $('gMode').onchange = (e) => { c.mode = e.target.value; buildGuidesUI(); changed(true); };
    if ($('gToward')) $('gToward').onchange = (e) => { c.toward = e.target.value; buildGuidesUI(); changed(true); };
    $('gAdd').onclick = () => { addPivot(i, Math.min(1, c.s + 0.2)); buildGuidesUI(); changed(true); };
    $('gDel').onclick = () => { removePivot(i); buildGuidesUI(); changed(true); };
    $('gReset').onclick = () => { S.curls[i] = curlDefault(S.guides[i]); buildGuidesUI(); changed(true); };
    $('gResetAll').onclick = () => { S.curls = S.guides.map(curlDefault); buildGuidesUI(); changed(true); };
  }
  function buildBodiesUI() {
    const el = $('bodies'); el.innerHTML = '';
    S.bodies.forEach((b, i) => {
      const btn = document.createElement('button'); btn.className = i === S.body ? 'on' : ''; btn.textContent = b.name;
      btn.onclick = () => selectBody(i);
      if (!b.imported) { el.appendChild(btn); return; }
      // Imported bodies (and re-imported results) can be removed; the built-in ones cannot.
      const row = document.createElement('div'); row.className = 'item';
      btn.classList.add('pick'); btn.title = b.name;
      const rm = document.createElement('button'); rm.className = 'rm'; rm.textContent = '×'; rm.title = `Remove ${b.name} from the list`;
      rm.onclick = (ev) => { ev.stopPropagation(); removeBody(b.name); };
      row.append(btn, rm); el.appendChild(row);
    });
  }
  function selectBody(i) {
    const nb = S.bodies[i].box || S.box, nc = S.bodies[i].counts || S.counts;
    const same = JSON.stringify(nb) === JSON.stringify(S.box) && JSON.stringify(nc) === JSON.stringify(S.counts);
    S.body = i; S.box = nb; S.counts = nc.slice(); showCounts();
    if (!same) { rebuildLattice(); fit(); selInfo(); }
    buildBodiesUI(); loadBody(); changed(true);
  }

  // ---------------- STEP import, STEP / STL export ----------------
  async function importFiles(files) {
    const msg = $('importMsg'), lines = [];
    let first = null;
    for (const f of files) {
      msg.innerHTML = `<span class="spin"></span> reading ${esc(f.name)}…`;
      let r;
      try {
        const text = await f.text();
        r = await (await fetch('/api/import', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: f.name, text }) })).json();
      } catch (err) { r = { error: String(err) }; }
      if (r.error) { lines.push(`<span class="err">${esc(f.name)}: ${esc(r.error)}</span>`); continue; }
      for (const a of r.added) {
        first = first || a.name;
        const ok = a.valid && a.outward;
        lines.push(`${ok ? '<span class="okc">✔</span>' : '<span class="err">⚠</span>'} ${esc(a.name)} · ${kinds(a.faces)} · ${fmt(a.volume)} mm³${ok ? '' : ' · <span class="err">not a valid outward solid</span>'}`);
        for (const p of (a.problems || []).slice(0, 8)) lines.push(`&nbsp;&nbsp;<span class="${p.startsWith('note:') ? '' : 'err'}">${esc(p)}</span>`);
      }
      for (const x of r.failures) lines.push(`<span class="err">${esc(f.name)}: ${esc(x)}</span>`);
      if (!r.added.length && !r.failures.length) lines.push(`<span class="err">${esc(f.name)}: no solids in the file</span>`);
    }
    msg.innerHTML = lines.join('<br>') || 'Nothing imported.';
    if (!first) return;
    const d = await (await fetch('/api/bodies')).json();
    S.bodies = d.bodies;
    const i = S.bodies.findIndex((b) => b.name === first);
    selectBody(i >= 0 ? i : S.body);
  }
  async function removeBody(name) {
    let r;
    try {
      r = await (await fetch('/api/remove', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name }) })).json();
    } catch (err) { r = { error: String(err) }; }
    if (r.error) { $('importMsg').innerHTML = `<span class="err">${esc(r.error)}</span>`; return; }
    const was = S.bodies[S.body].name;
    const d = await (await fetch('/api/bodies')).json();
    S.bodies = d.bodies;
    $('importMsg').textContent = `Removed ${name}.`;
    const i = S.bodies.findIndex((b) => b.name === was);
    if (i >= 0) { S.body = i; buildBodiesUI(); } else selectBody(Math.min(S.body, S.bodies.length - 1));
  }
  $('importStep').onclick = () => $('stepFile').click();
  $('stepFile').onchange = (ev) => { const fs = [...ev.target.files]; ev.target.value = ''; if (fs.length) importFiles(fs); };
  const viewEl = document.querySelector('main');
  viewEl.addEventListener('dragover', (ev) => { if ([...ev.dataTransfer.items].some((x) => x.kind === 'file')) { ev.preventDefault(); ev.dataTransfer.dropEffect = 'copy'; } });
  viewEl.addEventListener('drop', (ev) => {
    const fs = [...ev.dataTransfer.files].filter((f) => /\.(step|stp)$/i.test(f.name));
    if (!fs.length) return;
    ev.preventDefault(); importFiles(fs);
  });

  async function exportResult(format) {
    const r = current(), msg = $('exportMsg');
    if (!r || r.info.status !== 'ok' || !r.info.resultId) return;
    msg.innerHTML = `<span class="spin"></span> writing ${format.toUpperCase()}…`;
    try {
      const res = await fetch(`/api/export?result=${r.info.resultId}&format=${format}`);
      if (!res.ok) throw new Error(await res.text());
      const name = (res.headers.get('Content-Disposition') || '').match(/filename="([^"]+)"/)?.[1] || `deformed.${format}`;
      const blob = await res.blob();
      const a = document.createElement('a'); a.href = URL.createObjectURL(blob); a.download = name;
      document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 5000);
      msg.innerHTML = `<span class="okc">✔</span> ${esc(name)} · ${(blob.size / 1024).toFixed(0)} KB`;
    } catch (err) { msg.innerHTML = `<span class="err">Export failed: ${esc(err.message || err)}</span>`; }
  }
  $('exportStep').onclick = () => exportResult('step');
  $('exportStl').onclick = () => exportResult('stl');
  function loadBody() {
    S.guides = S.bodies[S.body].guides || []; S.curls = S.guides.map(curlDefault); S.guide = -1; buildGuidesUI();
    original = makeMesh(S.bodies[S.body].mesh, false);
    const b = S.box, diag = Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]);
    preview = makeMesh(refineMesh(S.bodies[S.body].mesh, diag / 40), false);
    S.ghostMesh = makeMesh(S.bodies[S.body].mesh, true);
    S.result = null; resultMesh = null;
    if (!S.frame || S.frameBox !== JSON.stringify(S.box)) { S.frame = frameDefault(); S.frameBox = JSON.stringify(S.box); }
    if (S.exact) recage(); else computePreviewWeights();
    if (!S.jam.ops || S.jam.box !== JSON.stringify(S.box)) { S.jam.ops = jamDefaults(); S.jam.box = JSON.stringify(S.box); }
    buildJamUI();
  }

  ['countX', 'countY', 'countZ'].forEach((id, a) => {
    $(id).onchange = (e) => { S.counts[a] = Number(e.target.value); rebuildLattice(); selInfo(); changed(true); };
  });
  function showCounts() { ['countX', 'countY', 'countZ'].forEach((id, a) => { $(id).value = String(S.counts[a]); }); }
  $('knots').onchange = (e) => { S.knots = e.target.value; rebuildLattice(); selInfo(); changed(true); };
  const showInfluence = () => { $('influenceVal').textContent = S.metric === 'mm' ? `${S.influence} mm` : S.influence; };
  $('influence').oninput = (e) => { S.influence = Number(e.target.value); showInfluence(); computeWeights(); selInfo(); };
  $('metric').onchange = (e) => { // keep about the same reach: one step ≈ the mean point spacing
    const b = S.box, sp = [0, 1, 2].reduce((t, a) => t + (b.max[a] - b.min[a]) / Math.max(1, S.counts[a] - 1), 0) / 3, r = $('influence');
    const toMM = e.target.value === 'mm';
    S.influence = toMM ? Math.round(S.influence * sp) : Math.round(S.influence / sp);
    S.metric = e.target.value;
    r.max = toMM ? Math.ceil(Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]) / 2) : 10; r.step = 1; r.value = S.influence;
    S.influence = Number(r.value); showInfluence(); computeWeights(); selInfo();
  };
  $('limit').onchange = (e) => { S.limit = e.target.value; computeWeights(); selInfo(); };
  const setGmode = (m) => { S.gmode = m; document.querySelectorAll('#gmode button').forEach((b) => b.classList.toggle('on', b.dataset.m === m)); dirty = true; };
  document.querySelectorAll('#gmode button').forEach((b) => { b.onclick = () => setGmode(b.dataset.m); });
  $('falloff').onchange = (e) => { S.falloff = e.target.value; computeWeights(); selInfo(); };
  $('clearSel').onclick = () => { S.sel.clear(); S.joint = -1; S.guide = -1; buildGuidesUI(); computeWeights(); selInfo(); dirty = true; };
  $('bones').onchange = (e) => { S.bones = e.target.checked; S.joint = -1; selInfo(); changed(true); };
  $('resetPose').onclick = () => { resetPose(); changed(true); };
  $('resetEdits').onclick = () => { S.offsets.fill(0); changed(true); };
  $('tol').onchange = (e) => { S.tol = Number(e.target.value); changed(true); };
  $('auto').onchange = (e) => { S.auto = e.target.checked; if (S.auto && !current()) certify(); };
  $('certify').onclick = () => certify();
  const boxes = { lattice: 'showLattice', edges: 'showEdges', ghost: 'showGhost', preview: 'showPreview', axesShown: 'showAxes' };
  for (const [k, id] of Object.entries(boxes)) { $(id).checked = S[k]; $(id).onchange = (e) => { S[k] = e.target.checked; status(); }; }
  window.addEventListener('keydown', (e) => {
    if (e.target.tagName === 'SELECT' || e.target.tagName === 'INPUT' && e.target.type !== 'checkbox' && e.target.type !== 'radio' && e.target.type !== 'range') return;
    const k = e.key.toLowerCase(), flip = { l: 'lattice', e: 'edges', g: 'ghost', p: 'preview', a: 'axesShown' }[k];
    if (k === 'escape') { S.sel.clear(); S.joint = -1; S.guide = -1; buildGuidesUI(); computeWeights(); selInfo(); dirty = true; }
    else if ((k === 'delete' || k === 'backspace') && S.guide >= 0) { e.preventDefault(); removePivot(S.guide); buildGuidesUI(); changed(true); }
    else if (k === 'f') fit();
    else if (k === 's') setGmode(S.gmode === 'scale' ? 'move' : 'scale');
    else if (k === 'c') certify();
    else if (flip) { S[flip] = !S[flip]; $(boxes[flip]).checked = S[flip]; status(); }
  });

  // ---------------- render ----------------
  function resize() {
    const r = canvas.parentElement.getBoundingClientRect(), dpr = window.devicePixelRatio || 1;
    CSS = { w: Math.max(1, r.width), h: Math.max(1, r.height) };
    for (const c of [canvas, overlay]) { c.width = CSS.w * dpr; c.height = CSS.h * dpr; }
    octx.setTransform(dpr, 0, 0, dpr, 0, 0); dirty = true;
  }
  new ResizeObserver(resize).observe(canvas.parentElement);

  const gridSegs = (() => { const s = []; for (let i = -60; i <= 60; i += 5) s.push(i, -60, 0, i, 60, 0, -60, i, 0, 60, i, 0); return new Float32Array(s); })();
  const gridBuf = buf(gridSegs);
  const latBuf = gl.createBuffer(), latPtBuf = gl.createBuffer(), cageBuf = gl.createBuffer();

  function drawTri(me, vp, e) {
    gl.useProgram(litProg);
    gl.uniformMatrix4fv(gl.getUniformLocation(litProg, 'uVP'), false, vp);
    gl.uniform3fv(gl.getUniformLocation(litProg, 'uEye'), e);
    gl.uniform1f(gl.getUniformLocation(litProg, 'uAlpha'), me.alpha);
    for (const [name, b] of [['aPos', me.posBuf], ['aNor', me.norBuf], ['aCol', me.colBuf]]) {
      const loc = gl.getAttribLocation(litProg, name); gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
    }
    gl.depthMask(!me.ghost);
    gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(me.ghost ? 6 : 1, me.ghost ? 12 : 1);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, me.idxBuf);
    gl.drawElements(gl.TRIANGLES, me.count, gl.UNSIGNED_INT, 0);
    gl.disable(gl.POLYGON_OFFSET_FILL); gl.depthMask(true);
    for (const name of ['aNor', 'aCol']) gl.disableVertexAttribArray(gl.getAttribLocation(litProg, name));
  }
  function drawFlat(vp, b, mode, count, col, alpha, size, ibuf) {
    gl.useProgram(flatProg);
    gl.uniformMatrix4fv(gl.getUniformLocation(flatProg, 'uVP'), false, vp);
    gl.uniform4f(gl.getUniformLocation(flatProg, 'uCol'), col[0], col[1], col[2], alpha);
    gl.uniform1f(gl.getUniformLocation(flatProg, 'uSize'), (size || 1) * (window.devicePixelRatio || 1));
    const loc = gl.getAttribLocation(flatProg, 'aPos'); gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
    if (ibuf) { gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibuf); gl.drawElements(mode, count, gl.UNSIGNED_INT, 0); }
    else gl.drawArrays(mode, 0, count);
  }

  function draw() {
    if (previewDirty && previewW) { previewDirty = false; updatePreview(); }
    computeVP();
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0.957, 0.957, 0.949, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    const e = eye(), vp = VP;
    drawFlat(vp, gridBuf, gl.LINES, gridSegs.length / 3, [0.82, 0.82, 0.80], 1);
    const r = current(), shown = !S.preview && r && resultMesh ? resultMesh : preview;
    if (shown) {
      drawTri(shown, vp, e);
      if (S.edges) drawFlat(vp, shown.eposBuf, gl.LINES, shown.ecount, [0.12, 0.12, 0.15], 1, 1, shown.eidxBuf);
    }
    if (S.ghost && S.ghostMesh) drawTri(S.ghostMesh, vp, e);
    const C = ctrl();
    if (S.lattice && !jamActive()) {
      const segs = [], [cx, cy, cz] = S.counts;
      const P = (n) => segs.push(C[3 * n], C[3 * n + 1], C[3 * n + 2]);
      for (let i = 0; i < cx; i++) for (let j = 0; j < cy; j++) for (let k = 0; k < cz; k++) {
        const n = idx3(i, j, k);
        if (i + 1 < cx) { P(n); P(idx3(i + 1, j, k)); }
        if (j + 1 < cy) { P(n); P(idx3(i, j + 1, k)); }
        if (k + 1 < cz) { P(n); P(idx3(i, j, k + 1)); }
      }
      upload(latBuf, new Float32Array(segs)); upload(latPtBuf, new Float32Array(C));
      drawFlat(vp, latBuf, gl.LINES, segs.length / 3, [0.82, 0.27, 0.17], 0.55);
      drawFlat(vp, latPtBuf, gl.POINTS, nPts(), [0.82, 0.27, 0.17], 1, 6);
      if (S.knots === 'uniform') { // the cage (domain) box, inside the outer layer of points
        const L = axes.map((x) => x.lo), H = axes.map((x) => x.hi), cs = [];
        const c = (m) => [m & 1 ? H[0] : L[0], m & 2 ? H[1] : L[1], m & 4 ? H[2] : L[2]];
        const at = (q) => { // the deformed position of rest point q
          const [fi, bi] = axes[0].basis(q[0]), [fj, bj] = axes[1].basis(q[1]), [fk, bk] = axes[2].basis(q[2]), o = [0, 0, 0];
          for (let a = 0; a < bi.length; a++) for (let b = 0; b < bj.length; b++) for (let d = 0; d < bk.length; d++) {
            const w = bi[a] * bj[b] * bk[d], n = idx3(fi + a, fj + b, fk + d);
            o[0] += w * C[3 * n]; o[1] += w * C[3 * n + 1]; o[2] += w * C[3 * n + 2];
          }
          return o;
        };
        for (let m = 0; m < 8; m++) for (const bit of [1, 2, 4]) if (!(m & bit)) {
          const A = c(m), B = c(m | bit), N = 24;
          for (let t = 0; t < N; t++) {
            const P = (u) => A.map((x, i) => x + (B[i] - x) * u);
            cs.push(...at(P(t / N)), ...at(P((t + 1) / N)));
          }
        }
        upload(cageBuf, new Float32Array(cs));
        gl.disable(gl.DEPTH_TEST);
        drawFlat(vp, cageBuf, gl.LINES, cs.length / 3, [0.18, 0.40, 0.87], 0.9);
        gl.enable(gl.DEPTH_TEST);
      }
    }
    drawOverlay(C);
  }

  // ---------------- our range in the view ----------------
  // The axes our programmed deformations act along (a bend's spine), each once: taper and twist
  // along / about theirs, shear up Z.
  function ourSpines() {
    if (jamActive()) return [];
    const out = new Set();
    for (const [k, m] of Object.entries(MAPS)) {
      if (!S.maps.has(k)) continue;
      if (!m.axes) { if (S.params[k]) out.add(2); continue; }
      for (let a = 0; a < 3; a++) if (S.params[k][a]) out.add(k === 'bend' ? bendFrame(a).a : a);
    }
    return [...out].sort();
  }
  const OUR_COL = '#2f6fde';
  // Per spine: the start and end of the range (squares), the stays-put position (diamond, the
  // shared profile position) and the axis line (circle at its low end, or the line itself).
  function ourHandles() {
    if (!S.axesShown) return [];
    const F = S.frame, b = S.box, diag = Math.hypot(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]), out = [];
    for (const A of ourSpines()) {
      const at = (x) => F.c.map((v, i) => (i === A ? x : v)), L = F.hi[A] - F.lo[A];
      const lo = Math.min(b.min[A], F.lo[A]) - 0.12 * diag, hi = Math.max(b.max[A], F.hi[A]) + 0.12 * diag;
      const line = [at(lo), at(hi)];
      out.push({ op: 'ours', A, what: 'start', p: at(F.lo[A]), shape: 'square' }, { op: 'ours', A, what: 'end', p: at(F.hi[A]), shape: 'square' },
        { op: 'ours', A, what: 'pos', p: at(F.lo[A] + S.profile.pos * L), shape: 'diamond' }, { op: 'ours', A, what: 'axis', p: at(lo), shape: 'circle', line });
    }
    return out;
  }
  function drawOurs() {
    const H = ourHandles(); if (!H.length) return;
    const F = S.frame, b = S.box, ext = (i) => b.max[i] - b.min[i], diag = Math.hypot(ext(0), ext(1), ext(2)), col = OUR_COL;
    const path = (pts, w, dash = [], close = false) => {
      const P = pts.map(project); if (P.some((q) => q[2] <= 0)) return;
      octx.beginPath(); P.forEach((q, k) => (k ? octx.lineTo(q[0], q[1]) : octx.moveTo(q[0], q[1]))); if (close) octx.closePath();
      octx.setLineDash(dash); octx.lineCap = 'round';
      if (w > 2) { octx.strokeStyle = 'rgba(255,255,255,0.85)'; octx.lineWidth = w + 3; octx.stroke(); }
      octx.strokeStyle = col; octx.lineWidth = w; octx.stroke(); octx.setLineDash([]);
    };
    const label = (p, text) => {
      const q = project(p); if (q[2] <= 0) return;
      octx.font = '600 11px -apple-system, sans-serif'; const w = octx.measureText(text).width;
      octx.fillStyle = 'rgba(255,255,255,0.88)'; octx.fillRect(q[0] + 7, q[1] - 15, w + 8, 16);
      octx.fillStyle = col; octx.fillText(text, q[0] + 11, q[1] - 3);
    };
    for (const A of ourSpines()) {
      const hs = H.filter((h) => h.A === A), [st, en, ps, ax] = ['start', 'end', 'pos', 'axis'].map((w) => hs.find((h) => h.what === w));
      path(ax.line, 1.3, [7, 5]); path([st.p, en.p], 4);
      const i = (A + 1) % 3, j = (A + 2) % 3, r = 0.5 * Math.hypot(ext(i), ext(j)) + 0.04 * diag, N = 64;
      const ring = (c) => Array.from({ length: N }, (_, m) => { const th = 2 * Math.PI * m / N, q = c.slice(); q[i] += r * Math.cos(th); q[j] += r * Math.sin(th); return q; });
      path(ring(st.p), 2, [], true); path(ring(en.p), 2, [6, 4], true);
      const rim = (c) => { const q = c.slice(); q[i] += r; return q; };
      label(rim(st.p), `${AXN[A]} start`); label(rim(en.p), `${AXN[A]} end · ${+(F.hi[A] - F.lo[A]).toFixed(2)} mm`);
      label(ps.p, 'stays put'); label(ax.p, 'axis');
    }
  }
  function moveOurs(d, m) {
    const F = S.frame, f0 = d.f0, dm = [m[0] - d.m0[0], m[1] - d.m0[1]], A = d.h.A;
    if (d.h.what === 'axis') {
      const [ei, ej] = d.e, det = ei[0] * ej[1] - ei[1] * ej[0];
      if (Math.abs(det) < 1e-6) return;
      const u = (dm[0] * ej[1] - dm[1] * ej[0]) / det, v = (ei[0] * dm[1] - ei[1] * dm[0]) / det;
      F.c = f0.c.slice(); F.c[d.dims[0]] = r01(f0.c[d.dims[0]] + u * d.L); F.c[d.dims[1]] = r01(f0.c[d.dims[1]] + v * d.L);
      d.label = `axis along ${AXN[A]} through (${F.c.map((x) => +x.toFixed(1)).join(', ')})`;
    } else {
      const l2 = d.dir[0] ** 2 + d.dir[1] ** 2; if (l2 < 1) return;
      const t = (dm[0] * d.dir[0] + dm[1] * d.dir[1]) / l2 * d.L;
      if (d.h.what === 'start') { F.lo[A] = r01(Math.min(f0.lo[A] + t, F.hi[A] - 0.5)); d.label = `${AXN[A]} start ${F.lo[A]} mm · length ${+(F.hi[A] - F.lo[A]).toFixed(2)} mm`; }
      else if (d.h.what === 'end') { F.hi[A] = r01(Math.max(f0.hi[A] + t, F.lo[A] + 0.5)); d.label = `${AXN[A]} end ${F.hi[A]} mm · length ${+(F.hi[A] - F.lo[A]).toFixed(2)} mm`; }
      else { // the shared profile position
        const x = f0.lo[A] + d.pos0 * (f0.hi[A] - f0.lo[A]) + t;
        S.profile.pos = Math.round(Math.min(1, Math.max(0, (x - F.lo[A]) / (F.hi[A] - F.lo[A]))) * 100) / 100;
        d.label = `stays put at ${S.profile.pos.toFixed(2)} of the range`;
      }
    }
    buildMapsUI(); changed(false);
  }
  // jamnut's operations in the view, in the body's own (undeformed) space: for a twist or taper
  // its axis line (dashed), the axis origin, and the stretch it acts over, from start to end, with
  // a ring at each end; for a bend the axis, the neutral plane, its line that stays put, and the
  // radius between them.
  const JAM_COL = { twist: '#d9822b', taper: '#8e44ad', bend: '#138d75' };
  function drawJam() {
    drawOurs();
    if (!jamActive()) { drawHandles(); return; }
    const b = S.box, ext = (i) => b.max[i] - b.min[i], diag = Math.hypot(ext(0), ext(1), ext(2));
    const at = (o, d, t) => [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    const path = (pts, col, w, dash = [], close = false) => {
      const P = pts.map(project); if (P.some((q) => q[2] <= 0)) return;
      octx.beginPath(); P.forEach((q, k) => (k ? octx.lineTo(q[0], q[1]) : octx.moveTo(q[0], q[1]))); if (close) octx.closePath();
      octx.setLineDash(dash); octx.lineCap = 'round';
      if (w > 2) { octx.strokeStyle = 'rgba(255,255,255,0.85)'; octx.lineWidth = w + 3; octx.stroke(); }
      octx.strokeStyle = col; octx.lineWidth = w; octx.stroke(); octx.setLineDash([]);
    };
    const label = (p, text, col) => {
      const q = project(p); if (q[2] <= 0) return;
      octx.font = '600 11px -apple-system, sans-serif'; const w = octx.measureText(text).width;
      octx.fillStyle = 'rgba(255,255,255,0.88)'; octx.fillRect(q[0] + 7, q[1] - 15, w + 8, 16);
      octx.fillStyle = col; octx.fillText(text, q[0] + 11, q[1] - 3);
    };
    let ringScale = 1;
    for (const k of JAM_KINDS) {
      const o = S.jam.ops[k], col = JAM_COL[k];
      if (!o.on) continue;
      if (k === 'bend') {
        if (o.axis === o.nn) continue;
        const a = unitAx(o.axis), n = unitAx(o.nn), t = cross(n, a), foot = o.origin.slice(); foot[o.nn] = o.np;
        const ta = [0, 1, 2].find((i) => i !== o.axis && i !== o.nn), half = (i) => ext(i) / 2 + 0.1 * diag;
        const c = [0, 1, 2].map((i) => (b.min[i] + b.max[i]) / 2), pc = c.slice(); pc[o.nn] = o.np; // the plane's patch, centred on the box
        const corner = (sa, st) => add(add(pc, scl(a, sa * half(o.axis))), scl(t, st * half(ta)));
        const quad = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)];
        const Q = quad.map(project);
        if (Q.every((q) => q[2] > 0)) {
          octx.beginPath(); Q.forEach((q, i) => (i ? octx.lineTo(q[0], q[1]) : octx.moveTo(q[0], q[1]))); octx.closePath();
          octx.fillStyle = 'rgba(19,141,117,0.08)'; octx.fill();
        }
        path(quad, col, 1.2, [5, 4], true);
        label(quad[2], 'neutral plane', col);
        // The line of the plane nearest the axis stays put.
        const fl = (tt) => at(add(foot, scl(a, dot(a, sub(pc, foot)))), a, tt);
        path([fl(-half(o.axis)), fl(half(o.axis))], col, 3);
        label(fl(-half(o.axis)), 'stays put', col);
        // The bend axis, and the radius from the fixed line to it.
        const ax0 = add(o.origin, scl(a, dot(a, sub(pc, o.origin))));
        path([at(ax0, a, -half(o.axis)), at(ax0, a, half(o.axis))], col, 2, [8, 5]);
        path([fl(0), ax0], col, 1.2, [2, 3]);
        label(at(ax0, a, half(o.axis)), `bend axis · R ${Math.abs(o.origin[o.nn] - o.np).toFixed(1)}`, col);
        continue;
      }
      const a = o.axis, d = unitAx(a), O = o.origin, s0 = at(O, d, o.start), s1 = at(s0, d, o.length);
      // The axis line, over the box and both ends with some to spare.
      const lo = Math.min(b.min[a], O[a], s0[a], s1[a]) - 0.12 * diag, hi = Math.max(b.max[a], O[a], s0[a], s1[a]) + 0.12 * diag;
      path([at(O, d, lo - O[a]), at(O, d, hi - O[a])], col, 1.3, [7, 5]);
      label(O, 'origin', col);
      path([s0, s1], col, 4);
      // A ring at the start and at the end, round the box's slice.
      const i = (a + 1) % 3, j = (a + 2) % 3, r = (0.5 * Math.hypot(ext(i), ext(j)) + 0.04 * diag) * ringScale, N = 64;
      const ring = (c) => Array.from({ length: N }, (_, m) => { const th = 2 * Math.PI * m / N, q = c.slice(); q[i] += r * Math.cos(th); q[j] += r * Math.sin(th); return q; });
      path(ring(s0), col, 2, [], true); path(ring(s1), col, 2, [6, 4], true);
      const rim = (c) => { const q = c.slice(); q[i] += r; return q; };
      label(rim(s0), `${k} start`, col);
      label(rim(s1), `${k} end · ${+o.length.toFixed(2)} mm`, col);
      ringScale *= 1.15;
    }
    drawHandles();
  }
  function drawHandles() {
    for (const h of [...jamHandles(), ...ourHandles()].reverse()) { // the drag handles (the axis's under the start's), larger under the mouse or while dragged
      const q = project(h.p); if (q[2] <= 0) continue;
      const on = hover === jamKey(h) || (drag && drag.kind === 'jam' && jamKey(drag.h) === jamKey(h)), r = on ? 7.5 : 5.5;
      octx.beginPath();
      if (h.shape === 'circle') octx.arc(q[0], q[1], r, 0, 2 * Math.PI);
      else if (h.shape === 'diamond') { octx.moveTo(q[0], q[1] - r - 1); octx.lineTo(q[0] + r + 1, q[1]); octx.lineTo(q[0], q[1] + r + 1); octx.lineTo(q[0] - r - 1, q[1]); octx.closePath(); }
      else octx.rect(q[0] - r, q[1] - r, 2 * r, 2 * r);
      octx.fillStyle = on ? '#ffcc00' : '#fff'; octx.fill(); octx.lineWidth = 2; octx.strokeStyle = h.op === 'ours' ? OUR_COL : JAM_COL[h.op]; octx.stroke();
    }
  }
  function drawOverlay(C) {
    octx.clearRect(0, 0, CSS.w, CSS.h);
    if (drag && drag.kind === 'box' && drag.moved) {
      const [a, b] = [drag.m0, drag.m];
      octx.fillStyle = 'rgba(47,111,222,0.10)'; octx.strokeStyle = '#2f6fde'; octx.lineWidth = 1; octx.setLineDash([4, 3]);
      octx.fillRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]));
      octx.strokeRect(Math.min(a[0], b[0]) + 0.5, Math.min(a[1], b[1]) + 0.5, Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]));
      octx.setLineDash([]);
    }
    if (S.bones) { // the skeleton
      const J = fk().J.map(project);
      octx.lineCap = 'round';
      for (let k = 0; k + 1 < J.length; k++) {
        octx.strokeStyle = '#1d1d1f'; octx.lineWidth = 6; octx.beginPath(); octx.moveTo(J[k][0], J[k][1]); octx.lineTo(J[k + 1][0], J[k + 1][1]); octx.stroke();
        octx.strokeStyle = '#5b8def'; octx.lineWidth = 3.5; octx.stroke();
      }
      J.forEach((p, k) => {
        const sel = k === S.joint, end = k + 1 === J.length;
        octx.beginPath(); octx.arc(p[0], p[1], sel ? 7 : end ? 3.5 : 5.5, 0, 2 * Math.PI);
        octx.fillStyle = sel ? '#ffcc00' : '#fff'; octx.fill(); octx.lineWidth = 2; octx.strokeStyle = '#2f5fd8'; octx.stroke();
      });
    }
    // Guide lines (through the lattice, as the body moves), the selected one's pivot as a diamond.
    if (S.guides.length) {
      octx.lineCap = 'round';
      guidePolys().forEach((gp, i) => {
        const P = gp.pts.map(project), sel = i === S.guide;
        octx.beginPath(); P.forEach((p, k) => (k ? octx.lineTo(p[0], p[1]) : octx.moveTo(p[0], p[1])));
        octx.strokeStyle = '#1d1d1f'; octx.lineWidth = sel ? 6.5 : 4.5; octx.stroke();
        octx.strokeStyle = sel ? '#ffb000' : '#e0559b'; octx.lineWidth = sel ? 4 : 2.5; octx.stroke();
      });
      if (S.guide >= 0) { // the pivots, each with a tick toward the side it moves
        const C = S.curls[S.guide], act = activePivots(S.guide, 1), Cp = ctrl();
        C.pivots.forEach((p, j) => {
          const sel = j === C.sel, o = project(ffd(Cp, guideAt(S.guide, p.s)));
          const ds = act[j].sg * 0.05, q = project(ffd(Cp, guideAt(S.guide, Math.max(0, Math.min(1, p.s + ds)))));
          const dx = q[0] - o[0], dy = q[1] - o[1], dl = Math.hypot(dx, dy) || 1;
          octx.beginPath(); octx.moveTo(o[0], o[1]); octx.lineTo(o[0] + 18 * dx / dl, o[1] + 18 * dy / dl);
          octx.strokeStyle = '#1d1d1f'; octx.lineWidth = 3; octx.stroke();
          const r = sel ? (drag && drag.kind === 'pivot' ? 9 : 7.5) : 6;
          octx.beginPath(); octx.moveTo(o[0], o[1] - r); octx.lineTo(o[0] + r, o[1]); octx.lineTo(o[0], o[1] + r); octx.lineTo(o[0] - r, o[1]); octx.closePath();
          octx.fillStyle = act[j].ignored ? '#aaa' : sel ? '#ffcc00' : '#fff'; octx.fill(); octx.lineWidth = 2; octx.strokeStyle = '#1d1d1f'; octx.stroke();
        });
      }
    }
    drawJam();
    // Influenced points (weight as fill), selected points ringed.
    if (S.lattice && !jamActive()) for (let n = 0; n < nPts(); n++) {
      const w = weights[n]; if (!w) continue;
      const s = project([C[3 * n], C[3 * n + 1], C[3 * n + 2]]);
      octx.beginPath(); octx.arc(s[0], s[1], S.sel.has(n) ? 7 : 3 + 3 * w, 0, 2 * Math.PI);
      octx.fillStyle = S.sel.has(n) ? '#ffcc00' : `rgba(255,170,0,${0.25 + 0.75 * w})`; octx.fill();
      octx.lineWidth = S.sel.has(n) ? 2 : 1; octx.strokeStyle = '#1d1d1f'; octx.stroke();
    }
    for (const h of gizmoHandles()) {
      const hv = hover === `${h.type}${h.axis}` || (drag && drag.h === h) || (drag && drag.h && drag.h.type === h.type && drag.h.axis === h.axis);
      if (h.fill) {
        octx.beginPath(); h.pts.forEach((p, i) => (i ? octx.lineTo(p[0], p[1]) : octx.moveTo(p[0], p[1]))); octx.closePath();
        const col = h.type === 'suni' ? '#ffffff' : AXC[h.axis];
        octx.globalAlpha = hv ? 0.75 : 0.4; octx.fillStyle = col; octx.fill(); octx.globalAlpha = 1;
        octx.lineWidth = hv ? 2.5 : 1.5; octx.strokeStyle = h.type === 'suni' ? '#1d1d1f' : col; octx.stroke();
        continue;
      }
      octx.strokeStyle = AXC[h.axis]; octx.lineWidth = hv ? 4 : 2.5; octx.lineCap = 'round';
      octx.beginPath(); h.pts.forEach((p, i) => (i ? octx.lineTo(p[0], p[1]) : octx.moveTo(p[0], p[1]))); octx.stroke();
      if (h.type === 'move') { // arrow head
        const [a, b] = h.pts, dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1, ux = dx / l, uy = dy / l, s = hv ? 10 : 8;
        octx.fillStyle = AXC[h.axis]; octx.beginPath(); octx.moveTo(b[0] + ux * s, b[1] + uy * s);
        octx.lineTo(b[0] - uy * s * 0.5, b[1] + ux * s * 0.5); octx.lineTo(b[0] + uy * s * 0.5, b[1] - ux * s * 0.5); octx.fill();
        octx.font = '600 11px -apple-system, sans-serif'; octx.fillText(AXL[h.axis], b[0] + ux * (s + 8) - 4, b[1] + uy * (s + 8) + 4);
      }
      if (h.type === 'scale') { // box end
        const b = h.pts[1], s = hv ? 6 : 5;
        octx.fillStyle = AXC[h.axis]; octx.fillRect(b[0] - s, b[1] - s, 2 * s, 2 * s);
        const a = h.pts[0], dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1;
        octx.font = '600 11px -apple-system, sans-serif'; octx.fillText(AXL[h.axis], b[0] + dx / l * 14 - 4, b[1] + dy / l * 14 + 4);
      }
    }
    if (S.sel.size || S.joint >= 0) { const o = project(pivot()); octx.fillStyle = '#fff'; octx.strokeStyle = '#1d1d1f'; octx.lineWidth = 1.5; octx.beginPath(); octx.arc(o[0], o[1], 4, 0, 2 * Math.PI); octx.fill(); octx.stroke(); }
  }
  let lastLabel = null;
  function loop() {
    if (dirty) {
      dirty = false; draw();
      const lbl = drag && drag.label; if (lbl !== lastLabel) { lastLabel = lbl; status(); dirty = false; }
    }
    requestAnimationFrame(loop);
  }

  // Debug hook: guide lines and the selected pivot in page coordinates (CSS px).
  // Debug hook: select lattice points by (i, j, k); returns the affected points and weights.
  window.__selectIJK = (list) => { S.sel = new Set(list.map(([i, j, k]) => idx3(i, j, k))); S.primary = [...S.sel][0]; S.guide = -1; computeWeights(); selInfo(); dirty = true;
    return [...weights].map((w, n) => (w > 0 ? [...ijk(n), +w.toFixed(2)] : null)).filter(Boolean); };
  window.__guideWorld = (k = [0, 12, 24, 36, 48]) => guidePolys().map((gp) => k.map((j) => gp.pts[j].map((x) => +x.toFixed(1))));
  window.__guideScreen = () => { const r = canvas.getBoundingClientRect(), f = (p) => { const q = project(p); return [Math.round(q[0] + r.left), Math.round(q[1] + r.top)]; };
    return { guides: guidePolys().map((gp) => gp.pts.map(f)), pivots: S.guide >= 0 ? S.curls[S.guide].pivots.map((_, j) => f(pivotPoint(S.guide, j))) : [] }; };
  // Debug hook: the request the next certification would send.
  window.__latticeRequest = () => ({ body: S.bodies[S.body].name, tol: S.tol, counts: S.counts, knots: S.knots, points: Array.from(ctrl()) });

  // ---------------- boot ----------------
  // The panel's sections fold; which are open is kept between visits.
  (() => {
    let st = {}; try { st = JSON.parse(localStorage.getItem('panelSections') || '{}'); } catch (err) { st = {}; }
    document.querySelectorAll('details.sec').forEach((d) => {
      if (d.dataset.k in st) d.open = !!st[d.dataset.k];
      d.addEventListener('toggle', () => { st[d.dataset.k] = d.open; try { localStorage.setItem('panelSections', JSON.stringify(st)); } catch (err) { /* private mode */ } });
    });
  })();
  fetch('/api/bodies').then((r) => r.json()).then((d) => {
    S.bodies = d.bodies; S.box = d.bodies[S.body].box || d.box; S.counts = (d.bodies[S.body].counts || S.counts).slice(); showCounts();
    rebuildLattice(); loadBody(); buildBodiesUI(); buildMapsUI(); selInfo(); resize(); fit(); status();
    changed(true); loop();
  }).catch((err) => {
    document.querySelector('main').innerHTML = `<div id="nodata"><b>No live server.</b> This page needs the Rust server, which runs the B-rep deform:<br><br>
      <code>cd lattice-deform && cargo run --release --example serve</code><br><br>then open <a href="http://localhost:8766/">http://localhost:8766/</a>.
      The precomputed cases are still available at <a href="static.html">static.html</a>.<br><br><span class="err">${esc(err)}</span></div>`;
  });
})();
