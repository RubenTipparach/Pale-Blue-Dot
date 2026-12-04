// M20's EARLY GRID and AUTOMATION tabs (industry.html#early-grid, #automation).
// openspec/changes/early-power (design 13, how power works) and openspec/changes/early-automation.
//
// Built into the page's one renderer as two more scenes: each is made the first time its tab opens,
// and only the open tab's scene is drawn (CLAUDE.md, "One 3D view at a time"). Everything is built of
// the settlement set's textures and the terrain atlas, sampled nearest (industry/early, copied and drawn
// by tools/art/early_automation_art.py), smooth-shaded where it is round, bevelled where it is a board,
// no outlines. At night every lamp lights what is near it (the page's per-pixel block light), the moon
// stays dim, and the line's lamps dim with the network's share. Sails and wheels turn because the wind
// and the river move them; machines and goods move only while Run machines is pressed.
(function () {
  "use strict";
  const T = THREE;
  // repeat_m of every texture in industry/early (manifest.json)
  const REP = { thatch: 2, poles: 2, reed: 2, rope: 1, linen: 1, hide: 0.6, shingle: 2, plaster: 2, gravel: 2, barrel: 1, net: 1, turf: 2, plank: 2, timber: 1, fieldstone: 2, iron: 1, boards: 2, cobble: 2, stone: 2, bark: 1, embers: 1, still_water: 1, litter: 2, leaves: 2, sailcloth: 2, millwheel: 1, riverwater: 4, copperwire: 0.25, wheat: 1, grain: 0.5, flour: 0.5, mash: 0.5, motor: 0.5, tilled: 2 };
  const E = n => "e:" + n;

  // ---------------------------------------------------------------- the power rule (early-power 13)
  const P = { rated: 6.0, fullFlow: 1.2, cutIn: 3, full: 8, furl: 20, steps: 20, cap: 20, lampKW: 0.1 };
  const windShare = (v, calm) => calm || v < P.cutIn || v > P.furl ? 0 : v < P.full ? (v - P.cutIn) / (P.full - P.cutIn) : 1;
  const millKW = (flow, sluice) => sluice ? P.rated * clamp(flow / P.fullFlow, 0, 1) : 0;
  const shareOf = (sup, dem) => dem <= 0 ? 1 : Math.floor(Math.min(1, Math.min(sup, P.cap) / dem) * P.steps + 1e-9) / P.steps;

  const EG = { flow: 1.2, wind: 9, sluice: true, calm: false, on: { grinder: true, mixer: true, bellows: true, lamps: true } };
  const AU = { flow: 1.2, wind: 9, sluice: true, calm: false, saw: false, wood: false };
  const APPL = [["grinder", "Motor grinder", 2.0, "e:icon-grinder"], ["mixer", "Motor mixer", 2.5, "e:icon-mixer"], ["bellows", "Forge bellows", 1.5, "e:icon-bellows"], ["lamps", "Lamp row", 0, "e:icon-electric-lamp"]];

  // ---------------------------------------------------------------- geometry: fitted, bevelled, smooth
  // A box with rounded, bevelled edges (b metres), base at y = 0; its texture laid at rep metres a tile.
  function rbox(w, h, d, b = 0.04, rep = 1) {
    const g = new T.BoxGeometry(1, 1, 1, 3, 3, 3), p = g.attributes.position, n = g.attributes.normal, uv = g.attributes.uv;
    const hf = [w / 2, h / 2, d / 2]; b = Math.min(b, hf[0] * 0.9, hf[1] * 0.9, hf[2] * 0.9);
    for (let i = 0; i < p.count; i++) {
      const v = [p.getX(i), p.getY(i), p.getZ(i)], on = [n.getX(i), n.getY(i), n.getZ(i)];
      const q = v.map((c, k) => Math.abs(c) > 0.4 ? Math.sign(c) * hf[k] : Math.sign(c) * (hf[k] - b));
      const inn = q.map((c, k) => clamp(c, -(hf[k] - b), hf[k] - b)), dir = q.map((c, k) => c - inn[k]), L = Math.hypot(...dir);
      const f = L > 1e-6 ? inn.map((c, k) => c + dir[k] / L * b) : q, nn = L > 1e-6 ? dir.map(c => c / L) : on;
      p.setXYZ(i, f[0], f[1] + h / 2, f[2]); n.setXYZ(i, nn[0], nn[1], nn[2]);
      const ax = Math.abs(on[0]) > 0.5 ? 0 : Math.abs(on[1]) > 0.5 ? 1 : 2;
      if (ax === 0) uv.setXY(i, f[2] / rep, (f[1] + h / 2) / rep); else if (ax === 1) uv.setXY(i, f[0] / rep, f[2] / rep); else uv.setXY(i, f[0] / rep, (f[1] + h / 2) / rep);
    }
    return g;
  }
  // A turned shape, smooth round it: pts = [[radius, y]...], u round the girth, v up, at rep metres a tile.
  function lathe(pts, rep = 1, seg = 18) {
    const g = new T.LatheGeometry(pts.map(q => new T.Vector2(q[0], q[1])), seg), uv = g.attributes.uv, p = g.attributes.position;
    const circ = 2 * Math.PI * Math.max(...pts.map(q => q[0]));
    for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * circ / rep, p.getY(i) / rep);
    return g;
  }
  // An open frustum (a hopper), square, boards inside and out: top w0, bottom w1, height h.
  function hopperGeo(w0, w1, h, rep = 1) {
    const a = w0 / 2, c = w1 / 2, P = [], U = [];
    const quad = (A, B, C, D) => { for (const v of [A, B, C, A, C, D]) { P.push(...v); } const uA = [0, 0], uB = [w1 / rep, 0], uC = [w0 / rep, h / rep], uD = [0, h / rep]; U.push(...uA, ...uB, ...uC, ...uA, ...uC, ...uD); };
    quad([-c, 0, c], [c, 0, c], [a, h, a], [-a, h, a]); quad([c, 0, -c], [-c, 0, -c], [-a, h, -a], [a, h, -a]);
    quad([c, 0, c], [c, 0, -c], [a, h, -a], [a, h, a]); quad([-c, 0, -c], [-c, 0, c], [-a, h, a], [-a, h, -a]);
    const g = new T.BufferGeometry(); g.setAttribute("position", new T.Float32BufferAttribute(P, 3)); g.setAttribute("uv", new T.Float32BufferAttribute(U, 2)); g.computeVertexNormals(); return g;
  }
  const put = (parent, geo, k, x = 0, y = 0, z = 0, o = {}) => {
    const m = new T.Mesh(geo, typeof k === "string" ? mat(k) : k); m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx; if (o.ry) m.rotation.y = o.ry; if (o.rz) m.rotation.z = o.rz;
    m.castShadow = o.cast !== false; m.receiveShadow = true; parent.add(m); return m;
  };
  const dsMat = {};
  const matDS = k => dsMat[k] || (dsMat[k] = PBD.litMaterial(texOf(k), 0xffffff, { side: T.DoubleSide }));
  // a board (bevelled box) between two points, thickness t, width w: chute floors, rails, braces
  function boardBetween(parent, k, a, b, w, t, rep = 1, up = [0, 1, 0]) {
    const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2], L = Math.hypot(dx, dy, dz);
    const m = put(parent, rbox(L, t, w, Math.min(0.03, t * 0.4), rep), k);
    const xa = new T.Vector3(dx, dy, dz).normalize(), ya = new T.Vector3(...up), za = new T.Vector3().crossVectors(xa, ya).normalize(); ya.crossVectors(za, xa).normalize();
    m.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(xa, ya, za));
    m.position.set(a[0], a[1], a[2]); m.geometry.translate(L / 2, -t / 2, 0); return m;
  }
  // UVs laid flat on each face by its main axis, in metres over rep (as rbox lays them)
  function planarUV(g, rep = 1) {
    const p = g.attributes.position, n = g.attributes.normal, uv = g.attributes.uv || new T.BufferAttribute(new Float32Array(p.count * 2), 2);
    for (let i = 0; i < p.count; i++) { const ax = Math.abs(n.getX(i)), ay = Math.abs(n.getY(i)), az = Math.abs(n.getZ(i));
      if (ax >= ay && ax >= az) uv.setXY(i, p.getZ(i) / rep, p.getY(i) / rep); else if (ay >= az) uv.setXY(i, p.getX(i) / rep, p.getZ(i) / rep); else uv.setXY(i, p.getX(i) / rep, p.getY(i) / rep); }
    g.setAttribute("uv", uv); return g;
  }
  // smooth normals across a curve, hard at a real crease (faces more than deg apart keep their own)
  function crease(g, deg = 40) {
    if (g.index) g = g.toNonIndexed();
    const p = g.attributes.position, nrm = new Float32Array(p.count * 3), fn = [], key = i => `${p.getX(i).toFixed(3)},${p.getY(i).toFixed(3)},${p.getZ(i).toFixed(3)}`, at = new Map();
    const a = new T.Vector3(), b = new T.Vector3(), c = new T.Vector3();
    for (let f = 0; f < p.count / 3; f++) { a.fromBufferAttribute(p, f * 3); b.fromBufferAttribute(p, f * 3 + 1); c.fromBufferAttribute(p, f * 3 + 2);
      const n = new T.Vector3().crossVectors(b.clone().sub(a), c.clone().sub(a)); const ar = n.length(); fn.push(ar > 1e-9 ? n.divideScalar(ar) : n); }
    for (let i = 0; i < p.count; i++) { const k = key(i); if (!at.has(k)) at.set(k, []); at.get(k).push(i); }
    const cs = Math.cos(deg * Math.PI / 180);
    for (let i = 0; i < p.count; i++) { const me = fn[Math.floor(i / 3)], s = new T.Vector3();
      for (const j of at.get(key(i))) { const o = fn[Math.floor(j / 3)]; if (o.dot(me) >= cs) s.add(o); }
      if (s.lengthSq() < 1e-9) s.copy(me); s.normalize(); nrm.set([s.x, s.y, s.z], i * 3); }
    g.setAttribute("normal", new T.BufferAttribute(nrm, 3)); return g;
  }
  // a tied grain sack, one turned form, linen
  const sackGeo = () => { const g = lathe([[0, 0], [0.1, 0.006], [0.145, 0.05], [0.15, 0.15], [0.12, 0.215], [0.05, 0.255], [0.035, 0.27], [0.055, 0.3], [0, 0.31]], 0.5, 14); g.scale(1, 0.85, 0.78); return g; };
  // a little flat-bottomed boat: one turned shell with its wall's thickness, drawn out long, planks
  const boatGeo = () => { const g = lathe([[0, 0], [0.13, 0.005], [0.2, 0.05], [0.225, 0.15], [0.232, 0.19], [0.212, 0.19], [0.205, 0.15], [0.182, 0.065], [0.12, 0.035], [0, 0.035]], 0.5, 20); g.scale(2.1, 1, 1); return g; };
  function wire(parent, a, b, sag) {
    const mid = new T.Vector3((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - sag, (a[2] + b[2]) / 2);
    const c = new T.QuadraticBezierCurve3(new T.Vector3(...a), mid, new T.Vector3(...b));
    put(parent, new T.TubeGeometry(c, 16, 0.026, 5, false), E("copperwire"), 0, 0, 0, { cast: false });
  }

  // ---------------------------------------------------------------- ground: hex columns from H(q, r)
  const grassTop = () => "a:4:0", grassSide = (q, r, y, h) => y === h ? "a:4:1" : y > h - 3 ? "a:4:2" : "a:4:3";
  function ground(S, N, H, topOf) {
    const GS = new PBD.GeoSet();
    columns(GS, { N, H, skirt: -4, top: (q, r, h) => (topOf && topOf(q, r, h)) || (h < 0 ? E("stone") : grassTop()), side: (q, r, y, h) => h < 0 && y >= h ? E("stone") : grassSide(q, r, y, h) });
    addMeshes(GS, S.group, true);
    S.H = H; S.gAt = (x, z) => { const [q, r] = cellAt(x, z); const h = H(q, r); return h == null ? 0 : h; };
  }
  // the river: a lit, moving surface over every river cell
  function river(S, N, isRiver, y) {
    const t = freshTex(E("riverwater")); S.water = t;
    const G = new PBD.Geo();
    for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) { if (hexDist(q, r) > N || !isRiver(q, r)) continue; G.face(hexPts(q, r).map(p => [p[0], y, p[1]]), [0, 1, 0], p => [p[0] / 4, p[2] / 4]); }
    const m = new T.Mesh(G.build(4), PBD.litMaterial(t, 0xffffff, { transparent: true, opacity: 0.88, depthWrite: false })); m.receiveShadow = true; S.group.add(m);
  }

  // ---------------------------------------------------------------- the mills
  // The windmill (early-power design 4): a fieldstone foot, a tapered plank tower, a thatched cap,
  // four sails on a timber stock. Returns its sails, which turn with the wind share.
  function windmill(S, x, y, z, face) {
    const g = new T.Group(); g.position.set(x, y, z); g.rotation.y = face; S.group.add(g);
    put(g, lathe([[0, -0.8], [1.42, -0.8], [1.42, 0.5], [1.36, 1.0], [1.25, 1.25], [0, 1.25]], 2), E("fieldstone"));
    put(g, lathe([[1.24, 0], [1.2, 0.6], [1.05, 4.0], [0.92, 6.4], [0, 6.42]], 2), E("shingle"), 0, 1.2, 0);
    put(g, lathe([[1.0, 0], [1.16, 0.1], [1.14, 0.55], [1.0, 1.1], [0.76, 1.55], [0.4, 1.82], [0, 1.9]], 2), matDS(E("thatch")), 0, 7.55, 0);
    put(g, rbox(0.82, 1.55, 0.22, 0.05, 1), E("timber"), 0, 1.2, 1.12);
    put(g, rbox(0.62, 1.38, 0.12, 0.03, 2), E("plank"), 0, 1.25, 1.2);
    for (const yy of [3.2, 5.2]) put(g, rbox(0.42, 0.5, 0.16, 0.04, 1), "glow:m:tex_window#ffc070", 0, yy, 1.06 - (yy - 3.2) * 0.06);
    put(g, new T.CylinderGeometry(0.14, 0.18, 1.3, 14), E("iron"), 0, 8.05, 0.95, { rx: Math.PI / 2 });
    const sails = new T.Group(); sails.position.set(0, 8.05, 1.6); g.add(sails);
    put(sails, lathe([[0, -0.3], [0.32, -0.25], [0.36, 0], [0.32, 0.25], [0, 0.3]], 1, 14), E("iron"), 0, 0, 0, { rx: Math.PI / 2 });
    for (let i = 0; i < 4; i++) {
      const arm = new T.Group(); arm.rotation.z = Math.PI / 2 * i + 0.35; sails.add(arm);
      const st = put(arm, rbox(0.18, 4.7, 0.14, 0.04, 1), E("timber"), 0, 0.1, 0.05);
      const sg = new T.BufferGeometry(), L0 = 0.9, L1 = 4.6, w0 = 0.6, w1 = 1.15;
      sg.setAttribute("position", new T.Float32BufferAttribute([0.1, L0, 0, w0, L0, -0.03, w1, L1, -0.06, 0.1, L1, 0], 3));
      sg.setAttribute("uv", new T.Float32BufferAttribute([0, L0 / 2, w0 / 2, L0 / 2, w1 / 2, L1 / 2, 0, L1 / 2], 2)); sg.setIndex([0, 1, 2, 0, 2, 3]); sg.computeVertexNormals();
      put(arm, sg, matDS(E("sailcloth")), 0, 0, 0.12); st.userData.k = 0;
    }
    g.updateMatrixWorld(true);
    const lp = g.localToWorld(new T.Vector3(0.62, 2.55, 1.35));
    put(S.group, lathe([[0, 0.34], [0.1, 0.32], [0.16, 0.18], [0.14, 0.02], [0, 0]], 1, 12), "glow:m:tex_white#ffb060", lp.x, lp.y - 0.17, lp.z, { cast: false });
    S.lights.push({ x: lp.x, y: lp.y, z: lp.z + 0.2, c: lin(0xffb060), p: 1.1, R: 4.5 });
    return { g, sails };
  }
  // The water mill (early-power design 5): a fieldstone ground storey, a plank upper storey under a
  // thatched gable, the wheel in the race, a sluice gate upstream. Returns the wheel and the gate.
  function waterMill(S, mx, my, mz, wheelX, riverY) {
    const g = new T.Group(); g.position.set(mx, my, mz); S.group.add(g);
    put(g, rbox(5.0, 1.8, 4.0, 0.08, 2), E("fieldstone"));
    put(g, rbox(4.8, 1.7, 3.8, 0.06, 2), E("plank"), 0, 1.8, 0);
    put(g, rbox(5.05, 0.16, 4.05, 0.05, 1), E("timber"), 0, 1.72, 0);
    { const w = 2.65, d = 2.4, h = 1.9, y0 = 3.42, P = [-w, y0, -d, w, y0, -d, w, y0 + h, 0, -w, y0 + h, 0, -w, y0, d, w, y0, d], tri = [0, 3, 2, 0, 2, 1, 4, 5, 2, 4, 2, 3], pos = [], uv = [];
      tri.forEach(i => { pos.push(P[i * 3], P[i * 3 + 1], P[i * 3 + 2]); uv.push(P[i * 3] / 2, Math.hypot(P[i * 3 + 1] - y0, Math.abs(P[i * 3 + 2]) - d) / 2); });
      const rg = new T.BufferGeometry(); rg.setAttribute("position", new T.Float32BufferAttribute(pos, 3)); rg.setAttribute("uv", new T.Float32BufferAttribute(uv, 2)); rg.computeVertexNormals(); put(g, rg, matDS(E("thatch")));
      const gp = [-2.4, y0, -1.9, -2.4, y0, 1.9, -2.4, y0 + 1.55, 0, 2.4, y0, 1.9, 2.4, y0, -1.9, 2.4, y0 + 1.55, 0], gab = new T.BufferGeometry();
      gab.setAttribute("position", new T.Float32BufferAttribute(gp, 3)); gab.setAttribute("uv", new T.Float32BufferAttribute([gp[2] / 2, gp[1] / 2, gp[5] / 2, gp[4] / 2, 0, gp[7] / 2, gp[11] / 2, gp[10] / 2, gp[14] / 2, gp[13] / 2, 0, gp[16] / 2], 2)); gab.computeVertexNormals(); put(g, gab, matDS(E("plank"))); }
    for (const [x, z, ry] of [[-1.2, 2.0, 0], [1.2, 2.0, 0], [-2.5, 0, Math.PI / 2]]) put(g, rbox(0.66, 0.66, 0.1, 0.03, 1), "glow:m:tex_window#ffc070", x, 2.35, z, { ry });
    put(g, rbox(0.95, 1.6, 0.14, 0.04, 2), E("plank"), 0, 0.02, 2.04);
    S.lights.push({ x: mx - 1.2, y: my + 2.6, z: mz + 2.6, c: lin(0xffc070), p: 0.9, R: 4.2 }, { x: mx + 1.2, y: my + 2.6, z: mz + 2.6, c: lin(0xffc070), p: 0.9, R: 4.2 });
    const wheel = new T.Group(); wheel.position.set(wheelX, riverY + 1.6, mz); wheel.rotation.y = Math.PI / 2; S.group.add(wheel);
    const spin = new T.Group(); wheel.add(spin);
    for (const s of [-0.55, 0.55]) { put(spin, new T.TorusGeometry(1.95, 0.09, 8, 44), E("millwheel"), 0, 0, s); put(spin, new T.TorusGeometry(0.55, 0.07, 8, 22), E("iron"), 0, 0, s); }
    for (let i = 0; i < 12; i++) { const a = i / 12 * Math.PI * 2;
      const pd = put(spin, rbox(0.62, 0.07, 1.2, 0.02, 0.5), E("millwheel"), Math.cos(a) * 1.9, Math.sin(a) * 1.9, 0); pd.geometry.translate(-0.31, 0, 0); pd.rotation.z = a;
      if (i % 2 === 0) for (const s of [-0.55, 0.55]) { const sp = put(spin, rbox(1.4, 0.09, 0.09, 0.025, 0.5), E("millwheel"), Math.cos(a) * 1.22, Math.sin(a) * 1.22, s); sp.geometry.translate(0, -0.045, 0); sp.rotation.z = a; } }
    put(wheel, new T.CylinderGeometry(0.14, 0.14, 3.2, 14), E("iron"), 0, 0, -0.9, { rx: Math.PI / 2 });
    // the sluice: two posts and a cross-beam over the race, the plank gate that drops to shut it
    const SZ = mz - 5.5, gx = wheelX;
    for (const s of [-1.5, 1.5]) put(S.group, rbox(0.26, 3.2, 0.26, 0.05, 1), E("timber"), gx + s, riverY - 0.6, SZ);
    put(S.group, rbox(3.3, 0.24, 0.3, 0.05, 1), E("timber"), gx, riverY + 2.6, SZ);
    const gate = put(S.group, rbox(2.75, 1.2, 0.14, 0.04, 2), E("plank"), gx, riverY + 1.2, SZ);
    gate.userData.up = riverY + 1.2; gate.userData.down = riverY - 0.55;
    return { g, spin, gate, lead: [mx - 1.6, my + 3.2, mz + 2.1] };
  }

  // ---------------------------------------------------------------- the line
  function pole(S, x, z, o = {}) {
    const y = S.gAt(x, z), H = 5.2, ang = o.ang || 0;
    put(S.group, lathe([[0.16, 0], [0.14, H * 0.5], [0.11, H], [0, H + 0.06]], 2, 12), E("poles"), x, y, z);
    const arm = put(S.group, rbox(0.14, 0.14, 1.5, 0.03, 1), E("timber"), x, y + H - 0.5, z, { ry: ang });
    const tips = [];
    for (const s of [-0.6, 0.6]) { const tx = x + Math.sin(ang) * s, tz = z + Math.cos(ang) * s; put(S.group, lathe([[0.05, 0], [0.075, 0.05], [0.06, 0.12], [0.03, 0.18], [0, 0.18]], 0.5, 10), E("iron"), tx, y + H - 0.36, tz); tips.push([tx, y + H - 0.2, tz]); }
    void arm; return { x, z, y, top: y + H, tips };
  }
  const lineAng = (a, b) => Math.atan2(-(b[1] - a[1]), b[0] - a[0]);
  function string(S, a, b, sag = 0.5) { for (let i = 0; i < 2; i++) wire(S.group, a.tips[i], b.tips[i], sag); }
  // an electric lamp: an iron bracket and hood on a pole or post, its bulb dimmed by the share
  function lampOn(S, x, y, z, ang, net) {
    const dx = Math.cos(ang), dz = Math.sin(ang);
    const br = put(S.group, rbox(0.7, 0.07, 0.07, 0.02, 0.5), E("iron"), x + dx * 0.35, y + 0.3, z + dz * 0.35, { ry: -ang }); br.geometry.translate(0, 0, 0);
    const hx2 = x + dx * 0.72, hz2 = z + dz * 0.72;
    put(S.group, lathe([[0, 0.28], [0.12, 0.26], [0.3, 0.05], [0.33, 0], [0.26, 0.02], [0.1, 0.2], [0, 0.22]], 1, 16), E("iron"), hx2, y - 0.02, hz2);
    const bm = new T.MeshBasicMaterial({ color: 0xfff0c0 });
    put(S.group, new T.SphereGeometry(0.12, 14, 10), bm, hx2, y + 0.01, hz2, { cast: false });
    const L = { x: hx2, y: y - 0.25, z: hz2, c: lin(0xffe0a8), p: 1.5, R: 6.5, full: 1.5 };
    S.lights.push(L); S.bulbs.push({ m: bm, L, net }); return L;
  }
  function lampPostAt(S, x, z, ang, net) {
    const y = S.gAt(x, z);
    put(S.group, lathe([[0.1, 0], [0.085, 1.4], [0.07, 2.8], [0, 2.84]], 1, 10), E("timber"), x, y, z);
    return lampOn(S, x, y + 2.6, z, ang, net);
  }

  // ---------------------------------------------------------------- stations and their kit
  const pad = (S, x, z, w, d, k = E("cobble")) => put(S.group, rbox(w, 0.12, d, 0.04, 2), k, x, S.gAt(x, z), z);
  // a heap in a bin or hopper: a low dome of loose goods
  const heapGeo = (r, h) => lathe([[0, h], [r * 0.45, h * 0.9], [r * 0.8, h * 0.5], [r, 0.02], [0, 0]], 0.5, 16);
  // an open bin of boards on short legs, slots inside; returns its heap (scaled as it fills)
  function bin(S, x, y, z, k, o = {}) {
    const g = new T.Group(); g.position.set(x, y, z); g.rotation.y = o.ry || 0; S.group.add(g);
    const w = o.w || 1.3, d = o.d || 1.0, h = o.h || 0.75;
    for (const [sx, sz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) put(g, rbox(0.12, 0.2, 0.12, 0.03, 1), E("timber"), sx * (w / 2 - 0.08), 0, sz * (d / 2 - 0.08));
    put(g, rbox(w, 0.08, d, 0.02, 2), E("boards"), 0, 0.2, 0);
    for (const s of [-1, 1]) { put(g, rbox(w, h, 0.07, 0.025, 2), E("plank"), 0, 0.2, s * (d / 2 - 0.035)); put(g, rbox(0.07, h, d - 0.14, 0.025, 2), E("plank"), s * (w / 2 - 0.035), 0.2, 0); }
    for (const s of [-1, 1]) put(g, rbox(w + 0.04, 0.08, 0.1, 0.02, 1), E("timber"), 0, 0.2 + h - 0.08, s * (d / 2 - 0.02));
    const heap = put(g, heapGeo(Math.min(w, d) * 0.48, 0.5), E(k), 0, 0.28, 0); heap.scale.set(w / Math.min(w, d), 1, d / Math.min(w, d));
    heap.userData.base = 0.28; return { g, heap, top: y + 0.2 + h, x, z };
  }
  // a hopper over a station: an open frustum of planks on a timber collar, a heap of what it holds
  function hopper(S, parent, x, y, z, k, w0 = 1.2, w1 = 0.4, h = 0.8) {
    put(parent, hopperGeo(w0, w1, h, 1), matDS(E("plank")), x, y, z);
    put(parent, rbox(w0 + 0.1, 0.09, 0.09, 0.025, 1), E("timber"), x, y + h - 0.05, z + w0 / 2); put(parent, rbox(w0 + 0.1, 0.09, 0.09, 0.025, 1), E("timber"), x, y + h - 0.05, z - w0 / 2);
    return put(parent, heapGeo(w0 * 0.42, 0.28), E(k), x, y + h - 0.32, z);
  }
  // a chute: an open trough of three boards from a to b, sloping down; goods slide along it while running
  function chute(S, a, b, k, n = 4, speed = 0.6) {
    const w = 0.42, dir = [b[0] - a[0], 0, b[2] - a[2]], L = Math.hypot(dir[0], dir[2]), side = [-dir[2] / L, 0, dir[0] / L];
    boardBetween(S.group, E("plank"), a, b, w, 0.05, 2);
    for (const s of [-1, 1]) { const o = side.map(c => c * s * (w / 2)); boardBetween(S.group, E("plank"), [a[0] + o[0], a[1] + 0.16, a[2] + o[2]], [b[0] + o[0], b[1] + 0.16, b[2] + o[2]], 0.05, 0.2, 2, side.map(c => c * s)); }
    const items = []; for (let i = 0; i < n; i++) { const it = put(S.group, rbox(0.17, 0.12, 0.15, 0.04, 0.25), E(k), 0, -50, 0); it.rotation.y = i * 1.3; items.push(it); }
    S.mach.push((t, dt) => { const sh = S.share ? S.share() : 1; S.chuteT = S.chuteT || {}; const key = a.join(); S.chuteT[key] = (S.chuteT[key] || 0) + dt * speed * sh;
      items.forEach((it, i) => { const f = (S.chuteT[key] + i / n) % 1; it.position.set(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f + 0.03, a[2] + (b[2] - a[2]) * f); }); });
    S.parked.push(() => items.forEach((it, i) => { const f = (i + 0.5) / n * 0.7; it.position.set(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f + 0.03, a[2] + (b[2] - a[2]) * f); }));
  }
  // an electric motor: a turned iron casing banded over copper, feet, a pulley; a leather belt to the shaft
  function motor(S, parent, x, y, z, ry, to) {
    const g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; parent.add(g);
    put(g, rbox(0.62, 0.1, 0.46, 0.03, 1), E("iron"));
    put(g, lathe([[0, -0.36], [0.2, -0.36], [0.25, -0.3], [0.26, 0.3], [0.2, 0.36], [0, 0.36]], 0.5, 20), E("motor"), 0, 0.36, 0, { rz: Math.PI / 2 });
    const pul = put(g, new T.CylinderGeometry(0.12, 0.12, 0.08, 16), E("iron"), 0.42, 0.36, 0, { rz: Math.PI / 2 });
    if (to) { g.updateMatrixWorld(true); const a = g.localToWorld(new T.Vector3(0.42, 0.36, 0)); const m = new T.Vector3((a.x + to[0]) / 2, (a.y + to[1]) / 2, (a.z + to[2]) / 2);
      for (const s of [-0.1, 0.1]) put(parent === S.group ? S.group : parent, new T.TubeGeometry(new T.QuadraticBezierCurve3(new T.Vector3(a.x, a.y + s, a.z), m.clone().add(new T.Vector3(0, s, 0)), new T.Vector3(to[0], to[1] + s, to[2])), 8, 0.025, 5, false), E("hide"), 0, 0, 0, { cast: false }); }
    return pul;
  }
  // The grinder (townsfolk design 41): a hopper over a pair of stone rollers in a timber frame, an apron
  // under them; with a motor (early-power design 8) belted to the rollers' shaft.
  function grinder(S, x, z, ry, o = {}) {
    const y = o.y != null ? o.y : S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    for (const [sx, sz] of [[-0.6, -0.55], [0.6, -0.55], [-0.6, 0.55], [0.6, 0.55]]) put(g, rbox(0.16, 1.55, 0.16, 0.035, 1), E("timber"), sx, 0, sz);
    for (const sz of [-0.55, 0.55]) put(g, rbox(1.36, 0.14, 0.16, 0.035, 1), E("timber"), 0, 1.4, sz);
    for (const sx of [-0.6, 0.6]) put(g, rbox(0.16, 0.12, 1.1, 0.03, 1), E("timber"), sx, 0.5, 0);
    const rolls = []; for (const s of [-1, 1]) { const r = put(g, lathe([[0, -0.48], [0.22, -0.48], [0.25, -0.44], [0.26, 0], [0.25, 0.44], [0.22, 0.48], [0, 0.48]], 1, 20), E("stone"), s * 0.25, 1.15, 0, { rx: Math.PI / 2 }); rolls.push([r, s]); }
    put(g, new T.CylinderGeometry(0.05, 0.05, 1.35, 10), E("iron"), 0.25, 1.15, 0, { rx: Math.PI / 2 });
    const heap = hopper(S, g, 0, 1.52, 0, o.inK || "gravel", 1.15, 0.45, 0.75);
    const apron = boardBetween(g, E("boards"), [-0.3, 0.75, 0], [0.75, 0.3, 0], 0.8, 0.05, 2); void apron;
    const pul = motor(S, g, -0.2, 0, 1.05, 0, null);
    put(g, new T.TubeGeometry(new T.CatmullRomCurve3([new T.Vector3(0.22, 0.36, 1.05), new T.Vector3(0.27, 0.8, 0.8), new T.Vector3(0.25, 1.15, 0.5)]), 10, 0.03, 5, false), E("hide"), 0, 0, 0, { cast: false });
    g.updateMatrixWorld(true);
    S.mach.push((t, dt) => { const k = (S.shareOf ? S.shareOf("grinder") : 1) * dt * 6; rolls.forEach(([r, s]) => r.rotation.y += k * s); pul.rotation.x += k * 2; });
    return { g, heap, out: g.localToWorld(new T.Vector3(0.85, 0.3, 0)) };
  }
  // The mixer (townsfolk design 41): a tumbling drum on a timber frame, a trough under it; a motor.
  function mixer(S, x, z, ry, o = {}) {
    const y = o.y != null ? o.y : S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    for (const sx of [-0.85, 0.85]) { boardBetween(g, E("timber"), [sx, 0, -0.55], [sx, 1.25, 0], 0.16, 0.14, 1, [1, 0, 0]); boardBetween(g, E("timber"), [sx, 0, 0.55], [sx, 1.25, 0], 0.16, 0.14, 1, [1, 0, 0]); }
    const drum = new T.Group(); drum.position.set(0, 1.12, 0); g.add(drum);
    put(drum, lathe([[0, -0.7], [0.42, -0.7], [0.52, -0.5], [0.56, 0], [0.52, 0.5], [0.42, 0.7], [0, 0.7]], 1, 22), E("barrel"), 0, 0, 0, { rz: Math.PI / 2 });
    put(g, new T.CylinderGeometry(0.05, 0.05, 1.9, 10), E("iron"), 0, 1.12, 0, { rz: Math.PI / 2 });
    put(g, rbox(1.3, 0.3, 0.55, 0.04, 2), E("plank"), 0, 0.12, 0);
    put(g, heapGeo(0.25, 0.12), E("gravel"), 0, 0.42, 0).scale.set(2.2, 1, 0.9);
    const heap = hopper(S, g, -0.2, 1.62, 0, o.inK || "gravel", 0.85, 0.3, 0.45);
    const pul = motor(S, g, 1.35, 0, 0.0, Math.PI / 2, null);
    put(g, new T.TubeGeometry(new T.CatmullRomCurve3([new T.Vector3(1.35, 0.78, 0), new T.Vector3(1.15, 1.0, 0), new T.Vector3(0.95, 1.12, 0)]), 10, 0.03, 5, false), E("hide"), 0, 0, 0, { cast: false });
    g.updateMatrixWorld(true);
    S.mach.push((t, dt) => { const k = (S.shareOf ? S.shareOf("mixer") : 1) * dt * 2.4; drum.rotation.x += k; pul.rotation.z += k * 3; });
    return { g, heap, hopTop: g.localToWorld(new T.Vector3(-0.2, 2.07, 0)), out: g.localToWorld(new T.Vector3(0.6, 0.4, 0)) };
  }
  // The forge with its bellows (early-power design 8): a fieldstone hearth with its coals and hood, a
  // pair of hide-sided bellows pumped by a motor's crank. The coals light what is near them.
  function forge(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, rbox(1.6, 0.85, 1.3, 0.1, 2), E("fieldstone"));
    put(g, lathe([[0, 0], [0.52, 0], [0.5, 0.06], [0.3, 0.1], [0, 0.1]], 0.5, 18), "glow:e:embers#ff9a50", 0, 0.85, 0, { cast: false });
    put(g, lathe([[0.85, 0], [0.8, 0.12], [0.45, 0.9], [0.3, 1.0], [0.28, 2.6], [0.32, 2.7], [0, 2.7]], 2, 18), E("fieldstone"), 0, 1.6, 0);
    for (const [sx, sz] of [[-0.6, -0.5], [0.6, -0.5]]) put(g, rbox(0.16, 1.0, 0.16, 0.04, 1), E("fieldstone"), sx, 0.85, sz);
    g.updateMatrixWorld(true); const cp = g.localToWorld(new T.Vector3(0, 1.2, 0));
    const L = { x: cp.x, y: cp.y, z: cp.z, c: lin(0xff8a3d), p: 1.3, R: 5.5 }; S.lights.push(L);
    // the bellows: two teardrop boards and the hide between them, pointing at the hearth
    const sh = new T.Shape(); sh.moveTo(0, 0); sh.quadraticCurveTo(0.55, 0.42, 1.05, 0.32); sh.quadraticCurveTo(1.25, 0, 1.05, -0.32); sh.quadraticCurveTo(0.55, -0.42, 0, 0);
    const bel = new T.Group(); bel.position.set(-0.9, 0.55, 0); bel.rotation.y = Math.PI; g.add(bel);
    const board = new T.ExtrudeGeometry(sh, { depth: 0.05, bevelEnabled: true, bevelThickness: 0.015, bevelSize: 0.015, bevelSegments: 2, curveSegments: 14 }); board.rotateX(Math.PI / 2); board.scale(1, 1, 1);
    const bot = put(bel, board, E("plank")), top = put(bel, board.clone(), E("plank"), 0, 0.3, 0);
    const hide = new T.ExtrudeGeometry(sh, { depth: 0.22, bevelEnabled: true, bevelThickness: 0.03, bevelSize: 0.01, bevelSegments: 3, curveSegments: 14 }); hide.rotateX(-Math.PI / 2);
    const hm = put(bel, hide, E("hide"), 0, 0.02, 0); void bot;
    put(g, lathe([[0.07, 0], [0.05, 0.4], [0.03, 0.45], [0, 0.45]], 0.5, 12), E("iron"), -1.0, 0.68, 0, { rz: -Math.PI / 2 });
    put(g, rbox(0.3, 0.52, 0.3, 0.05, 1), E("timber"), -1.55, 0, 0);
    const pul = motor(S, g, -2.0, 0, 0.75, Math.PI, null);
    S.mach.push((t, dt) => { const k = S.shareOf ? S.shareOf("bellows") : 1; S.belT = (S.belT || 0) + dt * 3 * k; const a = 0.5 + 0.5 * Math.sin(S.belT); top.position.y = 0.16 + 0.16 * a; hm.scale.y = 0.45 + 0.55 * a; pul.rotation.x += dt * 8 * k; });
    S.anim.push(t => { const k = ST.run && S.shareOf ? S.shareOf("bellows") : 0; L.p = 1.1 + 0.5 * k + 0.12 * Math.sin(t * 7) * Math.sin(t * 3.1); });
    return g;
  }
  const treeOn = (S, GS, q, r) => { const h = S.H(q, r); if (h != null && h >= 0) treeAt(GS, q, r, h); };
  const label = (S, text, x, y, z) => tag(S, text, x, y, z);

  // ---------------------------------------------------------------- EARLY GRID
  function buildEarlyGrid() {
    const S = newScene("early-grid"); S.bulbs = []; S.parked = []; S.etherLight = true;
    const N = 13, riverX = z => 15 + 2.2 * Math.sin(z / 9), RQ = -8, RR = 0;
    const isRiver = (q, r) => Math.abs(hx(q, r) - riverX(hz(q, r))) < 2.6;
    const rise = (q, r) => { const d = hexDist(q - RQ, r - RR); return d === 0 ? 5 : d <= 3 ? 3 - Math.floor((d - 1) / 2) : d <= 5 ? 1 : 0; };
    const H = (q, r) => isRiver(q, r) ? -1 : Math.max(rise(q, r), hexDist(q, r) > 11 && hx(q, r) < 0 ? 1 : 0);
    ground(S, N, H, (q, r, h) => { const x = hx(q, r), z = hz(q, r); return h === 0 && Math.hypot(x + 3, z - 11) < 7.2 ? "a:4:2" : null; });
    river(S, N, isRiver, -0.35);
    const GS = new PBD.GeoSet();
    for (const [q, r] of [[-3, -9], [0, -10], [3, -11], [-11, 8], [-12, 10], [5, -8], [-5, -8], [-10, -6], [-2, -12], [8, -11], [-13, 4], [2, 9], [-7, 12], [4, 11]]) if (!isRiver(q, r)) treeOn(S, GS, q, r);
    addMeshes(GS, S.group);
    // the windmill on its rise: the cell 2 layers above every cell within 3
    const WX = hx(RQ, RR), WZ = hz(RQ, RR); S.wind = windmill(S, WX, 5, WZ, 0.75);
    label(S, "Windmill", WX, 15.5, WZ);
    // the water mill on the west bank, its wheel in the race
    const MZ = -1, MX = riverX(MZ) - 6.2, wx = riverX(MZ) - 1.2; S.mill = waterMill(S, MX, 0, MZ, wx, -0.35);
    label(S, "Water mill", MX, 6.4, MZ);
    // the line: poles under 4 cells apart, mill to farmstead, a spur to the forge
    const at = (x, z, nb) => pole(S, x, z, { ang: lineAng([x, z], nb) });
    const P0 = at(MX - 2.0, MZ + 4.2, [1.0, 7.6]), P1 = at(1.0, 7.6, [-5.0, 10.6]), P2 = at(-5.0, 10.6, [1.0, 7.6]), P3 = at(4.0, 10.4, [1.0, 7.6]);
    wire(S.group, S.mill.lead, P0.tips[0], 0.25); wire(S.group, [S.mill.lead[0], S.mill.lead[1], S.mill.lead[2] - 0.3], P0.tips[1], 0.25);
    string(S, P0, P1, 0.55); string(S, P1, P2, 0.55); string(S, P1, P3, 0.35);
    [P0, P1, P2, P3].forEach((p, i) => lampOn(S, p.x, p.top - 1.9, p.z, i * 1.1 + 0.4, "lamps"));
    label(S, "Poles, under 4 cells apart", P1.x, P1.top + 1.2, P1.z);
    // the farmstead: a motor grinder, a motor mixer, a forge with bellows, each within a cell of a pole
    const FZ = 12.6;
    pad(S, -8.0, FZ, 3.4, 2.8); S.grinder = grinder(S, -8.0, FZ, 0.3, { inK: "stone" });
    bin(S, -6.2, S.gAt(-6.2, FZ + 0.6), FZ + 0.8, "gravel", { ry: 0.3 });
    pad(S, -1.5, 11.8, 3.6, 2.4); S.mixer = mixer(S, -1.5, 11.8, -0.15);
    pad(S, 6.2, 12.8, 5.0, 2.8); forge(S, 7.0, 12.8, -0.2);
    label(S, "Motor grinder", -8.0, 3.6, FZ); label(S, "Motor mixer", -1.5, 3.4, 11.8); label(S, "Forge and bellows", 6.4, 5.0, 12.8);
    // the lamp row: three more poles off the line, two lamps each
    for (const [from, x, z] of [[P2, -11.0, 8.6], [P3, 10.0, 8.8], [P1, 1.6, 15.8]]) { const L = at(x, z, [from.x, from.z]); string(S, from, L, 0.4); lampOn(S, L.x, L.top - 1.9, L.z, 0.4, "lamps"); lampOn(S, L.x, L.top - 1.9, L.z, 0.4 + Math.PI, "lamps"); }
    { const y0 = S.gAt(-8, FZ); wire(S.group, P2.tips[0], [-7.6, y0 + 1.5, FZ - 0.4], 0.3); const y1 = S.gAt(-1.5, 11.8); wire(S.group, P1.tips[0], [-1.2, y1 + 1.7, 11.5], 0.35); const y2 = S.gAt(5, 12.8); wire(S.group, P3.tips[1], [5.0, y2 + 0.9, 12.4], 0.3); }
    finish(S);
    S.cam = { tx: -1, ty: 2, tz: 5, dist: 48, yaw: 0.42, pitch: 0.5 };
    // the network, solved once a frame from the controls (early-power 13.3 to 13.5)
    S.net = () => {
      const lamps = S.bulbs.length, sup = millKW(EG.flow, EG.sluice), dem = APPL.reduce((a, [k, , kw]) => a + (EG.on[k] ? (k === "lamps" ? lamps * P.lampKW : kw) : 0), 0);
      return { sup, dem, share: shareOf(sup, dem), lamps, ws: windShare(EG.wind, EG.calm) };
    };
    S.share = () => S.net().share;
    S.shareOf = k => EG.on[k] ? S.net().share : 0;
    S.anim.push((t, dt) => {
      const n = S.net();
      S.wind.sails.rotation.z -= dt * 1.3 * n.ws * (EG.wind / 9);
      const wf = EG.sluice ? clamp(EG.flow / P.fullFlow, 0, 1.25) : 0; S.mill.spin.rotation.z -= dt * 0.9 * wf;
      S.water.offset.y -= dt * 0.18 * Math.max(0.2, EG.flow);
      const gt = EG.sluice ? S.mill.gate.userData.up : S.mill.gate.userData.down; S.mill.gate.position.y += (gt - S.mill.gate.position.y) * Math.min(1, dt * 4);
      const lit = EG.on.lamps ? n.share : 0;
      for (const b of S.bulbs) { b.L.p = b.L.full * lit; b.m.color.setRGB(...(ST.night ? [0.18 + 0.82 * lit, 0.15 + 0.79 * lit, 0.12 + 0.63 * lit] : [0.42 + 0.2 * lit, 0.42 + 0.19 * lit, 0.38 + 0.12 * lit])); }
    });
    S.status = () => { const n = S.net(); return `early grid | water mill ${n.sup.toFixed(1)} kW | line ${n.dem.toFixed(1)} kW | power ${Math.round(n.share * 100)}% | wind ${EG.calm ? 0 : EG.wind} m/s`; };
    S.hot = [["e:icon-power-pole", "Power pole", 12], ["e:icon-copper-wire", "Copper wire", 40], ["e:icon-electric-lamp", "Electric lamp", 6], ["e:icon-motor", "Motor", 2], ["e:icon-bellows", "Bellows", 1], ["e:icon-water-mill", "Water mill", 1], ["e:icon-windmill", "Windmill", 1], ["g:hand", "Hand"]];
    S.sel = 0;
    return S;
  }

  // ---------------------------------------------------------------- AUTOMATION
  function buildAutomation() {
    const S = newScene("automation"); S.bulbs = []; S.parked = []; S.etherLight = true;
    const N = 13, riverX = z => 18 + 1.6 * Math.sin(z / 8), RQ = -5, RR = -5;
    const isRiver = (q, r) => Math.abs(hx(q, r) - riverX(hz(q, r))) < 2.6;
    const rise = (q, r) => { const d = hexDist(q - RQ, r - RR); return d === 0 ? 5 : d <= 3 ? 3 - Math.floor((d - 1) / 2) : d <= 4 ? 2 : -9; };
    const terrace = (q, r) => hx(q, r) < -10.5 ? 2 : 0;
    const H = (q, r) => isRiver(q, r) ? -1 : Math.max(rise(q, r), terrace(q, r));
    // the field: tilled cells north of the flume; the ones within 2 cells of its end are watered
    const FE = [5.6, -3.2];
    const field = (q, r) => { const x = hx(q, r), z = hz(q, r); return x > -0.5 && x < 13.5 && z > -14.5 && z < -4.6 && H(q, r) === 0; };
    const fq = cellAt(FE[0], FE[1]), watered = (q, r) => field(q, r) && hexDist(q - fq[0], r - fq[1]) <= 2;
    ground(S, N, H, (q, r, h) => field(q, r) ? E("tilled") : (h === 0 && Math.hypot(hx(q, r) - 4, hz(q, r) - 3) < 5.5) ? E("litter") : (h === 2 && hx(q, r) > -17 && hz(q, r) > -1 && hz(q, r) < 9) ? E("cobble") : null);
    river(S, N, isRiver, -0.35);
    // watered soil is darker: a wet tint laid on the watered cells
    { const G = new PBD.Geo(); for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) if (hexDist(q, r) <= N && watered(q, r)) G.face(hexPts(q, r).map(p => [p[0], 0.012, p[1]]), [0, 1, 0], PBD.cellUV(hx(q, r), hz(q, r)));
      const m = new T.Mesh(G.build(2), PBD.litMaterial(texOf(E("tilled")), 0x7a6a5e)); m.receiveShadow = true; S.group.add(m); }
    // wheat: crossed cards on every tilled cell. Crops need water (survey G16): the watered cells grow
    // tall and gold; the dry ones stand short and pale, counting down to dying
    for (const wet of [true, false]) { const wm = PBD.litMaterial(texOf(E("wheat")), wet ? 0xffffff : 0xb89a70, { alphaTest: 0.5, side: T.DoubleSide }), GS = new PBD.Geo();
      for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) { if (hexDist(q, r) > N || !field(q, r) || watered(q, r) !== wet) continue; const cx = hx(q, r), cz = hz(q, r), hh = wet ? 0.95 : 0.42;
        for (let i = 0; i < 7; i++) { const a = H2(q * 7 + i, r * 3) * 6.28, rr = 0.25 + H2(q + i, r * 5 + i) * 0.85, x = cx + Math.cos(i * 2.4) * rr, z = cz + Math.sin(i * 2.4) * rr, s = hh * (0.85 + 0.3 * H2(q + i * 3, r - i));
          for (const b of [a, a + Math.PI / 2]) { const dx = Math.cos(b) * 0.42, dz = Math.sin(b) * 0.42; GS.face([[x - dx, 0, z - dz], [x + dx, 0, z + dz], [x + dx, s, z + dz], [x - dx, s, z - dz]], null, p => [Math.hypot(p[0] - (x - dx), p[2] - (z - dz)) / 0.84, p[1] / s]); } } }
      const g = GS.build(1); const nr = g.attributes.normal; for (let i = 0; i < nr.count; i++) nr.setXYZ(i, 0, 1, 0);
      const m = new T.Mesh(g, wm); m.castShadow = true; m.receiveShadow = true; S.group.add(m); }
    const GS = new PBD.GeoSet();
    for (const [q, r] of [[-1, 10], [2, 9], [-8, 11], [-11, 8], [7, 8], [-13, 2], [-2, -12], [-12, -3], [4, -12], [10, 6], [12, 2]]) if (!isRiver(q, r) && !field(q, r)) treeOn(S, GS, q, r);
    addMeshes(GS, S.group);

    // ---- the windmill on its rise, its stones in an open stone floor at its foot: grain hopper over the
    // stones, flour down a chute to a bin (A1, A2); wind drives it
    const WX = hx(RQ, RR), WZ = hz(RQ, RR); S.wind = windmill(S, WX, 5, WZ, 0.6);
    { const fx = WX + 3.2, fz = WZ + 2.4, fy = S.gAt(fx, fz); const g = new T.Group(); g.position.set(fx, fy, fz); g.rotation.y = 0.6; S.group.add(g);
      put(g, rbox(2.2, 0.16, 2.0, 0.04, 2), E("boards"));
      for (const [sx, sz] of [[-1, -0.9], [1, -0.9], [-1, 0.9], [1, 0.9]]) put(g, rbox(0.16, 2.4, 0.16, 0.035, 1), E("timber"), sx, 0.16, sz);
      put(g, rbox(2.5, 0.1, 2.3, 0.04, 2), E("shingle"), 0, 2.56, 0);
      const stones = new T.Group(); stones.position.set(0, 0.16, 0); g.add(stones);
      put(stones, lathe([[0, 0], [0.62, 0], [0.66, 0.04], [0.66, 0.26], [0.62, 0.3], [0, 0.3]], 1, 24), E("stone"));
      const runner = put(stones, lathe([[0, 0], [0.6, 0], [0.64, 0.04], [0.64, 0.22], [0.6, 0.26], [0.12, 0.26], [0.1, 0.2], [0, 0.2]], 1, 24), E("stone"), 0, 0.3, 0);
      put(stones, lathe([[0.7, 0], [0.74, 0.02], [0.74, 0.62], [0.7, 0.64], [0.68, 0.64], [0.68, 0], [0.7, 0]], 1, 24), matDS(E("plank")), 0, 0, 0);
      hopper(S, g, 0, 1.15, 0, "grain", 0.9, 0.22, 0.7);
      put(g, new T.CylinderGeometry(0.06, 0.06, 0.9, 10), E("iron"), 0, 1.25, 0);
      S.mach.push((t, dt) => { runner.rotation.y += dt * 2.2 * windShare(AU.wind, AU.calm); });
      g.updateMatrixWorld(true); const spout = g.localToWorld(new T.Vector3(0.9, 0.42, 0.2));
      const b = bin(S, WX + 6.8, S.gAt(WX + 6.8, WZ + 6.6), WZ + 6.6, "flour", { ry: 0.6 });
      chute(S, [spout.x, spout.y, spout.z], [b.x - 0.3, b.top + 0.05, b.z - 0.3], "flour", 4, 0.5);
      label(S, "Windmill: hopper, stones, flour bin", fx, 6.8, fz); }

    // ---- the upper yard: a motor grinder fed by its hopper, its bin, a chute down to the mixer (A1, A2)
    const GX = -15.5, GZ = 4.2, GY = 2;
    S.grinder = grinder(S, GX, GZ, 0, { y: GY + 0.0, inK: "stone" });
    const gb = bin(S, GX + 2.1, GY, GZ, "gravel", { w: 1.1, d: 1.0 });
    const MXx = -9.0, MZz = 5.0; pad(S, MXx, MZz, 3.6, 2.6, E("cobble"));
    S.mixer = mixer(S, MXx, MZz, 0, { inK: "gravel" });
    chute(S, [gb.x + 0.4, gb.top - 0.05, gb.z], [S.mixer.hopTop.x - 0.15, S.mixer.hopTop.y + 0.05, S.mixer.hopTop.z], "gravel", 5, 0.55);
    const xb = bin(S, MXx + 2.6, S.gAt(MXx + 2.6, MZz + 1.6), MZz + 1.6, "gravel", { w: 1.2, d: 1.0 });
    label(S, "Gravel bin", xb.x, 2.0, xb.z);
    label(S, "Motor grinder", GX, 4.6, GZ); label(S, "Chute", (gb.x + MXx) / 2, 4.2, (gb.z + MZz) / 2); label(S, "Motor mixer", MXx, 3.4, MZz);
    // ---- the saw bench: a log in, planks out to their bin (A3); on the saw's own lever
    { const sx = -4.2, sz = 10.6, sy = S.gAt(sx, sz), g = new T.Group(); g.position.set(sx, sy, sz); g.rotation.y = -0.15; S.group.add(g);
      for (const [px, pz] of [[-1.1, -0.4], [1.1, -0.4], [-1.1, 0.4], [1.1, 0.4]]) put(g, rbox(0.14, 0.85, 0.14, 0.03, 1), E("timber"), px, 0, pz);
      put(g, rbox(2.6, 0.12, 1.0, 0.03, 2), E("boards"), 0, 0.85, 0);
      const blade = put(g, lathe([[0, -0.015], [0.42, -0.01], [0.44, 0], [0.42, 0.01], [0, 0.015]], 0.5, 28), E("iron"), 0.2, 0.98, 0, { rx: Math.PI / 2 });
      const log = put(g, new T.CylinderGeometry(0.22, 0.24, 1.6, 16), E("bark"), -0.6, 1.2, 0, { rz: Math.PI / 2 });
      motor(S, g, 0.2, 0.0, 0.0, 0, null);
      S.mach.push((t, dt) => { const k = S.shareOf("saw"); blade.rotation.y += dt * 30 * k; S.sawT = (S.sawT || 0) + dt * 0.33 * k; log.position.x = -1.3 + (S.sawT % 1) * 1.5; });
      for (let i = 0; i < 6; i++) put(S.group, new T.CylinderGeometry(0.24, 0.26, 2.2, 16), E("bark"), sx - 3.0 + (i % 3) * 0.02, sy + 0.25 + Math.floor(i / 3) * 0.42, sz - 0.7 + (i % 3) * 0.5 + (i > 2 ? 0.25 : 0), { rx: Math.PI / 2, rz: 0.04 * i }).rotation.set(0, 0.1, Math.PI / 2);
      g.updateMatrixWorld(true); const o = g.localToWorld(new T.Vector3(1.3, 0.9, 0));
      const pb = bin(S, sx + 3.1, S.gAt(sx + 3.1, sz + 0.2), sz + 0.2, "plank", { w: 1.4, d: 0.9, h: 0.45, ry: -0.15 });
      chute(S, [o.x, o.y, o.z], [pb.x - 0.3, pb.top + 0.02, pb.z], "plank", 3, 0.45);
      label(S, "Saw bench", sx, sy + 2.6, sz); }

    // ---- the noria: a wheel of buckets turned by the river, pouring into a flume over the field (A4)
    const NZ = -3.2, NX = riverX(NZ) - 1.4;
    const nor = new T.Group(); nor.position.set(NX, 1.7, NZ); nor.rotation.y = Math.PI / 2; S.group.add(nor);
    const nspin = new T.Group(); nor.add(nspin);
    for (const s of [-0.35, 0.35]) put(nspin, new T.TorusGeometry(2.35, 0.08, 8, 48), E("millwheel"), 0, 0, s);
    for (let i = 0; i < 8; i++) { const a = i / 8 * Math.PI * 2; for (const s of [-0.35, 0.35]) { const sp = put(nspin, rbox(2.3, 0.08, 0.08, 0.02, 0.5), E("timber"), Math.cos(a) * 1.15, Math.sin(a) * 1.15, s); sp.geometry.translate(0, -0.04, 0); sp.rotation.z = a; } }
    for (let i = 0; i < 16; i++) { const a = i / 16 * Math.PI * 2, bk = new T.Group(); bk.position.set(Math.cos(a) * 2.35, Math.sin(a) * 2.35, 0); nspin.add(bk);
      put(bk, lathe([[0, -0.16], [0.13, -0.16], [0.17, -0.08], [0.18, 0.12], [0.16, 0.16]], 0.5, 14), matDS(E("barrel")), 0, 0, 0, { rx: Math.PI / 2 }); bk.userData.a = a; }
    put(nor, new T.CylinderGeometry(0.12, 0.12, 1.6, 12), E("iron"), 0, 0, 0, { rx: Math.PI / 2 });
    for (const s of [-1, 1]) { const ax = NX + s * 0.7; boardBetween(S.group, E("timber"), [ax, -1.0, NZ - 1.5], [ax, 1.75, NZ], 0.2, 0.18, 1, [1, 0, 0]); boardBetween(S.group, E("timber"), [ax, -1.0, NZ + 1.5], [ax, 1.75, NZ], 0.2, 0.18, 1, [1, 0, 0]); }
    S.anim.push((t, dt) => { nspin.rotation.z -= dt * 0.35 * clamp(AU.flow / P.fullFlow, 0, 1.25); });
    // ---- the aqueduct (survey, 2026-11-29: "Aquaducts too", "made of stone or wood"): from the noria's
    // head west past the field to a landing under the windmill's terrace. It drops a layer at each joint,
    // at least one every 4 cells, and carries the field's water and little boats of grain sacks. The one
    // line is built twice, a stone channel on arches and a plank flume on trestles; the toggle shows one.
    const AQ = { stone: new T.Group(), wood: new T.Group() }; S.group.add(AQ.stone, AQ.wood); S.aq = AQ; AQ.wood.visible = false;
    const aqTex = freshTex(E("riverwater")); S.aqTex = aqTex;
    const aqWater = PBD.litMaterial(aqTex, 0xffffff, { transparent: true, opacity: 0.88, depthWrite: false });
    const fallMat = PBD.litMaterial(aqTex, 0xcfe8f0, { transparent: true, opacity: 0.75, depthWrite: false, side: T.DoubleSide });
    // [from [x, z], to [x, z], channel floor y]: 3.1, 3.9 and 2.6 cells long
    const SEGS = [[[NX - 0.45, NZ], [6.8, NZ], 2.4], [[7.15, NZ], [-3.95, NZ], 1.4], [[-3.55, NZ - 0.05], [-10.2, -6.3], 0.4]];
    const uShape = (ho, hi, bot, top, r) => { const s = new T.Shape(); s.moveTo(-ho, bot); s.lineTo(ho, bot); s.lineTo(ho, top - r); s.quadraticCurveTo(ho, top, ho - r, top); s.lineTo(hi + r, top); s.quadraticCurveTo(hi, top, hi, top - r); s.lineTo(hi, r); s.quadraticCurveTo(hi, 0, hi - r, 0); s.lineTo(-hi + r, 0); s.quadraticCurveTo(-hi, 0, -hi, r); s.lineTo(-hi, top - r); s.quadraticCurveTo(-hi, top, -hi - r, top); s.lineTo(-ho + r, top); s.quadraticCurveTo(-ho, top, -ho, top - r); s.closePath(); return s; };
    // a U trough run along local +x for L metres, its rims rounded, its ends bevelled
    const troughGeo = (shape, L, bev, rep) => { const g = new T.ExtrudeGeometry(shape, { depth: L, bevelEnabled: bev > 0, bevelThickness: bev, bevelSize: bev * 0.7, bevelSegments: 2, curveSegments: 4 }); g.rotateY(Math.PI / 2); return planarUV(crease(g), rep); };
    const path = [];
    SEGS.forEach(([a, b, fy], si) => {
      const dx = b[0] - a[0], dz = b[1] - a[1], L = Math.hypot(dx, dz), ry = -Math.atan2(dz, dx), W = lx => [a[0] + dx / L * lx, a[1] + dz / L * lx];
      const mk = grp => { const g = new T.Group(); g.position.set(a[0], fy, a[1]); g.rotation.y = ry; grp.add(g); return g; };
      const gs = mk(AQ.stone), gw = mk(AQ.wood);
      // stone: a dressed channel, its cornice proud of an arcade cut through one wall
      put(gs, troughGeo(uShape(0.56, 0.3, -0.3, 0.42, 0.06), L, 0.03, 2), E("stone"));
      { const a0 = si === 0 ? 0.7 : 0.15, a1 = L - 0.15, gl = lx => Math.min(...[-0.6, 0, 0.6].map(o => S.gAt(...W(clamp(lx + o, 0, L))))) - fy;
        const yb = Math.min(gl(a0), gl(a1), gl((a0 + a1) / 2)) - 0.6, top = -0.3, sh = new T.Shape(); sh.moveTo(a0, yb); sh.lineTo(a1, yb); sh.lineTo(a1, top); sh.lineTo(a0, top); sh.closePath();
        const n = Math.max(1, Math.round((a1 - a0) / 2.4)), bay = (a1 - a0) / n;
        for (let i = 0; i < n; i++) { const x0 = a0 + i * bay + 0.32, x1 = a0 + (i + 1) * bay - 0.32, s2 = (x1 - x0) / 2, g0 = gl((x0 + x1) / 2), room = top - 0.26 - g0; if (room < 0.5) continue;
          const rv = Math.min(s2, room * 0.6), sp = top - 0.26 - rv, h = new T.Path(); h.moveTo(x0, g0 - 0.3); h.lineTo(x1, g0 - 0.3); h.lineTo(x1, sp); h.absellipse((x0 + x1) / 2, sp, s2, rv, 0, Math.PI, false); h.lineTo(x0, g0 - 0.3); sh.holes.push(h); }
        const ag = new T.ExtrudeGeometry(sh, { depth: 0.78, bevelEnabled: true, bevelThickness: 0.04, bevelSize: 0.03, bevelSegments: 2, curveSegments: 12 }); ag.translate(0, 0, -0.39); put(gs, planarUV(crease(ag), 2), E("stone")); }
      // wood: a plank flume, yoked across the top, on raked timber trestles
      put(gw, troughGeo(uShape(0.37, 0.3, -0.07, 0.36, 0.02), L, 0.015, 2), E("plank"));
      for (let lx = 0.5; lx < L - 0.2; lx += 1.4) put(gw, rbox(0.09, 0.07, 0.84, 0.025, 1), E("timber"), lx, 0.36, 0);
      const nT = Math.max(1, Math.round(L / 2.2));
      for (let i = 0; i <= nT; i++) { const lx = clamp(i * L / nT, 0.35, L - 0.35); if (si === 0 && lx < 0.9) continue; const gy = S.gAt(...W(lx)) - fy; if (gy > -0.25) continue;
        put(gw, rbox(0.14, 0.12, 1.0, 0.03, 1), E("timber"), lx, -0.19, 0);
        for (const s of [-1, 1]) boardBetween(gw, E("timber"), [lx, gy - 0.1, s * 0.62], [lx, -0.19, s * 0.36], 0.13, 0.13, 1, [1, 0, 0]);
        if (-0.19 - gy > 1.3) boardBetween(gw, E("timber"), [lx, gy + 0.35, -0.55], [lx, -0.55, 0.42], 0.08, 0.08, 1, [1, 0, 0]); }
      // the water in it, the head and the tail closed, a sheet falling at each step
      for (const grp of [gs, gw]) { const wg = new T.PlaneGeometry(L - 0.02, 0.58); wg.rotateX(-Math.PI / 2); wg.translate(L / 2, 0.34, 0); const uv = wg.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * L / 2, uv.getY(i) * 0.3); put(grp, wg, aqWater, 0, 0, 0, { cast: false }); }
      for (const lx of si === 0 ? [0.1] : si === 2 ? [L - 0.1] : []) { put(gs, rbox(0.2, 0.7, 1.1, 0.05, 2), E("stone"), lx, -0.3, 0); put(gw, rbox(0.07, 0.42, 0.72, 0.02, 2), E("plank"), lx, -0.07, 0); }
      if (si < 2) for (const grp of [gs, gw]) put(grp, new T.PlaneGeometry(0.5, 1.02), fallMat, L + 0.04, -0.2, 0, { ry: Math.PI / 2, cast: false });
      // the boats' way: along the water, down each step
      const y = fy + 0.34;
      if (si === 0) { const s0 = W(0.9); path.push([s0[0], y, s0[1]]); }
      else path.push([path[path.length - 1][0], y, path[path.length - 1][2]]);
      const e = W(si === 2 ? L - 0.75 : L); path.push([e[0], y, e[1]]);
    });
    S.anim.push((t, dt) => { aqTex.offset.x -= dt * 0.45 * clamp(AU.flow / P.fullFlow, 0, 1.25); });
    // little boats, two sacks of grain in each, floated from the landing by the field to the belt
    { const segL = [], at = d => { for (let i = 0; i < segL.length; i++) { if (d <= segL[i] || i === segL.length - 1) { const p = path[i], q = path[i + 1], f = segL[i] > 0 ? clamp(d / segL[i], 0, 1) : 1; return [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, p[2] + (q[2] - p[2]) * f]; } d -= segL[i]; } };
      for (let i = 0; i + 1 < path.length; i++) segL.push(Math.hypot(path[i + 1][0] - path[i][0], path[i + 1][1] - path[i][1], path[i + 1][2] - path[i][2]));
      const total = segL.reduce((a, b) => a + b, 0), BG = boatGeo(), SG = sackGeo(), boats = [];
      for (let i = 0; i < 3; i++) { const bt = new T.Group(); S.group.add(bt); put(bt, BG, matDS(E("plank")), 0, -0.1, 0);
        for (const [sx, rz] of [[-0.17, 0.2], [0.16, -0.18]]) put(bt, SG, E("linen"), sx, -0.07, 0, { rz }); boats.push(bt); }
      const place = (bt, d) => { const p = at(d), q = at(Math.min(total, d + 0.4)), r = at(Math.max(0, d - 0.4)); bt.position.set(...p); const hx2 = q[0] - r[0], hz2 = q[2] - r[2]; if (Math.hypot(hx2, hz2) > 1e-3) bt.rotation.y = -Math.atan2(hz2, hx2); };
      // the landing: boats are loaded from a bin on a stage by the field's edge
      S.mach.push((t, dt) => { S.boatT = ((S.boatT || 0) + dt * 0.55 * clamp(AU.flow / P.fullFlow, 0, 1.25)) % total; boats.forEach((bt, i) => place(bt, (S.boatT + i * total / 3) % total)); });
      S.parked.push(() => boats.forEach((bt, i) => place(bt, [0.28, 0.5, 0.86][i] * total))); }
    { const lx = 1.0, lz = NZ - 1.25, g = new T.Group(); g.position.set(lx, 0, lz); S.group.add(g);
      for (const [px, pz] of [[-0.8, -0.5], [0.8, -0.5], [-0.8, 0.5], [0.8, 0.5]]) put(g, rbox(0.13, 0.5, 0.13, 0.03, 1), E("timber"), px, 0, pz);
      put(g, rbox(1.9, 0.1, 1.2, 0.03, 2), E("boards"), 0, 0.5, 0);
      bin(S, lx - 0.25, 0.6, lz - 0.05, "grain", { w: 1.0, d: 0.8, h: 0.55 });
      for (const [sx, sz, ry] of [[0.55, -0.25, 0.3], [0.62, 0.25, -0.4]]) put(g, sackGeo(), E("linen"), sx, 0.6, sz, { ry });
      boardBetween(S.group, E("timber"), [lx + 1.0, 0, lz + 0.55], [lx + 0.95, 0.6, lz + 0.1], 0.32, 0.06, 1); // a step up to it
      label(S, "Grain landing", lx, 2.6, lz); }
    // spouts from the channel's side: one to the field's edge, one to the water trough
    const spout = (a, b) => { const w = 0.3, dir = [b[0] - a[0], 0, b[2] - a[2]], L = Math.hypot(dir[0], dir[2]), side = [-dir[2] / L, 0, dir[0] / L];
      boardBetween(S.group, E("plank"), a, b, w, 0.04, 2);
      for (const s of [-1, 1]) { const o = side.map(c => c * s * (w / 2)); boardBetween(S.group, E("plank"), [a[0] + o[0], a[1] + 0.12, a[2] + o[2]], [b[0] + o[0], b[1] + 0.12, b[2] + o[2]], 0.04, 0.15, 2, side.map(c => c * s)); }
      const fall = put(S.group, new T.PlaneGeometry(0.22, b[1] - 0.05), fallMat, b[0] + dir[0] / L * 0.08, (b[1] - 0.05) / 2, b[2] + dir[2] / L * 0.08, { cast: false }); fall.rotation.y = Math.atan2(dir[0], dir[2]); };
    spout([FE[0], 1.66, NZ - 0.34], [FE[0], 1.05, NZ - 1.35]);
    spout([FE[0] + 0.5, 1.66, NZ + 0.34], [FE[0] + 0.5, 1.0, NZ + 1.45]);
    { const tz = FE[1] + 2.0, tr = new T.Group(); tr.position.set(FE[0] + 0.5, 0, tz); S.group.add(tr);
      put(tr, rbox(1.9, 0.55, 0.8, 0.05, 2), E("plank")); put(tr, new T.PlaneGeometry(1.7, 0.6), PBD.litMaterial(texOf(E("still_water")), 0x9ac8e0, { transparent: true, opacity: 0.85 }), 0, 0.5, 0, { rx: -Math.PI / 2, cast: false });
      label(S, "Water trough", FE[0] + 0.5, 1.4, tz + 0.5); }
    label(S, "Noria", NX, 5.0, NZ); label(S, "Aqueduct", 9.0, 3.5, NZ);
    // the look-at line, as the game shows it on a crop: a watered one and a dry one
    tag(S, "Wheat &middot; Watered", FE[0] - 1.0, 1.4, -6.4, "look"); tag(S, "Needs water 18h left", 11.8, 0.9, -12.6, "look");
    // ---- the pen: a fence of poles, its feed trough under a hopper of mash (A5)
    { const px = 4.5, pz = 2.4, rx = 4.6, rz = 3.0, posts = [];
      for (let i = 0; i < 14; i++) { const a = i / 14 * Math.PI * 2, x = px + Math.cos(a) * rx, z = pz + Math.sin(a) * rz; if (i === 3) continue; posts.push([x, z]); put(S.group, lathe([[0.09, 0], [0.08, 0.9], [0.06, 1.15], [0, 1.18]], 1, 10), E("poles"), x, S.gAt(x, z), z); }
      for (let i = 0; i < posts.length; i++) { const a = posts[i], b = posts[(i + 1) % posts.length]; if (Math.hypot(b[0] - a[0], b[1] - a[1]) > 3) continue; for (const h of [0.45, 0.9]) boardBetween(S.group, E("poles"), [a[0], h + S.gAt(...a), a[1]], [b[0], h + S.gAt(...b), b[1]], 0.08, 0.1, 2); }
      const tx = px - 2.6, tz = pz + 0.6, tg = new T.Group(); tg.position.set(tx, 0, tz); tg.rotation.y = Math.PI / 2; S.group.add(tg);
      put(tg, rbox(1.8, 0.45, 0.7, 0.05, 2), E("plank")); put(tg, rbox(1.6, 0.06, 0.5, 0.03, 0.5), E("mash"), 0, 0.37, 0);
      for (const s of [-0.75, 0.75]) put(tg, rbox(0.12, 1.75, 0.12, 0.03, 1), E("timber"), s, 0, -0.35);
      put(tg, rbox(1.7, 0.1, 0.12, 0.03, 1), E("timber"), 0, 1.6, -0.35);
      hopper(S, tg, 0, 1.0, 0, "mash", 1.0, 0.35, 0.65); put(tg, rbox(0.3, 0.42, 0.3, 0.04, 1), E("plank"), 0, 0.62, 0.0);
      label(S, "Auto-feeder", tx + 0.6, 2.1, tz + 1.0); }
    // ---- the fish trap: a wicker cone in the current, staked to the bank (A6)
    { const z = 7.4, x = riverX(z) - 0.4, g = new T.Group(); g.position.set(x, -0.5, z); g.rotation.set(Math.PI / 2, 0, 0.08); S.group.add(g);
      put(g, lathe([[0.0, -0.9], [0.18, -0.85], [0.36, -0.5], [0.45, 0], [0.46, 0.55], [0.4, 0.6]], 1, 18), matDS(E("reed")));
      put(g, lathe([[0.4, 0.58], [0.2, 0.3], [0.08, 0.1], [0.07, 0.05]], 1, 18), matDS(E("reed")));
      const kx = riverX(z) - 3.1; put(S.group, lathe([[0.06, 0], [0.05, 1.2], [0, 1.3]], 1, 8), E("timber"), kx, S.gAt(kx, z), z + 0.3);
      put(S.group, new T.TubeGeometry(new T.QuadraticBezierCurve3(new T.Vector3(kx, 1.0, z + 0.3), new T.Vector3((kx + x) / 2, 0.1, z + 0.15), new T.Vector3(x - 0.3, -0.3, z - 0.4)), 8, 0.02, 5, false), E("rope"), 0, 0, 0, { cast: false });
      label(S, "Fish trap", x, 1.2, z); }

    // ---- the water mill on the river to the south, and the line to the yard
    const MZ = 13, MX = riverX(MZ) - 6.2; S.mill = waterMill(S, MX, 0, MZ, riverX(MZ) - 1.2, -0.35);
    const mp = [[MX - 2.2, MZ - 3.4], [MX - 10.4, MZ - 4.4], [MX - 18.2, MZ - 4.6], [MX - 25.4, MZ - 6.6]], main = mp.map(([x, z], i) => pole(S, x, z, { ang: lineAng(mp[Math.max(0, i - 1)], mp[Math.max(1, i)]) }));
    wire(S.group, S.mill.lead, main[0].tips[0], 0.25); wire(S.group, [S.mill.lead[0], S.mill.lead[1], S.mill.lead[2] - 0.3], main[0].tips[1], 0.25);
    for (let i = 1; i < main.length; i++) string(S, main[i - 1], main[i], 0.5);
    // a lever on the saw bench's pole, a daylight switch at the foot of the lamp branch (A7)
    const box = (p, k) => { put(S.group, rbox(0.34, 0.46, 0.2, 0.05, 0.5), E("iron"), p.x + 0.0, p.y + 1.3, p.z + 0.2); if (k === "day") put(S.group, lathe([[0, 0.16], [0.08, 0.13], [0.11, 0.05], [0.11, 0], [0, 0]], 0.25, 14), "glow:m:tex_white#cfe8ff", p.x, p.y + 1.76, p.z + 0.2, { cast: false }); else { const h = put(S.group, rbox(0.05, 0.36, 0.05, 0.015, 0.5), E("timber"), p.x + 0.14, p.y + 1.45, p.z + 0.32); h.rotation.z = 0.6; S.leverH = h; } };
    box(main[2], "lever"); label(S, "Lever", main[2].x, main[2].y + 2.4, main[2].z);
    const bp = [[-1.0, 4.6], [-2.0, -1.6], [-1.6, -7.8]], br = bp.map(([x, z], i) => pole(S, x, z, { ang: lineAng(bp[Math.max(0, i - 1)], bp[Math.max(1, i)]) }));
    string(S, main[1], br[0], 0.4); string(S, br[0], br[1], 0.45); string(S, br[1], br[2], 0.45); box(br[0], "day"); label(S, "Daylight switch", br[0].x, br[0].y + 2.5, br[0].z);
    br.forEach(p => { lampOn(S, p.x, p.top - 1.9, p.z, 0.1, "day"); lampOn(S, p.x, p.top - 1.9, p.z, 0.1 + Math.PI, "day"); });
    // a lamp on the line's last pole, over the grinder and the chute
    { const p = main[3]; lampOn(S, p.x, p.top - 1.9, p.z, Math.atan2(GZ - p.z, GX - p.x), "day"); }
    // ---- a powered belt (survey G24: power runs belts): two cells from the aqueduct's tail up onto the
    // terrace, sacks from the boats to a grain bin beside the windmill's floor
    { const gb2 = bin(S, -14.1, S.gAt(-14.1, -8.9), -8.9, "grain", { w: 1.1, d: 0.9, h: 0.5, ry: 0.6 });
      const a = [-10.75, 0.98, -6.62], b = [-13.75, gb2.top + 0.18, -8.68];
      const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2], L = Math.hypot(dx, dy, dz), w = 0.5;
      const xa = new T.Vector3(dx, dy, dz).normalize(), za = new T.Vector3().crossVectors(xa, new T.Vector3(0, 1, 0)).normalize(), ya = new T.Vector3().crossVectors(za, xa);
      const g = new T.Group(); g.position.set(...a); g.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(xa, ya, za)); S.group.add(g);
      const bt = freshTex(E("hide")); const band = put(g, rbox(L + 0.2, 0.05, w, 0.02, 1), PBD.litMaterial(bt, 0xffffff), L / 2, -0.05, 0); void band;
      for (const s of [-1, 1]) put(g, rbox(L + 0.3, 0.2, 0.06, 0.02, 1), E("timber"), L / 2, -0.17, s * (w / 2 + 0.04));
      for (const x of [-0.1, L + 0.1]) put(g, new T.CylinderGeometry(0.075, 0.075, w + 0.04, 16), E("iron"), x, -0.08, 0, { rx: Math.PI / 2 });
      const cleats = []; for (let i = 0; i < 7; i++) cleats.push(put(g, rbox(0.05, 0.05, w - 0.06, 0.015, 0.5), E("timber"), 0, 0, 0));
      const SG = sackGeo(), sacks = [0, 1].map(() => put(g, SG, E("linen"), 0, 0.01, 0, { rz: Math.PI / 2 - 0.1 }));
      const lay = f => { cleats.forEach((c, i) => c.position.x = ((f + i / cleats.length) % 1) * L); sacks.forEach((s2, i) => s2.position.x = 0.15 + ((f * 0.5 + i / 2 + 0.07) % 1) * (L - 0.3)); };
      // legs at the foot, the middle and the head
      for (const f of [0.05, 0.5, 0.95]) { const x = a[0] + dx * f, z = a[2] + dz * f, y = a[1] + dy * f - 0.27; for (const s of [-1, 1]) { const px = x + za.x * s * 0.3, pz = z + za.z * s * 0.3, gy = S.gAt(px, pz); if (y - gy > 0.1) put(S.group, lathe([[0.065, 0], [0.055, y - gy], [0, y - gy + 0.01]], 1, 10), E("timber"), px, gy, pz); } }
      const mx = a[0] - za.x * 0.85, mz = a[2] - za.z * 0.85, pul = motor(S, S.group, mx, S.gAt(mx, mz), mz, -Math.atan2(za.z, za.x) + Math.PI / 2, [a[0], a[1] - 0.08, a[2]]);
      S.mach.push((t, dt) => { const k = S.shareOf("belt"); S.beltT = ((S.beltT || 0) + dt * 0.35 * k) % 1; lay(S.beltT); bt.offset.x -= dt * 0.35 * k * L; pul.rotation.x += dt * 10 * k; });
      S.parked.push(() => lay(0.1));
      // its pole off the lamp branch, a lamp over the tail of the aqueduct
      const bpP = pole(S, -8.4, -4.2, { ang: lineAng([br[1].x, br[1].z], [-8.4, -4.2]) }); string(S, br[1], bpP, 0.45);
      wire(S.group, bpP.tips[0], [mx, S.gAt(mx, mz) + 0.55, mz], 0.35);
      lampOn(S, bpP.x, bpP.top - 1.9, bpP.z, Math.atan2(a[2] - bpP.z, a[0] - bpP.x), "day");
      label(S, "Belt", a[0], a[1] + 1.1, a[2]); label(S, "Grain bin", gb2.x, gb2.top + 1.3, gb2.z); }
    finish(S);
    S.cam = { tx: -1, ty: 1.5, tz: 1, dist: 52, yaw: 0.5, pitch: 0.55 };
    S.parked.forEach(f => f());
    // the network: grinder 2.0, mixer 2.5 and the belt 0.5 always; the saw bench 2.0 on its lever;
    // lamps on the daylight switch at night (early-automation design 3)
    S.net = () => { const sup = millKW(AU.flow, AU.sluice), lamps = ST.night ? S.bulbs.length * P.lampKW : 0, dem = 2.0 + 2.5 + 0.5 + (AU.saw ? 2.0 : 0) + lamps; return { sup, dem, share: shareOf(sup, dem), lamps, ws: windShare(AU.wind, AU.calm) }; };
    S.share = () => S.net().share;
    S.shareOf = k => k === "saw" && !AU.saw ? 0 : S.net().share;
    S.anim.push((t, dt) => {
      const n = S.net(); S.wind.sails.rotation.z -= dt * 1.3 * n.ws * (AU.wind / 9);
      S.mill.spin.rotation.z -= dt * 0.9 * (AU.sluice ? clamp(AU.flow / P.fullFlow, 0, 1.25) : 0); S.water.offset.y -= dt * 0.18 * Math.max(0.2, AU.flow);
      const gt = AU.sluice ? S.mill.gate.userData.up : S.mill.gate.userData.down; S.mill.gate.position.y += (gt - S.mill.gate.position.y) * Math.min(1, dt * 4);
      if (S.leverH) S.leverH.rotation.z = AU.saw ? -0.6 : 0.6;
      S.aq.stone.visible = !AU.wood; S.aq.wood.visible = AU.wood;
      const lit = ST.night ? n.share : 0;
      for (const b of S.bulbs) { b.L.p = b.L.full * lit; b.m.color.setRGB(...(ST.night ? [0.18 + 0.82 * lit, 0.15 + 0.79 * lit, 0.12 + 0.63 * lit] : [0.36, 0.36, 0.34])); }
    });
    S.status = () => { const n = S.net(); return `automation | ${ST.run ? "running" : "machines still"} | line ${n.dem.toFixed(1)} of ${n.sup.toFixed(1)} kW | power ${Math.round(n.share * 100)}% | lamps ${ST.night ? "on" : "off by daylight"}`; };
    S.hot = [["e:icon-grinder", "Hopper", 4], ["e:icon-crate", "Bin", 4], ["e:icon-planks", "Chute", 12], ["e:icon-wheel", "Noria", 1], ["e:icon-water-bucket", "Aqueduct", 12], ["e:icon-motor", "Belt", 2], ["e:icon-feed-mash", "Feed mash", 24], ["e:icon-perch", "Fish trap", 2], ["e:icon-electric-lamp", "Daylight switch", 1], ["g:hand", "Hand"]];
    S.sel = 0;
    return S;
  }

  // ---------------------------------------------------------------- the side panels
  const pct = v => Math.round(v * 100) + "%";
  const meter = (sup, dem) => { const mx = Math.max(sup, dem, 0.1); return `<div class="sdbar" aria-hidden="true"><i class="sup" style="width:${sup / mx * 100}%"></i><i class="dem" style="width:${dem / mx * 100}%"></i></div>`; };
  function side(el) {
    const S = CUR, A = ST.tab === "early-grid" ? EG : AU;
    const mills = `<div class="field"><span>Water mill</span><div class="seg"><button class="btn" id="eSl" aria-pressed="${!A.sluice}">${A.sluice ? "Shut sluice" : "Open sluice"}</button><button class="btn" id="eCalm" aria-pressed="${A.calm}">${A.calm ? "Wind back" : "Calm"}</button></div>
      <span>River flow <b id="eFv">${A.flow.toFixed(1)}</b> m/s</span><input type="range" id="eFlow" min="0" max="1.5" step="0.1" value="${A.flow}" aria-label="River flow">
      <span>Wind <b id="eWv">${A.wind}</b> m/s</span><input type="range" id="eWind" min="0" max="25" step="1" value="${A.wind}" aria-label="Wind"></div>`;
    const line = `<div class="field"><span>The line</span><div class="sd" id="eSd"></div></div>`;
    if (ST.tab === "early-grid") {
      el.innerHTML = mills + line + `<div class="field"><span>On the line</span><div class="rows" id="eRows"></div></div><div class="field"><span>Windmill</span><div class="sd" id="eWm"></div></div>`;
    } else {
      el.innerHTML = mills + line + `<div class="field"><span>Aqueduct</span><div class="seg"><button class="btn" id="eStone" aria-pressed="${!AU.wood}">Stone</button><button class="btn" id="eWood" aria-pressed="${AU.wood}">Wood</button></div></div><div class="field"><span>Saw bench lever</span><div class="seg"><button class="btn" id="eSaw" aria-pressed="${AU.saw}">${AU.saw ? "On" : "Off"}</button></div></div><div class="field"><span>The set</span><div class="rows" id="eRows"></div></div>`;
    }
    const upd = () => {
      const n = S.net(), sh = n.share;
      $("eSd").innerHTML = `<div>${n.sup.toFixed(1)} kW made, ${n.dem.toFixed(1)} kW asked</div>${meter(n.sup, n.dem)}<div>Power <b style="color:${sh >= 1 ? "var(--ok)" : sh > 0 ? "var(--amber)" : "var(--warn)"}">${n.sup <= 0 ? "none" : pct(sh)}</b>${!A.sluice ? " &middot; sluice shut" : ""}</div>`;
      if (ST.tab === "early-grid") {
        $("eRows").innerHTML = APPL.map(([k, nm, kw, ic]) => { const on = EG.on[k], d = k === "lamps" ? n.lamps * P.lampKW : kw; return `<div class="row ${on ? "" : "dim"}"><span>${img(ic)}</span><span><button class="btn" data-ap="${k}" aria-pressed="${on}" style="padding:2px 7px">${nm}</button></span><span class="v">${on ? d.toFixed(1) + " kW &middot; " + (n.sup > 0 ? pct(sh) : "stopped") : "off"}</span></div>`; }).join("");
        for (const b of el.querySelectorAll("[data-ap]")) b.addEventListener("click", () => { EG.on[b.dataset.ap] = !EG.on[b.dataset.ap]; upd(); });
        $("eWm").innerHTML = `<div>Shaft ${(3 * n.ws).toFixed(1)} of 3.0 kW &middot; ${n.ws > 0 ? "grinding " + pct(n.ws) : EG.calm || EG.wind < 3 ? "no wind" : "furled"}</div>${meter(3 * n.ws, 3)}`;
      } else {
        const ws = n.ws, rows = [
          ["e:icon-flour", "Windmill stones", "Wind", ws > 0 ? Math.round(20 * ws) + " flour a min" : "No wind"],
          ["e:icon-crushed-stone", "Motor grinder", "Electric", n.sup > 0 ? Math.round(90 * sh) + " crushed a min" : "No power"],
          ["e:icon-gravel", "Motor mixer", "Electric", n.sup > 0 ? Math.round(80 * sh) + " gravel a min" : "No power"],
          ["e:icon-planks", "Saw bench", "Electric", !AU.saw ? "Lever off" : n.sup > 0 ? Math.round(120 * sh) + " planks a min" : "No power"],
          ["e:icon-crate", "Chutes", "Gravity", "2 a second"],
          ["e:icon-wheel", "Noria", "Water", AU.flow > 0 ? "Lifting water" : "Still"],
          ["e:icon-water-bucket", AU.wood ? "Aqueduct, wood" : "Aqueduct, stone", "Water", AU.flow > 0 ? "Water and 3 boats" : "Still"],
          ["e:icon-water-drop", "Field", "Water", AU.flow > 0 ? "12 cells watered" : "Needs water"],
          ["e:icon-motor", "Belt", "Electric", n.sup > 0 ? Math.round(40 * sh) + " sacks a min" : "No power"],
          ["e:icon-feed-mash", "Auto-feeder", "Gravity", "Pen fed"],
          ["e:icon-perch", "Fish trap", "Water", AU.flow > 0 ? "1 fish in 10 min" : "Still"],
          ["e:icon-electric-lamp", "Daylight switch", "Electric", ST.night ? "Lamps on, " + (n.sup > 0 ? pct(sh) : "dark") : "Lamps off"]];
        $("eRows").innerHTML = rows.map(([ic, nm, dr, st]) => `<div class="row"><span>${img(ic)}</span><span>${nm}<br><small style="color:var(--muted)">${dr}</small></span><span class="v">${st}</span></div>`).join("");
      }
      status();
    };
    $("eSl").addEventListener("click", () => { A.sluice = !A.sluice; history.replaceState(null, "", "#" + hashFor()); side(el); });
    $("eCalm").addEventListener("click", () => { A.calm = !A.calm; history.replaceState(null, "", "#" + hashFor()); side(el); });
    $("eFlow").addEventListener("input", e => { A.flow = +e.target.value; $("eFv").textContent = A.flow.toFixed(1); upd(); });
    $("eWind").addEventListener("input", e => { A.wind = +e.target.value; $("eWv").textContent = A.wind; upd(); });
    if ($("eSaw")) $("eSaw").addEventListener("click", () => { AU.saw = !AU.saw; side(el); });
    for (const [id, v] of [["eStone", false], ["eWood", true]]) if ($(id)) $(id).addEventListener("click", () => { AU.wood = v; history.replaceState(null, "", "#" + hashFor()); side(el); });
    upd(); S.upd = upd;
  }

  // ---------------------------------------------------------------- the notes, for the info modal
  const NOTES = {
    "early-grid": `<section><div class="sec-head"><div class="eyebrow">Early grid &middot; openspec/changes/early-power, design 13</div><h2>How power works</h2>
      <p class="lede">The owner, 2026-11-29: "mockup stuff for rest of phase 4, propose how were gonna do power stuff". A windmill on a rise grinds food on its own shaft. A water mill on the river turns a dynamo: 6 kW at a flow of 1.2 m/s. Copper wire on wood poles carries it to a farmstead with a motor grinder, a motor mixer, a forge's bellows and a row of lamps. There are no batteries: power is used as it is made.</p></div>
      <div class="cards">
        <div class="card"><h3>The network</h3><p>Mills, poles and appliances are stored records. A pole joins every pole within 4 cells; a mill or appliance joins a pole within 1 cell. The network is derived from them, never saved, and rebuilt when a pole is set or broken. Break the middle pole and the far half has no supply: its lamps go dark and its machines wait.</p></div>
        <div class="card"><h3>The tick and the share</h3><p>Once a world second the server adds up each network's supply and demand. The share is supply over demand, at most 1, rounded down to twentieths. Every appliance on the network runs at that share and every lamp burns at it. No priority: the player decides what runs by what is on the line.</p></div>
        <div class="card"><h3>Supply</h3><p>Water mill: 6 kW times the river's flow over 1.2 m/s, a minute's mean, so a ripple is not a brownout. A shut sluice is 0 at once. Windmill: shaft only, 0 below 3 m/s, rising to full at 8, furled above 20; worth 3 kW on the readout.</p></div>
        <div class="card"><h3>Demand</h3><p>Motor grinder 2.0 kW, motor mixer 2.5, bellows 1.5, a lamp 0.1, each only while it works. With all of it on, 6.0 kW is asked for 7.0: everything runs at 85% and the lamps dim to match. Shut the sluice and it is 0: the wheel stands, the lamps go out, the grinder stops mid-job and finishes later.</p></div>
        <div class="card"><h3>What the player sees</h3><p>The lamps are the meter. Looking at a pole or mill: "Power 85%", "No power", "Sluice shut". A station's panel has a power row. No HUD meter while walking.</p></div>
        <div class="card"><h3>Saves and multiplayer</h3><p>Stored: mills and their sluice, poles, appliance fittings, switches, a station's checkpoint when the share changes. Derived: networks, supply, demand, share, wind and flow. One rule in <span class="src">pbd_core::power</span>, run by the server; clients get each network's share and draw from it.</p></div>
        <div class="card"><h3>Into M20's tier II</h3><p>The same network with bigger nodes: the wind turbine and the hydro dam are new sources, M20's heavier wire re-strings the same poles from 20 kW to 2,000. The share rule is M20's brownout rule. No battery yet.</p></div>
      </div>
      <div class="qs"><div class="q"><h3>Open: the brownout rule</h3><p>(a) everything slows by one share; (b) lamps first, then machines; (c) the line trips off. <span class="rec"><b>Recommended: (a)</b>, one rule a player reads from the lamps.</span></p></div>
      <div class="q"><h3>Open: a power readout while walking</h3><p>(a) none, the lamps and the look-at line; (b) a HUD line near a pole; (c) a networks overlay key. <span class="rec"><b>Recommended: (a)</b> now, (c) with M20.</span></p></div></div></section>`,
    automation: `<section><div class="sec-head"><div class="eyebrow">Automation &middot; openspec/changes/early-automation</div><h2>What the mills can run on their own</h2>
      <p class="lede">The owner, 2026-11-29: "what kind of automations we cando". Phase 4's set, before phase 5's minecart track. Each takes a chore the first loop already has and lets a mill do it. From the survey the same day, aqueducts join the set ("Aquaducts too", "made of stone or wood"), crops need water, and power runs conveyor belts. Run machines moves the goods and the boats (off until pressed); the sails, the wheels and the water move because the wind and the river move them. Night turns the lamps on through the daylight switch. The Aqueduct buttons show the same line built in stone or in wood.</p></div>
      <div class="tbl"><table><thead><tr><th>Piece</th><th>Drive</th><th>What it does</th><th>Rate at full power</th><th>Loop</th></tr></thead><tbody>
        <tr><td>Hopper and bin</td><td>Wind or electric</td><td>A powered station with a standing order takes inputs from its hopper and drops outputs in its bin</td><td class="num">windmill 20 flour/min</td><td>Cooking, herding</td></tr>
        <tr><td>Chute</td><td>Gravity</td><td>A bin into a hopper up to 2 cells away, a layer down per 2 cells</td><td class="num">2 items/s</td><td>Crafting</td></tr>
        <tr><td>Motor grinder and mixer</td><td>Electric</td><td>Stone to crushed stone to road gravel, chained by a chute</td><td class="num">90 crushed, 80 gravel/min</td><td>Crafting, roads</td></tr>
        <tr><td>Saw bench</td><td>Electric or wind</td><td>1 log to 6 planks (4 by hand)</td><td class="num">120 planks/min</td><td>Crafting</td></tr>
        <tr><td>Noria</td><td>Water</td><td>A wheel of buckets turned by the river lifts water 3 layers into the head of an aqueduct</td><td class="num">enough for 1 aqueduct</td><td>Farming, herding</td></tr>
        <tr><td>Aqueduct</td><td>Water</td><td>A channel, stone on arches or a plank flume on trestles, stepping down a layer at least every 4 cells. Carries the water it was fed (fresh from a river, salt from the sea) to spouts on its sides, and floats items in little boats from a landing to its tail</td><td class="num">3 boats, 2 sacks each</td><td>Farming, herding, all</td></tr>
        <tr><td>Belt</td><td>Electric</td><td>Carries goods level or uphill, from a bin or an aqueduct's tail to a hopper or a bin</td><td class="num">0.5 kW, 40 sacks/min</td><td>All</td></tr>
        <tr><td>Auto-feeder</td><td>Gravity</td><td>A hopper over a feed trough keeps it full</td><td class="num">4 slots</td><td>Herding</td></tr>
        <tr><td>Fish trap</td><td>Water</td><td>Small common fish from the cell's fish map</td><td class="num">1 per 10 min, 6 slots</td><td>Fishing</td></tr>
        <tr><td>Daylight switch, lever</td><td>Electric</td><td>Lamps past it on at dusk, off at dawn; a lever cuts the line past it</td><td class="num">draws nothing</td><td>All</td></tr>
        <tr><td>Hired hand</td><td>Hand</td><td>Works one hand station from hopper to bin by day</td><td class="num">3 coins a day</td><td>Crafting</td></tr>
        <tr><td>Electric fence</td><td>Electric</td><td>Survival only: a predator that touches it turns away</td><td class="num">0.05 kW a cell</td><td>Herding</td></tr></tbody></table></div>
      <div class="cards">
        <div class="card"><h3>Crops need water</h3><p>The owner (G16): "Crops without water will have : need water 24 hours left. More water speeds up growth, too much water slows growth". A planted cell with no water counts down 24 world hours; looking at it reads "Needs water 18h left", and at 0 the crop dies. Rain, a watering can or a spout resets it. Water speeds growth up to a best amount; past it, a waterlogged cell grows slower again. The field here: the cells within 2 of the spout are watered and stand tall; the rest are dry and short.</p></div>
        <div class="card"><h3>The aqueduct's water and boats</h3><p>Its water is the source's: a noria on a river fills it fresh, one on the shore fills it salt, and salt water on a field does it no good. Every step is a small fall. A boat is an item stack in a slot of the channel, not an entity: the settle moves the slots along. Loaded from a bin beside a landing, unloaded at the tail into a bin or onto a belt.</p></div>
        <div class="card"><h3>The decision it makes</h3><p>One water mill, 6 kW. Grinder, mixer and the belt: 5.0 kW by day. The eight lamps come on at night: 5.8. Turn the saw bench's lever on at night: 7.8 asked, everything at 75%, until the lever goes off or a second mill is built.</p></div>
        <div class="card"><h3>Stays manual</h3><p>Fishing with the rod, planting and harvest, cooking, taming and collecting, tools at the workbench, mining. Cut: the sprinkler (pipes are phase 5), the trip-hammer, a timer, sensors and logic (phase 6), the weir (with the dam, tier II).</p></div>
        <div class="card"><h3>Waits for phase 5</h3><p>Minecart track, and coal and oil power. Belts and aqueducts came forward to phase 4 (survey, 2026-11-29).</p></div>
        <div class="card"><h3>Saves and the server</h3><p>Every piece is a stored record. The automation world process settles each chain every 10 world seconds as one journal line, and when a piece is opened; a player's take is never put back. The server runs <span class="src">pbd_core::automation</span>; clients draw the goods and the boats from each settle. Nothing in transit is an entity.</p></div>
      </div>
      <div class="qs"><div class="q"><h3>Decided: watering (survey G16, 2026-11-29)</h3><p>(b) crops need water: 24 hours dry and the crop dies; more water grows it faster, too much slower.</p></div>
      <div class="q"><h3>Decided: belts and aqueducts (survey, 2026-11-29)</h3><p>Both in phase 4. Power runs belts (G24). Aqueducts in stone or wood carry water and little boats of items.</p></div>
      <div class="q"><h3>Open: chutes fall only</h3><p>(a) gravity only, a layer down per 2 cells; (b) flat chutes too; (c) no chutes, belts only. <span class="rec"><b>Recommended: (a)</b>, so belts are the thing that moves goods level.</span></p></div>
      <div class="q"><h3>Open: lamps burn by day</h3><p>(a) a lamp on the line is on until a switch says otherwise; (b) every lamp turns itself off by day. <span class="rec"><b>Recommended: (a)</b>, it makes the daylight switch worth building.</span></p></div></div></section>`,
  };

  // the hash flags a tab keeps (#early-grid-shut-calm-night, #automation-saw-wood-night)
  const flags = tab => tab === "early-grid" ? (EG.sluice ? "" : "-shut") + (EG.calm ? "-calm" : "") : tab === "automation" ? (AU.sluice ? "" : "-shut") + (AU.calm ? "-calm" : "") + (AU.saw ? "-saw" : "") + (AU.wood ? "-wood" : "") : "";
  function read(tab, parts) { const A = tab === "early-grid" ? EG : AU; A.sluice = !parts.includes("shut"); A.calm = parts.includes("calm"); if (tab === "automation") { AU.saw = parts.includes("saw"); AU.wood = parts.includes("wood"); } }
  // still poses for screenshots: park the goods partway down their chutes
  function park(S) { (S.parked || []).forEach(f => f()); }
  window.EARLY = { REP, buildEarlyGrid, buildAutomation, side, NOTES, flags, read, park, EG, AU, TABS: ["early-grid", "automation"],
    // the shared kit, for M20's later tabs (industry/smelting.js)
    KIT: { waterMill, windmill, rbox, lathe, put, matDS, boardBetween, crease, planarUV, hopperGeo, river, sackGeo, wire, ground, pole, lineAng, string, lampOn, lampPostAt, pad, heapGeo, bin, hopper, motor, forge, treeOn, label, P, shareOf } };
})();
