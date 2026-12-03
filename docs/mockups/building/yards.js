// yards.js: M6's Yards tab (openspec/changes/vehicle-yards, design 8 to 11).
//
// The owner, 2026-12-03: "can you show me what the whole ship yard and hangar looks like built
// into hex terrain? make a mockup with a slider to show me building progression for each".
//
// One yard at a time on the game's cells (2.833 m flat to flat, 1 m layers), its ground the
// terrain atlas's tiles, and a slider that builds it piece by piece from bare ground:
// - the shipyard follows the game (pbd_core::building::shipyard): the blueprints.ron row's basin,
//   10 cells by 5 rows, its floor 7 layers below the sea and its coping 1 over it, built in three
//   stages. Stage 1 digs the basin top layer first, landward first, the seaward bank left standing
//   against the sea; stage 2 stands the caisson gate, cuts the bank behind it, lays the floor,
//   the stepped walls, the keel blocks, the rails, the gantry, the pump house and the office; stage
//   3 stands a scaffold bay down each long side, a board walk every 3 layers. The gate, keel
//   blocks, pump house, office, gantry crane and coping lamps are the game's baked props
//   (assets/models/props/shipyard_props.glb), textured from the settlement set as its manifest
//   says; the floor, walls, rails and staging are cut here as the game cuts them;
// - the hangar and the airship hangar have no stages in the game yet, so the stages are the
//   Aerial view tab's: floor and apron, walls, the iron barrel roof, doors and bench (and the
//   mooring mast), lamps.
// Lit at night by its own lamps and windows, each lighting what is near it (scene-kit.js's
// per-pixel block light), the moon dim. One 3D view: made when the tab first opens, drawn only
// while it is open and only when something changed. Nothing moves on its own.
"use strict";
(function () {
  const $ = id => document.getElementById(id);
  if (!$("ycv")) return;
  const W = PBD.W, R = PBD.R, ROW = PBD.ROW;
  const DIRS = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]];
  const K = (q, r) => q + "," + r;
  const KC = c => c[0] + "," + c[1];
  const hx = (q, r) => W * (q + r / 2), hz = (q, r) => ROW * r;
  const cx = c => hx(c[0], c[1]), cz = c => hz(c[0], c[1]);
  const corner = (q, r, k) => { const a = (60 * k - 30) * Math.PI / 180; return [hx(q, r) + R * Math.cos(a), hz(q, r) + R * Math.sin(a)]; };
  const hexPts = (q, r) => [0, 1, 2, 3, 4, 5].map(k => corner(q, r, k));
  const step = (c, d) => [c[0] + DIRS[(d + 6) % 6][0], c[1] + DIRS[(d + 6) % 6][1]];
  const dvec = d => [Math.cos(d * Math.PI / 3), Math.sin(d * Math.PI / 3)];
  const hexDist = (q, r) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
  const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
  const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const hash2 = PBD.hash2;
  const cmpHex = (a, b) => a[0] - b[0] || a[1] - b[1];
  const norm2 = (x, z) => { const l = Math.hypot(x, z) || 1; return [x / l, z / l]; };
  const toAx = PBD.toAx;
  // The plan cell under a point, in cell radii (pbd_core::building::presets::nearest).
  function nearestU(x, z) { const r = z / 1.5, q = x / Math.sqrt(3) - r / 2, s = -q - r; let rq = Math.round(q), rr = Math.round(r); const rs = Math.round(s); const dq = Math.abs(rq - q), dr = Math.abs(rr - r), ds = Math.abs(rs - s); if (dq > dr && dq > ds) rq = -rr - rs; else if (dr > ds) rr = -rq - rs; return [rq, rr]; }

  // ================================================================= the shipyard's blueprint
  // pbd_core::building::shipyard::layout, on the plan grid: Rect(10, 5) centred, its seaward end at +x.
  const PRESET = { basin_cells: 10, basin_rows: 5, basin_layers: 7, coping_layers: 1, walk_layers: 3, lamp_every_cells: 4 };
  const SEA = 0, FLOOR = SEA - PRESET.basin_layers, TOP = SEA + PRESET.coping_layers, SEA_Y = SEA - 0.12;
  function rectCells(w, h) {
    const cells = []; for (let r = 0; r < h; r++) for (let q = 0; q < w; q++) cells.push([q - Math.floor(r / 2), r]);
    let mx = 0, mz = 0; for (const c of cells) { mx += Math.sqrt(3) * (c[0] + c[1] / 2); mz += 1.5 * c[1]; }
    const [dq, dr] = nearestU(mx / cells.length, mz / cells.length);
    return cells.map(([q, r]) => [q - dq, r - dr]);
  }
  function shipLayout() {
    const byX = (a, b) => cx(a) - cx(b) || cmpHex(a, b);
    const basin = rectCells(PRESET.basin_cells, PRESET.basin_rows), inside = new Set(basin.map(KC));
    const r0 = Math.min(...basin.map(c => c[1])), r1 = Math.max(...basin.map(c => c[1])), midRow = Math.floor((r0 + r1) / 2);
    const seaward = new Set(basin.filter(c => !inside.has(KC(step(c, 0)))).map(KC));
    const ring = new Map(); for (const c of basin) for (let d = 0; d < 6; d++) { const n = step(c, d); if (!inside.has(KC(n))) ring.set(KC(n), n); }
    const isMouth = n => [0, 1, 2, 3, 4, 5].map(d => step(n, d)).filter(c => inside.has(KC(c))).every(c => seaward.has(KC(c)));
    const mouth = [...ring.values()].filter(isMouth).sort(byX), coping = [...ring.values()].filter(n => !isMouth(n)).sort(byX);
    const long = new Set(coping.filter(c => c[1] < r0 || c[1] > r1).map(KC));
    const row = r => basin.filter(c => c[1] === r).sort(byX), middle = row(midRow);
    const gate = middle[middle.length - 1], landward = middle[0], pump = step(landward, 3);
    const office = coping.filter(c => c[1] === r0 - 1).sort(byX)[0] || step(landward, 4);
    const keel = middle.filter(c => !seaward.has(KC(c)));
    basin.sort(byX);
    const rows = [...new Set(coping.filter(c => long.has(KC(c))).map(c => c[1]))].sort((a, b) => a - b);
    const rails = rows.map(r => coping.filter(c => c[1] === r && long.has(KC(c)) && KC(c) !== KC(office)).sort(byX));
    const farRow = rows.find(r => r !== office[1]);
    const lamps = []; for (const rr of rails) rr.forEach((c, i) => { if (i % PRESET.lamp_every_cells === 0 || i + 1 === rr.length) lamps.push(c); });
    const longSides = c => [0, 1, 2, 3, 4, 5].filter(d => long.has(KC(step(c, d))));
    return { basin, inside, seaward, coping, copingSet: new Set(coping.map(KC)), long, mouth, mouthSet: new Set(mouth.map(KC)), gate, pump, office, keel, rails, farRow, lamps, longSides, r0, r1 };
  }
  const SL = shipLayout();

  // ================================================================= the hangars' blueprints
  // The Aerial view tab's (aerial.js): offset cells, the bay a rectangle of rows, the apron in front.
  function rectOff(c0, c1, r0, r1, role, out) { for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) out.push([...toAx(c, r), role]); return out; }
  const HANGARS = {
    hangar: { name: "Hangar", bay: { c0: -3, c1: 2, r0: -4, r1: -1, wall: 6, rise: 3.2 }, apron: [[-3, 2, 0, 1]], bench: true },
    airship: { name: "Airship hangar", bay: { c0: -6, c1: 5, r0: -5, r1: -1, wall: 13, rise: 7 }, apron: [[-6, 5, 0, 1], [-1, 0, 2, 6], [-1, 0, 7, 8]], mast: [0, 8], bench: true },
  };
  const offX = (c, r) => { const [q, rr] = toAx(c, r); return hx(q, rr); };
  const offZ = r => ROW * r;

  // ================================================================= state
  const YARDS = { shipyard: "Shipyard", hangar: "Hangar", airship: "Airship hangar" };
  const ST = { yard: "shipyard", p: 0, night: true, dock: "dry" };
  {
    const Q = new URLSearchParams(location.search);
    if (YARDS[Q.get("yard")]) ST.yard = Q.get("yard");
    if (Q.has("p")) ST.p = clamp(+Q.get("p") || 0, 0, 100);
    if (Q.get("t") === "day") ST.night = false;
    if (["dry", "flooded", "open"].includes(Q.get("dock"))) ST.dock = Q.get("dock");
  }
  const VIEWS = {
    shipyard: { tx: -2, ty: -3, tz: 0, yaw: -0.42, pitch: 0.82, dist: 46 },
    hangar: { tx: -1, ty: 2.5, tz: -2, yaw: -0.38, pitch: 0.36, dist: 30 },
    airship: { tx: 0, ty: 5, tz: 2, yaw: -0.58, pitch: 0.38, dist: 70 },
  };

  // A narrow view (a phone held upright) stands further back, so the whole yard is in it.
  const viewFor = (k, canvas) => { const v = { ...VIEWS[k] }, a = canvas.clientWidth / Math.max(1, canvas.clientHeight); if (a < 1.2) v.dist *= Math.min(1.9, Math.pow(1.35 / a, 0.75)); return v; };

  // ================================================================= the baked props
  // shipyard_props.glb, as the game ships it. Its images name the settlement textures by a path
  // in the repository; here each material takes the copy in building/game/ by its name (the
  // material is named by its texture, "+glow" for the emissive map lit at night), drawn with the
  // block light like the ground, so the glb is read without its images.
  const GLOW = [];
  let PROPS = null, propsTried = false;
  const PMATS = {};
  function propMat(name) {
    if (PMATS[name]) return PMATS[name];
    const [tex, glow] = name.split("+");
    const m = PBD.litMaterial(PBD.game(tex), 0xffffff, glow ? { emissive: 0x000000, emissiveMap: PBD.game(glow) } : {});
    if (glow) GLOW.push(m);
    return (PMATS[name] = m);
  }
  function stripImages(buf) {
    const dv = new DataView(buf), jl = dv.getUint32(12, true);
    const json = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 20, jl)));
    delete json.images; delete json.textures; delete json.samplers;
    for (const m of json.materials || []) { if (m.pbrMetallicRoughness) delete m.pbrMetallicRoughness.baseColorTexture; delete m.emissiveTexture; delete m.normalTexture; }
    let txt = JSON.stringify(json); while (txt.length % 4) txt += " ";
    const jb = new TextEncoder().encode(txt), rest = new Uint8Array(buf, 20 + jl), out = new Uint8Array(20 + jb.length + rest.length), o = new DataView(out.buffer);
    out.set(new Uint8Array(buf, 0, 12), 0); o.setUint32(8, out.length, true); o.setUint32(12, jb.length, true); o.setUint32(16, 0x4E4F534A, true);
    out.set(jb, 20); out.set(rest, 20 + jb.length);
    return out.buffer;
  }
  function loadProps(done) {
    if (!THREE.GLTFLoader) { propsTried = true; done(); return; }
    const url = PBD.base + "game/shipyard_props.glb";
    const ok = buf => {
      try {
        new THREE.GLTFLoader().parse(stripImages(buf), "", g => {
          g.scene.traverse(o => { if (o.isMesh) { o.material = propMat(o.material.name || "iron"); o.castShadow = true; o.receiveShadow = true; } });
          g.scene.updateMatrixWorld(true); PROPS = g.scene; propsTried = true; done();
        }, () => { propsTried = true; done(); });
      } catch (e) { propsTried = true; done(); }
    };
    const bin = new THREE.FileLoader(); bin.setResponseType("arraybuffer");
    bin.load(url, ok, undefined, () => {
      const txt = new THREE.FileLoader();
      txt.load(url + ".txt", t => { const s = atob(String(t).trim()), u = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i); ok(u.buffer); }, undefined, () => { propsTried = true; done(); });
    });
  }
  // A placed prop: its root turned so its front (+z) faces (fx, fz), standing on y. Lights for
  // its glowing meshes (windows, lantern glass) are pushed to `lights`, a little out from them.
  function prop(id, x, y, z, fx, fz, lights, opts = {}) {
    const src = PROPS && PROPS.getObjectByName(id);
    if (!src) return null;
    const o = src.clone(true);
    o.position.set(x, y, z); o.rotation.set(0, Math.atan2(fx, fz), 0);
    if (opts.sy) o.scale.y = opts.sy;
    o.updateMatrixWorld(true);
    if (lights) o.traverse(m => {
      if (!m.isMesh || !m.material.emissiveMap) return;
      if (id === "coping_lamp") { const c = new THREE.Box3().setFromObject(m).getCenter(new THREE.Vector3()); lights.push({ x: c.x, y: c.y, z: c.z, c: lin(0xffc070), p: 1.6, R: 13 }); return; }
      // one light a pane, a little out from it: its vertices clustered by place
      const P = m.geometry.attributes.position, N = m.geometry.attributes.normal, mw = m.matrixWorld, nm = new THREE.Matrix3().getNormalMatrix(mw), cl = [];
      for (let i = 0; i < P.count; i++) {
        const v = new THREE.Vector3().fromBufferAttribute(P, i).applyMatrix4(mw), nn = new THREE.Vector3().fromBufferAttribute(N, i).applyMatrix3(nm).normalize();
        let k = cl.find(q => q.c.distanceTo(v) < 1.6 && q.n.dot(nn) > 0.7);
        if (!k) cl.push(k = { s: new THREE.Vector3(), c: v.clone(), n: nn.clone(), k: 0 });
        k.s.add(v); k.k++; k.c.copy(k.s).divideScalar(k.k);
      }
      cl.filter(q => Math.abs(q.n.y) < 0.5).sort((a, b) => b.k - a.k).slice(0, 2).forEach(q => lights.push({ x: q.c.x + q.n.x * 0.7, y: q.c.y, z: q.c.z + q.n.z * 0.7, c: lin(0xffb05c), p: 1.0, R: 8 }));
    });
    return o;
  }

  // ================================================================= geometry helpers
  // Smooth-shaded triangles with their own normals and UVs (posts, ribs, the barrel roof).
  class Acc {
    constructor() { this.p = []; this.n = []; this.u = []; }
    v(p, n, u) { this.p.push(p[0], p[1], p[2]); this.n.push(n[0], n[1], n[2]); this.u.push(u[0], u[1]); }
    tri(a, b, c) { this.v(...a); this.v(...b); this.v(...c); }
    quad(a, b, c, d) { this.tri(a, b, c); this.tri(a, c, d); }
    geo() { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(this.p, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(this.n, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(this.u, 2)); return g; }
  }
  const DS = {};
  const matDS = n => DS[n] || (DS[n] = PBD.litMaterial(n.startsWith("a:") ? PBD.mat(n).map : PBD.game(n), 0xffffff, { side: THREE.DoubleSide }));
  function accMesh(acc, m, parent, ds) { const mesh = new THREE.Mesh(acc.geo(), ds ? matDS(m) : PBD.mat(m)); mesh.castShadow = true; mesh.receiveShadow = true; parent.add(mesh); return mesh; }
  // A round post tapering from r0 to r1, smooth round its sides, capped.
  function post(acc, x, z, y0, y1, r0, r1, n = 8, rep = 2) {
    const h = y1 - y0;
    for (let i = 0; i < n; i++) {
      const a = i / n * Math.PI * 2, b = (i + 1) / n * Math.PI * 2, na = [Math.cos(a), (r0 - r1) / h, Math.sin(a)], nb = [Math.cos(b), (r0 - r1) / h, Math.sin(b)];
      const ua = i / n * 2 * Math.PI * r0 / rep, ub = (i + 1) / n * 2 * Math.PI * r0 / rep;
      acc.quad([[x + r0 * Math.cos(a), y0, z + r0 * Math.sin(a)], na, [ua, 0]], [[x + r1 * Math.cos(a), y1, z + r1 * Math.sin(a)], na, [ua, h / rep]], [[x + r1 * Math.cos(b), y1, z + r1 * Math.sin(b)], nb, [ub, h / rep]], [[x + r0 * Math.cos(b), y0, z + r0 * Math.sin(b)], nb, [ub, 0]]);
      acc.tri([[x, y1, z], [0, 1, 0], [0.5, 0.5]], [[x + r1 * Math.cos(b), y1, z + r1 * Math.sin(b)], [0, 1, 0], [0.5 + Math.cos(b) * 0.3, 0.5 + Math.sin(b) * 0.3]], [[x + r1 * Math.cos(a), y1, z + r1 * Math.sin(a)], [0, 1, 0], [0.5 + Math.cos(a) * 0.3, 0.5 + Math.sin(a) * 0.3]]);
    }
  }
  // An oriented beam between two points: w across (level), h in the plane of its run.
  function beam(GS, m, p0, p1, w, h) {
    const d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]], L = Math.hypot(...d), u = d.map(v => v / L);
    let s = [-u[2], 0, u[0]]; const sl = Math.hypot(s[0], s[2]) || 1; s = s.map(v => v / sl);
    const up = [s[1] * u[2] - s[2] * u[1], s[2] * u[0] - s[0] * u[2], s[0] * u[1] - s[1] * u[0]];
    const P = (p, a, b) => [p[0] + s[0] * a + up[0] * b, p[1] + s[1] * a + up[1] * b, p[2] + s[2] * a + up[2] * b];
    const c = [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2, h / 2], [-w / 2, h / 2]];
    const g = GS.g(m);
    for (let i = 0; i < 4; i++) { const [a1, b1] = c[i], [a2, b2] = c[(i + 1) % 4]; g.face([P(p0, a1, b1), P(p0, a2, b2), P(p1, a2, b2), P(p1, a1, b1)], [s[0] * (a1 + a2) + up[0] * (b1 + b2), s[1] * (a1 + a2) + up[1] * (b1 + b2), s[2] * (a1 + a2) + up[2] * (b1 + b2)]); }
    g.face(c.map(([a, b]) => P(p0, a, b)), u.map(v => -v)); g.face(c.map(([a, b]) => P(p1, a, b)), u);
  }
  const groupOf = (GS, extra) => { const g = new THREE.Group(); PBD.addMeshes(GS, g); if (extra) extra(g); return g; };

  // ================================================================= the ground
  // Hex columns 1 m a layer. `cells`: key -> { q, r, x, z, g (top), sea, top, tree }.
  const MR = 24;
  function landTop(x, z, g, nearSea) { return nearSea && g <= 1 ? "sand" : "a:grass"; }
  function shipGround() {
    const cells = new Map(), F = new Set([...SL.basin.map(KC), ...SL.coping.map(KC)]);
    const coastX = z => 11.4 + smooth(13, 22, Math.abs(z)) * (2.6 * Math.sin(z / 6.5) + 1.5);
    for (let q = -MR - 8; q <= MR + 8; q++) for (let r = -MR; r <= MR; r++) {
      if (hexDist(q, r) > MR) continue;
      const x = hx(q, r), z = hz(q, r), k = K(q, r), f = F.has(k), m = SL.mouthSet.has(k);
      let g, sea = false;
      if (m || (!f && x > coastX(z))) {
        sea = true; const d = x - coastX(z);
        g = -Math.round(clamp(2 + d / 2.4, 2, 10));
        if (Math.abs(z) < 11 && x > 10) g = Math.min(g, -8);
      } else {
        g = x > -17 ? 1 : x > -34 ? 2 : 3;
        if (x < -24 && Math.abs(z) > 16) g += Math.floor((Math.sin(x / 7.5) + Math.cos(z / 6.1 + 0.6) + 2) * 0.9);
        if (!f && x > -17 && Math.abs(z) > 18 && hash2(q * 3 + 1, r * 5 + 2) < 0.25) g = 2;
      }
      cells.set(k, { q, r, x, z, g, sea, tree: false, foot: f });
    }
    for (const c of cells.values()) {
      if (c.sea) { c.top = "sand"; continue; }
      const nearSea = [0, 1, 2, 3, 4, 5].some(d => { const n = cells.get(KC(step([c.q, c.r], d))); return n && n.sea; }) || c.x > coastX(c.z) - W * 1.6;
      c.top = landTop(c.x, c.z, c.g, nearSea);
      const clear = c.x < -24 || Math.abs(c.z) > 15;
      c.tree = !c.foot && clear && c.g >= 1 && c.top === "a:grass" && hash2(c.q * 7 + 3, c.r * 13 + 1) < 0.07 && c.x < 0;
    }
    return cells;
  }
  function fieldGround(H) {
    const cells = new Map(), B = H.bay, x0 = offX(B.c0, 0) - W / 2 - R, x1 = offX(B.c1, 0) + W / 2 + R, z0 = offZ(B.r0) - R * 1.5;
    let z1 = offZ(B.r1) + R; for (const [, , , ra] of H.apron) z1 = Math.max(z1, offZ(ra) + R);
    const near = (x, z) => Math.max(x0 - x, x - x1, z0 - z, z - z1, 0);
    for (let q = -MR - 8; q <= MR + 8; q++) for (let r = -MR; r <= MR; r++) {
      if (hexDist(q, r) > MR + 2) continue;
      const x = hx(q, r), z = hz(q, r), d = near(x, z);
      let g = 1 + Math.floor((Math.sin(x / 11) + Math.cos(z / 9.5 + 0.4) + 2) * 0.9 * smooth(6, 26, d));
      if (d > 30 && hash2(q, r) < 0.15) g += 1;
      const tree = d > 10 && hash2(q * 7 + 3, r * 13 + 1) < 0.06;
      cells.set(K(q, r), { q, r, x, z, g, sea: false, tree, top: "a:grass", foot: d === 0 });
    }
    return cells;
  }
  // Every cell's top and its sides down to its lower neighbours.
  function buildGround(cells, hOf, topOf) {
    const GS = new PBD.GeoSet(), water = [];
    const H = c => hOf ? hOf(c) : c.g;
    for (const c of cells.values()) {
      const h = H(c), pts = hexPts(c.q, c.r), top = topOf ? topOf(c, h) : c.top;
      GS.g(top).face(pts.map(p => [p[0], h, p[1]]), [0, 1, 0], top.startsWith("a:") ? PBD.cellUV(c.x, c.z) : null);
      for (let d = 0; d < 6; d++) {
        const n = cells.get(KC(step([c.q, c.r], d))); const h2 = n ? H(n) : h - 4; if (h2 >= h) continue;
        const A = corner(c.q, c.r, d), B = corner(c.q, c.r, d + 1), [nx, nz] = dvec(d);
        for (let y = h; y > h2 + 1e-3; y -= 1) {
          const depth = c.g - y;
          const sm = c.sea ? (depth < 1 ? "sand" : "a:stone") : top === "a:grass" && y === h && h === c.g ? "a:grassside" : top === "sand" && depth < 1 ? "sand" : depth >= 4 || y <= -3 ? "a:stone" : "a:dirt";
          GS.g(sm).face([[A[0], y - 1, A[1]], [B[0], y - 1, B[1]], [B[0], y, B[1]], [A[0], y, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, y));
        }
      }
      if (c.tree) PBD.tree(GS, pts, c.x, c.z, h, (c.q * 31 + c.r * 17) >>> 0, "a:bark", "a:leaves");
      if (c.sea) water.push(c);
    }
    return { GS, water };
  }
  const WATERMAT = PBD.patch(new THREE.MeshStandardMaterial({ vertexColors: true, transparent: true, opacity: 0.86, roughness: 0.25, metalness: 0, side: THREE.DoubleSide }));
  // Water tops at the sea's level, and its side where it stands against a cell lower than it that
  // holds none (the game's water is cells: a dry dock beside the sea shows the sea's face).
  function waterMesh(cells, wet, hOf) {
    const P = [], N = [], Cl = [];
    const deep = lin(0x0d3a5a), shelf = lin(0x1e6a86), shal = lin(0x3a9aa6), dock = lin(0x1a5470);
    const push = (p, n, c) => { P.push(p[0], p[1], p[2]); N.push(n[0], n[1], n[2]); Cl.push(c.r, c.g, c.b); };
    for (const c of cells.values()) {
      if (!wet(c)) continue;
      const col = !c.sea ? dock : c.g >= -2 ? shal : c.g >= -6 ? shelf : deep, pts = hexPts(c.q, c.r);
      for (let i = 1; i < 5; i++) for (const k of [0, i + 1, i]) push([pts[k][0], SEA_Y, pts[k][1]], [0, 1, 0], col);
      for (let d = 0; d < 6; d++) {
        const n = cells.get(KC(step([c.q, c.r], d))); if (!n || wet(n)) continue;
        const hn = hOf(n); if (hn >= SEA_Y) continue;
        const A = corner(c.q, c.r, d), B = corner(c.q, c.r, d + 1), [nx, nz] = dvec(d), y0 = Math.max(hn, hOf(c));
        for (const p of [[A[0], y0, A[1]], [B[0], y0, B[1]], [B[0], SEA_Y, B[1]], [A[0], y0, A[1]], [B[0], SEA_Y, B[1]], [A[0], SEA_Y, A[1]]]) push(p, [nx, 0, nz], col);
      }
    }
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(N, 3)); g.setAttribute("color", new THREE.Float32BufferAttribute(Cl, 3));
    const m = new THREE.Mesh(g, WATERMAT); m.receiveShadow = true; m.renderOrder = 1; return m;
  }

  // ================================================================= lamps the mockup adds
  const LAMPMAT = new THREE.MeshBasicMaterial({ color: 0xffd9a0 });
  // A work lantern on a timber post (the Aerial view tab's), lighting the site from the start.
  function workLamp(G, lights, x, y, z) {
    const GS = new PBD.GeoSet(); PBD.lampPost(GS, x, y, z); PBD.addMeshes(GS, G);
    const lm = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.12, 0.3, 8), LAMPMAT); lm.position.set(x + 0.45, y + 2.26, z); G.add(lm);
    lights.push({ x: x + 0.45, y: y + 2.3, z, c: lin(0xffc878), p: 1.2, R: 16 });
  }
  // A lamp: the baked coping lamp, or the code-drawn lantern post if the props did not load.
  function lampPiece(lights, x, y, z, fx = 1, fz = 0) {
    const o = prop("coping_lamp", x, y, z, fx, fz, lights);
    if (o) return o;
    const g = new THREE.Group(); workLamp(g, lights, x, y, z); return g;
  }

  // ================================================================= the shipyard's pieces
  // pbd_core::building::shipyard::pieces, in its order, each with the mesh the game draws for it
  // (cut_yard.rs: the floor, the stepped walls, the rails on their sleepers; the baked props).
  const STEPS_M = [0.45, 0.25, 0.05], WALL_BACK_M = 0.6, FLOOR_LIFT_M = 0.03;
  function shipPieces(cells) {
    const pieces = [], gnd = c => cells.get(KC(c)).g;
    const S = (stage, extra) => pieces.push({ stage, count: true, ...extra });
    // Stage 1: the basin but its seaward end, down to the floor; the coping down to its layer.
    const dig = [];
    for (const c of SL.basin) { if (SL.seaward.has(KC(c))) continue; for (let l = FLOOR; l < gnd(c); l++) dig.push([l, cx(c), c]); }
    for (const c of SL.coping) for (let l = TOP; l < gnd(c); l++) dig.push([l, cx(c), c]);
    dig.sort((a, b) => b[0] - a[0] || a[1] - b[1] || cmpHex(a[2], b[2]));
    for (const [l, , c] of dig) S(0, { dig: KC(c), layer: l });
    // Stage 2: the gate, the seaward bank behind it from the top down, the floor, the walls, the
    // keel blocks, the rails, the gantry, the pump house, the office.
    S(1, { kind: "gate" });
    const bank = []; for (const k of SL.seaward) { const c = k.split(",").map(Number); for (let l = FLOOR; l < gnd(c); l++) bank.push([l, c]); }
    bank.sort((a, b) => b[0] - a[0] || cmpHex(a[1], b[1]));
    for (const [l, c] of bank) S(1, { dig: KC(c), layer: l, seacut: true });
    for (const c of SL.basin) S(1, { kind: "floor", c });
    for (const c of SL.basin) for (let d = 0; d < 6; d++) if (SL.copingSet.has(KC(step(c, d)))) S(1, { kind: "wall", c, d });
    for (const c of SL.keel) S(1, { kind: "keel", c });
    for (const c of SL.coping) if (SL.long.has(KC(c)) && KC(c) !== KC(SL.office)) S(1, { kind: "rail", c });
    S(1, { kind: "gantry" }); S(1, { kind: "pump" }); S(1, { kind: "office" });
    // The coping lamps: the game draws them once the yard works; here they stand last in stage 2.
    for (const c of SL.lamps) S(1, { kind: "lamp", c, count: false });
    // Stage 3: a scaffold bay down each long side's basin cell.
    for (const c of SL.basin) if (SL.longSides(c).length) S(2, { kind: "scaffold", c });
    return pieces;
  }
  const poleSeen = new Set();
  let ladderRows = new Set();
  function shipObject(pc, lights) {
    const GS = new PBD.GeoSet();
    switch (pc.kind) {
      case "floor": {
        GS.prism("flag", "stone", hexPts(...pc.c), FLOOR - 0.22, FLOOR + FLOOR_LIFT_M);
        return groupOf(GS);
      }
      case "wall": {
        const A = corner(pc.c[0], pc.c[1], pc.d), B = corner(pc.c[0], pc.c[1], pc.d + 1), mx = (A[0] + B[0]) / 2, mz = (A[1] + B[1]) / 2;
        const [ox, oz] = norm2(mx - cx(pc.c), mz - cz(pc.c)), [ax, az] = norm2(B[0] - A[0], B[1] - A[1]), rise = (TOP - FLOOR) / STEPS_M.length;
        STEPS_M.forEach((s, k) => {
          const y0 = FLOOR + rise * k, y1 = y0 + rise;
          const quad = [[A[0] - ax * 0.3 - ox * s, A[1] - az * 0.3 - oz * s], [B[0] + ax * 0.3 - ox * s, B[1] + az * 0.3 - oz * s], [B[0] + ax * 0.3 + ox * WALL_BACK_M, B[1] + az * 0.3 + oz * WALL_BACK_M], [A[0] - ax * 0.3 + ox * WALL_BACK_M, A[1] - az * 0.3 + oz * WALL_BACK_M]];
          GS.prism("stone", "stone", quad, y0 - 0.2, y1);
        });
        return groupOf(GS);
      }
      case "rail": {
        const x = cx(pc.c), z = cz(pc.c), e = step(pc.c, 0), onCoping = SL.copingSet.has(KC(e)), len = onCoping ? W : W / 2 - 0.15;
        for (let u = 0.45; u < len; u += 0.9) GS.box("timber", x + u, TOP, z, 0.22, 0.1, 1.2);
        GS.box("iron", x + len / 2, TOP + 0.1, z, len, 0.14, 0.14);
        return groupOf(GS);
      }
      case "gate": {
        // At the middle of the gate cell's seaward edge, on the floor, its front to the basin,
        // stretched to the coping (its baked height is the walkway's, 8 m).
        const x = cx(SL.gate) + W / 2;
        return prop("caisson_gate", x, FLOOR, 0, -1, 0, lights, { sy: (TOP - FLOOR) / 8 }) || fbGate(x);
      }
      case "keel": return prop("keel_block", cx(pc.c), FLOOR + FLOOR_LIFT_M, cz(pc.c), 1, 0, lights) || fbKeel(cx(pc.c), cz(pc.c));
      case "gantry": {
        // Parked square across the dock at the landward end of the near row's rails (the game's
        // pose runs between the two rows' first rail cells, which are a cell apart: design note).
        const x = Math.max(cx(SL.rails[0][0]), cx(SL.rails[1][0])), y = TOP + 0.24;
        return prop("gantry_crane", x, y, 0, 1, 0, lights) || fbGantry(x, y);
      }
      case "pump": return prop("pump_house", cx(SL.pump), TOP, cz(SL.pump), 1, 0, lights) || fbHouse(lights, cx(SL.pump), cz(SL.pump), 1, 0);
      case "office": return prop("yard_office", cx(SL.office), TOP, cz(SL.office), 1, 0, lights) || fbHouse(lights, cx(SL.office), cz(SL.office), 1, 0);
      case "lamp": {
        // On the coping a metre out from the rail, away from the dock.
        const s = Math.sign(pc.c[1]), z = cz(pc.c) + s * 1.0;
        return lampPiece(lights, cx(pc.c), TOP, z, 0, -s);
      }
      case "scaffold": return scaffoldBays(pc.c);
    }
    return null;
  }
  // The staging (pbd_core::building::scaffold): a board walk every walk_layers layers up from the
  // floor, out from the dock wall into the basin, on round poles bound with rope where the boards
  // cross them, and a ladder bay off the first bay of each long side.
  const BOARD_IN_M = 0.35, BOARD_OUT_M = 1.05, BOARD_M = 0.06, POLE_OVER_M = 1.1;
  function scaffoldBays(c) {
    const GS = new PBD.GeoSet(), poles = new Acc(), rope = new Acc(), g = new THREE.Group();
    const walks = []; for (let k = 1; FLOOR + k * PRESET.walk_layers < TOP; k++) walks.push(FLOOR + k * PRESET.walk_layers);
    const topY = walks[walks.length - 1] + POLE_OVER_M;
    for (const d of SL.longSides(c)) {
      const ins = step(c, d), A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1), mx = (A[0] + B[0]) / 2, mz = (A[1] + B[1]) / 2;
      const [ox, oz] = norm2(mx - cx(ins), mz - cz(ins));
      for (const y of walks) GS.prism("plank", "plank", [[A[0] + ox * BOARD_IN_M, A[1] + oz * BOARD_IN_M], [B[0] + ox * BOARD_IN_M, B[1] + oz * BOARD_IN_M], [B[0] + ox * BOARD_OUT_M, B[1] + oz * BOARD_OUT_M], [A[0] + ox * BOARD_OUT_M, A[1] + oz * BOARD_OUT_M]], y - BOARD_M, y);
      for (const p of [A, B]) {
        const px = p[0] + ox * (BOARD_IN_M + BOARD_OUT_M) / 2, pz = p[1] + oz * (BOARD_IN_M + BOARD_OUT_M) / 2, key = Math.round(px * 10) + "," + Math.round(pz * 10);
        if (poleSeen.has(key)) continue; poleSeen.add(key);
        post(poles, px, pz, FLOOR + FLOOR_LIFT_M, topY, 0.07, 0.05, 8, 2);
        for (const y of walks) { const r = 0.07 - 0.02 * (y - FLOOR) / (topY - FLOOR) + 0.014; post(rope, px, pz, y - 0.08, y + 0.08, r, r, 8, 1); }
      }
      // The ladder bay: off the first bay of each long row, the floor to the first walk.
      if (!ladderRows.has(ins[1])) { ladderRows.add(ins[1]); ladder(GS, mx, mz, ox, oz, FLOOR + FLOOR_LIFT_M, walks[0]); }
    }
    PBD.addMeshes(GS, g); accMesh(poles, "poles", g); accMesh(rope, "rope", g);
    return g;
  }
  // A ship's ladder straight out from the boards: treads 0.25 m a rise on a 0.22 m run, two stringers.
  function ladder(GS, mx, mz, ox, oz, y0, y1) {
    const risers = Math.max(1, Math.round((y1 - y0) / 0.25)), rise = (y1 - y0) / risers, run = 0.22, len = run * risers;
    const hx0 = mx + ox * BOARD_OUT_M, hz0 = mz + oz * BOARD_OUT_M, fx = hx0 + ox * len, fz = hz0 + oz * len, sx = -oz, sz = ox, half = 0.4;
    for (let i = 0; i < risers; i++) {
      const ax = fx - ox * run * i, az = fz - oz * run * i, bx = ax - ox * run, bz = az - oz * run, t = y0 + rise * (i + 1);
      GS.prism("plank", "plank", [[ax - sx * half, az - sz * half], [ax + sx * half, az + sz * half], [bx + sx * half, bz + sz * half], [bx - sx * half, bz - sz * half]], t - 0.05, t);
    }
    for (const s of [-1, 1]) beam(GS, "timber", [fx + sx * (half + 0.03) * s, y0 + 0.08, fz + sz * (half + 0.03) * s], [hx0 + sx * (half + 0.03) * s, y1 - 0.02, hz0 + sz * (half + 0.03) * s], 0.06, 0.16);
  }
  // Code-drawn stand-ins, the Aerial view tab's shapes, used only if the glb does not load.
  function fbGate(x) { const GS = new PBD.GeoSet(), span = 12.8; for (let i = 0; i < 6; i++) { const z0 = -span / 2 + i * span / 6, z1 = z0 + span / 6, bow = 0.6 * (1 - Math.pow((z0 + z1) / span, 2)); GS.box("iron", x + bow, FLOOR, (z0 + z1) / 2, 1.6, TOP - FLOOR + 0.3, span / 6 + 0.02); } GS.box("plank", x + 0.3, TOP + 0.3, 0, 2.0, 0.12, span); return groupOf(GS); }
  function fbKeel(x, z) { const GS = new PBD.GeoSet(), y = FLOOR; GS.box("timber", x, y, z, 0.7, 0.5, 1.6); GS.box("timber", x, y + 0.5, z, 1.5, 0.5, 0.7); GS.box("timber", x, y + 1.0, z, 0.7, 0.45, 1.4); return groupOf(GS); }
  function fbGantry(x, y) { const GS = new PBD.GeoSet(), H = 10, zL = -7.36, zR = 7.36; for (const z of [zL, zR]) { GS.box("iron", x, y, z, 5.4, 0.7, 0.8); for (const dx of [-2.2, 2.2]) GS.box("iron", x + dx, y + 0.7, z, 0.5, H - 0.7, 0.5); } for (const dx of [-1.1, 1.1]) GS.box("iron", x + dx, y + H, 0, 0.8, 1.2, zR - zL + 1.2); return groupOf(GS); }
  function fbHouse(lights, x, z) { const GS = new PBD.GeoSet(); GS.box("fieldstone", x, TOP, z, 2.4, 3, 2.4); GS.box("slate", x, TOP + 3, z, 2.8, 0.4, 2.8); lights.push({ x: x + 1.6, y: TOP + 1.6, z, c: lin(0xffb860), p: 0.95, R: 7 }); return groupOf(GS); }

  // ================================================================= the hangars' pieces
  // Floor and apron (a flag a cell, spreading from the doors), walls (a bay at a time: stone
  // base, boards, a post), the barrel roof (its iron ribs, then its sheets, then the boarded
  // gables), the doors and the bench (and the mooring mast), the lamps.
  function hangarPieces(H, cells) {
    const B = H.bay, x0 = offX(B.c0, 0) - W / 2, x1 = offX(B.c1, 0) + W / 2, z0 = offZ(B.r0) - R * 0.5, z1 = offZ(B.r1) + R * 0.5;
    const wx = x1 - x0, wz = z1 - z0, ccx = (x0 + x1) / 2, Hw = B.wall, half = wx / 2, A = half + 0.4, Bv = B.rise, Y = 1;
    const G = { x0, x1, z0, z1, wx, wz, ccx, Hw, half, A, Bv, Y };
    const pieces = [], S = (stage, extra) => pieces.push({ stage, count: true, ...extra });
    // floor: every cell whose middle is inside the walls a cell out, and the apron's cells
    const floor = new Map();
    for (const c of cells.values()) if (c.x > x0 - R && c.x < x1 + R && c.z > z0 - R && c.z < z1 + R * 0.3) floor.set(K(c.q, c.r), c);
    const ap = []; for (const [c0, c1, r0, r1] of H.apron) rectOff(c0, c1, r0, r1, "apron", ap);
    for (const [q, r] of ap) { const c = cells.get(K(q, r)); if (c) floor.set(K(q, r), c); }
    const fc = [ccx, z1];
    [...floor.values()].sort((a, b) => Math.hypot(a.x - fc[0], a.z - fc[1]) - Math.hypot(b.x - fc[0], b.z - fc[1])).forEach(c => S(0, { kind: "flag", c }));
    G.floor = floor;
    // walls: the left side front to back, the back left to right, the right side back to front
    const nz = B.r1 - B.r0 + 1, nx = B.c1 - B.c0 + 1;
    for (let i = nz - 1; i >= 0; i--) S(1, { kind: "wall", side: "L", a: z0 + wz * i / nz, b: z0 + wz * (i + 1) / nz });
    for (let i = 0; i < nx; i++) S(1, { kind: "wall", side: "B", a: x0 + wx * i / nx, b: x0 + wx * (i + 1) / nx });
    for (let i = 0; i < nz; i++) S(1, { kind: "wall", side: "R", a: z0 + wz * i / nz, b: z0 + wz * (i + 1) / nz });
    S(1, { kind: "header" });
    // roof
    const nRib = Math.max(3, Math.round(wz / 2.4) + 1), ribs = []; for (let i = 0; i < nRib; i++) ribs.push(z0 - 0.3 + (wz + 0.6) * i / (nRib - 1));
    for (let i = nRib - 1; i >= 0; i--) S(2, { kind: "rib", z: ribs[i] });
    for (let i = 0; i < nRib - 1; i++) for (const s of [0, 1]) S(2, { kind: "sheet", za: ribs[i], zb: ribs[i + 1], s });
    S(2, { kind: "gable", back: true }); S(2, { kind: "gable", back: false });
    // doors and bench (and the mast)
    for (let i = 0; i < 6; i++) S(3, { kind: "door", i });
    S(3, { kind: "bench" });
    if (H.mast) S(3, { kind: "mast" });
    // lamps
    for (const x of [x0 + 1.2, x1 - 1.2]) S(4, { kind: "hlamp", x, z: z1 + 1.4, f: [0, 1] });
    let apz = z1; for (const [q, r] of ap) apz = Math.max(apz, hz(q, r)); S(4, { kind: "hlamp", x: ccx + W * 1.5, z: Math.min(apz, z1 + 6), f: [0, 1] });
    S(4, { kind: "hlamp", x: x0 + 1.6, z: z0 + 1.6, f: [1, 1], inside: true });
    S(4, { kind: "hlamp", x: x1 - 1.6, z: z0 + 1.6, f: [-1, 1], inside: true });
    if (H.mast) S(4, { kind: "hlamp", x: offX(...H.mast) + 3, z: offZ(H.mast[1]) - 2, f: [0, 1] });
    return { pieces, G };
  }
  // The barrel's points: the ellipse over the bay, x = ccx + A cos t, y = Hw + Bv sin t.
  function archStrip(acc, G, za, zb, t0, t1, n, inset = 0) {
    const a = G.A - inset, b = G.Bv - inset * G.Bv / G.A;
    let s = 0; const pts = [];
    for (let i = 0; i <= n; i++) { const t = t0 + (t1 - t0) * i / n, p = [G.ccx + a * Math.cos(t), G.Hw + b * Math.sin(t)], nn = norm2(b * Math.cos(t), a * Math.sin(t)); if (i) s += Math.hypot(p[0] - pts[i - 1].p[0], p[1] - pts[i - 1].p[1]); pts.push({ p, n: nn, s }); }
    for (let i = 0; i < n; i++) {
      const P = pts[i], Q = pts[i + 1];
      acc.quad([[P.p[0], P.p[1], za], [P.n[0], P.n[1], 0], [P.s, za]], [[P.p[0], P.p[1], zb], [P.n[0], P.n[1], 0], [P.s, zb]], [[Q.p[0], Q.p[1], zb], [Q.n[0], Q.n[1], 0], [Q.s, zb]], [[Q.p[0], Q.p[1], za], [Q.n[0], Q.n[1], 0], [Q.s, za]]);
    }
  }
  // A rib: the arch's section swept round it, its outer and inner faces and its two sides.
  function ribStrip(acc, G, za, zb, i0, i1, n) {
    const at = (t, inset) => { const a = G.A - inset, b = G.Bv - inset * G.Bv / G.A; return [G.ccx + a * Math.cos(t), G.Hw + b * Math.sin(t)]; };
    archStrip(acc, G, za, zb, 0, Math.PI, n, i0); archStrip(acc, G, zb, za, 0, Math.PI, n, i1);
    for (const [z, s] of [[za, -1], [zb, 1]]) for (let i = 0; i < n; i++) {
      const t0 = Math.PI * i / n, t1 = Math.PI * (i + 1) / n, o0 = at(t0, i0), o1 = at(t1, i0), n0 = at(t0, i1), n1 = at(t1, i1), N = [0, 0, s];
      acc.quad([[o0[0], o0[1], z], N, [o0[0], o0[1]]], [[o1[0], o1[1], z], N, [o1[0], o1[1]]], [[n1[0], n1[1], z], N, [n1[0], n1[1]]], [[n0[0], n0[1], z], N, [n0[0], n0[1]]]);
    }
  }
  function hangarObject(pc, G, H, lights) {
    const GS = new PBD.GeoSet(), g = new THREE.Group(), Y = G.Y;
    switch (pc.kind) {
      case "flag": { GS.prism("flag", "stone", hexPts(pc.c.q, pc.c.r), Y - 0.1, Y + 0.04); break; }
      case "wall": {
        const Hw = G.Hw, len = pc.b - pc.a, mid = (pc.a + pc.b) / 2;
        if (pc.side === "B") { GS.box("fieldstone", mid, Y, G.z0 + 0.3, len, 1.2, 0.6); GS.box("boards", mid, Y + 1.2, G.z0 + 0.25, len, Hw - 1.2, 0.4); GS.box("timber", mid, Y + Hw - 0.3, G.z0 + 0.2, len, 0.3, 0.7); GS.box("timber", pc.a + 0.2, Y + 1.2, G.z0 + 0.62, 0.32, Hw - 1.5, 0.32); }
        else {
          const x = pc.side === "L" ? G.x0 + 0.3 : G.x1 - 0.3, xi = pc.side === "L" ? G.x0 + 0.62 : G.x1 - 0.62;
          GS.box("fieldstone", x, Y, mid, 0.6, 1.2, len); GS.box("boards", x - (pc.side === "L" ? 0.05 : -0.05), Y + 1.2, mid, 0.4, Hw - 1.2, len); GS.box("timber", x + (pc.side === "L" ? -0.2 : 0.2), Y + Hw - 0.3, mid, 1.0, 0.3, len);
          const edge = pc.side === "L" ? pc.b : pc.a; GS.box("timber", xi, Y + 1.2, edge - 0.2 * Math.sign(edge - mid), 0.32, Hw - 1.5, 0.32);
        }
        break;
      }
      case "header": { GS.box("timber", G.ccx, Y + G.Hw - 0.7, G.z1 - 0.2, G.wx + 0.4, 0.7, 0.6); for (const k of [0, 1, 2]) GS.box("iron", G.ccx, Y + G.Hw - 0.8, G.z1 + 0.27 + k * 0.22, G.wx, 0.08, 0.06); break; }
      case "rib": {
        const acc = new Acc();
        ribStrip(acc, { ...G, Hw: G.Hw + Y }, pc.z - 0.16, pc.z + 0.16, 0.05, 0.38, 28);
        accMesh(acc, "iron", g, true); break;
      }
      case "sheet": {
        const acc = new Acc(), t0 = pc.s ? 0 : Math.PI / 2, t1 = pc.s ? Math.PI / 2 : Math.PI;
        archStrip(acc, { ...G, Hw: G.Hw + Y }, pc.za, pc.zb, t0, t1, 14, 0);
        accMesh(acc, "iron", g, true); break;
      }
      case "gable": {
        const acc = new Acc(), z = pc.back ? G.z0 + 0.1 : G.z1 - 0.1, a = G.A - 0.3, b = G.Bv - 0.3 * G.Bv / G.A, nrm = [0, 0, pc.back ? -1 : 1], n = 24;
        for (let i = 0; i < n; i++) {
          const ta = Math.PI * i / n, tb = Math.PI * (i + 1) / n, pa = [G.ccx + a * Math.cos(ta), Y + G.Hw + b * Math.sin(ta)], pb = [G.ccx + a * Math.cos(tb), Y + G.Hw + b * Math.sin(tb)];
          acc.tri([[G.ccx, Y + G.Hw - 0.05, z], nrm, [G.ccx / 2, (Y + G.Hw) / 2]], [[pa[0], pa[1], z], nrm, [pa[0] / 2, pa[1] / 2]], [[pb[0], pb[1], z], nrm, [pb[0] / 2, pb[1] / 2]]);
        }
        accMesh(acc, "boards", g, true);
        break;
      }
      case "door": {
        // Three leaves a side on their own tracks, slid open to the corners.
        const w = G.wx / 6, side = pc.i < 3 ? -1 : 1, k = pc.i % 3, x = side < 0 ? G.x0 + w / 2 + 0.25 + k * 0.12 : G.x1 - w / 2 - 0.25 - k * 0.12;
        GS.box("boards", x, Y + 0.05, G.z1 + 0.05 + k * 0.22, w - 0.08, G.Hw - 0.85, 0.16);
        GS.box("timber", x, Y + 0.05, G.z1 + 0.05 + k * 0.22 + 0.09, w - 0.08, 0.22, 0.04);
        break;
      }
      case "bench": {
        const bx = G.ccx - 1.2, bz = G.z0 + 1.8;
        for (const [dx, dz] of [[-1.1, -0.38], [1.1, -0.38], [-1.1, 0.38], [1.1, 0.38]]) GS.box("timber", bx + dx, Y + 0.04, bz + dz, 0.12, 0.86, 0.12);
        GS.box("timber", bx, Y + 0.3, bz, 2.3, 0.08, 0.7); GS.box("plank", bx, Y + 0.9, bz, 2.6, 0.1, 1.0);
        GS.box("iron", bx + 1.0, Y + 1.0, bz + 0.42, 0.26, 0.16, 0.12);
        break;
      }
      case "mast": {
        // a braced iron tower: four legs leaning in, a ring every 3 m, a cross brace in each face
        const mx = offX(...H.mast), mz = offZ(H.mast[1]), Hm = 16, acc = new Acc(), b0 = 1.5, b1 = 0.45;
        const at = (y, sx, sz) => { const k = b0 + (b1 - b0) * (y - Y) / Hm; return [mx + sx * k, y, mz + sz * k]; };
        const C4 = [[1, 1], [1, -1], [-1, -1], [-1, 1]];
        for (const [sx, sz] of C4) beam(GS, "iron", at(Y, sx, sz), at(Y + Hm, sx, sz), 0.22, 0.22);
        for (let y = Y + 3; y <= Y + Hm + 0.01; y += 3) for (let i = 0; i < 4; i++) beam(GS, "iron", at(y, ...C4[i]), at(y, ...C4[(i + 1) % 4]), 0.12, 0.14);
        for (let y = Y; y < Y + Hm - 0.1; y += 3) for (let i = 0; i < 4; i++) beam(GS, "iron", at(y, ...C4[i]), at(Math.min(y + 3, Y + Hm), ...C4[(i + 1) % 4]), 0.08, 0.08);
        post(acc, mx, mz, Y + Hm + 0.3, Y + Hm + 2.6, 0.38, 0.06, 10, 1);
        accMesh(acc, "iron", g);
        GS.prism("plank", "timber", [0, 1, 2, 3, 4, 5].map(k => [mx + 1.4 * Math.cos(k * Math.PI / 3), mz + 1.4 * Math.sin(k * Math.PI / 3)]), Y + Hm, Y + Hm + 0.3);
        for (const [sx, sz] of C4) GS.prism("fieldstone", "fieldstone", [0, 1, 2, 3, 4, 5].map(k => [mx + sx * b0 + 0.4 * Math.cos(k * Math.PI / 3), mz + sz * b0 + 0.4 * Math.sin(k * Math.PI / 3)]), Y - 0.2, Y + 0.35);
        lights.push({ x: mx, y: Y + Hm + 1.2, z: mz, c: lin(0xff5040), p: 1.2, R: 6 });
        const lm = new THREE.Mesh(new THREE.SphereGeometry(0.16, 10, 8), new THREE.MeshBasicMaterial({ color: 0xff6a50 })); lm.position.set(mx, Y + Hm + 2.65, mz); g.add(lm);
        break;
      }
      case "hlamp": {
        const o = lampPiece(lights, pc.x, Y + 0.04, pc.z, pc.f[0], pc.f[1]);
        if (pc.inside) for (const L of lights.slice(-1)) { L.R = 15; L.p = 1.8; }
        return o;
      }
    }
    PBD.addMeshes(GS, g);
    return g;
  }

  // ================================================================= renderer
  let C3 = null, need = true;
  function init() {
    const canvas = $("ycv");
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x0e1424, 80, 190);
    const camera = new THREE.PerspectiveCamera(50, 1, 0.3, 600);
    const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -48, right: 48, top: 48, bottom: -48, near: 1, far: 300 }); sun.shadow.bias = -0.0006; scene.add(sun, sun.target);
    const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
    const stars = (() => { const n = 900, p = new Float32Array(n * 3); let sd = 41; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.05 + rn() * 1.45; p[3 * i] = Math.cos(a) * Math.cos(e) * 400; p[3 * i + 1] = Math.sin(e) * 400; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 400; } const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3)); const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true })); scene.add(m); return m; })();
    const world = new THREE.Group(), ground = new THREE.Group(), water = new THREE.Group(); scene.add(world, ground, water);
    C3 = { renderer, scene, camera, sun, hemi, stars, world, ground, water, canvas, ORB: null, on: false };
    // orbit: drag to turn, right-drag or two fingers to slide, wheel or pinch to come closer
    const pts = new Map(); let pair = null;
    const pairOf = () => { const [a, b] = [...pts.values()]; return { d: Math.hypot(a[0] - b[0], a[1] - b[1]), mx: (a[0] + b[0]) / 2, my: (a[1] + b[1]) / 2 }; };
    const pan = (dx, dy) => { const O = C3.ORB, c = Math.cos(O.yaw), s = Math.sin(O.yaw), k = O.dist * 0.0016; O.tx -= (dx * c + dy * s) * k; O.tz -= (-dx * s + dy * c) * k; };
    canvas.addEventListener("pointerdown", e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY, e.button, e.shiftKey]); pair = pts.size === 2 ? pairOf() : null; });
    canvas.addEventListener("pointermove", e => {
      const p = pts.get(e.pointerId); if (!p) return; const dx = e.clientX - p[0], dy = e.clientY - p[1], O = C3.ORB; p[0] = e.clientX; p[1] = e.clientY;
      if (pts.size >= 2) { const now = pairOf(); if (pair) { if (pair.d > 0 && now.d > 0) O.dist = clamp(O.dist * pair.d / now.d, 8, 160); pan(now.mx - pair.mx, now.my - pair.my); } pair = now; }
      else if (p[2] === 2 || p[3]) pan(dx, dy);
      else { O.yaw -= dx * 0.006; O.pitch = clamp(O.pitch + dy * 0.005, 0.04, 1.45); }
      need = true;
    });
    const up = e => { pts.delete(e.pointerId); pair = pts.size === 2 ? pairOf() : null; };
    canvas.addEventListener("pointerup", up); canvas.addEventListener("pointercancel", up);
    canvas.addEventListener("contextmenu", e => e.preventDefault());
    canvas.addEventListener("wheel", e => { e.preventDefault(); C3.ORB.dist = clamp(C3.ORB.dist * Math.exp(e.deltaY * 0.0012), 8, 160); need = true; }, { passive: false });
    addEventListener("resize", () => { if (TAB === "yards") { resize(); need = true; } });
  }
  function resize() { const { renderer, camera, canvas } = C3, w = canvas.clientWidth, h = canvas.clientHeight; renderer.setSize(w, h, false); camera.aspect = w / Math.max(1, h); camera.updateProjectionMatrix(); }
  const disposeAll = grp => { while (grp.children.length) { const o = grp.children.pop(); o.traverse(c => { if (c.geometry && !c.userData.shared) c.geometry.dispose(); }); } };

  // ================================================================= one yard
  // Built once a yard is chosen: its ground, every piece's object (hidden until built) and lights.
  let Y = null;
  function makeYard() {
    disposeAll(C3.world); poleSeen.clear(); ladderRows = new Set();
    const kind = ST.yard, extra = new THREE.Group(), lights0 = [];
    if (kind === "shipyard") {
      const cells = shipGround(), pieces = shipPieces(cells);
      for (const pc of pieces) { if (pc.dig) continue; pc.lights = []; pc.obj = shipObject(pc, pc.lights); }
      // the site's work lanterns, a cell out from the yard on the landward side and along it
      for (const [x, z] of [[-19.5, -10.5], [-19.5, 10.5], [8.5, -11.2], [8.5, 11.2]]) workLamp(extra, lights0, x, cells.get(KC(nearestCell(x, z))).g, z);
      const stages = [{ key: "clear", name: "Clear the dig site" }, { key: "structure", name: "Build the yard" }, { key: "scaffold", name: "Build the scaffolding" }];
      const weights = [1, 1, 1];
      Y = { kind, cells, pieces, stages, weights, lights0, ready: "Shipyard ready" };
    } else {
      const H = HANGARS[kind], cells = fieldGround(H), { pieces, G } = hangarPieces(H, cells);
      for (const pc of pieces) { pc.lights = []; pc.obj = hangarObject(pc, G, H, pc.lights); }
      for (const [x, z] of [[G.x0 - 4, G.z1 + 4], [G.x1 + 4, G.z1 + 4], [G.x0 - 4, G.z0 - 3], [G.x1 + 4, G.z0 - 3]]) workLamp(extra, lights0, x, cells.get(KC(nearestCell(x, z))).g, z);
      const stages = [{ name: "Floor and apron" }, { name: "Walls" }, { name: "Roof" }, { name: H.mast ? "Doors, bench and mast" : "Doors and bench" }, { name: "Lamps" }];
      Y = { kind, cells, pieces, stages, weights: [0.22, 0.24, 0.3, 0.14, 0.1], lights0, G, H, ready: H.name + " finished" };
    }
    Y.byStage = Y.stages.map((_, i) => Y.pieces.filter(p => p.stage === i));
    for (const pc of Y.pieces) if (pc.obj) { pc.obj.visible = false; C3.world.add(pc.obj); }
    C3.world.add(extra); Y.extra = extra;
    Y.stakes = new THREE.Group(); C3.world.add(Y.stakes);
    Y.digDone = -1; Y.dockShown = null;
  }
  function nearestCell(x, z) { const fq = x / W - (z / ROW) / 2, fr = z / ROW, fs = -fq - fr; let q = Math.round(fq), r = Math.round(fr); const s = Math.round(fs), dq = Math.abs(q - fq), dr = Math.abs(r - fr), ds = Math.abs(s - fs); if (dq > dr && dq > ds) q = -r - s; else if (dr > ds) r = -q - s; return [q, r]; }
  // How many pieces of each stage the slider has built.
  function builtCounts() {
    const tot = Y.weights.reduce((a, b) => a + b, 0); let at = 0; const out = [];
    for (let i = 0; i < Y.stages.length; i++) {
      const w = Y.weights[i] / tot * 100, f = clamp((ST.p - at) / w, 0, 1); at += w;
      out.push(ST.p >= 100 ? Y.byStage[i].length : Math.round(f * Y.byStage[i].length));
    }
    return out;
  }
  function apply() {
    const n = builtCounts(), lights = [...Y.lights0];
    let digKey = "";
    Y.byStage.forEach((list, s) => list.forEach((pc, i) => {
      const on = i < n[s]; pc.built = on;
      if (pc.dig) { if (on) digKey += "|"; return; }
      if (pc.obj) pc.obj.visible = on;
      if (on && pc.lights) lights.push(...pc.lights);
    }));
    // the ground and the water, when what is dug or the dock has changed
    const finished = n.every((v, i) => v === Y.byStage[i].length);
    const dock = Y.kind === "shipyard" && finished ? ST.dock : "dry";
    if (digKey.length !== Y.digDone || dock !== Y.dockShown) { Y.digDone = digKey.length; Y.dockShown = dock; groundNow(dock); }
    // the gate swung open along the coping's seaward end
    const gate = Y.pieces.find(p => p.kind === "gate");
    if (gate && gate.obj) {
      if (!gate.home) gate.home = { p: gate.obj.position.clone(), r: gate.obj.rotation.y };
      // swung about its heel at the dock's north corner, to lie along the sea off the coping's end
      if (dock === "open") { gate.obj.rotation.y = gate.home.r + Math.PI / 2; gate.obj.position.set(gate.home.p.x + 6.6, gate.home.p.y, 7.2); }
      else { gate.obj.position.copy(gate.home.p); gate.obj.rotation.y = gate.home.r; }
      gate.obj.updateMatrixWorld(true);
    }
    // the set-out stakes and lime lines while nothing stands
    Y.stakes.visible = n[0] < Y.byStage[0].length;
    C3.lights = lights; PBD.setLights(lights);
    applyTime(); need = true; hud(n, finished, dock);
  }
  // Each cell's top as the dig stands: dug from its ground down, one layer a piece.
  function groundNow(dock) {
    disposeAll(C3.ground); disposeAll(C3.water); disposeAll(Y.stakes);
    const dug = new Map();
    for (const pc of Y.pieces) if (pc.dig && pc.built) dug.set(pc.dig, Math.min(dug.get(pc.dig) ?? 99, pc.layer));
    const hOf = c => { const d = dug.get(K(c.q, c.r)); return d === undefined ? c.g : Math.min(c.g, d); };
    const topOf = (c, h) => h < c.g ? (c.g - h >= 4 || h <= -3 ? "a:stone" : "a:dirt") : c.top;
    const { GS } = buildGround(Y.cells, hOf, topOf);
    PBD.addMeshes(GS, C3.ground);
    const basin = Y.kind === "shipyard" ? new Set(SL.basin.map(KC)) : new Set();
    const wet = c => c.sea || (dock !== "dry" && basin.has(K(c.q, c.r)));
    C3.water.add(waterMesh(Y.cells, wet, c => wet(c) && !c.sea ? Math.min(hOf(c), FLOOR) : hOf(c)));
    setOut(hOf);
  }
  // Stakes with dyed cloth at the footprint's corners and lime lines along its outer edges.
  const LIMEMAT = PBD.litMaterial(null, 0xe6e2d2), CLOTHMAT = PBD.litMaterial(PBD.game("cloth"), 0xd8503c, { side: THREE.DoubleSide });
  function setOut(hOf) {
    const foot = Y.kind === "shipyard" ? [...SL.basin, ...SL.coping] : [...Y.G.floor.values()].map(c => [c.q, c.r]);
    const inF = new Set(foot.map(KC)), GS = new PBD.GeoSet(), stakes = new Acc(); let i = 0;
    for (const c of foot) for (let d = 0; d < 6; d++) {
      if (inF.has(KC(step(c, d)))) continue;
      const cell = Y.cells.get(KC(c)); if (!cell) continue;
      const h = hOf(cell) + 0.02, A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1), [nx, nz] = dvec(d), wd = 0.2, ix = -nx * wd, iz = -nz * wd;
      GS.g("lime").face([[A[0], h, A[1]], [B[0], h, B[1]], [B[0] + ix, h, B[1] + iz], [A[0] + ix, h, A[1] + iz]], [0, 1, 0]);
      if (i++ % 4 === 0) { post(stakes, A[0] + ix, A[1] + iz, h - 0.02, h + 1.1, 0.06, 0.04, 6, 1); GS.g("cloth").face([[A[0] + ix, h + 0.95, A[1] + iz], [A[0] + ix + 0.3, h + 0.86, A[1] + iz + 0.05], [A[0] + ix, h + 0.74, A[1] + iz]], [0, 0, 1]); }
    }
    for (const [k, g] of Object.entries(GS.G)) { const m = new THREE.Mesh(g.build(2), k === "lime" ? LIMEMAT : CLOTHMAT); m.receiveShadow = true; Y.stakes.add(m); }
    accMesh(stakes, "timber", Y.stakes);
  }
  const SUN_NIGHT = new THREE.Vector3(-50, 90, 60), SUN_DAY = new THREE.Vector3(60, 95, 45);
  function applyTime() {
    const { scene, sun, hemi, stars } = C3, c = new THREE.Color(ST.night ? 0x0e1424 : 0x9fc6e2);
    scene.background = c; scene.fog.color.copy(c);
    if (ST.night) { sun.color.set(0x8fa6d8); sun.intensity = 0.1; hemi.intensity = 0.035; hemi.color.set(0x34405a); hemi.groundColor.set(0x1a1a22); }
    else { sun.color.set(0xfff0d8); sun.intensity = 1.4; hemi.intensity = 0.45; hemi.color.set(0xc8dcea); hemi.groundColor.set(0x5a5040); }
    PBD.LU.uLamp.value = ST.night ? 1.05 : 0; LAMPMAT.color.set(ST.night ? 0xffd9a0 : 0x6a655a); stars.material.opacity = ST.night ? 1 : 0;
    for (const m of GLOW) m.emissive.setScalar(ST.night ? 1.8 : 0);
  }

  // ================================================================= the loop
  // Textures arrive after the first draw: draw again as each one lands, and for a moment after
  // any change (the atlas tiles are cut onto canvases when the sheet loads).
  let settle = 0;
  { const M = THREE.DefaultLoadingManager, prev = M.onProgress; M.onProgress = (...a) => { need = true; if (prev) prev(...a); }; }
  function frame() {
    if (TAB !== "yards") { C3.on = false; return; }
    if (need) settle = 30;
    if (settle > 0) {
      need = false; settle--;
      const O = C3.ORB, cp = Math.cos(O.pitch), cam = C3.camera;
      cam.position.set(O.tx + Math.sin(O.yaw) * cp * O.dist, O.ty + Math.sin(O.pitch) * O.dist, O.tz + Math.cos(O.yaw) * cp * O.dist); cam.lookAt(O.tx, O.ty, O.tz);
      C3.sun.target.position.set(O.tx, 0, O.tz); C3.sun.position.set(O.tx, 0, O.tz).add(ST.night ? SUN_NIGHT : SUN_DAY);
      C3.renderer.render(C3.scene, cam);
    }
    requestAnimationFrame(frame);
  }
  let built = null;
  function show() {
    if (!C3) init();
    resize();
    if (!C3.ORB) C3.ORB = viewFor(ST.yard, C3.canvas);
    const go = () => {
      if (built !== ST.yard) { built = ST.yard; makeYard(); }
      apply();
      if (!C3.on) { C3.on = true; requestAnimationFrame(frame); }
    };
    if (!propsTried) { hudLoading(); loadProps(go); } else go();
  }
  function pickYard(k) { ST.yard = k; if (C3) { C3.ORB = viewFor(k, C3.canvas); if (propsTried) { built = k; makeYard(); apply(); } } else hud(); }

  // ================================================================= controls
  function stageLine(n, finished, dock) {
    if (finished) return Y.kind === "shipyard" ? `${Y.ready}  ${{ dry: "Dry", flooded: "Flooded", open: "Gate open" }[dock]}` : Y.ready;
    const s = n.findIndex((v, i) => v < Y.byStage[i].length), list = Y.byStage[s].filter(p => p.count);
    const done = Y.byStage[s].slice(0, n[s]).filter(p => p.count).length;
    return `${Y.stages[s].name} ${done}/${list.length}`;
  }
  function hudLoading() { $("ytop").textContent = YARDS[ST.yard]; }
  function hud(n, finished, dock) {
    $("ysel").value = ST.yard; $("yp").value = Math.round(ST.p * 10); $("ypct").textContent = Math.round(ST.p) + "%";
    $("ytNight").setAttribute("aria-pressed", ST.night); $("ytDay").setAttribute("aria-pressed", !ST.night);
    if (!Y || !n) return;
    const line = stageLine(n, finished, dock);
    $("ytop").textContent = `${YARDS[ST.yard]}\n${line}`;
    const cur = n.findIndex((v, i) => v < Y.byStage[i].length);
    $("ystages").innerHTML = Y.stages.map((s, i) => { const t = Y.byStage[i].filter(p => p.count).length, d = Y.byStage[i].slice(0, n[i]).filter(p => p.count).length, cls = cur < 0 || i < cur ? "done" : i === cur ? "on" : ""; return `<li class="${cls}">${s.name} ${d}/${t}</li>`; }).join("");
    $("ydockF").hidden = !(Y.kind === "shipyard" && finished);
    $("ydock").value = ST.dock;
  }
  $("ysel").addEventListener("change", e => pickYard(e.target.value));
  $("yp").addEventListener("input", e => { ST.p = +e.target.value / 10; if (Y && C3) apply(); else hud(); });
  $("ytNight").addEventListener("click", () => { ST.night = true; if (Y) apply(); else hud(); });
  $("ytDay").addEventListener("click", () => { ST.night = false; if (Y) apply(); else hud(); });
  $("ydock").addEventListener("change", e => { ST.dock = e.target.value; if (Y) apply(); });
  // The controls fold away behind one button in the view's corner: folded on a phone, open on a wide screen.
  {
    const box = $("ybuilder"), btn = $("yctl");
    const set = open => { box.classList.toggle("folded", !open); btn.setAttribute("aria-expanded", open); if (C3 && TAB === "yards") { resize(); need = true; } };
    set(!matchMedia("(max-width: 640px)").matches);
    btn.addEventListener("click", () => set(box.classList.contains("folded")));
  }
  hud();
  window.__yardsShow = show;
  window.__yards = { ST, SL, get Y() { return Y; }, set: o => { if (o.yard && o.yard !== ST.yard) pickYard(o.yard); Object.assign(ST, o); if (Y && C3) apply(); }, orb: o => { if (C3) { Object.assign(C3.ORB, o); need = true; } return C3 && C3.ORB; }, get propsLoaded() { return !!PROPS; } };
  if (typeof TAB !== "undefined" && TAB === "yards") show();
})();
