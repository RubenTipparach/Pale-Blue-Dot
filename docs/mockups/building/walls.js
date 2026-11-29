// walls.js: M6's Town walls tab (openspec/changes/building-planner, design 13 to 22).
//
// A hamlet of four houses round a well on the game's cells (2.833 m flat to flat, 1 m layers),
// its ground the terrain atlas's tiles, its houses cut as the towns are (scene-kit.js), and a
// town wall traced round it with survey stakes on the hex grid: the straight hex line between
// each two stakes, closed or open. Three presets matched to the world's walled towns (masonry
// cells of rubble with a flag walk and merlons, a gate two cells wide under its vault, one-cell
// stone towers with slate cones) and a palisade of logs on an earth bank. Built stage by stage
// as a construction site: what is not built is a cyan ghost (a tint of the shape, as the Site
// tab's), marked runs a pale wash, cells in the way red. The well is the planner's well preset
// (design 18), open or under its well house. Lit at night by the gate's lanterns, the walk's
// braziers, the houses' windows and door lamps, the street lamps and the well's lamp, each
// lighting what is near it (scene-kit.js's per-pixel block light), the moon as dim as the
// game's. One 3D view at a time: the renderer is made when the tab first opens and its loop
// runs only while the tab is open. Nothing moves on its own but the braziers' flames.
"use strict";
(function () {
  const $ = id => document.getElementById(id);
  const W = PBD.W, R = PBD.R, ROW = PBD.ROW;
  const DIRS = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]];
  const K = (q, r) => q + "," + r;
  const hx = (q, r) => W * (q + r / 2), hz = (q, r) => ROW * r;
  const corner = (q, r, k) => { const a = (60 * k - 30) * Math.PI / 180; return [hx(q, r) + R * Math.cos(a), hz(q, r) + R * Math.sin(a)]; };
  const hexPts = (q, r) => [0, 1, 2, 3, 4, 5].map(k => corner(q, r, k));
  const nbr = (q, r, d) => [q + DIRS[d][0], r + DIRS[d][1]];
  const dvec = d => [Math.cos(d * Math.PI / 3), Math.sin(d * Math.PI / 3)];
  const hexDist = (q, r) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
  const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const WR = 12;
  PBD.REP.cloth = PBD.REP.cloth || 1;
  // ================================================================= geometry with smooth normals
  class MG {
    constructor(one) { this.G = {}; this.one = one; }
    g(m) { m = this.one || m; return this.G[m] || (this.G[m] = { p: [], n: [], u: [] }); }
    tri(m, a, b, c, na, nb, nc, ua, ub, uc) {
      const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2], vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
      const gx = uy * vz - uz * vy, gy = uz * vx - ux * vz, gz = ux * vy - uy * vx;
      if (gx * (na[0] + nb[0] + nc[0]) + gy * (na[1] + nb[1] + nc[1]) + gz * (na[2] + nb[2] + nc[2]) < 0) { [b, c] = [c, b]; [nb, nc] = [nc, nb]; [ub, uc] = [uc, ub]; }
      const g = this.g(m); for (const [p, n, u] of [[a, na, ua], [b, nb, ub], [c, nc, uc]]) { g.p.push(p[0], p[1], p[2]); g.n.push(n[0], n[1], n[2]); g.u.push(u[0], u[1]); }
    }
    quad(m, a, b, c, d, n, ua, ub, uc, ud) { this.tri(m, a, b, c, n, n, n, ua, ub, uc); this.tri(m, a, c, d, n, n, n, ua, uc, ud); }
    meshes(parent, matf) {
      for (const [k, g] of Object.entries(this.G)) {
        if (!g.p.length) continue;
        const geo = new THREE.BufferGeometry(); geo.setAttribute("position", new THREE.Float32BufferAttribute(g.p, 3)); geo.setAttribute("normal", new THREE.Float32BufferAttribute(g.n, 3)); geo.setAttribute("uv", new THREE.Float32BufferAttribute(g.u, 2));
        const m = new THREE.Mesh(geo, matf(k)); m.castShadow = k !== "ghost"; m.receiveShadow = k !== "ghost"; parent.add(m);
      }
    }
  }
  // A drawing target: flat pieces in a PBD GeoSet, curved ones in an MG. The ghost's put every
  // material into one.
  function target(ghost) {
    const gs = new PBD.GeoSet(); if (ghost) gs.g = function () { return PBD.GeoSet.prototype.g.call(this, "ghost"); };
    return { gs, mg: new MG(ghost ? "ghost" : null), ghost };
  }
  const GHOSTMAT = new THREE.MeshBasicMaterial({ color: 0x6fd0e8, transparent: true, opacity: 0.26, depthWrite: false, side: THREE.DoubleSide });
  function flush(D, parent) {
    if (D.ghost) { for (const [, g] of Object.entries(D.gs.G)) { const m = new THREE.Mesh(g.build(2), GHOSTMAT); m.renderOrder = 2; parent.add(m); } D.mg.meshes(parent, () => GHOSTMAT); return; }
    PBD.addMeshes(D.gs, parent); D.mg.meshes(parent, k => PBD.mat(k));
  }
  // An oriented box: centre c, unit axes ex, ey, ez, full sizes. UVs planar by the box's own axes.
  function obox(D, m, c, ex, ey, ez, sx, sy, sz, rep = 1) {
    const P = (a, b, h) => [c[0] + ex[0] * a + ey[0] * h + ez[0] * b, c[1] + ex[1] * a + ey[1] * h + ez[1] * b, c[2] + ex[2] * a + ey[2] * h + ez[2] * b];
    const hx2 = sx / 2, hy = sy / 2, hz2 = sz / 2, ng = v => [-v[0], -v[1], -v[2]];
    const F = (n, a, b, cc, d, ua, va) => D.mg.quad(m, a, b, cc, d, n, [0, 0], [ua / rep, 0], [ua / rep, va / rep], [0, va / rep]);
    F(ex, P(hx2, -hz2, -hy), P(hx2, hz2, -hy), P(hx2, hz2, hy), P(hx2, -hz2, hy), sz, sy); F(ng(ex), P(-hx2, hz2, -hy), P(-hx2, -hz2, -hy), P(-hx2, -hz2, hy), P(-hx2, hz2, hy), sz, sy);
    F(ez, P(-hx2, hz2, -hy), P(hx2, hz2, -hy), P(hx2, hz2, hy), P(-hx2, hz2, hy), sx, sy); F(ng(ez), P(hx2, -hz2, -hy), P(-hx2, -hz2, -hy), P(-hx2, -hz2, hy), P(hx2, -hz2, hy), sx, sy);
    F(ey, P(-hx2, -hz2, hy), P(hx2, -hz2, hy), P(hx2, hz2, hy), P(-hx2, hz2, hy), sx, sz); F(ng(ey), P(-hx2, hz2, -hy), P(hx2, hz2, -hy), P(hx2, -hz2, -hy), P(-hx2, -hz2, -hy), sx, sz);
  }
  // A tapered post of n sides (hewn timber, a stake).
  function post(D, m, x, z, y0, y1, r0, r1, n = 6, a0 = 0) {
    const ring = (rr, y) => { const o = []; for (let i = 0; i < n; i++) { const a = a0 + i * 2 * Math.PI / n; o.push([x + rr * Math.cos(a), y, z + rr * Math.sin(a)]); } return o; };
    const A = ring(r0, y0), B = ring(r1, y1);
    for (let i = 0; i < n; i++) { const j = (i + 1) % n, mx = (A[i][0] + A[j][0]) / 2 - x, mz = (A[i][2] + A[j][2]) / 2 - z; D.gs.g(m).face([A[i], A[j], B[j], B[i]], [mx, 0, mz], p => [Math.atan2(p[2] - z, p[0] - x) / (2 * Math.PI) * 0.6, p[1]]); }
    D.gs.g(m).face(B, [0, 1, 0]); D.gs.g(m).face(A, [0, -1, 0]);
  }
  // A profile (in across, up) extruded from A to B, its base at yA and yB: a parapet with a
  // chamfered coping, a wall's cap. Hard creases at the chamfers, as on a dressed stone.
  function extrude(D, m, A, B, yA, yB, prof, inset, out) {
    const L = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / L, tz = (B[1] - A[1]) / L, [nx, nz] = out;
    const P = (end, w, h) => { const e = end ? B : A, y = end ? yB : yA; return [e[0] - nx * (inset - w), y + h, e[1] - nz * (inset - w)]; };
    for (let i = 0; i < prof.length; i++) {
      const [w0, h0] = prof[i], [w1, h1] = prof[(i + 1) % prof.length];
      const ex = w1 - w0, ey = h1 - h0, nl = Math.hypot(ex, ey) || 1, n = [nx * (ey / nl), -ex / nl, nz * (ey / nl)];
      D.gs.g(m).face([P(0, w0, h0), P(1, w0, h0), P(1, w1, h1), P(0, w1, h1)], n, q => [((q[0] - A[0]) * tx + (q[2] - A[1]) * tz) / 2, (q[1] - yA) / 2 + w0 * 0.3]);
    }
    D.gs.g(m).face(prof.map(([w, h]) => P(0, w, h)), [-tx, 0, -tz]); D.gs.g(m).face(prof.map(([w, h]) => P(1, w, h)), [tx, 0, tz]);
  }
  // A profile run along a polyline of cell edges, mitred where the edges meet, so the pieces on
  // the edges join into one wall with one coping (design 3: pieces on edges, blended by the
  // mesher). outs[i] is segment i's outward normal; yf(x, z) its base.
  function run(D, m, pts, outs, yf, prof, inset) {
    const n = pts.length, off = (i, w) => {
      let mx, mz; if (i === 0) [mx, mz] = outs[0]; else if (i === n - 1) [mx, mz] = outs[n - 2]; else { mx = outs[i - 1][0] + outs[i][0]; mz = outs[i - 1][1] + outs[i][1]; const l = Math.hypot(mx, mz); mx /= l; mz /= l; }
      const ref = outs[Math.min(i, n - 2)], k = 1 / Math.max(0.3, mx * ref[0] + mz * ref[1]);
      return [pts[i][0] + mx * (w - inset) * k, pts[i][1] + mz * (w - inset) * k];
    };
    const V = (i, w, h) => { const o = off(i, w); return [o[0], yf(pts[i][0], pts[i][1]) + h, o[1]]; };
    for (let i = 0; i + 1 < n; i++) for (let j = 0; j < prof.length; j++) {
      const [w0, h0] = prof[j], [w1, h1] = prof[(j + 1) % prof.length], ex = w1 - w0, ey = h1 - h0, l = Math.hypot(ex, ey) || 1, [ox, oz] = outs[i];
      D.gs.g(m).face([V(i, w0, h0), V(i + 1, w0, h0), V(i + 1, w1, h1), V(i, w1, h1)], [ox * ey / l, -ex / l, oz * ey / l]);
    }
    for (const [i, sg] of [[0, -1], [n - 1, 1]]) { const a = pts[Math.max(0, i - 1)], b = pts[Math.min(n - 1, i + 1)], tx = b[0] - a[0], tz = b[1] - a[1], l = Math.hypot(tx, tz); D.gs.g(m).face(prof.map(([w, h]) => V(i, w, h)), [sg * tx / l, 0, sg * tz / l]); }
  }
  // A hex footprint, finely cut, its height y(x, z) and normal n(x, z): the arch's soffit and back.
  function hexSurface(D, m, q, r, yf, nf, uvf, N = 8) {
    const cx = hx(q, r), cz = hz(q, r);
    for (let k = 0; k < 6; k++) {
      const A = corner(q, r, k), B = corner(q, r, k + 1);
      const P = (i, j) => { const x = cx + (A[0] - cx) * i / N + (B[0] - cx) * j / N, z = cz + (A[1] - cz) * i / N + (B[1] - cz) * j / N; const y = yf(x, z); return [[x, y, z], nf(x, z), uvf(x, y, z)]; };
      for (let i = 0; i < N; i++) for (let j = 0; j < N - i; j++) {
        const a = P(i, j), b = P(i + 1, j), c = P(i, j + 1); D.mg.tri(m, a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]);
        if (j < N - i - 1) { const d = P(i + 1, j + 1); D.mg.tri(m, b[0], d[0], c[0], b[1], d[1], c[1], b[2], d[2], c[2]); }
      }
    }
  }
  // A vertical strip on an edge from lo(x) to hi(x), cut in segs along it.
  function edgeStrip(D, m, A, B, lo, hi, n, uvf, segs = 10) {
    for (let s = 0; s < segs; s++) {
      const P = t => [A[0] + (B[0] - A[0]) * t, A[1] + (B[1] - A[1]) * t], p0 = P(s / segs), p1 = P((s + 1) / segs);
      const a = [p0[0], lo(p0[0]), p0[1]], b = [p1[0], lo(p1[0]), p1[1]], c = [p1[0], hi(p1[0]), p1[1]], d = [p0[0], hi(p0[0]), p0[1]];
      if (hi(p0[0]) - lo(p0[0]) < 1e-3 && hi(p1[0]) - lo(p1[0]) < 1e-3) continue;
      D.mg.quad(m, a, b, c, d, n, uvf(a), uvf(b), uvf(c), uvf(d));
    }
  }
  const TEXM = 2.0;
  const WATERTEX = (() => {
    const IDX = "0000011000111100100000000000000000010121000000001000000000001012001000000100000000001001000000000000000000110010010000000000000000000101201000001000000000000122000000000000000010112221010001000000000000000000001000000002100020001001100000010000000000000000";
    const COL = [[29, 43, 83], [28, 94, 172], [88, 138, 192]], cv = document.createElement("canvas"); cv.width = cv.height = 16; const c = cv.getContext("2d"), img = c.createImageData(16, 16);
    for (let i = 0; i < 256; i++) { const k = +IDX[i]; img.data[4 * i] = COL[k][0]; img.data[4 * i + 1] = COL[k][1]; img.data[4 * i + 2] = COL[k][2]; img.data[4 * i + 3] = 255; }
    c.putImageData(img, 0, 0); const t = new THREE.CanvasTexture(cv); t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.encoding = THREE.sRGBEncoding; return t;
  })();
  const WATERMAT = PBD.litMaterial(WATERTEX, 0xffffff, { transparent: true, opacity: 0.86, roughness: 0.8, depthWrite: false, side: THREE.DoubleSide });
  const FLAMETEX = (() => {
    const cv = document.createElement("canvas"); cv.width = 16; cv.height = 24; const c = cv.getContext("2d"), img = c.createImageData(16, 24); let sd = 3; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (let y = 0; y < 24; y++) for (let x = 0; x < 16; x++) { const u = (x - 7.5) / 8, v = y / 24, w = (1 - v) * 0.9 * (0.75 + 0.25 * rn()), a = Math.abs(u) < w ? 1 : 0, i = (y * 16 + x) * 4, hot = Math.abs(u) < w * 0.45 && v > 0.4; img.data[i] = 255; img.data[i + 1] = hot ? 226 : 140 + 60 * v; img.data[i + 2] = hot ? 140 : 40; img.data[i + 3] = a * 255; }
    c.putImageData(img, 0, 0); const t = new THREE.CanvasTexture(cv); t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.encoding = THREE.sRGBEncoding; return t;
  })();
  const LIMETEX = (() => {
    const cv = document.createElement("canvas"); cv.width = 64; cv.height = 16; const c = cv.getContext("2d"), img = c.createImageData(64, 16); let sd = 11; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (let y = 0; y < 16; y++) for (let x = 0; x < 64; x++) { const e = Math.abs(y - 7.5) / 8, edge = 0.55 + 0.35 * Math.sin(x * 0.7) * Math.sin(x * 0.23 + 1) + rn() * 0.25, a = e < edge ? (0.55 + rn() * 0.45) : 0, i = (y * 64 + x) * 4; img.data[i] = 226 + rn() * 20; img.data[i + 1] = 224 + rn() * 18; img.data[i + 2] = 208 + rn() * 16; img.data[i + 3] = a * 255; }
    c.putImageData(img, 0, 0); const t = new THREE.CanvasTexture(cv); t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.encoding = THREE.sRGBEncoding; t.wrapS = THREE.RepeatWrapping; return t;
  })();
  const LIMEMAT = PBD.litMaterial(LIMETEX, 0xffffff, { transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  const LAMPMAT = new THREE.MeshBasicMaterial({ color: 0xffd9a0 });
  const SIDEMATS = {}; const sideMatOf = n => typeof n !== "string" ? n : SIDEMATS[n] || (SIDEMATS[n] = PBD.litMaterial(PBD.game(n), 0xffffff, { side: THREE.DoubleSide }));
  const PANE = { lit: new THREE.MeshBasicMaterial({ color: 0xe0a050 }), dark: PBD.litMaterial(null, 0x2a2c30, { roughness: 0.35 }) };
  const FLAMEMAT = new THREE.MeshBasicMaterial({ map: FLAMETEX, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide });
  function brazier(D, parent, lights, x, y, z) {
    for (let i = 0; i < 3; i++) { const a = i * 2.094 + 0.3; post(D, "iron", x + Math.cos(a) * 0.34, z + Math.sin(a) * 0.34, y - 0.05, y + 0.84, 0.035, 0.03, 5); }
    const bowl = new THREE.LatheGeometry([[0.12, 0], [0.34, 0.06], [0.46, 0.3], [0.48, 0.34], [0.44, 0.34], [0.42, 0.3], [0.3, 0.08], [0.1, 0.04]].map(([a, b]) => new THREE.Vector2(a, b)), 12);
    const bm = new THREE.Mesh(bowl, sideMatOf("iron")); bm.position.set(x, y + 0.78, z); bm.castShadow = true; parent.add(bm);
    const logs = new THREE.Group(); logs.position.set(x, y + 1.0, z); parent.add(logs);
    for (let i = 0; i < 3; i++) { const f = new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.75), FLAMEMAT); f.rotation.y = i * Math.PI / 3; f.position.y = 0.3; logs.add(f); C3.flames.push(f); }
    lights.push({ x, y: y + 1.5, z, c: lin(0xff9a48), p: 1.9, R: 10, fire: true });
  }
  function init() {
    const canvas = $("wcv");
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x0e1424, 70, 170);
    const camera = new THREE.PerspectiveCamera(46, 1, 0.3, 600);
    const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -40, right: 40, top: 40, bottom: -40, near: 1, far: 260 }); sun.shadow.bias = -0.0006; scene.add(sun, sun.target);
    const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
    const stars = (() => { const n = 900, p = new Float32Array(n * 3); let sd = 21; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.05 + rn() * 1.45; p[3 * i] = Math.cos(a) * Math.cos(e) * 400; p[3 * i + 1] = Math.sin(e) * 400; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 400; } const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3)); const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true })); scene.add(m); return m; })();
    const far = new THREE.Mesh((() => { const g = new THREE.RingGeometry(WR * W * 0.92, 300, 48, 1), p = g.attributes.position, u = g.attributes.uv; for (let i = 0; i < p.count; i++) u.setXY(i, p.getX(i) / 2, p.getY(i) / 2); return g; })(), PBD.mat("a:grass"));
    far.rotation.x = -Math.PI / 2; far.position.y = -0.03; far.receiveShadow = true; scene.add(far);
    const world = new THREE.Group(); scene.add(world);
    C3 = { renderer, scene, camera, sun, hemi, stars, world, canvas, ORB: { ...VIEWS.gate }, on: false, last: performance.now(), t: 0, flames: [] };
    // orbit: drag to turn, right-drag or two fingers to slide, wheel or pinch to come closer
    const pts = new Map(); let pinch = 0;
    canvas.addEventListener("pointerdown", e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY, e.button, e.shiftKey]); if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = Math.hypot(a[0] - b[0], a[1] - b[1]); } });
    canvas.addEventListener("pointermove", e => {
      const p = pts.get(e.pointerId); if (!p) return; const dx = e.clientX - p[0], dy = e.clientY - p[1], O = C3.ORB;
      if (pts.size === 2) { const [a, b] = [...pts.values()]; const d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) O.dist = clamp(O.dist * pinch / Math.max(1, d), 5, 110); pinch = d; }
      else if (p[2] === 2 || p[3]) { const c = Math.cos(O.yaw), s = Math.sin(O.yaw), k = O.dist * 0.0016; O.tx -= (dx * c - dy * s) * k; O.tz -= (dx * s + dy * c) * k; }
      else { O.yaw -= dx * 0.006; O.pitch = clamp(O.pitch + dy * 0.005, 0.05, 1.45); }
      p[0] = e.clientX; p[1] = e.clientY;
    });
    canvas.addEventListener("pointerup", e => { pts.delete(e.pointerId); if (pts.size < 2) pinch = 0; });
    canvas.addEventListener("pointercancel", e => pts.delete(e.pointerId));
    canvas.addEventListener("contextmenu", e => e.preventDefault());
    canvas.addEventListener("wheel", e => { e.preventDefault(); C3.ORB.dist = clamp(C3.ORB.dist * Math.exp(e.deltaY * 0.0012), 5, 110); }, { passive: false });
    addEventListener("resize", () => { if (TAB === "walls") resize(); });
  }
  function resize() { const { renderer, camera, canvas } = C3, w = canvas.clientWidth, h = canvas.clientHeight; renderer.setSize(w, h, false); camera.aspect = w / Math.max(1, h); camera.updateProjectionMatrix(); }

  // ================================================================= the hamlet
  // Four houses round a well on the game's cells; the ground a layer higher north of row -2, a
  // few knolls past the wall. A street from the well to the south, a road out through the gate.
  const isRoad = (q, r) => Math.abs(hx(q, r)) <= 0.55 * W && r >= 1;
  const PLAZA = new Set(); for (let q = -1; q <= 1; q++) for (let r = -1; r <= 1; r++) if (hexDist(q, r) <= 1) PLAZA.add(K(q, r));
  const WELL = [0, 0];
  function groundH(q, r) {
    let h = r <= -2 ? 1 : 0;
    if (!isRoad(q, r) && hexDist(q, r) >= 10 && PBD.hash2(q * 7 + 3, r * 11 + 5) < 0.3) h += 1;
    if (!isRoad(q, r) && hexDist(q, r) >= 10 && hx(q, r) < -5 * W) h += 1;
    return h;
  }
  // houses, in axial cells; doors and windows [q, r, edge, storey]
  const HOUSES = [
    { name: "Cottage", kit: "timber", cells: [[-3, -2], [-2, -2]], storeys: 1, roof: "shingle", doors: [[-2, -2, 1, 0]], windows: [[-3, -2, 2, 0], [-3, -2, 3, 0], [-2, -2, 5, 0]], chimney: [-3, -2] },
    { name: "Stone house", kit: "stone", cells: [[2, -3], [3, -3]], storeys: 1, roof: "slate", doors: [[2, -3, 2, 0]], windows: [[3, -3, 1, 0], [3, -3, 0, 0], [2, -3, 4, 0]], chimney: [3, -3] },
    { name: "Hall", kit: "halftimber", cells: [[-4, 2], [-3, 2]], storeys: 2, roof: "thatch", doors: [[-3, 2, 0, 0]], windows: [[-4, 2, 3, 0], [-3, 2, 1, 0], [-4, 2, 3, 1], [-3, 2, 0, 1], [-4, 2, 2, 1]], chimney: [-4, 2] },
    { name: "Workshop", kit: "ashlar", cells: [[3, 1], [4, 1]], storeys: 1, roof: "slate", doors: [[3, 1, 3, 0]], windows: [[4, 1, 0, 0], [3, 1, 2, 0], [4, 1, 5, 0]], chimney: null },
  ];
  const HOUSESET = new Set(HOUSES.flatMap(h => h.cells.map(c => K(...c))));
  const STREETLAMPS = [[0, 4], [1, -2]];
  const TREES = new Set(); for (let q = -WR; q <= WR; q++) for (let r = -WR; r <= WR; r++) { const d = hexDist(q, r); if (d >= 9 && d <= WR && !(r >= 4 && Math.abs(hx(q, r)) < 5 * W) && !(Math.abs(hz(q, r)) < 4 * ROW && hx(q, r) > 6 * W) && PBD.hash2(q * 3 + 7, r * 5 + 11) < 0.16) TREES.add(K(q, r)); }
  for (const k of ["-4,-1", "5,3", "-1,-5"]) TREES.add(k);
  const unK = k => k.split(",").map(Number);

  // ================================================================= the wall's line
  // Traced by stakes: the straight hex line between each two (the road planner's hex_line), the
  // ring closed when the last stake meets the first.
  function cubeRound(fq, fr) { let q = Math.round(fq), r = Math.round(fr); const s = Math.round(-fq - fr); const dq = Math.abs(q - fq), dr = Math.abs(r - fr), ds = Math.abs(s + fq + fr); if (dq > dr && dq > ds) q = -r - s; else if (dr > ds) r = -q - s; return [q, r]; }
  function hexLine(a, b) { const n = hexDist(b[0] - a[0], b[1] - a[1]), out = []; for (let i = 0; i <= n; i++) { const t = n ? i / n : 0; out.push(cubeRound(a[0] + (b[0] - a[0]) * t + 1e-6, a[1] + (b[1] - a[1]) * t + 2e-6)); } return out; }
  const RING = [[7, 0], [0, 7], [-7, 7], [-7, 0], [0, -7], [7, -7]];
  const PRESETS = {
    palisade: { name: "Palisade", walk: 0, logs: 3.7, tower: 0 },
    stone: { name: "Stone wall", walk: 5, tower: 0 },
    towers: { name: "Stone wall with towers", walk: 8, tower: 10 },
  };
  const ST = { preset: "towers", stakes: RING.map(c => c.slice()), closed: true, stage: 3, gateShift: 0, doors: true, wellHouse: false, night: true, view: "gate", lvl: new Map(), marked: new Map() };
  const GP = [0, hz(0, 7)];
  let L = null;   // the line: { cells, idx (key -> i), kind[], out[i] (edges outward), inn[i], gate: [i, j], stakesAt, clash }
  function trace() {
    const S = ST.stakes, cells = [];
    const n = S.length, segs = ST.closed && n >= 3 ? n : n - 1;
    if (n === 1) cells.push(S[0].slice());
    for (let i = 0; i < segs; i++) { const ln = hexLine(S[i], S[(i + 1) % n]); for (let j = cells.length ? 1 : 0; j < ln.length; j++) cells.push(ln[j]); }
    const closed = ST.closed && n >= 3;
    if (closed && cells.length > 1) { const a = cells[0], b = cells[cells.length - 1]; if (a[0] === b[0] && a[1] === b[1]) cells.pop(); }
    const idx = new Map(); const uniq = []; for (const c of cells) { const k = K(...c); if (idx.has(k)) continue; idx.set(k, uniq.length); uniq.push(c); }
    const N = uniq.length, poly = S.map(c => [hx(...c), hz(...c)]);
    const inside = (x, z) => { let c = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const [xi, zi] = poly[i], [xj, zj] = poly[j]; if ((zi > z) !== (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi) c = !c; } return c; };
    const isOut = (q, r, q0, r0) => closed ? !inside(hx(q, r), hz(q, r)) : Math.hypot(hx(q, r), hz(q, r)) > Math.hypot(hx(q0, r0), hz(q0, r0)) + 0.1;
    const out = [], inn = [];
    for (const [q, r] of uniq) { const o = [], ii = []; for (let d = 0; d < 6; d++) { const [q2, r2] = nbr(q, r, d); if (idx.has(K(q2, r2))) continue; (isOut(q2, r2, q, r) ? o : ii).push(d); } out.push(o); inn.push(ii); }
    // the gate: the two cells of the line nearest the road, shifted along it by the gate buttons
    let gate = null;
    if (N >= 4) {
      let best = 0, bd = 1e9; uniq.forEach((c, i) => { const d = Math.hypot(hx(...c) - GP[0], hz(...c) - GP[1]); if (d < bd) { bd = d; best = i; } });
      const nb = i => (closed ? (i + N) % N : clamp(i, 0, N - 1));
      let a = nb(best + ST.gateShift), b = nb(a + 1); if (a === b) b = nb(a - 1);
      const ca = uniq[a], cb = uniq[b], da = Math.hypot(hx(...uniq[nb(a - 1)]) - GP[0], hz(...uniq[nb(a - 1)]) - GP[1]), db = Math.hypot(hx(...cb) - GP[0], hz(...cb) - GP[1]);
      if (ST.gateShift === 0 && da < db) { b = a; a = nb(a - 1); }
      if (Math.abs(a - b) === 1 || (closed && Math.abs(a - b) === N - 1)) gate = a < b || (closed && a === N - 1 && b === 0) ? [a, b] : [b, a];
      void ca;
    }
    const stakesAt = new Set(S.map(c => idx.get(K(...c))).filter(v => v !== undefined));
    const kind = uniq.map(() => "run");
    if (gate) kind[gate[0]] = kind[gate[1]] = "gate";
    if (PRESETS[ST.preset].tower) {
      const nb = i => (closed ? (i + N) % N : i);
      const turn = i => { if (!closed && (i === 0 || i === N - 1)) return true; const a = uniq[nb(i - 1)], b = uniq[i], c = uniq[nb(i + 1)]; if (!a || !c) return false; return (b[0] - a[0]) !== (c[0] - b[0]) || (b[1] - a[1]) !== (c[1] - b[1]); };
      let since = 0;
      for (let i = 0; i < N; i++) { if (kind[i] !== "run") { since = 0; continue; } if (turn(i) || since >= 8) { kind[i] = "tower"; since = 0; } else since++; }
      if (gate) for (const i of [nb(gate[0] - 1), nb(gate[1] + 1)]) if (i >= 0 && i < N && kind[i] === "run") kind[i] = "tower";
    }
    const clash = uniq.map(([q, r]) => HOUSESET.has(K(q, r)) || TREES.has(K(q, r)) || hexDist(q - WELL[0], r - WELL[1]) === 0 || hexDist(q, r) > WR - 1);
    let steep = false; for (let i = 0; i < N; i++) { const j = closed ? (i + 1) % N : i + 1; if (j < N && Math.abs(groundH(...uniq[i]) - groundH(...uniq[j])) > 2) steep = true; }
    L = { cells: uniq, idx, kind, out, inn, gate, closed, stakesAt, clash, steep, N };
    return L;
  }
  const refusal = () => { if (!L || L.N < 4) return "Drive at least two stakes"; if (L.clash.some(Boolean)) return "Something is in the way"; if (L.steep) return "Too steep for a wall"; if (L.closed && !L.gate) return "No way in"; return ""; };

  // ================================================================= what is built
  // A run's level: 0 set out, then its courses (stone: footing, half, whole, the walk and
  // parapet; palisade: bank, logs, rails). Towers and the gate follow the stage once their run is up.
  const STAGES = {
    stone: [["Set out", "Stakes at each turn, lime along the line; the whole wall a ghost"], ["Footings", "The footing course along the whole line"], ["Half height", "Every run raised to half its height"], ["Whole wall", "Every run up to its walk"], ["The gate", "The gate's arch and its doors"], ["Wall stairs", "A stair up each side of the gate"], ["Walk", "The flag walk and the merlons"], ["Finished", "Stakes and lime gone; the lanterns and braziers lit"]],
    towers: [["Set out", "Stakes at each turn, lime along the line; the whole wall a ghost"], ["Footings", "The footing course along the whole line"], ["Half height", "Every run raised to half its height"], ["Whole wall", "Every run up to its walk"], ["The gate", "The gate's arch and its doors"], ["Towers", "A tower at every turn and beside the gate"], ["Walk", "The flag walk and the merlons"], ["Finished", "Stakes and lime gone; the lanterns and braziers lit"]],
    palisade: [["Set out", "Stakes at each turn, lime along the line; the whole wall a ghost"], ["Bank", "An earth bank along the line"], ["Half the logs", "Logs set along half the line"], ["All the logs", "Logs along the whole line"], ["The gate", "Gate posts, lintel and the two leaves"], ["Rails", "Rails lashed along the inside"], ["Braziers", "Braziers at the gate"], ["Finished", "Stakes and lime gone; the braziers lit"]],
  };
  const stagesOf = () => STAGES[ST.preset];
  function levelFor(i) {
    const s = ST.stage;
    if (ST.preset === "palisade") return s >= 5 ? 3 : s >= 3 ? 2 : s >= 2 ? (i < L.N / 2 ? 2 : 1) : s >= 1 ? 1 : 0;
    return s >= 6 ? 4 : s >= 3 ? 3 : s >= 2 ? 2 : s >= 1 ? 1 : 0;
  }
  function applyStage() { ST.lvl = new Map(); ST.marked = new Map(); ST.lvlPreset = ST.preset; L.cells.forEach((c, i) => ST.lvl.set(K(...c), levelFor(i))); }
  const lvlOf = i => ST.lvl.get(K(...L.cells[i])) || 0;
  // a line edit mid-build: runs still on the line keep what is built, new cells are ghosts,
  // built runs off the line are marked to come down (building-planner design 16)
  function relayout(change) {
    const before = L ? { cells: L.cells.slice(), kind: L.kind.slice() } : null, wasPreset = ST.lvlPreset || ST.preset;
    change(); trace();
    if (!before || ST.stage === 0) { applyStage(); return; }
    const keep = new Map();
    for (const c of L.cells) { const k = K(...c); if (ST.lvl.has(k) && wasPreset === ST.preset) keep.set(k, ST.lvl.get(k)); else keep.set(k, 0); }
    before.cells.forEach((c, i) => { const k = K(...c), v = ST.lvl.get(k) || 0; if (v > 0 && (!L.idx.has(k) || wasPreset !== ST.preset)) ST.marked.set(k, { lvl: v, preset: wasPreset, kind: before.kind[i] }); });
    ST.lvl = keep; ST.lvlPreset = ST.preset;
  }
  const H = () => PRESETS[ST.preset].walk;
  const baseOf = i => groundH(...L.cells[i]);
  const builtTop = (i, lvl = lvlOf(i), preset = ST.preset) => { const b = baseOf(i), h = PRESETS[preset].walk; return [b, b + 1, b + Math.ceil(h / 2), b + h, b + h][lvl]; };
  const gateBuilt = () => ST.stage >= 4 && L.gate && lvlOf(L.gate[0]) >= (ST.preset === "palisade" ? 2 : 3);
  const towerBuilt = i => ST.stage >= 5 && lvlOf(i) >= 3;
  const finished = () => ST.stage >= 7;
  const SPRING = 3.0, CROWN = 4.2;

  // ================================================================= geometry helpers of this tab
  // A vertical strip on an edge between lo(x, z) and hi(x, z), cut along it.
  function edgeStrip2(D, m, A, B, lo, hi, n, segs = 10) {
    for (let s = 0; s < segs; s++) {
      const P = t => [A[0] + (B[0] - A[0]) * t, A[1] + (B[1] - A[1]) * t], p0 = P(s / segs), p1 = P((s + 1) / segs);
      const l0 = lo(...p0), l1 = lo(...p1), h0 = hi(...p0), h1 = hi(...p1); if (h0 - l0 < 1e-3 && h1 - l1 < 1e-3) continue;
      D.gs.g(m).face([[p0[0], l0, p0[1]], [p1[0], l1, p1[1]], [p1[0], h1, p1[1]], [p0[0], h0, p0[1]]], n);
    }
  }
  // spans of [lo, hi] not covered by the fills
  function open(lo, hi, fills) {
    let spans = [[lo, hi]];
    for (const [a, b] of fills) { const nx = []; for (const [s, e] of spans) { if (b <= s || a >= e) { nx.push([s, e]); continue; } if (a > s) nx.push([s, a]); if (b < e) nx.push([b, e]); } spans = nx; }
    return spans.filter(([s, e]) => e - s > 1e-3);
  }
  // what stands in a neighbour cell, for the sides of a column beside it
  function fillOf(q, r, ghost) {
    const k = K(q, r), i = L.idx.get(k), g = hexDist(q, r) <= WR ? groundH(q, r) : -20;
    if (i === undefined || ghost) return [[-99, g]];
    const kd = L.kind[i];
    if (ST.preset === "palisade") return [[-99, g]];
    if (kd === "gate") return gateBuilt() ? [[-99, g], [baseOf(i) + SPRING, baseOf(i) + H()]] : [[-99, g]];
    if (kd === "tower") return towerBuilt(i) ? [[-99, baseOf(i) + PRESETS[ST.preset].tower]] : [[-99, g]];
    return [[-99, builtTop(i)]];
  }
  // a hex column from lo to hi, its sides where its neighbours leave them open, its top
  function column(D, m, q, r, lo, hi, top, ghost) {
    if (hi - lo < 1e-3) return;
    for (let d = 0; d < 6; d++) {
      const [q2, r2] = nbr(q, r, d), A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d);
      for (const [a, b] of open(lo, hi, fillOf(q2, r2, ghost))) D.gs.g(m).face([[A[0], a, A[1]], [B[0], a, B[1]], [B[0], b, B[1]], [A[0], b, A[1]]], [nx, 0, nz]);
    }
    if (top) D.gs.g(top).face(hexPts(q, r).map(p => [p[0], hi, p[1]]), [0, 1, 0]);
  }
  // The parapet on an outward edge: one form, a low breastwork with the merlons rising out of it
  // on bevelled shoulders, at the world's spacing (two to an edge at 0.19 and 0.81, 0.62 m wide,
  // 1.2 m over the walk, 0.5 m deep).
  function parapet(D, m, A, B, nx, nz, y0) {
    const Lg = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / Lg, tz = (B[1] - A[1]) / Lg, T = 0.5, h0 = 0.42, h1 = 1.2, w = 0.62, bv = 0.12;
    const pts = [[0, h0]]; for (const c of [0.19, 0.81]) { const s = c * Lg; pts.push([s - w / 2 - bv, h0], [s - w / 2, h1], [s + w / 2, h1], [s + w / 2 + bv, h0]); } pts.push([Lg, h0]);
    const P = (s, dep, h) => [A[0] + tx * s - nx * dep, y0 + h, A[1] + tz * s - nz * dep];
    for (let i = 0; i + 1 < pts.length; i++) {
      const [s0, a] = pts[i], [s1, b] = pts[i + 1]; if (s1 - s0 < 1e-4) continue;
      D.gs.g(m).face([P(s0, 0, 0), P(s1, 0, 0), P(s1, 0, b), P(s0, 0, a)], [nx, 0, nz]);
      D.gs.g(m).face([P(s0, T, 0), P(s1, T, 0), P(s1, T, b), P(s0, T, a)], [-nx, 0, -nz]);
      D.gs.g(m).face([P(s0, 0, a), P(s1, 0, b), P(s1, T, b), P(s0, T, a)], [0, 1, 0]);
    }
    D.gs.g(m).face([P(0, 0, 0), P(0, T, 0), P(0, T, h0), P(0, 0, h0)], [-tx, 0, -tz]);
    D.gs.g(m).face([P(Lg, 0, 0), P(Lg, T, 0), P(Lg, T, h0), P(Lg, 0, h0)], [tx, 0, tz]);
  }
  // A palisade log: one round form, its bark smooth across the round, sharpened at the top, its
  // foot sunk in the bank. Seeded lean and height (the game scatters three baked logs this way).
  function log(D, x, z, y0, y1, r, lx, lz, n = 8) {
    const tip = 0.42, rings = [[y0 - 0.3, r * 1.04, 0], [y1 - tip, r, 1], [y1, 0.025, 2]];
    const P = (k, a) => { const [y, rr, j] = rings[k], f = (y - y0) / (y1 - y0); return [x + lx * f + rr * Math.cos(a), y, z + lz * f + rr * Math.sin(a)]; };
    for (let i = 0; i < n; i++) {
      const a0 = i * 2 * Math.PI / n, a1 = (i + 1) * 2 * Math.PI / n, N0 = [Math.cos(a0), 0, Math.sin(a0)], N1 = [Math.cos(a1), 0, Math.sin(a1)];
      const u0 = i / n * 0.6, u1 = (i + 1) / n * 0.6;
      D.mg.tri("bark", P(0, a0), P(0, a1), P(1, a1), N0, N1, N1, [u0, y0 - 0.3], [u1, y0 - 0.3], [u1, y1 - tip]);
      D.mg.tri("bark", P(0, a0), P(1, a1), P(1, a0), N0, N1, N0, [u0, y0 - 0.3], [u1, y1 - tip], [u0, y1 - tip]);
      const T0 = [Math.cos(a0) * 0.9, 0.45, Math.sin(a0) * 0.9], T1 = [Math.cos(a1) * 0.9, 0.45, Math.sin(a1) * 0.9];
      D.mg.tri("timber", P(1, a0), P(1, a1), P(2, (a0 + a1) / 2), T0, T1, [0, 1, 0], [u0 * 2, 0], [u1 * 2, 0], [(u0 + u1), 0.4]);
    }
  }

  // ================================================================= the scene
  const MARKMAT = new THREE.MeshBasicMaterial({ color: 0xf4c9b8, transparent: true, opacity: 0.42, depthWrite: false, side: THREE.DoubleSide });
  const REDMAT = new THREE.MeshBasicMaterial({ color: 0xff6b57, transparent: true, opacity: 0.32, depthWrite: false, side: THREE.DoubleSide });
  function flushAs(D, parent, mat) { for (const [, g] of Object.entries(D.gs.G)) { const m = new THREE.Mesh(g.build(2), mat); m.renderOrder = 2; parent.add(m); } D.mg.meshes(parent, () => mat); }
  let C3 = null, dirty = true;
  function buildGround(D) {
    for (let q = -WR; q <= WR; q++) for (let r = -WR; r <= WR; r++) {
      if (hexDist(q, r) > WR) continue;
      const k = K(q, r), x = hx(q, r), z = hz(q, r), h = groundH(q, r), pts = hexPts(q, r);
      const li = L.idx.get(k), gate = li !== undefined && L.kind[li] === "gate";
      const path = isRoad(q, r) || PLAZA.has(k) || gate;
      if (!HOUSESET.has(k) && !(q === WELL[0] && r === WELL[1])) D.gs.g(path ? "a:path" : "a:grass").face(pts.map(p => [p[0], h, p[1]]), [0, 1, 0], PBD.cellUV(x, z));
      for (let d = 0; d < 6 && !HOUSESET.has(k); d++) {
        const [q2, r2] = nbr(q, r, d), h2 = hexDist(q2, r2) <= WR ? groundH(q2, r2) : h - 4; if (h2 >= h) continue;
        const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d);
        for (let y = h; y > h2 + 1e-3; y -= 1) D.gs.g(!path && y === h ? "a:grassside" : "a:dirt").face([[A[0], y - 1, A[1]], [B[0], y - 1, B[1]], [B[0], y, B[1]], [A[0], y, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, y));
      }
      if (TREES.has(k)) PBD.tree(D.gs, pts, x, z, h, (q * 31 + r * 17) >>> 0, "a:bark", "a:leaves");
    }
  }
  function buildHouses(parent, lights) {
    const OFF = 20, par = PBD.par, toOff = (q, r) => [q + (r - par(r)) / 2 + OFF, r + OFF];
    const tpl = { grid: { columns: 40, rows: 40 }, ground: [], lamps: [], buildings: HOUSES.map(h => ({ name: h.name, kit: h.kit, cells: h.cells.map(c => toOff(...c)), base: groundH(...h.cells[0]), storeys: h.storeys, doors: h.doors.map(([q, r, d, s]) => [...toOff(q, r), d, s]), windows: h.windows.map(([q, r, d, s]) => [...toOff(q, r), d, s]), roof: h.roof, chimney: h.chimney ? toOff(...h.chimney) : null })) };
    for (const h of HOUSES) for (const c of h.cells) tpl.ground.push({ c: toOff(...c)[0], r: toOff(...c)[1], h: groundH(...c), top: "flag" });
    const T = PBD.buildTown(tpl, { ox: W * OFF, oz: ROW * OFF });
    PBD.addMeshes(T.GS, parent);
    for (const p of T.panes) {
      const m = new THREE.Mesh(new THREE.PlaneGeometry(p.w, p.h), ST.night && p.lit ? new THREE.MeshBasicMaterial({ color: new THREE.Color(0xe0a050).multiplyScalar(p.b), side: THREE.DoubleSide }) : PANE.dark);
      m.position.set(p.x, p.y, p.z); m.rotation.y = Math.atan2(p.nx, p.nz); parent.add(m);
      if (p.lit) lights.push({ x: p.x + p.nx * 0.7, y: p.y, z: p.z + p.nz * 0.7, c: lin(0xffb860), p: 0.9 * p.b, R: 6.5 });
    }
    for (const d of T.doors) { const [x, y, z] = d.lamp; const m = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.11, 0.26, 6), LAMPMAT); m.position.set(x, y, z); parent.add(m); lights.push({ x, y, z, c: lin(0xffc878), p: 1.25, R: 7.5 }); }
  }
  function buildWell(parent, lights) {
    const [q, r] = WELL, x = hx(q, r), z = hz(q, r), g = groundH(q, r), D = target(false);
    const sh = new THREE.Shape(hexPts(q, r).map(p => new THREE.Vector2(p[0] - x, -(p[1] - z)))); const hole = new THREE.Path(); hole.absarc(0, 0, 0.88, 0, Math.PI * 2, true); sh.holes.push(hole);
    const tg = new THREE.ShapeGeometry(sh, 24); const tu = tg.attributes.uv, tp = tg.attributes.position; for (let i = 0; i < tp.count; i++) tu.setXY(i, tp.getX(i) / (1.7 * R) + 0.5, -tp.getY(i) / (1.7 * R) + 0.5);
    const top = new THREE.Mesh(tg, PBD.mat("a:path")); top.rotation.x = -Math.PI / 2; top.position.set(x, g, z); top.receiveShadow = true; parent.add(top);
    const lathe = (pts, mat, rep, seg = 24) => { mat = sideMatOf(mat); const geo = new THREE.LatheGeometry(pts.map(([a, b]) => new THREE.Vector2(a, b)), seg); const u = geo.attributes.uv; let len = 0; for (let i = 1; i < pts.length; i++) len += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]); const circ = 2 * Math.PI * Math.max(...pts.map(p => p[0])); for (let i = 0; i < u.count; i++) u.setXY(i, u.getX(i) * circ / rep, u.getY(i) * len / rep); const m = new THREE.Mesh(geo, mat); m.position.set(x, 0, z); m.castShadow = true; m.receiveShadow = true; parent.add(m); return m; };
    // the shaft, well_depth (4) layers down and lined, water at its foot
    lathe([[0.86, g], [0.86, g - 4]], "fieldstone", 2);
    const wat = new THREE.Mesh(new THREE.CircleGeometry(0.87, 20), WATERMAT); wat.rotation.x = -Math.PI / 2; wat.position.set(x, g - 3.2, z); parent.add(wat);
    // the parapet ring with a rounded coping, one form
    const pr = [[1.18, g - 0.02], [1.18, g + 0.8]]; for (let i = 1; i < 8; i++) { const a = Math.PI * i / 8; pr.push([1.02 + 0.16 * Math.cos(a), g + 0.8 + 0.14 * Math.sin(a)]); } pr.push([0.86, g + 0.8], [0.86, g - 0.02]);
    lathe(pr, "fieldstone", 2, 32);
    // posts, the windlass, its rope and bucket (baked models in the game)
    const ax = 0.94;
    for (const sx of [-1, 1]) post(D, "timber", x + sx * ax, z, g + 0.8, g + 2.55, 0.09, 0.075, 6, 0.3);
    const axle = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 2 * ax + 0.2, 10), sideMatOf("timber")); axle.rotation.z = Math.PI / 2; axle.position.set(x, g + 1.75, z); axle.castShadow = true; parent.add(axle);
    const coil = new THREE.Mesh(new THREE.CylinderGeometry(0.15, 0.15, 0.6, 12), sideMatOf("bark")); coil.rotation.z = Math.PI / 2; coil.position.set(x, g + 1.75, z); parent.add(coil);
    const rope = new THREE.Mesh(new THREE.CylinderGeometry(0.018, 0.018, 0.7, 5), sideMatOf("bark")); rope.position.set(x, g + 1.3, z + 0.15); parent.add(rope);
    lathe([[0.15, 0], [0.18, 0.02], [0.21, 0.34], [0.19, 0.34], [0.165, 0.04], [0, 0.04]].map(([a, b]) => [a, b + g + 0.62]), "boards", 1, 12).position.set(x, 0, z + 0.15);
    if (ST.wellHouse) {
      // the well house: a shingle roof on four posts
      const rh = 3.15, eave = 2.5, px = 1.25, pz = 1.1;
      for (const sx of [-1, 1]) for (const sz of [-1, 1]) post(D, "timber", x + sx * px, z + sz * pz, g, g + eave + 0.05, 0.1, 0.085, 6, 0.3);
      for (const sz of [-1, 1]) obox(D, "timber", [x, g + eave - 0.06, z + sz * pz], [1, 0, 0], [0, 1, 0], [0, 0, 1], 2 * px + 0.3, 0.14, 0.14);
      for (const sz of [-1, 1]) { const pa = [x - px - 0.45, g + eave, z + sz * (pz + 0.4)], pb = [x + px + 0.45, g + eave, z + sz * (pz + 0.4)], pc = [x + px + 0.45, g + rh, z], pd = [x - px - 0.45, g + rh, z]; D.gs.g("shingle").face([pa, pb, pc, pd], [0, 1, sz * 0.6], p => [p[0] / 2, Math.hypot(p[1] - g - eave, p[2] - z - sz * (pz + 0.4)) / 2]); D.gs.g("plank").face([pa, pb, pc, pd], [0, -1, -sz * 0.2]); }
      obox(D, "timber", [x, g + rh - 0.02, z], [1, 0, 0], [0, 1, 0], [0, 0, 1], 2 * px + 1.0, 0.12, 0.16);
      for (const sx of [-1, 1]) D.gs.g("plank").face([[x + sx * (px + 0.02), g + eave, z - pz - 0.1], [x + sx * (px + 0.02), g + eave, z + pz + 0.1], [x + sx * (px + 0.02), g + rh - 0.05, z]], [sx, 0, 0]);
    }
    // its lamp
    PBD.lampPost(D.gs, x - 1.6, g, z + 1.2); const head = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.32, 6), LAMPMAT); head.position.set(x - 1.15, g + 2.26, z + 1.2); parent.add(head);
    lights.push({ x: x - 1.15, y: g + 2.25, z: z + 1.2, c: lin(0xffc878), p: 1.4, R: 8.5 });
    for (const [q2, r2] of STREETLAMPS) { const lx = hx(q2, r2) + 0.6, lz = hz(q2, r2), ly = groundH(q2, r2); PBD.lampPost(D.gs, lx, ly, lz); const h2 = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.32, 6), LAMPMAT); h2.position.set(lx + 0.45, ly + 2.26, lz); parent.add(h2); lights.push({ x: lx + 0.45, y: ly + 2.25, z: lz, c: lin(0xffc878), p: 1.3, R: 8 }); }
    flush(D, parent);
  }

  // ---- the wall ---------------------------------------------------------------------------------
  function gateFrame() {
    const [a, b] = L.gate, A = L.cells[a], B = L.cells[b];
    const mx = (hx(...A) + hx(...B)) / 2, mz = (hz(...A) + hz(...B)) / 2, ul = Math.hypot(hx(...B) - hx(...A), hz(...B) - hz(...A));
    const u = [(hx(...B) - hx(...A)) / ul, (hz(...B) - hz(...A)) / ul];
    // outward: toward the side the gate cells' outward edges face
    const d0 = L.out[a][0] !== undefined ? L.out[a][0] : 1, dv = dvec(d0); let v = [-u[1], u[0]]; if (v[0] * dv[0] + v[1] * dv[1] < 0) v = [-v[0], -v[1]];
    return { mx, mz, u, v, base: baseOf(a) };
  }
  const soffitAt = (G, x, z) => { const s = (x - G.mx) * G.u[0] + (z - G.mz) * G.u[1], t = clamp(Math.abs(s) / W, 0, 1); return G.base + SPRING + (CROWN - SPRING) * Math.sqrt(Math.max(0, 1 - t * t)); };
  function stoneRun(B, Gh, i, parent) {
    const [q, r] = L.cells[i], base = baseOf(i), T = base + H(), lv = lvlOf(i), yb = builtTop(i);
    column(B, "rubble", q, r, base, yb, lv >= 4 ? "flag" : "rubble", false);
    if (yb < T) column(Gh, "ghost", q, r, yb, T, "ghost", true);
    for (const d of L.out[i]) { const A = corner(q, r, d), Bc = corner(q, r, d + 1), [nx, nz] = dvec(d); parapet(lv >= 4 ? B : Gh, lv >= 4 ? "rubble" : "ghost", A, Bc, nx, nz, T); }
    // a step in the walk: three treads cut into the lower run's edge
    if (lv >= 4) for (let d = 0; d < 6; d++) {
      const [q2, r2] = nbr(q, r, d), j = L.idx.get(K(q2, r2)); if (j === undefined || L.kind[j] !== "run") continue;
      const T2 = baseOf(j) + H(); if (T2 !== T + 1) continue;
      const A = corner(q, r, d), Bc = corner(q, r, d + 1), [nx, nz] = dvec(d);
      for (let s = 1; s <= 2; s++) { const dep = (3 - s) * 0.42; B.gs.prism("flag", "stone", [A, Bc, [Bc[0] - nx * dep, Bc[1] - nz * dep], [A[0] - nx * dep, A[1] - nz * dep]], T, T + s / 3); }
    }
  }
  function stoneGate(B, Gh, parent, lights) {
    const G = gateFrame(), built = gateBuilt(), T = G.base + H();
    for (const i of L.gate) {
      const [q, r] = L.cells[i], D = built ? B : Gh, m = built ? "stone" : "ghost";
      if (built) {
        hexSurface(B, "stone", q, r, (x, z) => soffitAt(G, x, z), (x, z) => { const s = (x - G.mx) * G.u[0] + (z - G.mz) * G.u[1], t = clamp(Math.abs(s) / W, 0, 0.97), dy = -(CROWN - SPRING) * t / Math.sqrt(1 - t * t) / W * Math.sign(s); const l = Math.hypot(dy, 1); return [dy * G.u[0] / l, -1 / l, dy * G.u[1] / l]; }, (x, y, z) => [(x * G.v[0] + z * G.v[1]) / 2, ((x - G.mx) * G.u[0] + (z - G.mz) * G.u[1]) / 2]);
        for (const d of [...L.out[i], ...L.inn[i]]) { const A = corner(q, r, d), Bc = corner(q, r, d + 1), [nx, nz] = dvec(d); edgeStrip2(B, "rubble", A, Bc, (x, z) => soffitAt(G, x, z), () => T, [nx, 0, nz]); }
        B.gs.g(lvlOf(i) >= 4 ? "flag" : "rubble").face(hexPts(q, r).map(p => [p[0], T, p[1]]), [0, 1, 0]);
      } else column(Gh, "ghost", q, r, G.base + SPRING, T, "ghost", true);
      for (const d of L.out[i]) { const A = corner(q, r, d), Bc = corner(q, r, d + 1), [nx, nz] = dvec(d); const lv = lvlOf(i) >= 4 && built; parapet(lv ? B : Gh, lv ? "rubble" : "ghost", A, Bc, nx, nz, T); }
      void D; void m;
    }
    gateDoors(built ? B : Gh, G, built ? "plank" : "ghost", ST.doors ? 1.35 : 0, T);
    if (finished()) for (const sg of [-1, 1]) {
      // a lantern on a bracket each side of the opening, on the outer face
      const bx = G.mx + G.u[0] * sg * (W + 0.55) + G.v[0] * (R / 2 + 0.1), bz = G.mz + G.u[1] * sg * (W + 0.55) + G.v[1] * (R / 2 + 0.1), y = G.base + 3.1;
      obox(B, "iron", [bx + G.v[0] * 0.2, y + 0.38, bz + G.v[1] * 0.2], [G.v[0], 0, G.v[1]], [0, 1, 0], [-G.v[1], 0, G.v[0]], 0.42, 0.05, 0.05);
      const lt = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.13, 0.3, 6), LAMPMAT); lt.position.set(bx + G.v[0] * 0.4, y + 0.18, bz + G.v[1] * 0.4); parent.add(lt);
      const cap = new THREE.Mesh(new THREE.ConeGeometry(0.16, 0.14, 6), sideMatOf("iron")); cap.position.set(bx + G.v[0] * 0.4, y + 0.4, bz + G.v[1] * 0.4); parent.add(cap);
      lights.push({ x: bx + G.v[0] * 0.6, y: y + 0.2, z: bz + G.v[1] * 0.6, c: lin(0xffc070), p: 1.6, R: 10 });
    }
  }
  // Two leaves hung on the outer face, shaped to the arch (planks; their iron bands go in the
  // game's door texture), swung in about their hinges.
  function gateDoors(D, G, m, ang, T) {
    void T;
    const dep = 0.12, hingeV = R / 2 - 0.02, segs = 8;
    for (const sg of [-1, 1]) {
      const hx2 = G.mx + G.u[0] * sg * W + G.v[0] * hingeV, hz2 = G.mz + G.u[1] * sg * W + G.v[1] * hingeV;
      const al = [-G.u[0] * sg, -G.u[1] * sg], inw = [-G.v[0], -G.v[1]], ca = Math.cos(ang), sa = Math.sin(ang);
      const dir = [al[0] * ca + inw[0] * sa, al[1] * ca + inw[1] * sa], nrm = [-al[0] * sa + inw[0] * ca, -al[1] * sa + inw[1] * ca];
      const P = (s, dd, y) => [hx2 + dir[0] * s + nrm[0] * dd, y, hz2 + dir[1] * s + nrm[1] * dd];
      const top = s => G.base + SPRING + (CROWN - SPRING) * Math.sqrt(Math.max(0, 1 - ((W - s) / W) ** 2)) - 0.05, y0 = G.base + 0.02, len = W - 0.03;
      for (let k = 0; k < segs; k++) {
        const s0 = len * k / segs, s1 = len * (k + 1) / segs, t0 = top(s0), t1 = top(s1);
        D.gs.g(m).face([P(s0, 0, y0), P(s1, 0, y0), P(s1, 0, t1), P(s0, 0, t0)], [-nrm[0], 0, -nrm[1]], p => [((p[0] - hx2) * dir[0] + (p[2] - hz2) * dir[1]) / 1.2, p[1] / 2]);
        D.gs.g(m).face([P(s0, dep, y0), P(s1, dep, y0), P(s1, dep, t1), P(s0, dep, t0)], [nrm[0], 0, nrm[1]], p => [((p[0] - hx2) * dir[0] + (p[2] - hz2) * dir[1]) / 1.2, p[1] / 2]);
        D.gs.g(m).face([P(s0, 0, t0), P(s1, 0, t1), P(s1, dep, t1), P(s0, dep, t0)], [0, 1, 0]);
      }
      D.gs.g(m).face([P(len, 0, y0), P(len, dep, y0), P(len, dep, top(len)), P(len, 0, top(len))], [dir[0], 0, dir[1]]);
    }
  }
  function tower(B, Gh, i, lights) {
    const [q, r] = L.cells[i], base = baseOf(i), top = base + PRESETS[ST.preset].tower, T = base + H(), built = towerBuilt(i), D = built ? B : Gh, m = built ? "stone" : "ghost";
    column(D, m, q, r, base, top, built ? "flag" : "ghost", !built);
    // a slate cone over an eave a little proud of the walls
    const x = hx(q, r), z = hz(q, r), apex = [x, top + 3.1, z], ring = []; for (let k = 0; k < 6; k++) { const a = (60 * k - 30) * Math.PI / 180; ring.push([x + (R + 0.38) * Math.cos(a), top - 0.3, z + (R + 0.38) * Math.sin(a)]); }
    for (let k = 0; k < 6; k++) { const a = ring[k], b = ring[(k + 1) % 6]; D.gs.g(built ? "slate" : "ghost").face([a, b, apex], [(a[0] + b[0]) / 2 - x, 0.6, (a[2] + b[2]) / 2 - z], p => [((p[0] - x) * Math.cos(k) + (p[2] - z) * Math.sin(k)) / 2, p[1] / 2]); D.gs.g(built ? "plank" : "ghost").face([a, b, [x, top - 0.3, z]], [0, -1, 0]); }
    if (!built) return;
    for (let d = 0; d < 6; d++) {
      const [q2, r2] = nbr(q, r, d), j = L.idx.get(K(q2, r2)), A = corner(q, r, d), Bc = corner(q, r, d + 1), [nx, nz] = dvec(d);
      const mx = (A[0] + Bc[0]) / 2 + nx * 0.025, mz = (A[1] + Bc[1]) / 2 + nz * 0.025, tx = (Bc[0] - A[0]) / R, tz = (Bc[1] - A[1]) / R;
      const door = y => B.gs.g("door").face([[mx - tx * 0.5, y, mz - tz * 0.5], [mx + tx * 0.5, y, mz + tz * 0.5], [mx + tx * 0.5, y + 2.1, mz + tz * 0.5], [mx - tx * 0.5, y + 2.1, mz - tz * 0.5]], [nx, 0, nz], p => [((p[0] - mx) * tx + (p[2] - mz) * tz) + 0.5, (p[1] - y) / 2.1]);
      if (j !== undefined && L.kind[j] === "run") door(baseOf(j) + H());
      else if (L.inn[i].includes(d) && L.inn[i][0] === d) door(base + (groundH(q2, r2) - base));
      else if (L.out[i].includes(d)) {
        // an arrow slit, lit from inside at night
        const sl = new THREE.Mesh(new THREE.PlaneGeometry(0.16, 0.95), ST.night ? new THREE.MeshBasicMaterial({ color: 0xd89048 }) : PANE.dark); sl.position.set(mx + nx * 0.005, base + 5.4, mz + nz * 0.005); sl.rotation.y = Math.atan2(nx, nz); C3.world.add(sl);
        lights.push({ x: mx + nx * 0.5, y: base + 5.4, z: mz + nz * 0.5, c: lin(0xffa860), p: 0.55, R: 4.5 });
      }
    }
  }
  function palisade(B, Gh, parent, lights) {
    const N = L.N, segs = L.closed ? N : N - 1, G = L.gate ? gateFrame() : null, Y = (x, z) => { const [q, r] = cubeRound(x / W - (z / ROW) / 2, z / ROW); return groundH(q, r); };
    const inGate = (x, z) => G && Math.abs((x - G.mx) * G.u[0] + (z - G.mz) * G.u[1]) < W - 0.2 && Math.abs((x - G.mx) * G.v[0] + (z - G.mz) * G.v[1]) < R;
    let li = 0;
    for (let i = 0; i < segs; i++) {
      const j = (i + 1) % N, a = L.cells[i], b = L.cells[j], ax = hx(...a), az = hz(...a), bx = hx(...b), bz = hz(...b), len = Math.hypot(bx - ax, bz - az), tx = (bx - ax) / len, tz = (bz - az) / len;
      // which side is in: the town side of this segment
      const oi = L.out[i][0], ov = oi !== undefined ? dvec(oi) : [0, 1]; let nIn = [-tz, tx]; if (nIn[0] * ov[0] + nIn[1] * ov[1] > 0) nIn = [tz, -tx];
      const lvA = lvlOf(i), lvB = lvlOf(j), lvMin = Math.min(lvA, lvB);
      // the bank: one earth form along the line
      const bankD = lvMin >= 1 ? B : Gh, bm = lvMin >= 1 ? "a:dirt" : "ghost";
      run(bankD, bm, [[ax, az], [(ax + bx) / 2, (az + bz) / 2], [bx, bz]], [[-tz, tx], [-tz, tx]], (x, z) => Y(x, z) - 0.02, [[-0.75, 0], [-0.32, 0.4], [0.32, 0.4], [0.75, 0]], 0);
      // the logs, every 0.3 m, a seeded lean and height
      const n = Math.round(len / 0.3);
      for (let k = 0; k < n; k++) {
        const t = (k + 0.5) / n, x = ax + (bx - ax) * t, z = az + (bz - az) * t; if (inGate(x, z)) continue;
        const own = t < 0.5 ? i : j, lv = lvlOf(own), hh = PBD.hash2(li * 13 + 5, li * 7 + 1); li++;
        const y = Y(x, z) + 0.38, top = y + PRESETS.palisade.logs + (hh - 0.5) * 0.5, rr = 0.15 + 0.03 * PBD.hash2(li, 3);
        log(lv >= 2 ? B : Gh, x, z, y, top, rr, (PBD.hash2(li, 9) - 0.5) * 0.08, (PBD.hash2(li, 17) - 0.5) * 0.08);
      }
      // rails lashed along the inside
      const rl = lvMin >= 3 ? B : Gh, rm = lvMin >= 3 ? "timber" : "ghost", y0 = Math.max(Y(ax, az), Y(bx, bz)) + 0.38;
      for (const yy of [1.0, 2.5]) { const sx = (ax + bx) / 2 + nIn[0] * 0.27, sz = (az + bz) / 2 + nIn[1] * 0.27; if (inGate(sx, sz)) continue; obox(rl, rm, [sx, y0 + yy, sz], [tx, 0, tz], [0, 1, 0], [nIn[0], 0, nIn[1]], len + 0.1, 0.16, 0.14); }
    }
    if (!G) return;
    // the gate: two tall posts, a lintel, two leaves of logs
    const built = gateBuilt(), D = built ? B : Gh, base = G.base + 0.38;
    for (const sg of [-1, 1]) log(D, G.mx + G.u[0] * sg * W, G.mz + G.u[1] * sg * W, base - 0.1, base + 4.9, 0.24, 0, 0);
    obox(D, built ? "bark" : "ghost", [G.mx, base + 3.75, G.mz], [G.u[0], 0, G.u[1]], [0, 1, 0], [G.v[0], 0, G.v[1]], 2 * W + 0.7, 0.3, 0.3);
    const ang = ST.doors ? 1.35 : 0;
    for (const sg of [-1, 1]) {
      const hx2 = G.mx + G.u[0] * sg * (W - 0.3), hz2 = G.mz + G.u[1] * sg * (W - 0.3), al = [-G.u[0] * sg, -G.u[1] * sg], inw = [-G.v[0], -G.v[1]], ca = Math.cos(ang), sa = Math.sin(ang);
      const dir = [al[0] * ca + inw[0] * sa, al[1] * ca + inw[1] * sa];
      for (let k = 0; k < 9; k++) { const s = 0.15 + k * 0.3; log(D, hx2 + dir[0] * s, hz2 + dir[1] * s, base, base + 3.1 + 0.12 * Math.sin(k * 1.7), 0.14, 0, 0, 7); }
      for (const yy of [0.7, 2.3]) obox(D, built ? "timber" : "ghost", [hx2 + dir[0] * 1.35 - G.v[0] * 0.2 * ca + al[0] * 0 , base + yy, hz2 + dir[1] * 1.35 - G.v[1] * 0.2 * ca], [dir[0], 0, dir[1]], [0, 1, 0], [-dir[1], 0, dir[0]], 2.7, 0.14, 0.1);
    }
    if (ST.stage >= 6) for (const sg of [-1, 1]) brazier(B, parent, lights, G.mx + G.u[0] * sg * (W + 0.9) - G.v[0] * 2.2, G.base, G.mz + G.u[1] * sg * (W + 0.9) - G.v[1] * 2.2);
  }
  // A straight stone flight up the inner face beside the gate (the stone wall without towers).
  function wallStairs(B, Gh) {
    const G = gateFrame(), built = ST.stage >= 5 && lvlOf(L.gate[0]) >= 3, D = built ? B : Gh, T = G.base + H(), n = Math.round(H() / 0.25), run2 = n * 0.3;
    for (const sg of [-1, 1]) {
      const s0 = W + 0.25, back = R / 2 - 0.05;
      for (let k = 0; k < n; k++) {
        const a = s0 + run2 - (k + 1) * 0.3, b = a + 0.3, pt = (s, dv) => [G.mx + G.u[0] * sg * s - G.v[0] * dv, G.mz + G.u[1] * sg * s - G.v[1] * dv];
        D.gs.prism(built ? "flag" : "ghost", built ? "stone" : "ghost", [pt(a, back), pt(b, back), pt(b, back + 1.3), pt(a, back + 1.3)], G.base, G.base + (k + 1) * (T - G.base) / n);
      }
    }
  }
  function buildWall(parent, lights) {
    const B = target(false), Gh = target(true), Rd = target(false), Mk = target(false);
    if (ST.preset === "palisade") palisade(B, Gh, parent, lights);
    else {
      for (let i = 0; i < L.N; i++) { const kd = L.kind[i]; if (kd === "run") stoneRun(B, Gh, i, parent); else if (kd === "tower") tower(B, Gh, i, lights); }
      if (L.gate) stoneGate(B, Gh, parent, lights);
      if (L.gate && ST.preset === "stone") wallStairs(B, Gh);
      // braziers on the walk, once it is finished: halfway along each side
      if (finished()) { const step = Math.max(4, Math.round(L.N / 6)); for (let i = Math.round(step / 2); i < L.N; i += step) { if (L.kind[i] !== "run") continue; const [q, r] = L.cells[i]; brazier(B, parent, lights, hx(q, r), baseOf(i) + H(), hz(q, r)); } }
    }
    // cells in the way, red
    L.cells.forEach(([q, r], i) => { if (L.clash[i]) Rd.gs.prism("x", "x", hexPts(q, r), groundH(q, r), groundH(q, r) + 2); });
    // marked runs: built, off the line now, to come down
    for (const [k, mk] of ST.marked) {
      const [q, r] = unK(k), g = groundH(q, r);
      if (mk.preset === "palisade") { for (let t = 0; t < 6; t++) log(Mk, hx(q, r) + (t - 2.5) * 0.3, hz(q, r), g + 0.38, g + 3.9, 0.15, 0, 0); }
      else { const h = PRESETS[mk.preset].walk, top = [g, g + 1, g + Math.ceil(h / 2), g + h, g + h][mk.lvl]; Mk.gs.prism("x", "x", hexPts(q, r), g, top); }
    }
    // stakes and lime while it is a site
    if (!finished()) {
      const cen = [0, 0];
      for (const s of ST.stakes) {
        const x = hx(...s), z = hz(...s), l = Math.hypot(x - cen[0], z - cen[1]) || 1, ox = x - (x - cen[0]) / l * 1.9, oz = z - (z - cen[1]) / l * 1.9, g = groundH(...cubeRound(ox / W - (oz / ROW) / 2, oz / ROW));
        post(B, "timber", ox, oz, g - 0.25, g + 1.05, 0.06, 0.035, 6, 0.4); B.gs.box("cloth", ox + 0.06, g + 0.7, oz, 0.02, 0.22, 0.17, 0.3);
      }
      const P = [], U = []; const segs = L.closed ? L.N : L.N - 1;
      for (let i = 0; i < segs; i++) {
        const j = (i + 1) % L.N; if (lvlOf(i) > 0 && lvlOf(j) > 0) continue;
        const a = L.cells[i], b = L.cells[j], ax = hx(...a), az = hz(...a), bx = hx(...b), bz = hz(...b), l = Math.hypot(bx - ax, bz - az), nx = -(bz - az) / l * 0.22, nz = (bx - ax) / l * 0.22, ya = groundH(...a) + 0.015, yb = groundH(...b) + 0.015, ym = Math.max(ya, yb);
        const q = [[ax - nx, ya, az - nz], [ax + nx, ya, az + nz], [bx + nx, yb, bz + nz], [bx - nx, yb, bz - nz]]; void ym;
        for (const t of [[0, 1, 2], [0, 2, 3]]) for (const v of t) { P.push(...q[v]); U.push(v === 2 || v === 3 ? l / 1.4 : 0, v === 1 || v === 2 ? 1 : 0); }
      }
      if (P.length) { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(U, 2)); g.computeVertexNormals(); const m = new THREE.Mesh(g, LIMEMAT); m.renderOrder = 1; m.receiveShadow = true; parent.add(m); }
      // the works' brazier inside the gate
      if (L.gate && ST.preset !== "palisade") { const G = gateFrame(); brazier(B, parent, lights, G.mx - G.v[0] * 4.2 + G.u[0] * 2.6, G.base, G.mz - G.v[1] * 4.2 + G.u[1] * 2.6); }
    }
    flush(B, parent); flush(Gh, parent); flushAs(Rd, parent, REDMAT); flushAs(Mk, parent, MARKMAT);
  }

  function rebuild() {
    const { world } = C3; while (world.children.length) { const o = world.children.pop(); o.traverse(c => { if (c.geometry) c.geometry.dispose(); }); }
    C3.flames = [];
    const lights = [], G = target(false);
    buildGround(G); flush(G, world);
    buildHouses(world, lights);
    buildWell(world, lights);
    buildWall(world, lights);
    C3.lights = lights; PBD.setLights(lights);
    applyTime(); hud(); dirty = false;
  }
  function applyTime() {
    const { scene, sun, hemi, stars } = C3, c = new THREE.Color(ST.night ? 0x0e1424 : 0x9fc6e2);
    scene.background = c; scene.fog.color.copy(c);
    if (ST.night) { sun.color.set(0x8fa6d8); sun.intensity = 0.035; sun.position.set(-30, 50, 40); hemi.intensity = 0.008; hemi.color.set(0x34405a); hemi.groundColor.set(0x1a1a22); }
    else { sun.color.set(0xfff0d8); sun.intensity = 1.4; sun.position.set(40, 55, 30); hemi.intensity = 0.45; hemi.color.set(0xc8dcea); hemi.groundColor.set(0x5a5040); }
    PBD.LU.uLamp.value = ST.night ? 1.15 : 0; LAMPMAT.color.set(ST.night ? 0xffd9a0 : 0x6a655a); stars.material.opacity = ST.night ? 1 : 0;
    for (const f of C3.flames) f.visible = true;
  }

  // ================================================================= the bill, the HUD, the plan
  const GOODS = { stone: ["Stone", "game/items/stone.png"], log: ["Log", "game/items/log.png"], planks: ["Planks", "game/items/planks.png"], rope: ["Rope", "game/items/rope.png"], iron: ["Iron ingot", "game/items/iron-ingot.png"], lantern: ["Lantern", "game/items/lantern_post.png"] };
  // first guesses (building-planner design 17): a stone run 12 stone by its courses, a gate 10 planks
  // and 2 iron, a tower 30 stone and 6 planks, a stair 8 stone; a palisade 3 log a cell, rails a rope
  // every 3 cells, its gate 6 log and 2 rope
  const COURSE = [0, 3, 7, 10, 12];
  function bill() {
    const all = {}, have = {}, back = {}, add = (o, g, v) => { if (v) o[g] = (o[g] || 0) + v; };
    const pal = ST.preset === "palisade";
    let pieces = 0, done = 0;
    for (let i = 0; i < L.N; i++) {
      const lv = lvlOf(i), kd = L.kind[i];
      if (pal) { if (kd === "gate") continue; add(all, "log", 3); add(all, "rope", 1 / 3); pieces += 3; done += lv; if (lv >= 2) add(have, "log", 3); if (lv >= 3) add(have, "rope", 1 / 3); continue; }
      if (kd === "tower") { add(all, "stone", 30); add(all, "planks", 6); pieces += 2; if (towerBuilt(i)) { add(have, "stone", 30); add(have, "planks", 6); done += 2; } continue; }
      add(all, "stone", 12); pieces += 4; done += lv; add(have, "stone", COURSE[lv]);
    }
    if (L.gate) { pieces += 2; if (pal) { add(all, "log", 6); add(all, "rope", 2); if (gateBuilt()) { add(have, "log", 6); add(have, "rope", 2); done += 2; } } else { add(all, "planks", 10); add(all, "iron", 2); if (gateBuilt()) { add(have, "planks", 10); add(have, "iron", 2); done += 2; } } }
    if (!pal && ST.preset === "stone" && L.gate) { add(all, "stone", 16); pieces += 2; if (ST.stage >= 5) { add(have, "stone", 16); done += 2; } }
    const lamps = pal ? 2 : 2 + Math.floor(L.N / Math.max(4, Math.round(L.N / 6))); add(all, "lantern", lamps); pieces += lamps; if ((pal && ST.stage >= 6) || finished()) { add(have, "lantern", lamps); done += lamps; }
    for (const [, mk] of ST.marked) { if (mk.preset === "palisade") { if (mk.lvl >= 2) add(back, "log", 3); } else add(back, "stone", COURSE[mk.lvl]); }
    for (const o of [all, have, back]) for (const g in o) o[g] = Math.ceil(o[g] - 1e-6);
    return { all, have, back, pieces, done };
  }
  function hud() {
    if (!L) return;
    const b = bill(), left = b.pieces - b.done, why = refusal(), stg = stagesOf();
    const mk = ST.marked.size ? `\n${ST.marked.size} marked to come down` : "";
    $("wtop").textContent = `${PRESETS[ST.preset].name}  ${L.N} cells${L.closed ? ", closed" : ", open"}\n` + (why ? why : finished() ? "Finished" : `${left} of ${b.pieces} left`) + mk;
    $("wpill").textContent = why ? why : `${ST.stage}. ${stg[ST.stage][0]}`;
    $("wpill").classList.toggle("bad", !!why);
    const need = Object.entries(b.all).map(([g, v]) => [g, v - (b.have[g] || 0)]).filter(([, v]) => v > 0);
    $("wbom").innerHTML = finished() || why ? "" : need.map(([g, v]) => `<div class="chip"><img src="building/${GOODS[g][1]}" alt="">${v}</div>`).join("");
    $("wbill").innerHTML = Object.entries(b.all).map(([g, v]) => `<div class="row"><img src="building/${GOODS[g][1]}" alt=""><span>${GOODS[g][0]}</span><span class="n">${b.have[g] || 0} / ${v}</span><span class="have">${b.back[g] ? b.back[g] + " back" : ""}</span></div>`).join("");
    $("wstages").innerHTML = stg.map(([l], i) => `<button class="btn" data-s="${i}" title="${l}" aria-pressed="${i === ST.stage}">${i}</button>`).join("");
    for (const btn of $("wstages").children) btn.addEventListener("click", () => setStage(+btn.dataset.s));
    $("wstep").textContent = stg[ST.stage][1];
    for (const btn of $("wpre").children) btn.setAttribute("aria-pressed", btn.dataset.p === ST.preset);
    $("wclose").setAttribute("aria-pressed", ST.closed); $("wclose").textContent = ST.closed ? "Closed" : "Open";
    $("wdOpen").setAttribute("aria-pressed", ST.doors); $("wdShut").setAttribute("aria-pressed", !ST.doors);
    $("wwOpen").setAttribute("aria-pressed", !ST.wellHouse); $("wwHouse").setAttribute("aria-pressed", ST.wellHouse);
    $("wtNight").setAttribute("aria-pressed", ST.night); $("wtDay").setAttribute("aria-pressed", !ST.night);
    for (const btn of $("wviews").children) btn.setAttribute("aria-pressed", btn.dataset.v === ST.view);
    drawPlan();
  }
  function setStage(s) { if (refusal() && s > 0) { ST.stage = 0; applyStage(); dirty = true; hud(); return; } ST.stage = clamp(s, 0, 7); applyStage(); dirty = true; hud(); }
  // The wall's plan, top down as the planner draws it: built runs filled, ghosts dashed cyan, marked
  // runs pale, red where something is in the way; the stakes numbered. Click a cell to drive a
  // stake there; click a stake to pull it.
  let PV = null;
  function drawPlan() {
    const cv = $("wplan"), dpr = Math.min(2, devicePixelRatio || 1), w = cv.clientWidth || 260, h = cv.clientHeight || 220; cv.width = w * dpr; cv.height = h * dpr; const c = cv.getContext("2d"); c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.fillStyle = "#0f2433"; c.fillRect(0, 0, w, h);
    const sc = Math.min(w, h) / (2 * (WR - 1.5) * W), X = x => w / 2 + x * sc, Z = z => h / 2 + z * sc; PV = { sc, w, h };
    const hexPath = (q, r, k = 1) => { c.beginPath(); hexPts(q, r).forEach(([x, z], i) => { const px = X(hx(q, r) + (x - hx(q, r)) * k), pz = Z(hz(q, r) + (z - hz(q, r)) * k); i ? c.lineTo(px, pz) : c.moveTo(px, pz); }); c.closePath(); };
    for (let q = -WR; q <= WR; q++) for (let r = -WR; r <= WR; r++) {
      if (hexDist(q, r) > WR - 1) continue; const k = K(q, r);
      hexPath(q, r); c.fillStyle = HOUSESET.has(k) ? "#7a5a3c" : (q === WELL[0] && r === WELL[1]) ? "#3d7fb8" : isRoad(q, r) || PLAZA.has(k) ? "#6e6450" : TREES.has(k) ? "#2c5232" : groundH(q, r) > 0 ? "#3f6a42" : "#365c3a"; c.fill();
      c.strokeStyle = "rgba(111,208,232,.10)"; c.lineWidth = 1; c.stroke();
    }
    L.cells.forEach(([q, r], i) => {
      const k = K(q, r), lv = lvlOf(i), kd = L.kind[i];
      hexPath(q, r, 0.92);
      if (L.clash[i]) { c.fillStyle = "rgba(255,107,87,.7)"; c.fill(); return; }
      const builtFrac = ST.preset === "palisade" ? lv / 3 : kd === "tower" ? (towerBuilt(i) ? 1 : 0) : lv / 4;
      if (builtFrac > 0) { c.fillStyle = kd === "gate" ? "#f0b43c" : kd === "tower" ? "#9a8f80" : ST.preset === "palisade" ? "#8a6a44" : "#c9b894"; c.globalAlpha = 0.45 + 0.55 * builtFrac; c.fill(); c.globalAlpha = 1; }
      else { c.setLineDash([3, 3]); c.strokeStyle = kd === "gate" ? "#f0b43c" : "rgba(111,208,232,.9)"; c.lineWidth = 1.4; c.stroke(); c.setLineDash([]); }
      if (kd === "tower") { c.beginPath(); c.arc(X(hx(q, r)), Z(hz(q, r)), R * sc * 0.45, 0, 7); c.strokeStyle = "#2a2a30"; c.lineWidth = 1.5; c.stroke(); }
      void k;
    });
    for (const [k] of ST.marked) { const [q, r] = unK(k); hexPath(q, r, 0.8); c.fillStyle = "rgba(244,201,184,.65)"; c.fill(); }
    c.font = "600 10px " + getComputedStyle(document.body).getPropertyValue("--mono"); c.textAlign = "center"; c.textBaseline = "middle";
    ST.stakes.forEach(([q, r], i) => { const x = X(hx(q, r)), z = Z(hz(q, r)); c.beginPath(); c.arc(x, z, 6.5, 0, 7); c.fillStyle = "#f2efe6"; c.fill(); c.fillStyle = "#14202a"; c.fillText(String(i + 1), x, z + 0.5); });
  }
  function planClick(e) {
    if (!PV) return; const rc = $("wplan").getBoundingClientRect(), x = (e.clientX - rc.left - PV.w / 2) / PV.sc, z = (e.clientY - rc.top - PV.h / 2) / PV.sc;
    const [q, r] = cubeRound(x / W - (z / ROW) / 2, z / ROW); if (hexDist(q, r) > WR - 2) return;
    const at = ST.stakes.findIndex(s => s[0] === q && s[1] === r);
    relayout(() => { if (at >= 0) ST.stakes.splice(at, 1); else ST.stakes.push([q, r]); });
    dirty = true; hud();
  }

  // ================================================================= views and the loop
  const VIEWS = {
    gate: { tx: 0, ty: 4, tz: 7 * ROW, dist: 27, yaw: 0.42, pitch: 0.2 },
    inside: { tx: 0, ty: 2.6, tz: 6.6 * ROW, dist: 15, yaw: Math.PI - 0.35, pitch: 0.32 },
    corner: { tx: 7 * W, ty: 4.5, tz: 0, dist: 26, yaw: 1.25, pitch: 0.3 },
    walk: { tx: hx(-6, -1), ty: 8.8, tz: hz(-6, -1), dist: 9, yaw: 2.55, pitch: 0.36 },
    well: { tx: 0, ty: 1.4, tz: 0, dist: 9.5, yaw: 0.55, pitch: 0.36 },
    all: { tx: 0, ty: 0, tz: 0.6 * ROW, dist: 62, yaw: 0.5, pitch: 0.78 },
  };
  function frame(now) {
    if (TAB !== "walls") { C3.on = false; return; }
    const dt = Math.min(0.1, (now - C3.last) / 1000); C3.last = now; C3.t += dt;
    if (dirty) rebuild();
    for (const f of C3.flames) f.scale.y = 0.85 + 0.15 * Math.sin(C3.t * 9 + f.rotation.y * 3);
    if (C3.lights) { for (const Lt of C3.lights) if (Lt.fire) Lt.p = 1.8 + 0.15 * Math.sin(C3.t * 7.3); PBD.setLights(C3.lights); }
    const O = C3.ORB, cp = Math.cos(O.pitch); C3.camera.position.set(O.tx + Math.sin(O.yaw) * cp * O.dist, O.ty + Math.sin(O.pitch) * O.dist, O.tz + Math.cos(O.yaw) * cp * O.dist); C3.camera.lookAt(O.tx, O.ty, O.tz);
    C3.sun.target.position.set(O.tx, 0, O.tz);
    C3.renderer.render(C3.scene, C3.camera); requestAnimationFrame(frame);
  }
  function show() { const first = !C3; if (!C3) init(); if (first) C3.ORB = { ...VIEWS[ST.view] }; resize(); dirty = true; if (!C3.on) { C3.on = true; C3.last = performance.now(); requestAnimationFrame(frame); } hud(); }

  // ================================================================= controls
  const PL = { palisade: "Palisade", stone: "Stone wall", towers: "With towers" };
  $("wpre").innerHTML = Object.entries(PL).map(([k, l]) => `<button class="btn" data-p="${k}">${l}</button>`).join("");
  for (const btn of $("wpre").children) btn.addEventListener("click", () => { relayout(() => { ST.preset = btn.dataset.p; }); dirty = true; hud(); });
  $("wring").addEventListener("click", () => { relayout(() => { ST.stakes = RING.map(c => c.slice()); ST.closed = true; ST.gateShift = 0; }); dirty = true; hud(); });
  $("wclear").addEventListener("click", () => { ST.stakes = []; ST.stage = 0; trace(); applyStage(); dirty = true; hud(); });
  $("wclose").addEventListener("click", () => { relayout(() => { ST.closed = !ST.closed; }); dirty = true; hud(); });
  $("wgL").addEventListener("click", () => { relayout(() => { ST.gateShift--; }); dirty = true; hud(); });
  $("wgR").addEventListener("click", () => { relayout(() => { ST.gateShift++; }); dirty = true; hud(); });
  $("wplan").addEventListener("click", planClick);
  $("wprev").addEventListener("click", () => setStage(ST.stage - 1));
  $("wnext").addEventListener("click", () => setStage(ST.stage + 1));
  $("wdOpen").addEventListener("click", () => { ST.doors = true; dirty = true; hud(); });
  $("wdShut").addEventListener("click", () => { ST.doors = false; dirty = true; hud(); });
  $("wwOpen").addEventListener("click", () => { ST.wellHouse = false; dirty = true; hud(); });
  $("wwHouse").addEventListener("click", () => { ST.wellHouse = true; dirty = true; hud(); });
  $("wtNight").addEventListener("click", () => { ST.night = true; dirty = true; hud(); });
  $("wtDay").addEventListener("click", () => { ST.night = false; dirty = true; hud(); });
  const VL = { gate: "Gate", inside: "Inside", corner: "Corner", walk: "Walk", well: "Well", all: "All" };
  $("wviews").innerHTML = Object.entries(VL).map(([k, l]) => `<button class="btn" data-v="${k}">${l}</button>`).join("");
  for (const btn of $("wviews").children) btn.addEventListener("click", () => { ST.view = btn.dataset.v; if (C3) C3.ORB = { ...VIEWS[ST.view] }; hud(); });
  addEventListener("resize", () => { if (TAB === "walls") drawPlan(); });
  { const Q = new URLSearchParams(location.search); if (Q.get("t") === "day") ST.night = false; if (Q.has("preset") && PRESETS[Q.get("preset")]) ST.preset = Q.get("preset"); if (Q.has("stage")) ST.stage = clamp(+Q.get("stage"), 0, 7); if (Q.has("view") && VIEWS[Q.get("view")]) ST.view = Q.get("view"); }
  trace(); applyStage();
  window.__wallsShow = show;
  window.__walls = { ST, VIEWS, set: (o) => { const st = o.stage; delete o.stage; if (o.stakes || o.preset || o.closed !== undefined || o.gateShift !== undefined) relayout(() => Object.assign(ST, o)); else Object.assign(ST, o); if (st !== undefined) setStage(st); if (o.view && C3) C3.ORB = { ...VIEWS[o.view] }; if (o.orb && C3) Object.assign(C3.ORB, o.orb); dirty = true; hud(); }, relayout, orb: () => C3 && C3.ORB };
  hud();
  if (typeof TAB !== "undefined" && TAB === "walls") show();
})();
