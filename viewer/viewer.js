// Lattice Deform testbed: a dependency-free WebGL viewer (no network needed).
// Draws the original or deformed body (faces + B-rep edges), the lattice, and a ghost of the
// original, with a toggle to apply the programmed deformation.
(function () {
  'use strict';
  const DATA = window.LATTICE_DATA;
  const $ = (id) => document.getElementById(id);
  if (!DATA) {
    document.querySelector('main').innerHTML =
      '<div id="nodata">No <code>data.js</code>. Run <code>cargo run --release --example export_viewer</code> in <code>lattice-deform/</code>.</div>';
    return;
  }

  // ---------------- tiny mat4 (column-major) ----------------
  const M = {
    persp(fovy, asp, n, f) {
      const t = 1 / Math.tan(fovy / 2), nf = 1 / (n - f);
      return [t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) * nf, -1, 0, 0, 2 * f * n * nf, 0];
    },
    lookAt(e, c, up) {
      let z = norm(sub(e, c)), x = norm(cross(up, z)), y = cross(z, x);
      return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0,
        -dot(x, e), -dot(y, e), -dot(z, e), 1];
    },
    mul(a, b) {
      const o = new Array(16);
      for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) {
        let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s;
      }
      return o;
    },
  };
  function sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]; }
  function add(a, b) { return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]; }
  function scl(a, s) { return [a[0] * s, a[1] * s, a[2] * s]; }
  function dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
  function cross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
  function norm(a) { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; }

  // ---------------- GL setup ----------------
  const host = $('view');
  const canvas = document.createElement('canvas');
  canvas.style.width = '100%'; canvas.style.height = '100%'; canvas.style.display = 'block';
  host.appendChild(canvas);
  const gl = canvas.getContext('webgl', { antialias: true });
  if (!gl) { host.innerHTML = '<div id="nodata">WebGL is not available.</div>'; return; }
  gl.getExtension('OES_element_index_uint');

  function prog(vs, fs) {
    const mk = (t, s) => { const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh)); return sh; };
    const p = gl.createProgram();
    gl.attachShader(p, mk(gl.VERTEX_SHADER, vs)); gl.attachShader(p, mk(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return p;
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

  function buf(data, target = gl.ARRAY_BUFFER) {
    const b = gl.createBuffer(); gl.bindBuffer(target, b); gl.bufferData(target, data, gl.STATIC_DRAW); return b;
  }

  // ---------------- drawables ----------------
  const FACE_COLORS = [[0.56, 0.70, 0.91], [0.91, 0.70, 0.56], [0.60, 0.82, 0.64], [0.85, 0.64, 0.82],
    [0.89, 0.82, 0.50], [0.56, 0.83, 0.84], [0.78, 0.71, 0.94], [0.94, 0.66, 0.66]];

  function meshDrawable(m, ghost) {
    // De-index per face so each face gets smooth normals of its own and its own colour.
    const P = m.positions, T = m.triangles, F = m.triFace;
    const nT = T.length / 3;
    const pos = new Float32Array(nT * 9), col = new Float32Array(nT * 9), nor = new Float32Array(nT * 9);
    // Smooth normals per (face, vertex).
    const acc = new Map();
    const key = (f, v) => f * 4194304 + v;
    for (let t = 0; t < nT; t++) {
      const a = T[3 * t], b = T[3 * t + 1], c = T[3 * t + 2];
      const pa = [P[3 * a], P[3 * a + 1], P[3 * a + 2]], pb = [P[3 * b], P[3 * b + 1], P[3 * b + 2]], pc = [P[3 * c], P[3 * c + 1], P[3 * c + 2]];
      const n = cross(sub(pb, pa), sub(pc, pa));
      for (const v of [a, b, c]) { const k = key(F[t] || 0, v); acc.set(k, add(acc.get(k) || [0, 0, 0], n)); }
    }
    for (let t = 0; t < nT; t++) {
      const fc = ghost ? [0.6, 0.6, 0.63] : FACE_COLORS[(F[t] || 0) % FACE_COLORS.length];
      for (let j = 0; j < 3; j++) {
        const v = T[3 * t + j], o = (3 * t + j) * 3;
        pos[o] = P[3 * v]; pos[o + 1] = P[3 * v + 1]; pos[o + 2] = P[3 * v + 2];
        const n = norm(acc.get(key(F[t] || 0, v)));
        nor[o] = n[0]; nor[o + 1] = n[1]; nor[o + 2] = n[2];
        col[o] = fc[0]; col[o + 1] = fc[1]; col[o + 2] = fc[2];
      }
    }
    return { kind: 'tri', pos: buf(pos), nor: buf(nor), col: buf(col), count: nT * 3, alpha: ghost ? 0.18 : 1, ghost, bounds: pos };
  }

  function linesDrawable(segs, color, alpha) {
    return { kind: 'lines', pos: buf(new Float32Array(segs)), count: segs.length / 3, color, alpha };
  }
  function pointsDrawable(pts, color, size) {
    return { kind: 'points', pos: buf(new Float32Array(pts)), count: pts.length / 3, color, alpha: 1, size };
  }
  function edgeSegs(m) {
    const s = [];
    for (const poly of m.edges) for (let i = 0; i + 5 < poly.length; i += 3) s.push(poly[i], poly[i + 1], poly[i + 2], poly[i + 3], poly[i + 4], poly[i + 5]);
    return s;
  }
  function latticeSegs(L, which) {
    const [nx, ny, nz] = L.count, P = L[which], s = [];
    const id = (i, j, k) => ((i * ny + j) * nz + k) * 3;
    const push = (a, b) => s.push(P[a], P[a + 1], P[a + 2], P[b], P[b + 1], P[b + 2]);
    for (let i = 0; i < nx; i++) for (let j = 0; j < ny; j++) for (let k = 0; k < nz; k++) {
      if (i + 1 < nx) push(id(i, j, k), id(i + 1, j, k));
      if (j + 1 < ny) push(id(i, j, k), id(i, j + 1, k));
      if (k + 1 < nz) push(id(i, j, k), id(i, j, k + 1));
    }
    return s;
  }
  const gridSegs = (() => { const s = []; for (let i = -60; i <= 60; i += 5) { s.push(i, -60, 0, i, 60, 0, -60, i, 0, 60, i, 0); } return s; })();
  const grid = linesDrawable(gridSegs, [0.82, 0.82, 0.80], 1);
  const axes = [linesDrawable([0, 0, 0, 12, 0, 0], [0.85, 0.2, 0.2], 1), linesDrawable([0, 0, 0, 0, 12, 0], [0.2, 0.7, 0.2], 1), linesDrawable([0, 0, 0, 0, 0, 12], [0.2, 0.35, 0.9], 1)];

  // Cache GPU objects per case/view so toggling is instant.
  const cache = new Map();
  function cached(k, make) { if (!cache.has(k)) cache.set(k, make()); return cache.get(k); }

  // ---------------- camera ----------------
  const cam = { target: [0, 0, 20], dist: 120, yaw: -0.95, pitch: 0.45 };
  function eye() {
    const cp = Math.cos(cam.pitch);
    return add(cam.target, scl([cp * Math.cos(cam.yaw), cp * Math.sin(cam.yaw), Math.sin(cam.pitch)], cam.dist));
  }
  let drag = null;
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('pointerdown', (e) => { drag = { x: e.clientX, y: e.clientY, pan: e.button === 2 || e.shiftKey }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointerup', () => { drag = null; });
  canvas.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y; drag.x = e.clientX; drag.y = e.clientY;
    if (drag.pan) {
      const e0 = eye(), f = norm(sub(cam.target, e0)), r = norm(cross(f, [0, 0, 1])), u = cross(r, f);
      const k = cam.dist * 0.0015;
      cam.target = add(cam.target, add(scl(r, -dx * k), scl(u, dy * k)));
    } else {
      cam.yaw -= dx * 0.008; cam.pitch = Math.max(-1.5, Math.min(1.5, cam.pitch + dy * 0.008));
    }
    dirty = true;
  });
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); cam.dist *= Math.exp(e.deltaY * 0.0012); dirty = true; }, { passive: false });

  function fit(drawables) {
    let lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
    for (const d of drawables) {
      if (!d.bounds) continue;
      const p = d.bounds;
      for (let i = 0; i < p.length; i += 3) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], p[i + a]); hi[a] = Math.max(hi[a], p[i + a]); }
    }
    if (!isFinite(lo[0])) return;
    cam.target = scl(add(lo, hi), 0.5);
    cam.dist = Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) * 1.9;
    dirty = true;
  }

  // ---------------- state & UI ----------------
  const cases = DATA.cases;
  const bodies = [...new Set(cases.map((c) => c.body))];
  const maps = [...new Set(cases.map((c) => c.map))];
  const S = { body: bodies[0], map: maps[maps.length - 1], applied: false, lattice: true, edges: true, ghost: true, preview: false };
  const caseOf = (b, m) => cases.find((c) => c.body === b && c.map === m);
  const statusOf = (c) => (!c ? 'none' : c.info.status === 'ok' ? 'ok' : 'refused');
  const DOT = { ok: '#1e8e3e', refused: '#c0392b', none: '#bbb' };
  let scene = [], dirty = true, fitted = false;

  function list(el, items, sel, caseFor, pick) {
    el.innerHTML = '';
    for (const it of items) {
      const b = document.createElement('button');
      b.className = it === sel ? 'on' : '';
      b.innerHTML = `<span class="dot" style="background:${DOT[statusOf(caseFor(it))]}"></span>${it}`;
      b.onclick = () => { pick(it); update(); };
      el.appendChild(b);
    }
  }
  const fmt = (x, d = 2) => (typeof x === 'number' ? x.toFixed(d) : x == null ? '–' : x);
  const kinds = (o) => (o ? Object.entries(o).map(([k, v]) => `${k}×${v}`).join(', ') : '–');
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');

  function info(c) {
    const i = c.info, r = [];
    r.push(['Status', i.status === 'ok' ? `<span class="okc">ok</span> — ${i.route}` : '<span class="err">refused</span>']);
    if (i.error) r.push(['Reason', `<span class="err">${esc(i.error)}</span>`]);
    r.push(['Tolerance', `${i.tolerance} mm`], ['Time', `${i.ms} ms`], ['Faces before', kinds(i.facesBefore)]);
    if (i.status === 'ok') {
      r.push(['Faces after', kinds(i.facesAfter)], ['Volume', `${fmt(i.volumeBefore)} → ${fmt(i.volumeAfter)}`],
        ['Max edge tol', `${Number(i.maxEdgeTolerance).toExponential(2)} mm`],
        ['Valid / outward', `${i.valid ? '✔' : '✘'} / ${i.outward ? '✔' : '✘'}`]);
      if (i.meshError) r.push(['Mesh', `<span class="err">${esc(i.meshError)}</span>`]);
    }
    r.push(['Lattice', `${c.lattice.count.join('×')} cubic`]);
    $('info').innerHTML = r.map(([a, b]) => `<tr><td>${a}</td><td>${b}</td></tr>`).join('');
  }

  function update() {
    const c = caseOf(S.body, S.map);
    list($('bodies'), bodies, S.body, (b) => caseOf(b, S.map), (b) => (S.body = b));
    list($('maps'), maps, S.map, (m) => caseOf(S.body, m), (m) => (S.map = m));
    const ap = $('apply'); ap.classList.toggle('on', S.applied);
    ap.firstChild.textContent = S.applied ? 'Deformation applied ' : 'Apply deformation ';
    scene = [];
    if (!c) return;
    info(c);
    const id = `${c.body}|${c.map}`;
    let which, label;
    if (!S.applied) { which = 'original'; label = 'Original'; }
    else if (S.preview || !c.deformed) { which = 'preview'; label = c.deformed ? 'FFD mesh preview' : 'FFD mesh preview — B-rep deform refused'; }
    else { which = 'deformed'; label = 'Deformed B-rep'; }
    const m = c[which];
    scene.push(cached(`${id}|${which}|faces`, () => meshDrawable(m, false)));
    if (S.edges) scene.push(cached(`${id}|${which}|edges`, () => linesDrawable(edgeSegs(m), [0.12, 0.12, 0.15], 1)));
    if (S.lattice) {
      const w = S.applied ? 'deformed' : 'rest';
      scene.push(cached(`${id}|lat|${w}`, () => linesDrawable(latticeSegs(c.lattice, w), [0.82, 0.27, 0.17], 0.6)));
      scene.push(cached(`${id}|latp|${w}`, () => pointsDrawable(c.lattice[w], [0.82, 0.27, 0.17, 1], 6)));
    }
    if (S.applied && S.ghost) scene.push(cached(`${id}|ghost`, () => meshDrawable(c.original, true)));
    const refused = S.applied && !c.deformed;
    $('banner').innerHTML = `${c.body} · ${c.map} — ${label}`;
    $('banner').style.color = refused ? 'var(--bad)' : '';
    if (!fitted) { fit(scene); fitted = true; }
    dirty = true;
  }

  $('apply').onclick = () => { S.applied = !S.applied; update(); };
  const boxes = { lattice: 'showLattice', edges: 'showEdges', ghost: 'showGhost', preview: 'showPreview' };
  for (const [k, id] of Object.entries(boxes)) { $(id).checked = S[k]; $(id).onchange = (e) => { S[k] = e.target.checked; update(); }; }
  window.addEventListener('keydown', (e) => {
    const k = e.key.toLowerCase();
    const flip = { l: 'lattice', e: 'edges', g: 'ghost', p: 'preview' }[k];
    if (k === 'd') { S.applied = !S.applied; update(); }
    else if (k === 'f') fit(scene);
    else if (flip) { S[flip] = !S[flip]; $(boxes[flip]).checked = S[flip]; update(); }
  });

  // ---------------- render ----------------
  function resize() {
    const r = host.getBoundingClientRect(), dpr = window.devicePixelRatio || 1;
    canvas.width = Math.max(1, r.width * dpr); canvas.height = Math.max(1, r.height * dpr);
    dirty = true;
  }
  new ResizeObserver(resize).observe(host);

  function draw() {
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0.957, 0.957, 0.949, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    const e = eye();
    const vp = M.mul(M.persp(0.6, canvas.width / canvas.height, cam.dist * 0.01, cam.dist * 20), M.lookAt(e, cam.target, [0, 0, 1]));
    const all = [grid, ...axes, ...scene];
    const opaque = all.filter((d) => !d.ghost), ghosts = all.filter((d) => d.ghost);
    for (const d of [...opaque, ...ghosts]) {
      if (d.kind === 'tri') {
        gl.useProgram(litProg);
        gl.uniformMatrix4fv(gl.getUniformLocation(litProg, 'uVP'), false, vp);
        gl.uniform3fv(gl.getUniformLocation(litProg, 'uEye'), e);
        gl.uniform1f(gl.getUniformLocation(litProg, 'uAlpha'), d.alpha);
        for (const [name, b] of [['aPos', d.pos], ['aNor', d.nor], ['aCol', d.col]]) {
          const loc = gl.getAttribLocation(litProg, name); gl.bindBuffer(gl.ARRAY_BUFFER, b);
          gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
        }
        gl.depthMask(!d.ghost);
        // The ghost sits behind coincident faces of the shown body (no z-fighting).
        gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(d.ghost ? 6 : 1, d.ghost ? 12 : 1);
        gl.drawArrays(gl.TRIANGLES, 0, d.count);
        gl.disable(gl.POLYGON_OFFSET_FILL); gl.depthMask(true);
        for (const name of ['aNor', 'aCol']) gl.disableVertexAttribArray(gl.getAttribLocation(litProg, name));
      } else {
        gl.useProgram(flatProg);
        gl.uniformMatrix4fv(gl.getUniformLocation(flatProg, 'uVP'), false, vp);
        const c = d.color; gl.uniform4f(gl.getUniformLocation(flatProg, 'uCol'), c[0], c[1], c[2], d.alpha);
        gl.uniform1f(gl.getUniformLocation(flatProg, 'uSize'), (d.size || 1) * (window.devicePixelRatio || 1));
        const loc = gl.getAttribLocation(flatProg, 'aPos'); gl.bindBuffer(gl.ARRAY_BUFFER, d.pos);
        gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
        gl.drawArrays(d.kind === 'lines' ? gl.LINES : gl.POINTS, 0, d.count);
      }
    }
  }
  function loop() { if (dirty) { dirty = false; draw(); } requestAnimationFrame(loop); }
  resize(); update(); loop();
})();
