// aerial.js: M6's Aerial view tab (openspec/changes/vehicle-yards, design 7 and 8).
//
// The yards are fixed blueprints, used exactly as drawn: a shipyard (the drydock of design 3,
// a basin 10 cells by 5 rows cut 7 layers below the sea, stepped stone walls, a caisson gate
// on the seaward end, keel blocks, gantry rails on both copings and a gantry, a pump house and
// the yard office), a hangar and an airship hangar. The player sets one out from the aerial
// view: a camera about 30 m (aerial_height_m) over the player's head, looking down at 55
// degrees and sliding at most 50 m (aerial_reach_m) across the ground from them, a hard
// stop, with the whole blueprint a ghost under its aim, checked live against the ground (the
// planner's checks, then the shipyard's own: the ocean beside its gate, at the sea's height).
// Place sets the site out with stakes and lime lines; the build slider shows it go up.
//
// The coast is the game's cells (2.833 m flat to flat, 1 m layers): sea from shallows to deep,
// a beach at the sea's height, a field two layers up, a cliff in the south, hills in the
// south-west and a lake above the sea in the north-west. The ground is the terrain atlas's
// tiles and the yards the settlement set's, sampled nearest. Lit at night by the yard's own
// lamps and windows and the player's lantern, each lighting what is near it (scene-kit.js's
// per-pixel block light), the moon as dim as the game's. One 3D view at a time: made when the
// tab first opens, its loop stopped while the tab is hidden. Nothing moves on its own.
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
  const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const cubeRound = (fq, fr) => { const fs = -fq - fr; let q = Math.round(fq), r = Math.round(fr), s = Math.round(fs); const dq = Math.abs(q - fq), dr = Math.abs(r - fr), ds = Math.abs(s - fs); if (dq > dr && dq > ds) q = -r - s; else if (dr > ds) r = -q - s; return [q, r]; };
  const cellAt = (x, z) => cubeRound(x / W - (z / ROW) / 2, z / ROW);
  const par = PBD.par, toAx = PBD.toAx;
  const rot = (q, r, t) => { for (let i = 0; i < t; i++) [q, r] = [-r, q + r]; return [q, r]; };

  // ================================================================= the coast
  const MR = 56, SEA_Y = -0.15, LAKE_Y = 1.72, REACH = 50, PLAYER = [0, 0];
  const LAKE = [-38, -50], LAKE_R = 14;
  const coastX = z => 38 + 9 * Math.sin(z / 33) + 4 * Math.sin(z / 11 + 1);
  const CELL = new Map();
  function genCell(q, r) {
    const x = hx(q, r), z = hz(q, r), d = x - coastX(z), cliff = smooth(50, 64, z);
    let h, water = null;
    if (d > 0) {
      h = -Math.min(10, 1 + Math.floor(d / 6));
      if (cliff > 0.5) h = Math.min(h, -3 - Math.floor(d / 8));
      water = "sea";
    } else {
      const dist = -d;
      h = dist < 9 ? 0 : dist < 17 ? 1 : 2;
      if (cliff > 0) h = Math.max(h, Math.round(7 * cliff));
      if (x < -42 && z > 24) h = Math.max(h, 2 + Math.floor((Math.sin(x / 8.5) + Math.cos(z / 6.5 + 0.7) + 2) * 1.6 * smooth(24, 40, z) * smooth(-42, -58, x)));
      const ld = Math.hypot(x - LAKE[0], z - LAKE[1]);
      if (ld < LAKE_R) { h = ld < LAKE_R - 4 ? 0 : 1; water = "lake"; }
    }
    const hsh = PBD.hash2(q * 7 + 3, r * 13 + 1);
    const nearLake = Math.hypot(x - LAKE[0], z - LAKE[1]);
    const treeZone = (x < -100 || z < -95 || (nearLake < LAKE_R + 16 && x > LAKE[0] - 4) || (x < -48 && z > 30 && z < 70)) && !(x < -40 && z > 70);
    const tree = !water && h >= 1 && hsh < (treeZone ? 0.16 : 0) && Math.hypot(x - PLAYER[0], z - PLAYER[1]) > 14;
    return { q, r, x, z, h, water, tree };
  }
  for (let q = -MR; q <= MR; q++) for (let r = -MR; r <= MR; r++) if (hexDist(q, r) <= MR) CELL.set(K(q, r), genCell(q, r));
  const cell = (q, r) => CELL.get(K(q, r));
  const groundAt = (x, z) => { const c = cell(...cellAt(x, z)); return c ? (c.water === "sea" ? SEA_Y : c.water === "lake" ? LAKE_Y : c.h) : 0; };

  // ================================================================= the blueprints
  // Each is cells in its own offset coordinates (rows alternate half a cell, as the world's),
  // its origin cell (0, 0) the seaward or front side's middle; a role per cell; its parts, each
  // with the build stage it goes up in and how many pieces it is.
  function layout(spec) {
    const cells = new Map();
    for (const [c, r, role] of spec) { const [q, rr] = toAx(c, r); cells.set(K(q, rr), { q, r: rr, role }); }
    return cells;
  }
  function rectOff(c0, c1, r0, r1, role, out) { for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) out.push([c, r, role]); return out; }
  const BP = {};
  {
    const s = [];
    rectOff(0, 0, -2, 2, "gate", s);
    rectOff(-9, -1, -1, 1, "basin", s);
    rectOff(-10, -1, -2, -2, "altar", s); rectOff(-10, -1, 2, 2, "altar", s); rectOff(-10, -10, -1, 1, "altar", s);
    rectOff(-11, 0, -3, -3, "coping", s); rectOff(-11, 0, 3, 3, "coping", s); rectOff(-11, -11, -2, 2, "coping", s);
    rectOff(-13, -12, -2, 2, "yard", s); rectOff(-13, 0, -4, -4, "yard", s); rectOff(-13, 0, 4, 4, "yard", s);
    rectOff(-9, -6, -6, -5, "office", s); rectOff(-13, -12, -3, -3, "yard", s); rectOff(-13, -12, 3, 3, "yard", s);
    BP.shipyard = { name: "Shipyard", cells: layout(s), shipyard: true,
      stages: [["Set out", "Stakes and lime lines"], ["Basin dug", "50 cells cut 7 layers below the sea"], ["Dock walls", "Stepped stone walls and the copings"], ["Keel blocks and rails", "Keel blocks on the floor, crane rails on both copings"], ["Caisson gate", "The gate on the seaward end"], ["Gantry and buildings", "The gantry crane, the pump house, the yard office"], ["Lamps", "Finished: the ship builder opens at the office"]],
      pieces: [0, 50, 72, 32, 1, 3, 10] };
  }
  {
    const s = [];
    rectOff(-3, 2, -4, -1, "bay", s); rectOff(-3, 2, 0, 1, "apron", s);
    BP.hangar = { name: "Hangar", cells: layout(s), bay: { c0: -3, c1: 2, r0: -4, r1: -1, wall: 6, rise: 3.2 },
      stages: [["Set out", "Stakes and lime lines"], ["Floor and apron", "Flagged floor and apron"], ["Walls", "Stone base and boarded walls"], ["Roof", "The iron barrel roof"], ["Doors and bench", "The big doors and the workbench"], ["Lamps", "Finished: the aircraft builder opens at the bench"]],
      pieces: [0, 36, 24, 12, 3, 6] };
  }
  {
    const s = [];
    rectOff(-6, 5, -5, -1, "bay", s); rectOff(-6, 5, 0, 1, "apron", s); rectOff(-1, 0, 2, 6, "apron", s); rectOff(-1, 0, 7, 8, "mast", s);
    BP.airship = { name: "Airship hangar", cells: layout(s), bay: { c0: -6, c1: 5, r0: -5, r1: -1, wall: 13, rise: 7 }, mast: [0, 8],
      stages: [["Set out", "Stakes and lime lines"], ["Floor and apron", "Flagged floor, apron and the way to the mast"], ["Walls", "Stone base and boarded walls"], ["Roof", "The iron barrel roof"], ["Doors, bench and mast", "The big doors, the workbench and the mooring mast"], ["Lamps", "Finished: the airship builder opens at the bench"]],
      pieces: [0, 88, 40, 20, 5, 10] };
  }

  // ================================================================= state
  const ST = { height: 30, bp: "shipyard", turn: 0, aim: [6, -10], yaw: 0, night: true, view: "aerial", placed: null, stage: 0, eye: { yaw: 0, pitch: -0.12 } };
  // The blueprint's cells charted on the world at an origin cell and a turn.
  function chart(bp, oq, or, turn) {
    const out = [];
    for (const v of BP[bp].cells.values()) { const [dq, dr] = rot(v.q, v.r, turn); const q = oq + dq, r = or + dr; out.push({ q, r, role: v.role, w: cell(q, r) }); }
    return out;
  }
  // The planner's checks (building-planner design 5), then the shipyard's own (design 7).
  function check(bp, oq, or, turn) {
    const C = chart(bp, oq, or, turn), land = C.filter(c => c.role !== "gate");
    if (C.some(c => !c.w)) return { ok: false, why: "Something is in the way", C, Y: 0 };
    if (land.some(c => c.w.water || c.w.h < 0)) return { ok: false, why: "Needs dry ground", C, Y: 0 };
    let lo = 99, hi = -99; for (const c of land) { lo = Math.min(lo, c.w.h); hi = Math.max(hi, c.w.h); }
    const Y = Math.max(0, hi);
    if (hi - lo > 2) return { ok: false, why: "Too steep here", C, Y };
    if (C.some(c => c.w.tree)) return { ok: false, why: "Something is in the way", C, Y };
    const ocean = [];
    if (BP[bp].shipyard) {
      if (hi > 2) return { ok: false, why: "Too high above the sea", C, Y, ocean: oceanBy(C) };
      const o = oceanBy(C); if (!o.length) return { ok: false, why: "Needs the ocean beside it", C, Y, ocean: o };
      return { ok: true, why: null, C, Y, ocean: o };
    }
    return { ok: true, why: null, C, Y, ocean };
  }
  // Sea cells (never a lake) within one cell of the gate.
  function oceanBy(C) {
    const seen = new Set(), out = [];
    for (const g of C.filter(c => c.role === "gate")) for (const [q, r] of [[g.q, g.r], ...[0, 1, 2, 3, 4, 5].map(d => nbr(g.q, g.r, d))]) {
      const w = cell(q, r); if (!w || w.water !== "sea" || seen.has(K(q, r))) continue; seen.add(K(q, r)); out.push(w);
    }
    return out;
  }
  const aimCell = () => cellAt(ST.aim[0], ST.aim[1]);

  // ================================================================= renderer
  let C3 = null, dirty = true, ghostDirty = true;
  const LAMPMAT = new THREE.MeshBasicMaterial({ color: 0xffd9a0 });
  const PANEMAT = { dark: new THREE.MeshStandardMaterial({ color: 0x1a2230, roughness: 0.4 }), lit: new THREE.MeshBasicMaterial({ color: 0xe8a858, side: THREE.DoubleSide }) };
  const MATS2 = {}; const mat2 = (n, extra = {}) => MATS2[n] || (MATS2[n] = PBD.litMaterial(n.startsWith("a:") ? PBD.mat(n).map : PBD.game(n), 0xffffff, { side: THREE.DoubleSide, ...extra }));
  const GHOST = { ok: new THREE.MeshBasicMaterial({ color: 0x6fd0e8, transparent: true, opacity: 0.28, depthWrite: false, side: THREE.DoubleSide }), bad: new THREE.MeshBasicMaterial({ color: 0xff6b57, transparent: true, opacity: 0.3, depthWrite: false, side: THREE.DoubleSide }) };
  const TILE = { ok: new THREE.MeshBasicMaterial({ color: 0x8fdc9a, transparent: true, opacity: 0.34, depthWrite: false }), bad: new THREE.MeshBasicMaterial({ color: 0xff6b57, transparent: true, opacity: 0.38, depthWrite: false }), sea: new THREE.MeshBasicMaterial({ color: 0xf0b43c, transparent: true, opacity: 0.42, depthWrite: false }) };
  const WATERMAT = PBD.patch(new THREE.MeshStandardMaterial({ vertexColors: true, transparent: true, opacity: 0.86, roughness: 0.25, metalness: 0 }));
  const LIMEMAT = PBD.litMaterial(null, 0xe6e2d2);
  const CLOTHMAT = PBD.litMaterial(PBD.game("cloth"), 0xd8503c, { side: THREE.DoubleSide });

  function init() {
    const canvas = $("dcv");
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x0e1424, 140, 330);
    const camera = new THREE.PerspectiveCamera(62, 1, 0.3, 900);
    const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -70, right: 70, top: 70, bottom: -70, near: 1, far: 400 }); sun.shadow.bias = -0.0008; scene.add(sun, sun.target);
    const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
    const stars = (() => { const n = 900, p = new Float32Array(n * 3); let sd = 23; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.05 + rn() * 1.45; p[3 * i] = Math.cos(a) * Math.cos(e) * 600; p[3 * i + 1] = Math.sin(e) * 600; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 600; } const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3)); const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true })); scene.add(m); return m; })();
    const world = new THREE.Group(), ghost = new THREE.Group(), ui = new THREE.Group(); scene.add(world, ghost, ui);
    C3 = { renderer, scene, camera, sun, hemi, stars, world, ghost, ui, canvas, on: false, last: performance.now(), keys: new Set() };
    // the tether: a faint ring 50 m round the player, on the ground and the water
    C3.ring = new THREE.Line(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: 0x6fd0e8, transparent: true, opacity: 0.5, fog: false })); scene.add(C3.ring);
    // the player, small at the view's height
    const fig = PBD.figure({ h: 1, b: 1, skin: 0xd8a47a, hair: 0x4a3020, tunic: 0x3f6a8a, legs: 0x4a4038, hat: "none" });
    fig.g.rotation.y = Math.PI / 2; scene.add(fig.g); C3.fig = fig.g; placePlayer();
    // input: WASD and drag fly the view; right-drag or Q/E turn it; the wheel turns the blueprint
    const pts = new Map();
    canvas.addEventListener("pointerdown", e => { canvas.focus(); canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY, e.button, e.shiftKey]); });
    // two fingers: pinch for height, twist to turn the view (a phone has no keys or right button)
    let pair = null;
    const pairOf = () => { const [a, b] = [...pts.values()]; return { d: Math.hypot(a[0] - b[0], a[1] - b[1]), ang: Math.atan2(b[1] - a[1], b[0] - a[0]) }; };
    canvas.addEventListener("pointermove", e => {
      const p = pts.get(e.pointerId); if (!p) return; const dx = e.clientX - p[0], dy = e.clientY - p[1]; p[0] = e.clientX; p[1] = e.clientY;
      if (pts.size >= 2) {
        const now = pairOf();
        if (pair && ST.view === "aerial") { if (now.d > 0 && pair.d > 0) ST.height = clamp(ST.height * pair.d / now.d, 20, 45); let da = now.ang - pair.ang; if (da > Math.PI) da -= 2 * Math.PI; if (da < -Math.PI) da += 2 * Math.PI; ST.yaw += da; hud(); }
        pair = now; return;
      }
      pair = null;
      if (ST.view === "eye") { ST.eye.yaw -= dx * 0.005; ST.eye.pitch = clamp(ST.eye.pitch - dy * 0.004, -1.2, 1.0); return; }
      if (p[2] === 2 || p[3]) { ST.yaw += dx * 0.006; return; }
      const k = 0.11, c = Math.cos(ST.yaw), s = Math.sin(ST.yaw);
      fly(-(dx * c - dy * s) * k, -(dx * s + dy * c) * k);
    });
    canvas.addEventListener("pointerup", e => { pts.delete(e.pointerId); pair = null; });
    canvas.addEventListener("pointercancel", e => { pts.delete(e.pointerId); pair = null; });
    // the same as buttons, for a phone
    $("dcl").addEventListener("click", () => { ST.yaw -= Math.PI / 6; hud(); });
    $("dcr").addEventListener("click", () => { ST.yaw += Math.PI / 6; hud(); });
    $("dhi").addEventListener("click", () => { ST.height = clamp(ST.height + 5, 20, 45); hud(); });
    $("dlo").addEventListener("click", () => { ST.height = clamp(ST.height - 5, 20, 45); hud(); });
    canvas.addEventListener("contextmenu", e => e.preventDefault());
    let wheelAt = 0;
    canvas.addEventListener("wheel", e => { e.preventDefault(); const now = performance.now(); if (now - wheelAt < 160 || ST.placed || ST.view !== "aerial") return; wheelAt = now; turn(e.deltaY > 0 ? 1 : -1); }, { passive: false });
    canvas.addEventListener("keydown", e => {
      const k = e.key.toLowerCase();
      if (["w", "a", "s", "d", "q", "e", "arrowup", "arrowdown", "arrowleft", "arrowright"].includes(k)) { C3.keys.add(k); e.preventDefault(); }
      if (k === "r") turn(1);
      if (k === "-" || k === "z") { ST.height = clamp(ST.height + 5, 20, 45); hud(); }
      if (k === "=" || k === "+" || k === "x") { ST.height = clamp(ST.height - 5, 20, 45); hud(); }
      if (k === "enter") place();
      if (k === "escape") back();
    });
    canvas.addEventListener("keyup", e => C3.keys.delete(e.key.toLowerCase()));
    canvas.addEventListener("blur", () => C3.keys.clear());
    addEventListener("resize", () => { if (TAB === "aerial") resize(); });
  }
  // The player's figure and the tether's ring where the player stands.
  function placePlayer() {
    if (!C3) return;
    C3.fig.position.set(PLAYER[0], groundAt(...PLAYER), PLAYER[1]);
    const pts = []; for (let i = 0; i <= 96; i++) { const a = i / 96 * Math.PI * 2, x = PLAYER[0] + Math.cos(a) * REACH, z = PLAYER[1] + Math.sin(a) * REACH; pts.push(new THREE.Vector3(x, groundAt(x, z) + 0.3, z)); }
    C3.ring.geometry.dispose(); C3.ring.geometry = new THREE.BufferGeometry().setFromPoints(pts);
  }
  // Walk the player to a dry cell: the view's aim, or the nearest dry cell to it.
  function walkTo(x, z) {
    let best = null;
    for (const w of CELL.values()) { if (w.water || w.h < 0 || w.tree) continue; const d = Math.hypot(w.x - x, w.z - z); if (!best || d < best.d) best = { d, w }; }
    if (!best) return; PLAYER[0] = best.w.x; PLAYER[1] = best.w.z; placePlayer(); dirty = true; hud();
  }
  function resize() { const { renderer, camera, canvas } = C3, w = canvas.clientWidth, h = canvas.clientHeight; renderer.setSize(w, h, false); camera.aspect = w / Math.max(1, h); camera.updateProjectionMatrix(); }
  // Move the view's aim, kept within the reach of the player.
  function fly(dx, dz) {
    if (ST.view !== "aerial") return;
    ST.aim[0] += dx; ST.aim[1] += dz;
    const ox = ST.aim[0] - PLAYER[0], oz = ST.aim[1] - PLAYER[1], d = Math.hypot(ox, oz);
    if (d > REACH) { ST.aim[0] = PLAYER[0] + ox / d * REACH; ST.aim[1] = PLAYER[1] + oz / d * REACH; }
    ghostDirty = true; hud();
  }

  // ================================================================= the ground
  // Tops and sides of every cell; a placed site's cells take its heights and dressing.
  function siteCells() {
    const out = new Map(); if (!ST.placed) return out;
    const P = ST.placed, s = ST.stage, bp = BP[P.bp];
    for (const c of P.C) {
      let h = c.w.h, top = null, side = null, dug = false;
      if (s >= 1) {
        h = P.Y; top = "a:path";
        if (bp.shipyard) {
          if (c.role === "basin") { h = -7; dug = true; } else if (c.role === "altar") { h = -4; dug = true; } else if (c.role === "gate") { if (s >= 4) { h = -7; dug = true; } else { h = Math.max(c.w.h, 0); top = "sand"; } }
          if (dug) { top = s >= 2 ? "flag" : "a:dirt"; side = s >= 2 ? "stone" : "a:dirt"; }
          if (s >= 2 && (c.role === "coping" || c.role === "yard" || c.role === "office")) { top = "flag"; side = "stone"; }
        } else if (["bay", "apron", "mast"].includes(c.role)) { top = "flag"; side = "stone"; }
      }
      out.set(K(c.q, c.r), { h, top, side, dug, role: c.role });
    }
    return out;
  }
  function buildGround(GS, water, site) {
    const hOf = (q, r) => { const o = site.get(K(q, r)); if (o) return o.h; const w = cell(q, r); return w ? w.h : null; };
    for (const w of CELL.values()) {
      const o = site.get(K(w.q, w.r)), h = o ? o.h : w.h, pts = hexPts(w.q, w.r);
      const top = o && o.top ? o.top : w.water || h <= 0 ? "sand" : "a:grass";
      GS.g(top).face(pts.map(p => [p[0], h, p[1]]), [0, 1, 0], top.startsWith("a:") ? PBD.cellUV(w.x, w.z) : null);
      for (let d = 0; d < 6; d++) {
        const [q2, r2] = nbr(w.q, w.r, d); let h2 = hOf(q2, r2); if (h2 === null) h2 = h - 3; if (h2 >= h) continue;
        const A = corner(w.q, w.r, d), B = corner(w.q, w.r, d + 1), [nx, nz] = dvec(d);
        for (let y = h; y > h2 + 1e-3; y -= 1) {
          const sm = o && o.side ? o.side : top === "a:grass" && y === h ? "a:grassside" : top === "sand" || y > h - 1 ? (top === "sand" ? "sand" : "a:dirt") : h >= 4 ? "a:stone" : "a:dirt";
          GS.g(sm).face([[A[0], y - 1, A[1]], [B[0], y - 1, B[1]], [B[0], y, B[1]], [A[0], y, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, y));
        }
      }
      if (w.tree && !o) PBD.tree(GS, pts, w.x, w.z, h, (w.q * 31 + w.r * 17) >>> 0, "a:bark", "a:leaves");
      const dock = o && o.dug;
      if (w.water && !dock) water.push([w, w.water === "sea" ? SEA_Y : LAKE_Y]);
    }
  }
  function waterMesh(list) {
    const P = [], N = [], Cl = [];
    const deep = lin(0x0d3a5a), shelf = lin(0x1e6a86), shal = lin(0x3a9aa6), lake = lin(0x2a6a6e);
    for (const [w, y] of list) {
      const c = w.water === "lake" ? lake : w.h >= -2 ? shal : w.h >= -6 ? shelf : deep, pts = hexPts(w.q, w.r);
      for (let i = 1; i < 5; i++) for (const k of [0, i + 1, i]) { P.push(pts[k][0], y, pts[k][1]); N.push(0, 1, 0); Cl.push(c.r, c.g, c.b); }
    }
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(N, 3)); g.setAttribute("color", new THREE.Float32BufferAttribute(Cl, 3));
    const m = new THREE.Mesh(g, WATERMAT); m.receiveShadow = true; m.renderOrder = 1; return m;
  }

  // ================================================================= the yards' models
  // Built in the blueprint's own frame (metres from its origin cell, y from its yard level),
  // then the group is turned and set on the world. Each mesh carries the stage it goes up in.
  function offX(c, r) { const [q, rr] = toAx(c, r); return hx(q, rr); }
  function offZ(r) { return ROW * r; }
  // smooth-shaded geometry helpers
  function taper(GS, m, x, z, r0, r1, y0, y1, n = 6, a0 = Math.PI / 6) {
    for (let i = 0; i < n; i++) {
      const a = a0 + i / n * Math.PI * 2, b = a0 + (i + 1) / n * Math.PI * 2;
      GS.g(m).face([[x + r0 * Math.cos(a), y0, z + r0 * Math.sin(a)], [x + r0 * Math.cos(b), y0, z + r0 * Math.sin(b)], [x + r1 * Math.cos(b), y1, z + r1 * Math.sin(b)], [x + r1 * Math.cos(a), y1, z + r1 * Math.sin(a)]], [Math.cos((a + b) / 2), 0, Math.sin((a + b) / 2)]);
    }
  }
  function lampAt(G, lights, x, y, z, stage) {
    const GS = new PBD.GeoSet(); PBD.lampPost(GS, x, y, z);
    const g = new THREE.Group(); PBD.addMeshes(GS, g); const lm = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.12, 0.3, 6), LAMPMAT); lm.position.set(x + 0.45, y + 2.26, z); g.add(lm);
    g.userData.stage = stage; G.add(g); lights.push({ lx: x + 0.45, ly: y + 2.3, lz: z, c: lin(0xffc878), p: 1.45, R: 11, stage });
  }
  function part(G, stage, fn) { const g = new THREE.Group(); g.userData.stage = stage; fn(g); G.add(g); return g; }
  function gsMesh(g, GS) { PBD.addMeshes(GS, g); }
  // A small stone house with a slate gable roof, a door and lit windows facing +z.
  function house(g, lights, x0, x1, z0, z1, h, stage) {
    const GS = new PBD.GeoSet(), cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, wx = x1 - x0, wz = z1 - z0;
    GS.box("fieldstone", cx, 0, cz, wx, h, wz);
    const ridge = h + wz * 0.42, e = 0.35;
    GS.g("slate").face([[x0 - e, h - 0.2, z0 - e], [x1 + e, h - 0.2, z0 - e], [x1 + e, ridge, cz], [x0 - e, ridge, cz]], [0, 1, -1]);
    GS.g("slate").face([[x0 - e, h - 0.2, z1 + e], [x1 + e, h - 0.2, z1 + e], [x1 + e, ridge, cz], [x0 - e, ridge, cz]], [0, 1, 1]);
    for (const x of [x0, x1]) GS.g("fieldstone").face([[x, h, z0], [x, h, z1], [x, ridge - 0.1, cz]], [x === x0 ? -1 : 1, 0, 0]);
    GS.box("stone", x1 - 1.2, h - 0.3, cz, 0.7, ridge - h + 1.2, 0.7);
    gsMesh(g, GS);
    const door = new THREE.Mesh(new THREE.PlaneGeometry(1.1, 2.1), mat2("door")); door.position.set(cx, 1.05, z1 + 0.02); g.add(door);
    for (const x of [x0 + wx * 0.2, x1 - wx * 0.2]) {
      const pane = new THREE.Mesh(new THREE.PlaneGeometry(0.8, 0.9), ST.night ? PANEMAT.lit : PANEMAT.dark); pane.position.set(x, 1.6, z1 + 0.03); g.add(pane);
      lights.push({ lx: x, ly: 1.6, lz: z1 + 0.8, c: lin(0xffb860), p: 0.95, R: 7, stage });
    }
    const lm = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.11, 0.26, 6), LAMPMAT); lm.position.set(cx + 0.9, 2.3, z1 + 0.2); g.add(lm);
    lights.push({ lx: cx + 0.9, ly: 2.3, lz: z1 + 0.6, c: lin(0xffc878), p: 1.25, R: 8, stage });
  }
  function shipyardModel(G, lights, Y) {
    const top = 0, floor = -7 - Y, altar = -4 - Y;
    const xGate = offX(0, 0), xEnd = offX(-11, 0), zL = offZ(-3), zR = offZ(3);
    // keel blocks: timber cribs down the middle row
    part(G, 3, g => { const GS = new PBD.GeoSet(); for (let c = -9; c <= -2; c++) { const x = offX(c, 0); GS.box("timber", x, floor, 0, 0.7, 0.5, 1.6); GS.box("timber", x, floor + 0.5, 0, 1.5, 0.5, 0.7); GS.box("timber", x, floor + 1.0, 0, 0.7, 0.45, 1.4); } gsMesh(g, GS); });
    // crane rails on both copings
    part(G, 3, g => { const GS = new PBD.GeoSet(); for (const z of [zL, zR]) { GS.box("iron", (xGate + xEnd) / 2, top, z, xGate - xEnd + 2, 0.18, 0.22); GS.box("timber", (xGate + xEnd) / 2, top - 0.02, z, xGate - xEnd + 2, 0.06, 0.9); } gsMesh(g, GS); });
    // the caisson gate across the seaward end
    part(G, 4, g => {
      const GS = new PBD.GeoSet(), x = xGate, span = offZ(2) - offZ(-2) + 2 * R;
      for (let i = 0; i < 6; i++) { const z0 = -span / 2 + i * span / 6, z1 = z0 + span / 6, bow = 0.6 * (1 - Math.pow((z0 + z1) / span, 2)); GS.box("iron", x + 0.6 + bow, floor, (z0 + z1) / 2, 1.6, top - floor + 0.3, span / 6 + 0.02); }
      GS.box("plank", x + 0.9, top + 0.3, 0, 2.0, 0.12, span); for (const z of [-span / 2, span / 2]) GS.box("iron", x + 0.9, top + 0.3, z * 0.98, 0.1, 1.0, 0.1);
      gsMesh(g, GS);
    });
    // the gantry: two tapered leg frames on the rails, a girder across, a trolley and its hook
    part(G, 5, g => {
      const GS = new PBD.GeoSet(), x = offX(-5, 0), H = 11;
      for (const z of [zL, zR]) { for (const dx of [-2.2, 2.2]) taper(GS, "iron", x + dx, z, 0.32, 0.2, top + 0.2, H, 4, Math.PI / 4); GS.box("iron", x, top + 0.2, z, 5.4, 0.7, 0.8); GS.box("iron", x, H - 1.2, z, 5.2, 0.5, 0.6); }
      GS.box("iron", x - 1.1, H, 0, 0.8, 1.2, zR - zL + 1.2); GS.box("iron", x + 1.1, H, 0, 0.8, 1.2, zR - zL + 1.2);
      GS.box("timber", x, H + 1.2, 1.5, 3.0, 1.1, 2.0);
      GS.box("iron", x, floor + 3.5, 1.5, 0.05, H - floor - 3.5, 0.05); GS.box("iron", x, floor + 3.2, 1.5, 0.5, 0.3, 0.3);
      gsMesh(g, GS);
    });
    // the pump house at the head and the office on the north side
    part(G, 5, g => house(g, lights, offX(-13, 0) - R, offX(-12, 0) + R * 0.6, offZ(-2) - 0.6, offZ(2) + 0.6, 3.2, 5));
    part(G, 5, g => house(g, lights, offX(-9, -6) - R * 0.8, offX(-6, -6) + R * 0.8, offZ(-6) - 1.2, offZ(-5) + 0.8, 3.4, 5));
    // lamps along both copings and at the gate
    const lg = new THREE.Group(); lg.userData.stage = 6; G.add(lg);
    for (const c of [-10, -6, -2]) for (const z of [zL - 1.4, zR + 1.4]) lampAt(lg, lights, offX(c, 0), top, z, 6);
    for (const z of [zL + 0.4, zR - 0.4]) lampAt(lg, lights, xGate + 0.6, top, z, 6);
    // the basin as a ghost before it is dug: its floor and stepped walls
    part(G, 1, g => { g.userData.ghostOnly = true; const GS = new PBD.GeoSet(); const bp = BP.shipyard; for (const v of bp.cells.values()) { if (!["basin", "altar", "gate"].includes(v.role)) continue; const y = v.role === "altar" ? altar : floor; GS.g("stone").face(hexPts(v.q, v.r).map(p => [p[0], y, p[1]]), [0, 1, 0]); for (let d = 0; d < 6; d++) { const [q2, r2] = nbr(v.q, v.r, d), o = bp.cells.get(K(q2, r2)); const y2 = !o ? top : o.role === "altar" ? altar : ["basin", "gate"].includes(o.role) ? floor : top; if (y2 <= y) continue; const A = corner(v.q, v.r, d), B = corner(v.q, v.r, d + 1); GS.g("stone").face([[A[0], y, A[1]], [B[0], y, B[1]], [B[0], y2, B[1]], [A[0], y2, A[1]]], [-dvec(d)[0], 0, -dvec(d)[1]]); } } gsMesh(g, GS); });
  }
  function hangarModel(G, lights, bpKey) {
    const bp = BP[bpKey], B = bp.bay, x0 = offX(B.c0, 0) - W / 2, x1 = offX(B.c1, 0) + W / 2, z0 = offZ(B.r0) - R * 0.5, z1 = offZ(B.r1) + R * 0.5;
    const wx = x1 - x0, wz = z1 - z0, cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, Hw = B.wall, half = wx / 2;
    // walls: a stone base and boarded walls down the long sides
    part(G, 2, g => { const GS = new PBD.GeoSet(); GS.box("fieldstone", cx, 0, z0 + 0.3, wx, 1.2, 0.6); GS.box("boards", cx, 1.2, z0 + 0.25, wx, Hw - 1.2, 0.4); for (const x of [x0 + 0.3, x1 - 0.3]) { GS.box("fieldstone", x, 0, cz, 0.6, 1.2, wz); GS.box("boards", x, 1.2, cz, 0.4, Hw - 1.2, wz); } for (const x of [x0, x1]) for (let z = z0 + 0.6; z < z1; z += wz / 4) GS.box("timber", x + (x === x0 ? 0.55 : -0.55), 0, z, 0.35, Hw, 0.35); gsMesh(g, GS); });
    // the barrel roof over the bay, its axis along z, smooth-shaded iron
    part(G, 3, g => {
      const geo = new THREE.CylinderGeometry(half + 0.4, half + 0.4, wz + 0.8, 28, 1, true, -Math.PI / 2, Math.PI);
      const u = geo.attributes.uv, arc = Math.PI * (half + 0.4); for (let i = 0; i < u.count; i++) u.setXY(i, u.getX(i) * arc / 2, u.getY(i) * (wz + 0.8) / 2);
      const m = new THREE.Mesh(geo, mat2("iron")); m.rotation.x = Math.PI / 2; m.rotation.y = Math.PI / 2; m.rotation.z = Math.PI / 2; m.scale.set(1, 1, B.rise / (half + 0.4)); m.position.set(cx, Hw, cz); m.castShadow = true; m.receiveShadow = true; g.add(m);
      // the back gable, boards, closing the arch
      const sh = new THREE.Shape(); sh.moveTo(-half, 0); for (let i = 0; i <= 24; i++) { const a = Math.PI - i / 24 * Math.PI; sh.lineTo(Math.cos(a) * half, Math.sin(a) * B.rise); }
      const sg = new THREE.ShapeGeometry(sh); const su = sg.attributes.uv; for (let i = 0; i < su.count; i++) su.setXY(i, su.getX(i) / 2, su.getY(i) / 2);
      const back = new THREE.Mesh(sg, mat2("boards")); back.position.set(cx, Hw, z0 + 0.05); back.rotation.y = Math.PI; g.add(back);
      const front = new THREE.Mesh(sg, mat2("boards")); front.position.set(cx, Hw, z1 - 0.05); g.add(front);
    });
    // the doors: two leaves across the front, framed in timber, and the workbench inside
    part(G, 4, g => {
      const GS = new PBD.GeoSet(); GS.box("timber", cx, Hw - 0.6, z1 - 0.2, wx, 0.6, 0.6);
      for (const s of [-1, 1]) { GS.box("boards", cx + s * wx / 4, 0, z1 - 0.25, wx / 2 - 0.1, Hw - 0.65, 0.25); for (const k of [0.2, 0.5, 0.8]) GS.box("iron", cx + s * wx / 4, (Hw - 0.65) * k, z1 - 0.08, wx / 2 - 0.4, 0.14, 0.06); }
      GS.box("plank", x0 + 2.5, 0, cz, 1.4, 0.9, 3.2); GS.box("timber", x0 + 2.5, 0.9, cz, 1.6, 0.12, 3.4);
      if (bp.mast) { const mx = offX(...bp.mast), mz = offZ(bp.mast[1]), H = 15; taper(GS, "iron", mx, mz, 0.9, 0.3, 0, H, 4, Math.PI / 4); GS.prism("plank", "timber", [0, 1, 2, 3, 4, 5].map(k => [mx + 1.3 * Math.cos(k * Math.PI / 3), mz + 1.3 * Math.sin(k * Math.PI / 3)]), H, H + 0.25); taper(GS, "iron", mx, mz, 0.4, 0.08, H + 0.25, H + 2.6, 6); }
      gsMesh(g, GS);
    });
    // lamps on the apron and by the doors
    const lg = new THREE.Group(); lg.userData.stage = bp.stages.length - 1; G.add(lg);
    for (const x of [x0 + 1, x1 - 1]) lampAt(lg, lights, x, 0, z1 + 1.2, bp.stages.length - 1);
    lampAt(lg, lights, cx, 0, offZ(1) + R, bp.stages.length - 1);
    if (bp.mast) lampAt(lg, lights, offX(bp.mast[0], bp.mast[1]) + 2.5, 0, offZ(bp.mast[1]) - 2, bp.stages.length - 1);
  }
  // Stakes at the footprint's outer corners and lime lines along its outer edges.
  function setOut(GS, C, Y, site) {
    const inF = new Set(C.map(c => K(c.q, c.r)));
    let i = 0;
    for (const c of C) for (let d = 0; d < 6; d++) {
      const [q2, r2] = nbr(c.q, c.r, d); if (inF.has(K(q2, r2))) continue;
      const o = site.get(K(c.q, c.r)), h = (o ? o.h : c.w.h) + 0.02, A = corner(c.q, c.r, d), B = corner(c.q, c.r, d + 1), [nx, nz] = dvec(d);
      const wd = 0.18 + 0.08 * PBD.hash2(c.q * 5 + d, c.r * 3), ix = -nx * wd, iz = -nz * wd;
      GS.g("lime").face([[A[0], h, A[1]], [B[0], h, B[1]], [B[0] + ix, h, B[1] + iz], [A[0] + ix, h, A[1] + iz]], [0, 1, 0]);
      if (i++ % 5 === 0) { taper(GS, "timber", A[0] + ix, A[1] + iz, 0.07, 0.05, h - 0.02, h + 1.1, 6); GS.g("cloth").face([[A[0] + ix, h + 0.9, A[1] + iz], [A[0] + ix + 0.28, h + 0.82, A[1] + iz + 0.05], [A[0] + ix, h + 0.7, A[1] + iz]], [0, 0, 1]); }
    }
  }

  // ================================================================= building the scene
  function makeYard(bp, Y, lights) {
    const G = new THREE.Group();
    if (BP[bp].shipyard) shipyardModel(G, lights, Y); else hangarModel(G, lights, bp);
    return G;
  }
  function placeGroup(G, q, r, turn, Y) { G.position.set(hx(q, r), Y, hz(q, r)); G.rotation.y = -turn * Math.PI / 3; G.updateMatrixWorld(true); }
  function ghostify(G, m) { G.traverse(o => { if (o.isMesh) { o.material = m; o.castShadow = false; o.receiveShadow = false; o.renderOrder = 3; } }); }
  function rebuild() {
    const { world } = C3; while (world.children.length) { const o = world.children.pop(); o.traverse(c => { if (c.geometry) c.geometry.dispose(); }); }
    const site = siteCells(), GS = new PBD.GeoSet(), water = [];
    buildGround(GS, water, site);
    const lights = [];
    // the player's lantern and the path lamps by the shore
    const L0 = new THREE.Group(); for (const [x, z] of [[PLAYER[0] - 2.5, PLAYER[1] + 2.5], [22, 6], [24, -24], [-30, 20], [-46, -30]]) lampAt(L0, lights, x, groundAt(x, z), z, 0); world.add(L0);
    for (const l of lights) { l.x = l.lx; l.y = l.ly; l.z = l.lz; }
    if (ST.placed) {
      const P = ST.placed, lightsY = [], G2 = makeYard(P.bp, P.Y, lightsY);
      placeGroup(G2, P.q, P.r, P.turn, P.Y);
      const real = new THREE.Group(), ghost = new THREE.Group();
      for (const ch of [...G2.children]) { const st = ch.userData.stage; if (ch.userData.ghostOnly) { if (ST.stage < st) ghost.add(ch); continue; } (st <= ST.stage ? real : ghost).add(ch); }
      for (const grp of [real, ghost]) { grp.position.copy(G2.position); grp.rotation.copy(G2.rotation); grp.updateMatrixWorld(true); }
      ghostify(ghost, GHOST.ok); world.add(real, ghost);
      const v = new THREE.Vector3();
      for (const l of lightsY) if (l.stage <= ST.stage) { v.set(l.lx, l.ly, l.lz); G2.localToWorld(v); lights.push({ x: v.x, y: v.y, z: v.z, c: l.c, p: l.p, R: l.R }); }
      setOut(GS, P.C, P.Y, site);
    }
    for (const [k, g] of Object.entries(GS.G)) { const m = new THREE.Mesh(g.build(PBD.rep(k)), k === "lime" ? LIMEMAT : k === "cloth" ? CLOTHMAT : PBD.mat(k)); m.castShadow = k !== "lime"; m.receiveShadow = true; world.add(m); }
    world.add(waterMesh(water));
    C3.lights = lights; PBD.setLights(lights);
    applyTime(); dirty = false; ghostDirty = true;
  }
  function rebuildGhost() {
    const { ghost } = C3; while (ghost.children.length) { const o = ghost.children.pop(); o.traverse(c => { if (c.geometry && !c.userData.shared) c.geometry.dispose(); }); }
    ghostDirty = false;
    if (ST.placed || ST.view !== "aerial") { hud(); return; }
    const [q, r] = aimCell(), res = check(ST.bp, q, r, ST.turn); C3.res = res;
    const G = makeYard(ST.bp, res.Y, []); placeGroup(G, q, r, ST.turn, res.Y); ghostify(G, res.ok ? GHOST.ok : GHOST.bad); ghost.add(G);
    // the footprint on the ground, green where it may go and red where not
    const tiles = { ok: [], bad: [], sea: [] };
    for (const c of res.C) if (c.w) tiles[res.ok ? "ok" : "bad"].push([c.q, c.r, (c.w.water === "sea" ? SEA_Y : c.w.water === "lake" ? LAKE_Y : c.w.h) + 0.06]);
    for (const w of res.ocean || []) tiles.sea.push([w.q, w.r, SEA_Y + 0.05]);
    for (const [k, list] of Object.entries(tiles)) {
      if (!list.length) continue; const P = [];
      for (const [tq, tr, y] of list) { const pts = hexPts(tq, tr).map(p => [hx(tq, tr) + (p[0] - hx(tq, tr)) * 0.92, hz(tq, tr) + (p[1] - hz(tq, tr)) * 0.92]); for (let i = 1; i < 5; i++) for (const j of [0, i + 1, i]) P.push(pts[j][0], y, pts[j][1]); }
      const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); const m = new THREE.Mesh(g, TILE[k]); m.renderOrder = 4; ghost.add(m);
    }
    hud();
  }
  function applyTime() {
    const { scene, sun, hemi, stars } = C3, c = new THREE.Color(ST.night ? 0x0e1424 : 0x9fc6e2);
    scene.background = c; scene.fog.color.copy(c);
    if (ST.night) { sun.color.set(0x8fa6d8); sun.intensity = 0.05; sun.position.set(-60, 90, 70); hemi.intensity = 0.012; hemi.color.set(0x34405a); hemi.groundColor.set(0x1a1a22); }
    else { sun.color.set(0xfff0d8); sun.intensity = 1.4; sun.position.set(70, 95, 50); hemi.intensity = 0.45; hemi.color.set(0xc8dcea); hemi.groundColor.set(0x5a5040); }
    PBD.LU.uLamp.value = ST.night ? 1.15 : 0; LAMPMAT.color.set(ST.night ? 0xffd9a0 : 0x6a655a); stars.material.opacity = ST.night ? 1 : 0;
    PANEMAT.lit.color.set(ST.night ? 0xe8a858 : 0x2a3240);
  }

  // ================================================================= actions
  function turn(d) { if (ST.placed) return; ST.turn = (ST.turn + d + 6) % 6; ghostDirty = true; }
  function place() {
    if (ST.placed || ST.view !== "aerial") return;
    const [q, r] = aimCell(), res = check(ST.bp, q, r, ST.turn); if (!res.ok) { hud(); return; }
    ST.placed = { bp: ST.bp, q, r, turn: ST.turn, Y: res.Y, C: res.C }; ST.stage = 0; dirty = true; hud();
  }
  function back() { if (ST.view === "eye") return; ST.view = "eye"; const t = ST.placed ? [hx(ST.placed.q, ST.placed.r), hz(ST.placed.q, ST.placed.r)] : ST.aim; ST.eye.yaw = Math.atan2(t[0] - PLAYER[0], -(t[1] - PLAYER[1])); ST.eye.pitch = -0.08; ghostDirty = true; hud(); }
  function aerial() { ST.view = "aerial"; ghostDirty = true; hud(); }
  function clearSite() { ST.placed = null; ST.stage = 0; dirty = true; hud(); }
  function setStage(s) { if (!ST.placed) return; ST.stage = clamp(s, 0, BP[ST.placed.bp].stages.length - 1); dirty = true; hud(); }
  function pickBp(k) { if (ST.placed) clearSite(); ST.bp = k; ghostDirty = true; hud(); }
  // The spots to check by link: searched near a target for the outcome each shows.
  const SPOTS = {
    coast: { bp: "shipyard", at: [coastX(-6) - 4, -6], want: null, yaw: 0 },
    lake: { bp: "shipyard", at: [LAKE[0] - LAKE_R - 3, LAKE[1]], want: "Needs the ocean beside it", yaw: 0 },
    cliff: { bp: "shipyard", at: [coastX(80) - 4, 80], want: "Too high above the sea", yaw: 0 },
    field: { bp: "hangar", at: [-16, 26], want: null, yaw: 0 },
    airship: { bp: "airship", at: [-34, -2], want: null, yaw: 0 },
  };
  function spot(name) {
    const S = SPOTS[name]; if (!S) return; if (ST.placed) clearSite();
    ST.bp = S.bp; ST.turn = 0; ST.view = "aerial"; ST.yaw = S.yaw;
    let best = null;
    const [q0, r0] = cellAt(...S.at);
    for (let dq = -12; dq <= 12; dq++) for (let dr = -8; dr <= 8; dr++) {
      const q = q0 + dq, r = r0 + dr, x = hx(q, r), z = hz(q, r);
      const res = check(S.bp, q, r, 0); if (S.want ? res.why !== S.want : !res.ok) continue;
      const sc = Math.hypot(x - S.at[0], z - S.at[1]); if (!best || sc < best.sc) best = { sc, x, z };
    }
    if (best) {
      ST.aim = [best.x, best.z];
      // The player walks there first: a dry cell 18 to 30 m from it, on the landward side.
      const foot = new Set(check(S.bp, ...cellAt(best.x, best.z), 0).C.map(c => K(c.q, c.r)));
      let stand = null;
      for (const w of CELL.values()) {
        if (w.water || w.h < 0 || w.tree || foot.has(K(w.q, w.r))) continue;
        const d = Math.hypot(w.x - best.x, w.z - best.z); if (d < 18 || d > 30) continue;
        const sc = Math.abs(d - 24) + (w.x > best.x ? 30 : 0) + Math.abs(w.z - best.z) * 0.3;
        if (!stand || sc < stand.sc) stand = { sc, w };
      }
      if (stand) { PLAYER[0] = stand.w.x; PLAYER[1] = stand.w.z; placePlayer(); dirty = true; }
    }
    ghostDirty = true; hud();
  }

  // ================================================================= the loop
  function frame(now) {
    if (TAB !== "aerial") { C3.on = false; return; }
    const dt = Math.min(0.1, (now - C3.last) / 1000); C3.last = now;
    if (C3.keys.size && ST.view === "aerial") {
      const k = C3.keys, f = (k.has("w") || k.has("arrowup") ? 1 : 0) - (k.has("s") || k.has("arrowdown") ? 1 : 0), s = (k.has("d") || k.has("arrowright") ? 1 : 0) - (k.has("a") || k.has("arrowleft") ? 1 : 0), sp = 26 * dt;
      if (k.has("q")) ST.yaw -= 1.2 * dt; if (k.has("e")) ST.yaw += 1.2 * dt;
      const fx = Math.sin(ST.yaw), fz = -Math.cos(ST.yaw); if (f || s) fly((fx * f + -fz * s) * sp, (fz * f + fx * s) * sp);
    }
    if (dirty) rebuild();
    if (ghostDirty) rebuildGhost();
    const cam = C3.camera, gy = Math.max(0, groundAt(...ST.aim));
    if (ST.view === "aerial") {
      const H = ST.height, back = H / Math.tan(55 * Math.PI / 180), fx = Math.sin(ST.yaw), fz = -Math.cos(ST.yaw);
      cam.position.set(ST.aim[0] - fx * back, gy + H, ST.aim[1] - fz * back); cam.lookAt(ST.aim[0], gy, ST.aim[1]);
      C3.fig.visible = true; C3.ring.visible = true;
    } else {
      const ey = groundAt(...PLAYER) + 1.62, cp = Math.cos(ST.eye.pitch);
      cam.position.set(PLAYER[0], ey, PLAYER[1]); cam.lookAt(PLAYER[0] + Math.sin(ST.eye.yaw) * cp, ey + Math.sin(ST.eye.pitch), PLAYER[1] - Math.cos(ST.eye.yaw) * cp);
      C3.fig.visible = false; C3.ring.visible = false;
    }
    C3.sun.target.position.set(ST.aim[0], 0, ST.aim[1]);
    C3.renderer.render(C3.scene, C3.camera); requestAnimationFrame(frame);
  }
  function show() { if (!C3) init(); resize(); dirty = true; if (!C3.on) { C3.on = true; C3.last = performance.now(); requestAnimationFrame(frame); } hud(); }

  // ================================================================= the HUD and controls
  function hud() {
    const bp = BP[ST.bp], d = Math.round(Math.hypot(ST.aim[0] - PLAYER[0], ST.aim[1] - PLAYER[1]));
    const res = C3 && C3.res;
    let top, pill, cls;
    if (ST.placed) {
      const P = BP[ST.placed.bp], total = P.pieces.reduce((a, b) => a + b, 0), done = P.pieces.slice(0, ST.stage + 1).reduce((a, b) => a + b, 0), fin = ST.stage === P.stages.length - 1;
      top = `${P.name}\n${fin ? "Finished" : `${done} of ${total} built`}`;
      pill = `${ST.stage}. ${P.stages[ST.stage][0]}`; cls = fin ? "ok" : "";
    } else if (ST.view === "eye") { top = `${bp.name}\nOn foot`; pill = "Aerial view to set it out"; cls = ""; }
    else {
      top = `AERIAL  ${d} m  /  ${REACH} m   ${Math.round(ST.height)} m up\n${bp.name}  ${ST.turn * 60}°`;
      pill = res ? (res.ok ? "Place" : res.why) : "Place"; cls = res && !res.ok ? "bad" : "ok";
    }
    $("dtop").textContent = top; $("dpill").textContent = pill; $("dpill").className = "pill " + cls;
    $("dplace").disabled = !!(ST.placed || ST.view !== "aerial" || (res && !res.ok));
    for (const b of $("dbps").children) b.setAttribute("aria-pressed", b.dataset.b === ST.bp);
    $("dvAerial").setAttribute("aria-pressed", ST.view === "aerial"); $("dvEye").setAttribute("aria-pressed", ST.view === "eye");
    $("dtNight").setAttribute("aria-pressed", ST.night); $("dtDay").setAttribute("aria-pressed", !ST.night);
    $("dbuildF").hidden = !ST.placed;
    if (ST.placed) {
      const P = BP[ST.placed.bp];
      $("dstages").innerHTML = P.stages.map(([l], i) => `<button class="btn" data-s="${i}" title="${l}" aria-pressed="${i === ST.stage}">${i}</button>`).join("");
      for (const btn of $("dstages").children) btn.addEventListener("click", () => setStage(+btn.dataset.s));
      $("dstep").textContent = P.stages[ST.stage][1];
    }
  }
  $("dbps").innerHTML = Object.entries(BP).map(([k, b]) => `<button class="btn" data-b="${k}">${b.name}</button>`).join("");
  for (const b of $("dbps").children) b.addEventListener("click", () => pickBp(b.dataset.b));
  $("dspots").innerHTML = [["coast", "Coast"], ["lake", "Lake"], ["cliff", "Cliff"], ["field", "Field"], ["airship", "Airship field"]].map(([k, l]) => `<button class="btn" data-s="${k}">${l}</button>`).join("");
  for (const b of $("dspots").children) b.addEventListener("click", () => spot(b.dataset.s));
  $("dtl").addEventListener("click", () => turn(-1)); $("dtr").addEventListener("click", () => turn(1));
  $("dplace").addEventListener("click", place); $("dwalk").addEventListener("click", () => walkTo(...ST.aim)); $("dclear").addEventListener("click", clearSite);
  $("dvAerial").addEventListener("click", aerial); $("dvEye").addEventListener("click", back);
  $("dprev").addEventListener("click", () => setStage(ST.stage - 1)); $("dnext").addEventListener("click", () => setStage(ST.stage + 1));
  $("dtNight").addEventListener("click", () => { ST.night = true; dirty = true; hud(); });
  $("dtDay").addEventListener("click", () => { ST.night = false; dirty = true; hud(); });
  {
    const Q = new URLSearchParams(location.search);
    if (Q.get("t") === "day") ST.night = false;
    if (Q.has("spot")) spot(Q.get("spot"));
    if (Q.has("place")) { place(); if (Q.has("stage")) setStage(+Q.get("stage")); }
    if (Q.get("view") === "eye") back();
  }
  window.__aerialShow = show;
  window.__aerial = { ST, BP, walkTo, PLAYER, check, spot, place, setStage, back, aerial, clearSite, pickBp, turn, aimCell, setNight: v => { ST.night = v; dirty = true; hud(); }, get res() { return C3 && C3.res; } };
  hud();
  if (typeof TAB !== "undefined" && TAB === "aerial") show();
})();
