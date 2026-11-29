// civil.js: M6's Civil works tab (openspec/changes/civil-works).
//
// One river valley on the game's cells (2.833 m flat to flat, 1 m layers), its ground the
// terrain atlas's tiles and its stone the settlement set's, sampled nearest:
// - a dressed stone bridge of one 3-cell arch, built stage by stage (design 6): set out, the
//   abutments, the centring, the ring from both springings, the keystone, the centring struck
//   and the spandrels, the deck and parapets, finished. What is not built yet is a cyan ghost,
//   a tint of the shape, as the Site tab's ghost;
// - the road crossing a mill race on a culvert (design 8): the cover's shallow arch, the
//   headwalls, the channel open so the water runs through;
// - the mill race (design 9) from a head gate on the river, its bed a layer down after four
//   cells (the water rule's own grade), a wheel pit and a tail race back to the river. Shut the
//   gate and the race is dry and the wheel stands;
// - a retaining wall of mortared fieldstone holding the slope behind the mill's yard (design 5);
// - a well with its parapet, posts and windlass (design 4).
// The arch's underside is cut by its arc on the ring's cells, smooth across the ring, the
// ashlar courses following the curve (design 3). Lit at night by every lamp and the brazier,
// each lighting what is near it (scene-kit.js's per-pixel block light), the moon as dim as the
// game's night. One 3D view at a time: the renderer is made when the tab first opens and its
// loop runs only while the tab is open. Nothing turns on its own: the water runs and the wheel
// turns because the water moves them, and stop when the gate is shut.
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
  const WR = 14;
  PBD.REP.cloth = PBD.REP.cloth || 1;

  // ================================================================= the valley
  // The river runs south (+z) through three cells; its water falls a layer at rows 2 and 6.
  const isRiver = (q, r) => Math.abs(hx(q, r)) <= 1.55 * W;
  const riverL = r => r <= 1 ? -1 : r <= 5 ? -2 : -3;      // the water cell's layer
  // The race: [q, r, water layer, tag]. Four cells at -1, a step, four at -2, the pit at -3, the tail.
  const RACE = [[0, -5, -1, "gate"], [-1, -4, -1], [-2, -3, -1], [-3, -2, -1], [-4, -1, -2], [-5, 0, -2, "culvert"], [-5, 1, -2], [-5, 2, -2], [-5, 3, -3, "pit"], [-5, 4, -3], [-5, 5, -3], [-5, 6, -3]];
  const RACE_END = [-4, 6];
  const RACEMAP = new Map(RACE.map((c, i) => [K(c[0], c[1]), { i, L: c[2], tag: c[3] }]));
  const GATE = [0, -5], CULV = [-5, 0], PIT = [-5, 3];
  // The retaining wall: the cell nearest x = -9W in rows -2 to 8.
  const WALL = new Map(); for (let r = -2; r <= 8; r++) { const q = Math.round(-9 - r / 2); WALL.set(K(q, r), hx(q, r)); }
  const wallX = r => hx(Math.round(-9 - r / 2), r);
  const MILL = [[-6, 3], [-7, 3]], MILLSET = new Set(MILL.map(c => K(...c)));
  const WELL = [5, -3];
  const YARD = new Set([K(-6, 1), K(-6, 2), K(-7, 2), K(-7, 1), K(-6, 4), K(-7, 4), K(-8, 2), K(-8, 3), K(-7, 0), K(-8, 0), K(-8, 1)]);

  function groundTop(q, r) {
    const x = hx(q, r);
    if (isRiver(q, r)) return riverL(r);
    const rc = RACEMAP.get(K(q, r)); if (rc) return rc.L;
    if (x > 0) {
      let h = 2; if (x > 6.5 * W) h += Math.min(4, Math.floor((x - 6.5 * W) / (1.3 * W)) + (PBD.hash2(q, r) < 0.25 ? 1 : 0));
      return h;
    }
    if (WALL.has(K(q, r))) return 3;
    if (r <= -3) { let h = 1; if (x < -6 * W) h += Math.min(4, Math.floor((-x - 6 * W) / W)); return h; }
    if (r === -2) { if (x < wallX(r)) return 3 + Math.min(3, Math.floor((wallX(r) - x) / (1.3 * W))); return x < -6 * W ? 2 : 1; }
    if (x < wallX(r)) return 3 + Math.min(3, Math.floor((wallX(r) - x) / (1.3 * W)) + (PBD.hash2(q, r) < 0.2 ? 1 : 0));
    return 0;
  }

  // ================================================================= state
  const ST = { stage: 3, gate: true, night: true, view: "bridge" };
  const STAGES = [
    ["Set out", "Stakes and lime lines on both banks; the whole bridge a ghost"],
    ["Abutments", "Dressed stone on each bank, up to the springing"],
    ["Centring", "Timber ribs and lagging on legs in the river"],
    ["Haunches", "The ring laid from both springings"],
    ["Keystone", "The crown cell, struck last; the ring is closed"],
    ["Spandrels", "The centring struck, its timber back; rubble fill over the ring"],
    ["Deck", "Gravel deck, parapets, the approach ramps"],
    ["Finished", "Stakes and lime gone; the bridge's lamps lit"],
  ];
  // Goods each stage takes (centring lent at 2, given back at 5).
  const GOODS = { dressed: ["Dressed stone", "civil/dressed-stone.png"], mortar: ["Mortar", "civil/mortar.png"], stone: ["Stone", "game/items/stone.png"], gravel: ["Gravel", "game/items/gravel.png"], planks: ["Planks", "game/items/planks.png"], log: ["Log", "game/items/log.png"], lantern: ["Lantern", "game/items/lantern_post.png"] };
  const STAGE_GOODS = [{}, { dressed: 10, mortar: 10 }, { planks: 18, log: 6 }, { dressed: 6, mortar: 6 }, { dressed: 1, mortar: 1 }, { stone: 2, mortar: 2, planks: -18, log: -6 }, { gravel: 18, dressed: 28, mortar: 4 }, { lantern: 2 }];
  const STAGE_PIECES = [0, 10, 3, 6, 1, 5, 37, 2];
  const TOTAL_PIECES = STAGE_PIECES.reduce((a, b) => a + b, 0);

  // Road cells: [top at the cell's west edge, top at its east edge], and from which stage.
  const ROAD = new Map([
    [K(-5, 0), [1, 2, 0]], [K(-6, 0), [0, 1, 0]], [K(-7, 0), [0, 0, 0]], [K(-8, 0), [0, 0, 0]],
    [K(-4, 0), [2, 3, 6]], [K(-3, 0), [3, 4, 6]], [K(-2, 0), [4, 4, 6]], [K(2, 0), [4, 4, 6]], [K(3, 0), [4, 3, 6]], [K(4, 0), [3, 2, 6]],
  ]);
  for (let q = 5; q <= 13; q++) ROAD.set(K(q, 0), [2, 2, 0]);
  const ABUT = new Set([K(-2, 0), K(2, 0)]);
  const RAMP = new Set([K(-4, 0), K(-3, 0), K(3, 0), K(4, 0)]);
  // A column's top at x on its cell (roads slope across a cell; the rest are flat).
  function colTop(q, r) {
    const k = K(q, r), rd = ROAD.get(k), g = groundTop(q, r);
    if (ABUT.has(k)) { if (ST.stage >= 6) return [4, 4]; if (ST.stage >= 1) return [3, 3]; return [g, g]; }
    if (rd && ST.stage >= rd[2]) return [rd[0], rd[1]];
    return [g, g];
  }
  const topAt = (q, r, x) => { const [a, b] = colTop(q, r); if (a === b) return a; const t = clamp((x - (hx(q, r) - W / 2)) / W, 0, 1); return a + (b - a) * t; };
  const isRace = (q, r) => RACEMAP.has(K(q, r)) && !(q === CULV[0] && r === CULV[1]);
  const isWet = (q, r) => isRiver(q, r) || RACEMAP.has(K(q, r));
  const inWorld = (q, r) => hexDist(q, r) <= WR;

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

  // ================================================================= the arch (design 6)
  // A segmental arch over three cells: springing at y 0 on the abutments' faces (x = +-1.5W),
  // the crown's soffit at y 3 (rise 0.3 of the 8.5 m span, rounded up to 3 layers), the ring
  // 0.9 m deep, the deck's top at y 4.
  const SPAN = 1.5 * W, RISE = 3, Y0 = 0, RC = (SPAN * SPAN + RISE * RISE) / (2 * RISE), YC = Y0 + RISE - RC, RING = 0.9, RO = RC + RING, FILL = 3.8, DECK = 4;
  const soffit = x => YC + Math.sqrt(Math.max(0, RC * RC - x * x));
  const extrados = x => Math.min(FILL, YC + Math.sqrt(Math.max(0, RO * RO - x * x)));
  const soffitN = (x, z) => { const y = soffit(x), l = Math.hypot(x, y - YC); return [-x / l, -(y - YC) / l, 0]; };
  const backN = (x, z) => { const y = YC + Math.sqrt(Math.max(0, RO * RO - x * x)); if (y > FILL) return [0, 1, 0]; const l = Math.hypot(x, y - YC); return [x / l, (y - YC) / l, 0]; };
  const ang = (x, y) => Math.atan2(x, y - YC);
  const SPANCELLS = [[-1, 0], [0, 0], [1, 0]];
  const SIDE_EDGES = [1, 2, 4, 5];     // the bridge's outer edges: the zigzag faces north and south
  function ringCell(D, q) {
    // the soffit: courses along the barrel (u along z), joints radial
    hexSurface(D, "stone", q, 0, x => soffit(x), soffitN, (x, y, z) => [z / 2, ang(x, y) * RC / 2]);
    for (const d of SIDE_EDGES) {
      const A = corner(q, 0, d), B = corner(q, 0, d + 1), [nx, nz] = dvec(d);
      // the ring's face: courses following the arc, joints radial, as voussoirs
      edgeStrip(D, "stone", A, B, soffit, extrados, [nx, 0, nz], p => [ang(p[0], p[1]) * (RC + RING / 2) / 2, (Math.hypot(p[0], p[1] - YC) - RC) / 2 + 0.06]);
    }
  }
  function ringBack(D, q) {
    hexSurface(D, "stone", q, 0, x => extrados(x), backN, (x, y, z) => [z / 2, ang(x, y) * RO / 2]);
  }
  function spandrel(D, q) {
    for (const d of SIDE_EDGES) {
      const A = corner(q, 0, d), B = corner(q, 0, d + 1), [nx, nz] = dvec(d);
      edgeStrip(D, "stone", A, B, extrados, () => FILL, [nx, 0, nz], p => [((p[0]) + p[2] * 0.3) / 2, p[1] / 2]);
    }
    D.gs.g("fieldstone").face(hexPts(q, 0).map(p => [p[0], FILL, p[1]]), [0, 1, 0]);
  }
  function deckCell(D, q, r, yW, yE, sides) {
    const cx = hx(q, r), y = x => yW + (yE - yW) * clamp((x - (cx - W / 2)) / W, 0, 1);
    D.gs.g("a:path").face(hexPts(q, r).map(p => [p[0], y(p[0]) + 0.005, p[1]]), [0, 1, 0], PBD.cellUV(cx, hz(q, r)));
    if (sides) for (const d of SIDE_EDGES) { const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d); D.gs.g("stone").face([[A[0], y(A[0]) - 0.2, A[1]], [B[0], y(B[0]) - 0.2, B[1]], [B[0], y(B[0]), B[1]], [A[0], y(A[0]), A[1]]], [nx, 0, nz]); }
  }
  // A parapet on each outer edge: 0.32 m thick, 0.85 m tall, a chamfered coping.
  const PARAPET = [[0, 0], [0.32, 0], [0.32, 0.72], [0.26, 0.86], [0.06, 0.86], [0, 0.72]];
  const deckY = x => { const ax = Math.abs(x); return ax <= 2.5 * W ? DECK : clamp(DECK - (ax - 2.5 * W) / W, 2, DECK); };
  function parapetRuns(D) {
    for (const [ks, ds] of [[[4, 5, 0], [4, 5]], [[3, 2, 1], [2, 1]]]) {
      const pts = [], outs = [];
      for (let q = -4; q <= 4; q++) { if (q === -4) pts.push(corner(q, 0, ks[0])); pts.push(corner(q, 0, ks[1]), corner(q, 0, ks[2])); outs.push(dvec(ds[0]), dvec(ds[1])); }
      run(D, "stone", pts, outs, x => deckY(x) - 0.02, PARAPET, 0.34);
    }
  }
  function parapets(D, q, r, yW, yE) {
    const cx = hx(q, r), y = x => yW + (yE - yW) * clamp((x - (cx - W / 2)) / W, 0, 1);
    for (const d of SIDE_EDGES) {
      const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d), L = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / L, tz = (B[1] - A[1]) / L, e = 0.1;
      const A2 = [A[0] - tx * e, A[1] - tz * e], B2 = [B[0] + tx * e, B[1] + tz * e];
      extrude(D, "stone", A2, B2, y(A2[0]) - 0.02, y(B2[0]) - 0.02, PARAPET, 0.34, [nx, nz]);
    }
  }
  // The centring: three ribs on the arc, lagging boards across them, legs to the bed.
  function centring(D) {
    const N = 14, a0 = Math.asin(SPAN / RC), zs = [-0.55 * R, 0, 0.55 * R];
    for (const z of zs) for (let i = 0; i < N; i++) {
      const t0 = -a0 + 2 * a0 * i / N, t1 = -a0 + 2 * a0 * (i + 1) / N, tm = (t0 + t1) / 2, rr = RC - 0.16;
      const c = [Math.sin(tm) * rr, YC + Math.cos(tm) * rr, z], ex = [Math.cos(tm), -Math.sin(tm), 0], ey = [Math.sin(tm), Math.cos(tm), 0];
      obox(D, "timber", c, ex, ey, [0, 0, 1], (t1 - t0) * rr + 0.04, 0.24, 0.16);
    }
    for (let i = 0; i <= 18; i++) {
      const t = -a0 * 0.97 + 2 * a0 * 0.97 * i / 18, rr = RC - 0.02;
      obox(D, "plank", [Math.sin(t) * rr, YC + Math.cos(t) * rr, 0], [Math.cos(t), -Math.sin(t), 0], [Math.sin(t), Math.cos(t), 0], [0, 0, 1], 0.36, 0.05, 2 * 0.55 * R + 0.5, 2);
    }
    for (const z of zs) for (const x of [-0.95 * W, -0.35 * W, 0.35 * W, 0.95 * W]) {
      const top = soffit(x) - 0.3; post(D, "timber", x, z, -1, top, 0.1, 0.09, 6, 0.3);
      obox(D, "timber", [x, top - 0.15, z], [1, 0, 0], [0, 1, 0], [0, 0, 1], 0.5, 0.12, 0.2);
    }
    for (const x of [-0.95 * W, 0.95 * W]) obox(D, "timber", [x * 0.5, 0.45, zs[0]], [Math.cos(0), 0, 0], [0, 1, 0], [0, 0, 1], 0.6 * W * 2, 0.12, 0.12);
    for (const x of [-0.65 * W, 0.65 * W]) obox(D, "timber", [x, 0.6, 0], [0, 0, 1], [0, 1, 0], [1, 0, 0], 1.1 * R * 2, 0.12, 0.12);
  }
  function stakes(D, out) {
    const spots = [[2 * W + 0.9, -R * 0.9, 2], [2 * W + 0.9, R * 0.9, 2], [-2 * W - 0.9, -R * 0.9, 0], [-2 * W - 0.9, R * 0.9, 0], [4.6 * W, -R * 0.8, 2], [4.6 * W, R * 0.8, 2], [-4.6 * W, -R * 0.8, 0], [-4.6 * W, R * 0.8, 0]];
    for (const [x, z, g] of spots) { post(D, "timber", x, z, g - 0.25, g + 0.95, 0.055, 0.03, 6, 0.4); D.gs.box("cloth", x + 0.05, g + 0.62, z, 0.02, 0.2, 0.16, 0.3); }
    out.push(...spots);
  }

  // ================================================================= the scene
  let C3 = null, dirty = true;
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

  function init() {
    const canvas = $("ccv");
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x0e1424, 70, 170);
    const camera = new THREE.PerspectiveCamera(46, 1, 0.3, 600);
    const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -40, right: 40, top: 40, bottom: -40, near: 1, far: 260 }); sun.shadow.bias = -0.0006; scene.add(sun, sun.target);
    const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
    const stars = (() => { const n = 900, p = new Float32Array(n * 3); let sd = 21; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.05 + rn() * 1.45; p[3 * i] = Math.cos(a) * Math.cos(e) * 400; p[3 * i + 1] = Math.sin(e) * 400; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 400; } const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3)); const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true })); scene.add(m); return m; })();
    const far = new THREE.Mesh((() => { const g = new THREE.RingGeometry(WR * W * 0.92, 300, 48, 1), p = g.attributes.position, u = g.attributes.uv; for (let i = 0; i < p.count; i++) u.setXY(i, p.getX(i) / 2, p.getY(i) / 2); return g; })(), PBD.mat("a:grass"));
    far.rotation.x = -Math.PI / 2; far.position.y = 1.6; far.receiveShadow = true; scene.add(far);
    const world = new THREE.Group(); scene.add(world);
    const wheel = new THREE.Group(); scene.add(wheel);
    C3 = { renderer, scene, camera, sun, hemi, stars, world, wheel, canvas, ORB: { ...VIEWS.bridge }, on: false, last: performance.now(), t: 0, flames: [] };
    buildWheel();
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
    addEventListener("resize", () => { if (TAB === "civil") resize(); });
  }
  function resize() { const { renderer, camera, canvas } = C3, w = canvas.clientWidth, h = canvas.clientHeight; renderer.setSize(w, h, false); camera.aspect = w / Math.max(1, h); camera.updateProjectionMatrix(); }

  // ---- the ground, the river, the race --------------------------------------------------------
  function sideMat(q, r, d, y, top) {
    const k = K(q, r), [q2, r2] = nbr(q, r, d), k2 = K(q2, r2);
    if (k === K(...CULV) || k === K(-6, 0)) return "stone";
    if ((ABUT.has(k) && ST.stage >= 1) || (RAMP.has(k) && ST.stage >= 6)) return "stone";
    if (WALL.has(k)) return x0isYard(q2, r2) ? "fieldstone" : "a:dirt";
    if (RACEMAP.has(k2) || MILLSET.has(k)) return "stone";
    return "a:grassside";
  }
  const x0isYard = (q, r) => inWorld(q, r) && hx(q, r) > wallX(r) && !WALL.has(K(q, r));
  // Solid intervals of a column (the culvert's channel is open under its cover).
  const solid = (q, r) => { const [a, b] = colTop(q, r); if (q === CULV[0] && r === CULV[1]) return [[-20, -2, -2], [-1, a, b]]; return [[-20, a, b]]; };
  function buildGround(D, lights) {
    const cells = []; for (let q = -WR; q <= WR; q++) for (let r = -WR; r <= WR; r++) if (inWorld(q, r)) cells.push([q, r]);
    for (const [q, r] of cells) {
      const k = K(q, r), x = hx(q, r), z = hz(q, r), pts = hexPts(q, r), [tw, te] = colTop(q, r);
      const yAt = px => tw === te ? tw : tw + (te - tw) * clamp((px - (x - W / 2)) / W, 0, 1);
      // the top
      if (!(q === WELL[0] && r === WELL[1])) {
        const wet = isWet(q, r), rd = ROAD.get(k), road = rd && ST.stage >= rd[2] && !(ABUT.has(k) && ST.stage < 6);
        const m = road ? "a:path" : ABUT.has(k) && ST.stage >= 1 ? "stone" : WALL.has(k) ? "fieldstone" : wet ? (isRiver(q, r) ? "a:dirt" : "stone") : YARD.has(k) || MILLSET.has(k) ? "a:path" : "a:grass";
        D.gs.g(m).face(pts.map(p => [p[0], yAt(p[0]), p[1]]), [0, 1, 0], m.startsWith("a:") ? PBD.cellUV(x, z) : null);
      }
      // the sides: what of this column the neighbour leaves open
      for (let d = 0; d < 6; d++) {
        const [q2, r2] = nbr(q, r, d), A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d);
        const mine = solid(q, r), theirs = inWorld(q2, r2) ? solid(q2, r2) : [[-20, Math.min(tw, te) - 4, Math.min(tw, te) - 4]];
        for (const [lo, a, b] of mine) {
          if (q === CULV[0] && r === CULV[1] && lo === -1 && (d === 1 || d === 5)) continue;
          const top = P => (a === b ? a : a + (b - a) * clamp((P[0] - (x - W / 2)) / W, 0, 1));
          const tA = top(A), tB = top(B);
          // their solid tops at the two ends
          const theirTop = P => { let best = -20; for (const [l2, a2, b2] of theirs) { const t2 = a2 === b2 ? a2 : a2 + (b2 - a2) * clamp((P[0] - (hx(q2, r2) - W / 2)) / W, 0, 1); if (l2 <= lo + 1e-3 || l2 < Math.min(tA, tB)) best = Math.max(best, t2); } return best; };
          let oA = Math.max(lo, theirTop(A)), oB = Math.max(lo, theirTop(B));
          // an opening below theirs (the culvert's channel seen from beside it)
          if (theirs.length > 1) { const ch = [theirs[0][1], theirs[1][0]]; if (lo <= ch[0] && Math.min(tA, tB) >= ch[1]) { const m = "stone"; D.gs.g(m).face([[A[0], ch[0], A[1]], [B[0], ch[0], B[1]], [B[0], ch[1], B[1]], [A[0], ch[1], A[1]]], [nx, 0, nz]); } oA = Math.max(lo, theirs[1][1]); oB = oA; if (theirs[1][1] !== theirs[1][2]) { oA = theirs[1][1] + (theirs[1][2] - theirs[1][1]) * clamp((A[0] - (hx(q2, r2) - W / 2)) / W, 0, 1); oB = theirs[1][1] + (theirs[1][2] - theirs[1][1]) * clamp((B[0] - (hx(q2, r2) - W / 2)) / W, 0, 1); } }
          if (tA <= oA + 1e-3 && tB <= oB + 1e-3) continue;
          const sm = sideMat(q, r, d, Math.max(tA, tB) - 0.5, Math.max(tA, tB));
          if (sm.startsWith("a:")) {
            if (tA !== tB || oA !== oB) { D.gs.g("a:dirt").face([[A[0], Math.min(oA, tA), A[1]], [B[0], Math.min(oB, tB), B[1]], [B[0], tB, B[1]], [A[0], tA, A[1]]], [nx, 0, nz]); continue; }
            for (let y = tA; y > oA + 1e-3; y -= 1) { const y0 = Math.max(oA, y - 1), m = y === tA && !isWet(q, r) && !YARD.has(K(q, r)) && !ROAD.has(K(q, r)) ? "a:grassside" : "a:dirt"; D.gs.g(m).face([[A[0], y0, A[1]], [B[0], y0, B[1]], [B[0], y, B[1]], [A[0], y, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, y)); }
          } else D.gs.g(sm).face([[A[0], Math.min(oA, tA), A[1]], [B[0], Math.min(oB, tB), B[1]], [B[0], tB, B[1]], [A[0], tA, A[1]]], [nx, 0, nz]);
        }
      }
      // the culvert's cover: a shallow arch over its channel, which runs from its north-east
      // edge to its south-east edge, under the east half of the cell
      if (q === CULV[0] && r === CULV[1]) {
        const ax = x + W / 4, aw = 0.26 * W, cy = x2 => -1 + 0.34 * Math.max(0, 1 - ((x2 - ax) / aw) ** 2);
        const cn = x2 => { const inside = Math.abs(x2 - ax) < aw, sl = inside ? -0.68 * (x2 - ax) / (aw * aw) : 0, l = Math.hypot(sl, 1); return [sl / l, -1 / l, 0]; };
        hexSurface(D, "stone", q, r, cy, cn, (x2, y2, z2) => [z2 / 2, x2 / 2]);
        for (const d of [1, 5]) { const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d); edgeStrip(D, "stone", A, B, cy, x2 => topAt(q, r, x2), [nx, 0, nz], p => [(p[0] + p[2] * 0.5) / 2, p[1] / 2]); }
        for (const d of [0, 2, 3, 4]) { const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d); edgeStrip(D, "stone", A, B, () => -1, cy, [-nx, 0, -nz], p => [(p[0] + p[2] * 0.5) / 2, p[1] / 2]); }
        D.gs.g("stone").face(pts.map(p => [p[0], -2, p[1]]), [0, 1, 0]);
      }
      // trees off the works
      if (!isWet(q, r) && !ROAD.has(k) && !YARD.has(k) && !WALL.has(k) && !MILLSET.has(k) && hexDist(q - WELL[0], r - WELL[1]) > 1 && Math.abs(r) > 1 && (Math.abs(x) > 6.8 * W || Math.abs(r) > 8) && !(x < 0 && r >= -3 && r <= 9 && x > wallX(r) - 1.5 * W) && PBD.hash2(q * 3 + 7, r * 5 + 11) < 0.2) PBD.tree(D.gs, pts, x, z, Math.min(tw, te), (q * 31 + r * 17) >>> 0, "a:bark", "a:leaves");
    }
  }
  // Water caps and falls, each panning along its own flow (one offset for all).
  function buildWater(parent) {
    const P = [], N = [], U = [];
    const flowOf = (q, r) => { const rc = RACEMAP.get(K(q, r)); if (!rc) return [0, 1]; const nx2 = rc.i + 1 < RACE.length ? RACE[rc.i + 1] : RACE_END; const dx = hx(nx2[0], nx2[1]) - hx(q, r), dz = hz(nx2[0], nx2[1]) - hz(q, r), l = Math.hypot(dx, dz); return [dx / l, dz / l]; };
    const surf = (q, r) => { if (isRiver(q, r)) return riverL(r) + 0.9; const rc = RACEMAP.get(K(q, r)); if (rc && ST.gate) return rc.L + 0.9; return null; };
    const push = (p, n, u) => { P.push(...p); N.push(...n); U.push(...u); };
    for (let q = -WR; q <= WR; q++) for (let r = -WR; r <= WR; r++) {
      if (!inWorld(q, r)) continue; const s = surf(q, r); if (s === null) continue;
      const [fx, fz] = flowOf(q, r), uv = p => [(p[0] * -fz + p[2] * fx) / TEXM, (p[0] * fx + p[2] * fz) / TEXM];
      const pts = hexPts(q, r), c = [hx(q, r), s, hz(q, r)];
      for (let k = 0; k < 6; k++) { const a = [pts[k][0], s, pts[k][1]], b = [pts[(k + 1) % 6][0], s, pts[(k + 1) % 6][1]]; push(c, [0, 1, 0], uv(c)); push(b, [0, 1, 0], uv(b)); push(a, [0, 1, 0], uv(a)); }
      for (let d = 0; d < 6; d++) {
        const [q2, r2] = nbr(q, r, d); if (!inWorld(q2, r2)) continue; const s2 = surf(q2, r2); if (s2 === null || s2 >= s - 0.01) continue;
        const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d), L = Math.hypot(B[0] - A[0], B[1] - A[1]);
        const a = [A[0], s2, A[1]], b = [B[0], s2, B[1]], cc = [B[0], s, B[1]], dd = [A[0], s, A[1]], n = [nx, 0, nz];
        const fu = (p, t) => [t * L / TEXM, -p[1] / TEXM];
        push(a, n, fu(a, 0)); push(b, n, fu(b, 1)); push(cc, n, fu(cc, 1)); push(a, n, fu(a, 0)); push(cc, n, fu(cc, 1)); push(dd, n, fu(dd, 0));
      }
    }
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(N, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(U, 2));
    const m = new THREE.Mesh(g, WATERMAT); m.renderOrder = 1; m.receiveShadow = true; parent.add(m);
  }

  // ---- the works ------------------------------------------------------------------------------------
  function buildBridge(parent, lights) {
    const B = target(false), G = target(true), s = ST.stage;
    const Dof = st => s >= st ? B : G;
    // abutments' ghosts (the built ones are the ground's own columns)
    if (s < 1) for (const q of [-2, 2]) { const g = groundTop(q, 0); G.gs.prism("ghost", "ghost", hexPts(q, 0), g, 3); }
    if (s < 6) for (const q of [-2, 2]) G.gs.prism("ghost", "ghost", hexPts(q, 0), 3, DECK);
    // the centring: up from stage 2, struck at 5
    if (s >= 2 && s < 5) centring(B); else if (s < 2) centring(G);
    // the ring
    for (const q of [-1, 1]) ringCell(Dof(3), q);
    ringCell(Dof(4), 0);
    for (const [q] of SPANCELLS) { if (s >= 3 + (q === 0 ? 1 : 0) && s < 5) ringBack(B, q); }
    // spandrels and fill
    for (const [q] of SPANCELLS) spandrel(Dof(5), q);
    // deck, parapets, ramps
    const DK = Dof(6);
    for (const q of [-1, 0, 1]) deckCell(DK, q, 0, DECK, DECK, true);
    parapetRuns(DK);
    for (const k of RAMP) { const [q, r] = k.split(",").map(Number), [a, b] = ROAD.get(k); if (s < 6) { const g = groundTop(q, r), pts = hexPts(q, r), cx = hx(q, r); G.gs.g("ghost").face(pts.map(p => [p[0], a + (b - a) * clamp((p[0] - (cx - W / 2)) / W, 0, 1), p[1]]), [0, 1, 0]); for (let d = 0; d < 6; d++) { const A2 = corner(q, r, d), B2 = corner(q, r, d + 1), [nx, nz] = dvec(d), yA = a + (b - a) * clamp((A2[0] - (cx - W / 2)) / W, 0, 1), yB = a + (b - a) * clamp((B2[0] - (cx - W / 2)) / W, 0, 1); G.gs.g("ghost").face([[A2[0], g, A2[1]], [B2[0], g, B2[1]], [B2[0], yB, B2[1]], [A2[0], yA, A2[1]]], [nx, 0, nz]); } } }
    // set-out marks until it is finished
    const marks = [];
    if (s < 7) {
      stakes(B, marks);
      for (const [x0, x1, y] of [[1.6 * W, 4.6 * W, 2.012], [-4.6 * W, -1.6 * W, 0.012]]) for (const z of [-0.78 * R, 0.78 * R]) {
        if (s >= 6) continue; if (s >= 1 && Math.abs(x0) < 2 * W + 1) { /* the abutment covers its own part */ }
        const m = new THREE.Mesh(new THREE.PlaneGeometry(x1 - x0, 0.42), LIMEMAT); m.rotation.x = -Math.PI / 2; m.position.set((x0 + x1) / 2, y, z); m.receiveShadow = true; m.renderOrder = 1; LIMETEX.repeat.set(3, 1); parent.add(m);
      }
    }
    // the bridge's lamps once finished; a brazier at the works until then
    for (const sx of [-1, 1]) {
      const lx = sx * 2 * W, lz = -R + 0.62;
      if (s >= 7) { PBD.lampPost(B.gs, lx, DECK, lz); const head = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.32, 6), LAMPMAT); head.position.set(lx + 0.45, DECK + 2.26, lz); parent.add(head); lights.push({ x: lx + 0.45, y: DECK + 2.25, z: lz, c: lin(0xffc878), p: 1.45, R: 9 }); }
      else PBD.lampPost(G.gs, lx, DECK, lz);
    }
    if (s < 7) brazier(B, parent, lights, 3.1 * W, 2, -2.2 * ROW);
    flush(B, parent); flush(G, parent);
  }
  function brazier(D, parent, lights, x, y, z) {
    for (let i = 0; i < 3; i++) { const a = i * 2.094 + 0.3; post(D, "iron", x + Math.cos(a) * 0.34, z + Math.sin(a) * 0.34, y - 0.05, y + 0.84, 0.035, 0.03, 5); }
    const bowl = new THREE.LatheGeometry([[0.12, 0], [0.34, 0.06], [0.46, 0.3], [0.48, 0.34], [0.44, 0.34], [0.42, 0.3], [0.3, 0.08], [0.1, 0.04]].map(([a, b]) => new THREE.Vector2(a, b)), 12);
    const bm = new THREE.Mesh(bowl, sideMatOf("iron")); bm.position.set(x, y + 0.78, z); bm.castShadow = true; parent.add(bm);
    const logs = new THREE.Group(); logs.position.set(x, y + 1.0, z); parent.add(logs);
    for (let i = 0; i < 3; i++) { const f = new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.75), FLAMEMAT); f.rotation.y = i * Math.PI / 3; f.position.y = 0.3; logs.add(f); C3.flames.push(f); }
    lights.push({ x, y: y + 1.5, z, c: lin(0xff9a48), p: 1.9, R: 10, fire: true });
  }
  function buildWell(parent, lights) {
    const [q, r] = WELL, x = hx(q, r), z = hz(q, r), g = groundTop(q, r), D = target(false);
    // the ground round the shaft: a hex with a round hole
    const sh = new THREE.Shape(hexPts(q, r).map(p => new THREE.Vector2(p[0] - x, -(p[1] - z)))); const hole = new THREE.Path(); hole.absarc(0, 0, 0.88, 0, Math.PI * 2, true); sh.holes.push(hole);
    const tg = new THREE.ShapeGeometry(sh, 24); const tu = tg.attributes.uv, tp = tg.attributes.position; for (let i = 0; i < tp.count; i++) tu.setXY(i, tp.getX(i) / (1.7 * R) + 0.5, -tp.getY(i) / (1.7 * R) + 0.5);
    const top = new THREE.Mesh(tg, PBD.mat("a:grass")); top.rotation.x = -Math.PI / 2; top.position.set(x, g, z); top.receiveShadow = true; parent.add(top);
    // the lined shaft down to the water table (the river's surface, within its reach)
    const lathe = (pts, mat, rep, seg = 24) => { mat = sideMatOf(mat); const geo = new THREE.LatheGeometry(pts.map(([a, b]) => new THREE.Vector2(a, b)), seg); const u = geo.attributes.uv; let len = 0; for (let i = 1; i < pts.length; i++) len += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]); const circ = 2 * Math.PI * Math.max(...pts.map(p => p[0])); for (let i = 0; i < u.count; i++) u.setXY(i, u.getX(i) * circ / rep, u.getY(i) * len / rep); const m = new THREE.Mesh(geo, mat); m.position.set(x, 0, z); m.castShadow = true; m.receiveShadow = true; parent.add(m); return m; };
    lathe([[0.86, g], [0.86, -0.8]], "stone", 2);
    const wat = new THREE.Mesh(new THREE.CircleGeometry(0.87, 20), WATERMAT); wat.rotation.x = -Math.PI / 2; wat.position.set(x, -0.15, z); parent.add(wat);
    // the parapet ring with a rounded coping, one form
    const pr = [[1.18, g - 0.02], [1.18, g + 0.8]]; for (let i = 1; i < 8; i++) { const a = Math.PI * i / 8; pr.push([1.02 + 0.16 * Math.cos(a), g + 0.8 + 0.14 * Math.sin(a)]); } pr.push([0.86, g + 0.8], [0.86, g - 0.02]);
    lathe(pr, "stone", 2, 32);
    // two posts, the windlass and its rope and bucket, a little roof
    const ax = 0.94;
    for (const sx of [-1, 1]) post(D, "timber", x + sx * ax, z, g + 0.8, g + 2.55, 0.09, 0.075, 6, 0.3);
    const axle = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 2 * ax + 0.2, 10), PBD.mat("timber")); axle.rotation.z = Math.PI / 2; axle.position.set(x, g + 1.75, z); axle.castShadow = true; parent.add(axle);
    const coil = new THREE.Mesh(new THREE.CylinderGeometry(0.15, 0.15, 0.6, 12), PBD.mat("bark")); coil.rotation.z = Math.PI / 2; coil.position.set(x, g + 1.75, z); parent.add(coil);
    obox(D, "iron", [x + ax + 0.17, g + 1.6, z], [1, 0, 0], [0, 1, 0], [0, 0, 1], 0.05, 0.32, 0.05); obox(D, "iron", [x + ax + 0.17, g + 1.45, z + 0.12], [1, 0, 0], [0, 0, 1], [0, 1, 0], 0.05, 0.28, 0.05);
    const rope = new THREE.Mesh(new THREE.CylinderGeometry(0.018, 0.018, 0.7, 5), PBD.mat("bark")); rope.position.set(x, g + 1.3, z + 0.15); parent.add(rope);
    lathe([[0.15, 0], [0.18, 0.02], [0.21, 0.34], [0.19, 0.34], [0.165, 0.04], [0, 0.04]].map(([a, b]) => [a, b + g + 0.62]), "boards", 1, 12).position.set(x, 0, z + 0.15);
    const rh = 2.95, eave = 2.4;
    for (const sz of [-1, 1]) { const pa = [x - ax - 0.4, g + eave, z + sz * 0.95], pb = [x + ax + 0.4, g + eave, z + sz * 0.95], pc = [x + ax + 0.4, g + rh, z], pd = [x - ax - 0.4, g + rh, z]; D.gs.g("shingle").face([pa, pb, pc, pd], [0, 1, sz * 0.6], p => [p[0] / 2, Math.hypot(p[1] - g - eave, p[2] - z - sz * 0.95) / 2]); D.gs.g("plank").face([pa, pb, pc, pd], [0, -1, -sz * 0.2]); }
    obox(D, "timber", [x, g + rh + 0.02, z], [1, 0, 0], [0, 1, 0], [0, 0, 1], 2 * ax + 0.9, 0.1, 0.14);
    for (const sx of [-1, 1]) D.gs.g("plank").face([[x + sx * (ax + 0.02), g + eave, z - 0.95], [x + sx * (ax + 0.02), g + eave, z + 0.95], [x + sx * (ax + 0.02), g + rh, z]], [sx, 0, 0]);
    // its lamp
    PBD.lampPost(D.gs, x - 1.2, g, z + 1.35); const head = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.32, 6), LAMPMAT); head.position.set(x - 0.75, g + 2.26, z + 1.35); parent.add(head);
    lights.push({ x: x - 0.75, y: g + 2.25, z: z + 1.35, c: lin(0xffc878), p: 1.4, R: 8 });
    flush(D, parent);
  }
  function buildWallCap(parent) {
    const D = target(false);
    for (const [k] of WALL) { const [q, r] = k.split(",").map(Number); for (let d = 0; d < 6; d++) { const [q2, r2] = nbr(q, r, d); if (!x0isYard(q2, r2)) continue; const A = corner(q, r, d), B = corner(q, r, d + 1), L = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / L, tz = (B[1] - A[1]) / L, e = 0.12; extrude(D, "stone", [A[0] - tx * e, A[1] - tz * e], [B[0] + tx * e, B[1] + tz * e], 3, 3, [[0, 0], [0.5, 0], [0.5, 0.12], [0.42, 0.22], [0, 0.22]], 0.42, dvec(d)); } }
    // a lantern on the wall's top by the yard
    flush(D, parent);
  }
  function buildMill(parent, lights) {
    const D = target(false), y0 = 0, H = 3, set = MILLSET;
    let minx = 1e9, maxx = -1e9, minz = 1e9, maxz = -1e9;
    for (const [q, r] of MILL) for (const p of hexPts(q, r)) { minx = Math.min(minx, p[0]); maxx = Math.max(maxx, p[0]); minz = Math.min(minz, p[1]); maxz = Math.max(maxz, p[1]); }
    for (const [q, r] of MILL) for (let d = 0; d < 6; d++) {
      const [q2, r2] = nbr(q, r, d); if (set.has(K(q2, r2))) continue;
      const A = corner(q, r, d), B = corner(q, r, d + 1), L = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / L, tz = (B[1] - A[1]) / L, [nx, nz] = dvec(d), mx = (A[0] + B[0]) / 2, mz = (A[1] + B[1]) / 2, ang = Math.atan2(tz, tx), t = 0.3, len = L + t * 0.58;
      const pick = n => (n[0] * nx + n[2] * nz) > 0.5 ? "boards" : "plank";
      const seg = (along, l, a, b, m) => { if (b - a < 0.005) return; D.gs.box(m || pick, mx + tx * along, a, mz + tz * along, l, b - a, t, ang); };
      seg(0, len, y0 - 0.6, y0 + 0.5, "fieldstone");
      const door = q === -6 && r === 3 && d === 4, win = (q === -7 && r === 3 && (d === 4 || d === 2)) || (q === -6 && d === 1);
      if (door) { const ww = 1.0, jl = (len - ww) / 2; seg(-(ww / 2 + jl / 2), jl, y0 + 0.5, y0 + 2.2); seg(ww / 2 + jl / 2, jl, y0 + 0.5, y0 + 2.2); seg(0, len, y0 + 2.2, y0 + H); D.gs.box("timber", mx - nx * 0.04, y0 + 0.02, mz - nz * 0.04, ww, 2.18, 0.08, ang); lights.push({ x: mx + nx * 0.6 + tx * 0.8, y: y0 + 2.3, z: mz + nz * 0.6 + tz * 0.8, c: lin(0xffc878), p: 1.2, R: 7 }); const lamp = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.09, 0.26, 6), LAMPMAT); lamp.position.set(mx + nx * 0.25 + tx * 0.8, y0 + 2.3, mz + nz * 0.25 + tz * 0.8); parent.add(lamp); D.gs.box("iron", mx + nx * 0.2 + tx * 0.8, y0 + 2.43, mz + nz * 0.2 + tz * 0.8, 0.12, 0.04, 0.3, ang + Math.PI / 2); continue; }
      if (win) { const ww = 0.8, jl = (len - ww) / 2; seg(-(ww / 2 + jl / 2), jl, y0 + 0.5, y0 + 2.0); seg(ww / 2 + jl / 2, jl, y0 + 0.5, y0 + 2.0); seg(0, len, y0 + 0.5, y0 + 1.0); seg(0, len, y0 + 2.0, y0 + H); const pane = new THREE.Mesh(new THREE.PlaneGeometry(ww, 1.0), ST.night ? PANE.lit : PANE.dark); pane.position.set(mx + nx * 0.02, y0 + 1.5, mz + nz * 0.02); pane.lookAt(mx + nx, y0 + 1.5, mz + nz); parent.add(pane); D.gs.box("timber", mx + nx * 0.05, y0 + 0.95, mz + nz * 0.05, ww + 0.12, 0.07, t + 0.12, ang); if (ST.night) lights.push({ x: mx + nx * 0.7, y: y0 + 1.5, z: mz + nz * 0.7, c: lin(0xffb860), p: 0.5, R: 3.2 }); continue; }
      seg(0, len, y0 + 0.5, y0 + H);
    }
    // a gable roof over the footprint, ridge along x
    const top = y0 + H, oh = 0.45, zc = (minz + maxz) / 2, hw = (maxz - minz) / 2, pitch = 0.9, yR = top + hw * pitch, eY = top - oh * pitch, th = 0.18, x0 = minx, x1 = maxx;
    for (const s of [-1, 1]) {
      const ze = zc + s * (hw + oh), uv = p => [p[0] / 2, (Math.abs(p[2] - zc) * Math.sqrt(1 + pitch * pitch)) / 2];
      D.gs.g("shingle").face([[x0 - oh, eY + th, ze], [x1 + oh, eY + th, ze], [x1 + oh, yR + th, zc], [x0 - oh, yR + th, zc]], [0, 1, s * 0.01], uv);
      D.gs.g("plank").face([[x0 - oh, eY, ze], [x1 + oh, eY, ze], [x1 + oh, yR, zc], [x0 - oh, yR, zc]], [0, -1, 0]);
      D.gs.g("shingle").face([[x0 - oh, eY, ze], [x1 + oh, eY, ze], [x1 + oh, eY + th, ze], [x0 - oh, eY + th, ze]], [0, 0, s]);
      for (const xe of [x0 - oh, x1 + oh]) D.gs.g("shingle").face([[xe, eY, ze], [xe, eY + th, ze], [xe, yR + th, zc], [xe, yR, zc]], [xe < x0 ? -1 : 1, 0, 0]);
    }
    for (const xe of [x0 + 0.05, x1 - 0.05]) D.gs.g("boards").face([[xe, top, minz], [xe, top, maxz], [xe, yR, zc]], [xe < (x0 + x1) / 2 ? -1 : 1, 0, 0]);
    D.gs.g("plank").face([[x0, top, minz], [x1, top, minz], [x1, top, maxz], [x0, top, maxz]], [0, -1, 0]);
    D.gs.box("timber", (x0 + x1) / 2, yR + th - 0.05, zc, x1 - x0 + 2 * oh + 0.1, 0.16, 0.22);
    flush(D, parent);
  }
  function buildGate(parent, lights) {
    const D = target(false), [q, r] = GATE, A = corner(q, r, 0), B = corner(q, r, 1), [nx, nz] = dvec(0), L = Math.hypot(B[0] - A[0], B[1] - A[1]), tx = (B[0] - A[0]) / L, tz = (B[1] - A[1]) / L, ang = Math.atan2(tz, tx), floor = groundTop(-1, -5);
    // dressed stone cheeks with chamfered caps, a lintel, the sluice board and its winch
    for (const s of [0, 1]) { const P = s ? B : A, px = P[0] - tx * (s ? 0.22 : -0.22) - nx * 0.05, pz = P[1] - tz * (s ? 0.22 : -0.22) - nz * 0.05; D.gs.box("stone", px, -1, pz, 0.44, floor + 1.9, 0.5, ang); extrude(D, "stone", [px - tx * 0.26, pz - tz * 0.26], [px + tx * 0.26, pz + tz * 0.26], floor + 0.9, floor + 0.9, [[0, 0], [0.56, 0], [0.56, 0.08], [0.46, 0.18], [0.1, 0.18], [0, 0.08]], 0.28, [nx, nz]); }
    const mx = (A[0] + B[0]) / 2, mz = (A[1] + B[1]) / 2;
    extrude(D, "stone", [A[0] - tx * 0.05, A[1] - tz * 0.05], [B[0] + tx * 0.05, B[1] + tz * 0.05], floor + 1.08, floor + 1.08, [[0, 0], [0.5, 0], [0.5, 0.3], [0.42, 0.38], [0.08, 0.38], [0, 0.3]], 0.3, [nx, nz]);
    // the sluice board: down in the water when shut, wound up under the lintel when open
    const by = ST.gate ? floor - 0.15 : -1; D.gs.box("plank", mx, by, mz, L - 0.8, 1.2, 0.1, ang);
    for (const f of [-0.25, 0.25]) obox(D, "iron", [mx + tx * f, (by + 1.2 + floor + 1.46) / 2, mz + tz * f], [tx, 0, tz], [0, 1, 0], [nx, 0, nz], 0.04, floor + 1.46 - by - 1.2 + 0.2, 0.04);
    D.gs.box("timber", mx, floor + 1.46, mz, 0.5, 0.36, 0.36, ang);
    obox(D, "iron", [mx + tx * 0.34, floor + 1.64, mz + tz * 0.34], [tx, 0, tz], [0, 1, 0], [-tz, 0, tx], 0.05, 0.36, 0.05);
    // the grating that keeps logs out, on the river side
    for (let i = 0; i < 6; i++) { const f = -0.9 + 1.8 * i / 5; obox(D, "iron", [mx + tx * f * 0.5 + nx * 0.42, -0.4, mz + tz * f * 0.5 + nz * 0.42], [tx, 0, tz], [0, 1, 0], [nx, 0, nz], 0.04, 1.4, 0.04); }
    // a lantern on its cheek
    const lp = [A[0] + tx * 0.25 - nx * 0.05, floor + 1.46 + 0.15, A[1] + tz * 0.25 - nz * 0.05]; const lamp = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.1, 0.26, 6), LAMPMAT); lamp.position.set(...lp); parent.add(lamp);
    post(D, "iron", lp[0], lp[2], lp[1] + 0.12, lp[1] + 0.22, 0.13, 0.04, 6);
    lights.push({ x: lp[0] - nx * 0.3, y: lp[1] + 0.1, z: lp[2] - nz * 0.3, c: lin(0xffc878), p: 1.1, R: 7 });
    flush(D, parent);
  }
  function buildWheel() {
    const D = target(false), Rw = 1.22, w = 0.85, Nsp = 8, Np = 16;
    for (const sz of [-w / 2, w / 2]) for (let i = 0; i < 24; i++) { const a0 = i * Math.PI * 2 / 24, a1 = (i + 1) * Math.PI * 2 / 24, am = (a0 + a1) / 2; obox(D, "timber", [Math.cos(am) * Rw, Math.sin(am) * Rw, sz], [-Math.sin(am), Math.cos(am), 0], [Math.cos(am), Math.sin(am), 0], [0, 0, 1], (a1 - a0) * Rw + 0.03, 0.16, 0.1); }
    for (const sz of [-w / 2, w / 2]) for (let i = 0; i < Nsp; i++) { const a = i * Math.PI * 2 / Nsp; obox(D, "timber", [Math.cos(a) * Rw / 2, Math.sin(a) * Rw / 2, sz], [Math.cos(a), Math.sin(a), 0], [-Math.sin(a), Math.cos(a), 0], [0, 0, 1], Rw - 0.1, 0.1, 0.08); }
    for (let i = 0; i < Np; i++) { const a = i * Math.PI * 2 / Np; obox(D, "plank", [Math.cos(a) * (Rw + 0.08), Math.sin(a) * (Rw + 0.08), 0], [Math.cos(a), Math.sin(a), 0], [0, 0, 1], [-Math.sin(a), Math.cos(a), 0], 0.42, w + 0.1, 0.05, 1); }
    const hub = new THREE.Group(); flush(D, hub);
    const boss = new THREE.Mesh(new THREE.CylinderGeometry(0.24, 0.24, w + 0.16, 10), PBD.mat("timber")); boss.rotation.x = Math.PI / 2; boss.castShadow = true; hub.add(boss);
    C3.wheel.add(hub);
    const axle = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.11, 2.4, 8), PBD.mat("timber")); axle.rotation.x = Math.PI / 2; axle.position.z = 1.0; axle.castShadow = true; C3.wheel.add(axle);
    C3.wheelHub = hub;
    // the wheel stands in the pit, its plane along the race's flow, its axle into the mill
    const [q, r] = PIT, fx = Math.cos(Math.PI / 3), fz = Math.sin(Math.PI / 3);
    C3.wheel.position.set(hx(q, r) - 0.05, -0.75, hz(q, r));
    C3.wheel.rotation.y = -Math.atan2(fz, fx);
  }

  function rebuild() {
    const { world } = C3; while (world.children.length) { const o = world.children.pop(); o.traverse(c => { if (c.geometry) c.geometry.dispose(); }); }
    C3.flames = [];
    const lights = [], G = target(false);
    buildGround(G, lights); flush(G, world);
    buildWater(world);
    buildBridge(world, lights);
    buildWell(world, lights);
    buildWallCap(world);
    buildMill(world, lights);
    buildGate(world, lights);
    // the road's lamps: by the culvert and the east approach
    const LP = target(false);
    for (const [x, y, z] of [[-6.2 * W, 0, -R + 0.4], [-3.5 * W + 0.2, 0, -ROW - 0.3], [6 * W, 2, R - 0.4], [-8.3 * W, 0, 2.2 * ROW]]) { PBD.lampPost(LP.gs, x, y, z); const h = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.32, 6), LAMPMAT); h.position.set(x + 0.45, y + 2.26, z); world.add(h); lights.push({ x: x + 0.45, y: y + 2.25, z, c: lin(0xffc878), p: 1.4, R: 8.5 }); }
    flush(LP, world);
    C3.lights = lights; PBD.setLights(lights);
    applyTime(); hud(); dirty = false;
  }
  function applyTime() {
    const { scene, sun, hemi, stars } = C3, c = new THREE.Color(ST.night ? 0x0e1424 : 0x9fc6e2);
    scene.background = c; scene.fog.color.copy(c);
    if (ST.night) { sun.color.set(0x8fa6d8); sun.intensity = 0.035; sun.position.set(-30, 50, 40); hemi.intensity = 0.008; hemi.color.set(0x34405a); hemi.groundColor.set(0x1a1a22); }
    else { sun.color.set(0xfff0d8); sun.intensity = 1.4; sun.position.set(45, 50, 25); hemi.intensity = 0.45; hemi.color.set(0xc8dcea); hemi.groundColor.set(0x5a5040); }
    PBD.LU.uLamp.value = ST.night ? 1.15 : 0; LAMPMAT.color.set(ST.night ? 0xffd9a0 : 0x6a655a); stars.material.opacity = ST.night ? 1 : 0;
    for (const f of C3.flames) f.visible = true;
  }

  // ================================================================= the HUD, the blueprint, the bill
  function billAt(stage) { const b = {}; for (let i = 0; i <= stage; i++) for (const [g, v] of Object.entries(STAGE_GOODS[i])) b[g] = (b[g] || 0) + v; return b; }
  function billAll() { const b = {}; for (const s of STAGE_GOODS) for (const [g, v] of Object.entries(s)) if (v > 0) b[g] = (b[g] || 0) + v; return b; }
  function hud() {
    const s = ST.stage, done = STAGE_PIECES.slice(0, s + 1).reduce((a, b) => a + b, 0), left = TOTAL_PIECES - done;
    $("ctop").textContent = `Stone bridge  ${left} of ${TOTAL_PIECES} left` + (s >= 7 ? "  finished" : "") + `\nMill race  ${ST.gate ? "gate open" : "gate shut, dry"}`;
    $("cpill").textContent = `${s}. ${STAGES[s][0]}`;
    const all = billAll(), now = billAt(s), lent = s >= 2 && s < 5;
    const need = {}; for (const [g, v] of Object.entries(all)) { if (g === "planks" || g === "log") continue; need[g] = v - Math.max(0, now[g] || 0); }
    $("cbom").innerHTML = s >= 7 ? "" : Object.entries(need).filter(([, v]) => v > 0).map(([g, v]) => `<div class="chip"><img src="building/${GOODS[g][1]}" alt="">${v}</div>`).join("");
    $("cbill").innerHTML = Object.entries(all).map(([g, v]) => { const have = g === "planks" || g === "log" ? (lent ? v : 0) : Math.max(0, now[g] || 0); const note = g === "planks" || g === "log" ? (lent ? "lent" : s >= 5 ? "back" : "") : ""; return `<div class="row"><img src="building/${GOODS[g][1]}" alt=""><span>${GOODS[g][0]}</span><span class="n">${have} / ${v}</span><span class="have">${note}</span></div>`; }).join("");
    for (const b of $("cstages").children) b.setAttribute("aria-pressed", +b.dataset.s === s);
    $("cstep").textContent = STAGES[s][1];
    $("cgOpen").setAttribute("aria-pressed", ST.gate); $("cgShut").setAttribute("aria-pressed", !ST.gate);
    $("ctNight").setAttribute("aria-pressed", ST.night); $("ctDay").setAttribute("aria-pressed", !ST.night);
    for (const b of $("cviews").children) b.setAttribute("aria-pressed", b.dataset.v === ST.view);
    drawPlan();
  }
  // The bridge's elevation, as the planner would draw it: built pieces filled, the stage's in
  // amber, the rest a cyan ghost; the water, the bed and the banks.
  function drawPlan() {
    const cv = $("cplan"), dpr = Math.min(2, devicePixelRatio || 1), w = cv.clientWidth || 256, h = cv.clientHeight || 150; cv.width = w * dpr; cv.height = h * dpr; const c = cv.getContext("2d"); c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.fillStyle = "#0f2433"; c.fillRect(0, 0, w, h);
    const sx = w / (11 * W), X = x => w / 2 + x * sx, Y = y => h * 0.62 - y * sx, s = ST.stage;
    const fillFor = st => s >= st ? (s === st ? "#f0b43c" : "#c9b894") : null, strokeFor = st => s >= st ? null : "rgba(111,208,232,.75)";
    const shape = (st, path) => { c.beginPath(); path(); const f = fillFor(st), k = strokeFor(st); if (f) { c.fillStyle = f; c.fill(); } if (k) { c.strokeStyle = k; c.setLineDash([3, 3]); c.lineWidth = 1; c.stroke(); c.setLineDash([]); } };
    // grid in cells and layers
    c.strokeStyle = "rgba(111,208,232,.12)"; c.lineWidth = 1; for (let i = -6; i <= 6; i++) { c.beginPath(); c.moveTo(X((i + 0.5) * W), 0); c.lineTo(X((i + 0.5) * W), h); c.stroke(); } for (let y = -2; y <= 6; y++) { c.beginPath(); c.moveTo(0, Y(y)); c.lineTo(w, Y(y)); c.stroke(); }
    // banks and bed
    c.fillStyle = "#3a3226"; c.beginPath(); c.moveTo(0, h); c.lineTo(0, Y(0)); c.lineTo(X(-1.5 * W), Y(0)); c.lineTo(X(-1.5 * W), Y(-1)); c.lineTo(X(1.5 * W), Y(-1)); c.lineTo(X(1.5 * W), Y(2)); c.lineTo(w, Y(2)); c.lineTo(w, h); c.fill();
    c.fillStyle = "rgba(60,120,200,.55)"; c.fillRect(X(-1.5 * W), Y(-0.1), X(1.5 * W) - X(-1.5 * W), Y(-1) - Y(-0.1));
    // abutments
    for (const q of [-2, 2]) shape(1, () => c.rect(X(q * W - W / 2), Y(3), W * sx, Y(-1) - Y(3)));
    // centring
    if (s < 5) { c.beginPath(); for (let i = 0; i <= 30; i++) { const x = -SPAN + 2 * SPAN * i / 30; const y = soffit(x) - 0.2; if (i) c.lineTo(X(x), Y(y)); else c.moveTo(X(x), Y(y)); } c.strokeStyle = s >= 2 ? (s === 2 ? "#f0b43c" : "#a07a4a") : "rgba(111,208,232,.75)"; c.setLineDash(s >= 2 ? [] : [3, 3]); c.lineWidth = 2; c.stroke(); c.setLineDash([]); c.lineWidth = 1; }
    // ring: haunches then crown
    const ring = (x0, x1) => () => { for (let i = 0; i <= 20; i++) { const x = x0 + (x1 - x0) * i / 20; const y = soffit(x); if (i) c.lineTo(X(x), Y(y)); else c.moveTo(X(x), Y(y)); } for (let i = 20; i >= 0; i--) { const x = x0 + (x1 - x0) * i / 20; c.lineTo(X(x), Y(YC + Math.sqrt(RO * RO - x * x))); } c.closePath(); };
    shape(3, ring(-SPAN, -0.5 * W)); shape(3, ring(0.5 * W, SPAN)); shape(4, ring(-0.5 * W, 0.5 * W));
    // spandrels
    shape(5, () => { c.moveTo(X(-SPAN), Y(YC + Math.sqrt(RO * RO - SPAN * SPAN))); for (let i = 0; i <= 30; i++) { const x = -SPAN + 2 * SPAN * i / 30; c.lineTo(X(x), Y(Math.min(FILL, YC + Math.sqrt(RO * RO - x * x)))); } c.lineTo(X(SPAN), Y(FILL)); c.lineTo(X(-SPAN), Y(FILL)); c.closePath(); });
    // deck and ramps, parapets
    shape(6, () => { c.moveTo(X(-4.5 * W), Y(2)); c.lineTo(X(-2.5 * W), Y(4)); c.lineTo(X(2.5 * W), Y(4)); c.lineTo(X(4.5 * W), Y(2)); c.lineTo(X(4.5 * W), Y(1.8)); c.lineTo(X(2.5 * W), Y(3.8)); c.lineTo(X(-2.5 * W), Y(3.8)); c.lineTo(X(-4.5 * W), Y(1.8)); c.closePath(); });
    shape(6, () => { c.moveTo(X(-4.5 * W), Y(2)); c.lineTo(X(-2.5 * W), Y(4)); c.lineTo(X(2.5 * W), Y(4)); c.lineTo(X(4.5 * W), Y(2)); c.lineTo(X(4.5 * W), Y(2.85)); c.lineTo(X(2.5 * W), Y(4.85)); c.lineTo(X(-2.5 * W), Y(4.85)); c.lineTo(X(-4.5 * W), Y(2.85)); c.closePath(); });
    // labels
    c.fillStyle = "#cfe6f0"; c.font = "11px " + getComputedStyle(document.body).getPropertyValue("--mono"); c.textAlign = "center";
    c.fillText("8.5 m, 3 cells", X(0), Y(-1) + 13); c.textAlign = "left"; c.fillText("rise 3", X(0.08 * W), Y(1.6));
    c.strokeStyle = "#cfe6f0"; c.beginPath(); c.moveTo(X(-SPAN), Y(-1) + 4); c.lineTo(X(SPAN), Y(-1) + 4); c.stroke();
    c.beginPath(); c.moveTo(X(0), Y(0)); c.lineTo(X(0), Y(RISE)); c.stroke();
  }

  // ================================================================= views and the loop
  const VIEWS = {
    bridge: { tx: 0, ty: 1.6, tz: 0, dist: 27, yaw: 0.62, pitch: 0.3 },
    arch: { tx: 0, ty: 1.4, tz: 0, dist: 14, yaw: 0.08, pitch: 0.06 },
    culvert: { tx: -13.3, ty: -0.9, tz: -1.3, dist: 8, yaw: 2.62, pitch: 0.36 },
    race: { tx: -3.6 * W, ty: -0.8, tz: 0.6 * ROW, dist: 25, yaw: -2.55, pitch: 0.78 },
    gate: { tx: -2.2 * W, ty: 0.2, tz: -5 * ROW, dist: 9, yaw: -0.93, pitch: 0.36 },
    mill: { tx: -4.3 * W, ty: -0.2, tz: 3 * ROW, dist: 13, yaw: 0.9, pitch: 0.3 },
    wall: { tx: -8.2 * W, ty: 1.4, tz: 6 * ROW, dist: 16, yaw: 1.0, pitch: 0.24 },
    well: { tx: hx(...WELL), ty: 3.2, tz: hz(...WELL), dist: 9, yaw: 0.5, pitch: 0.34 },
    all: { tx: -2 * W, ty: 0, tz: 1 * ROW, dist: 58, yaw: 0.45, pitch: 0.78 },
  };
  function frame(now) {
    if (TAB !== "civil") { C3.on = false; return; }
    const dt = Math.min(0.1, (now - C3.last) / 1000); C3.last = now; C3.t += dt;
    if (dirty) rebuild();
    // the water pans along its flow; the wheel turns while water falls on it; the brazier flickers
    WATERTEX.offset.y = -(C3.t * 0.8 / TEXM) % 1;
    if (ST.gate) C3.wheelHub.rotation.z -= dt * 0.9;
    for (const f of C3.flames) f.scale.y = 0.85 + 0.15 * Math.sin(C3.t * 9 + f.rotation.y * 3);
    if (C3.lights) for (const L of C3.lights) if (L.fire) L.p = 1.8 + 0.15 * Math.sin(C3.t * 7.3);
    if (C3.lights) PBD.setLights(C3.lights);
    const O = C3.ORB, cp = Math.cos(O.pitch); C3.camera.position.set(O.tx + Math.sin(O.yaw) * cp * O.dist, O.ty + Math.sin(O.pitch) * O.dist, O.tz + Math.cos(O.yaw) * cp * O.dist); C3.camera.lookAt(O.tx, O.ty, O.tz);
    C3.sun.target.position.set(O.tx, 0, O.tz);
    C3.renderer.render(C3.scene, C3.camera); requestAnimationFrame(frame);
  }
  function show() { if (!C3) init(); resize(); dirty = true; if (!C3.on) { C3.on = true; C3.last = performance.now(); requestAnimationFrame(frame); } }
  window.__civilShow = show;

  // ================================================================= controls
  $("cstages").innerHTML = STAGES.map(([l], i) => `<button class="btn" data-s="${i}" title="${l}">${i}</button>`).join("");
  for (const b of $("cstages").children) b.addEventListener("click", () => { ST.stage = +b.dataset.s; dirty = true; hud(); });
  $("cprev").addEventListener("click", () => { ST.stage = Math.max(0, ST.stage - 1); dirty = true; hud(); });
  $("cnext").addEventListener("click", () => { ST.stage = Math.min(7, ST.stage + 1); dirty = true; hud(); });
  $("cgOpen").addEventListener("click", () => { ST.gate = true; dirty = true; hud(); });
  $("cgShut").addEventListener("click", () => { ST.gate = false; dirty = true; hud(); });
  $("ctNight").addEventListener("click", () => { ST.night = true; dirty = true; hud(); });
  $("ctDay").addEventListener("click", () => { ST.night = false; dirty = true; hud(); });
  const VL = { bridge: "Bridge", arch: "Arch", culvert: "Culvert", race: "Race", gate: "Gate", mill: "Mill", wall: "Wall", well: "Well", all: "All" };
  $("cviews").innerHTML = Object.entries(VL).map(([k, l]) => `<button class="btn" data-v="${k}">${l}</button>`).join("");
  for (const b of $("cviews").children) b.addEventListener("click", () => { ST.view = b.dataset.v; if (C3) C3.ORB = { ...VIEWS[ST.view] }; hud(); });
  addEventListener("resize", () => { if (TAB === "civil") drawPlan(); });
  { const Q = new URLSearchParams(location.search); if (Q.get("t") === "day") ST.night = false; if (Q.has("stage")) ST.stage = clamp(+Q.get("stage"), 0, 7); if (Q.get("gate") === "shut") ST.gate = false; if (Q.has("view") && VIEWS[Q.get("view")]) ST.view = Q.get("view"); }
  const origShow = show;
  window.__civilShow = () => { const first = !C3; origShow(); if (first) C3.ORB = { ...VIEWS[ST.view] }; hud(); };
  window.__civil = { ST, VIEWS, set: (o) => { Object.assign(ST, o); if (o.view && C3) C3.ORB = { ...VIEWS[o.view] }; dirty = true; hud(); }, orb: () => C3 && C3.ORB };
  hud();
  if (typeof TAB !== "undefined" && TAB === "civil") window.__civilShow();
})();
