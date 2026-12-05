// scaffold.js: M6's Scaffolding tab (openspec/changes/building-planner, "Scaffolding grid").
//
// The owner, 2026-12-03: "can you mockup how scaffolding grids work?", and the design in their
// words: "all blocks should be treated as scaffolding for when building stuff, once construction
// is done, the player can hammer the door in and the scaffolding crumbles", "that way, no matter
// the size of structures player can always climb in any direction", and site materials "should be
// deposited into a supply crate", "not sitting in my damn inventory".
//
// One site at a time on the game's cells (2.833 m flat to flat, 1 m layers): a small house, or the
// shipyard's basin (yards.js's layout, pbd_core::building::shipyard). The scaffolding zone is the
// footprint and a ring of MARGIN cells round it, a faint overlay on the ground. A block placed in
// the zone is scaffolding (the placed block's own texture, pale, with poles and lashing painted
// into it); outside it is an ordinary block. The plan's own cells refuse it ("Plan cell"). Pieces
// build from the supply crate only. Hammering the door (or the gate) once every other piece is
// built crumbles this site's scaffolding and returns its blocks to the pack.
// Lit at night by its own lamps (scene-kit.js's per-pixel block light), the moon dim. One 3D view:
// made when the tab first opens, drawn only while it is open and only when something changed.
// Nothing moves on its own; the crumble plays only when the player hammers.
"use strict";
(function () {
  const $ = id => document.getElementById(id);
  if (!$("kcv")) return;
  const W = PBD.W, R = PBD.R, ROW = PBD.ROW;
  const DIRS = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]];
  const K = (q, r) => q + "," + r, KC = c => c[0] + "," + c[1], KB = (q, r, y) => q + "," + r + "," + y;
  const hx = (q, r) => W * (q + r / 2), hz = (q, r) => ROW * r;
  const corner = (q, r, k) => { const a = (60 * k - 30) * Math.PI / 180; return [hx(q, r) + R * Math.cos(a), hz(q, r) + R * Math.sin(a)]; };
  const hexPts = (q, r) => [0, 1, 2, 3, 4, 5].map(k => corner(q, r, k));
  const step = (c, d) => [c[0] + DIRS[(d + 6) % 6][0], c[1] + DIRS[(d + 6) % 6][1]];
  const dvec = d => [Math.cos(d * Math.PI / 3), Math.sin(d * Math.PI / 3)];
  const hexDist = (q, r) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
  const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
  const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const hash2 = PBD.hash2;
  function nearestCell(x, z) { const fq = x / W - (z / ROW) / 2, fr = z / ROW, fs = -fq - fr; let q = Math.round(fq), r = Math.round(fr); const s = Math.round(fs), dq = Math.abs(q - fq), dr = Math.abs(r - fr), ds = Math.abs(s - fs); if (dq > dr && dq > ds) q = -r - s; else if (dr > ds) r = -q - s; return [q, r]; }

  // ================================================================= tunables (a first guess)
  const MARGIN = 2;                 // scaffold_margin_cells: the ring round the footprint
  const SLOTS = 10, STACK = 99;     // the pack: ten slots of 99
  const SITES = { house: "House site", yard: "Shipyard" };
  const ITEMS = {
    planks: { name: "Planks", icon: "game/items/planks.png" },
    stone: { name: "Stone", icon: "game/items/stone.png" },
    iron: { name: "Iron", icon: "game/items/iron-ingot.png" },
    rope: { name: "Rope", icon: "game/items/rope.png" },
    dirt: { name: "Dirt", icon: "game/dirt.png" },
    stoneblk: { name: "Stone block", icon: "game/stone.png" },
  };
  const BLOCK_ITEM = { dirt: "dirt", stone: "stoneblk" };

  const ST = { site: "house", night: true, block: "dirt" };
  {
    const Q = new URLSearchParams(location.search);
    if (SITES[Q.get("site")]) ST.site = Q.get("site");
    if (Q.get("t") === "day") ST.night = false;
  }

  // ================================================================= sites
  // A site: its ground cells, footprint, plan pieces (each with cost and drawing), the plan's own
  // cells (key q,r,y), the starting blocks, crate and pack.
  const SEA = 0, FLOOR = -7, SEA_Y = SEA - 0.12;
  function ringOf(cells, n) {
    const inF = new Set(cells.map(KC)), zone = new Map(cells.map(c => [KC(c), c]));
    let front = cells;
    for (let i = 0; i < n; i++) { const nx = []; for (const c of front) for (let d = 0; d < 6; d++) { const m = step(c, d); if (!zone.has(KC(m))) { zone.set(KC(m), m); nx.push(m); } } front = nx; }
    return { inF, zone };
  }
  function outerEdges(cells, inF) { const out = []; for (const c of cells) for (let d = 0; d < 6; d++) if (!inF.has(KC(step(c, d)))) out.push([c, d]); return out; }
  function edgeBox(GS, m, c, d, y0, h, t, inset = 0.14) {
    const A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1), [nx, nz] = dvec(d);
    const mx = (A[0] + B[0]) / 2 - nx * inset, mz = (A[1] + B[1]) / 2 - nz * inset;
    GS.box(m, mx, y0, mz, Math.hypot(B[0] - A[0], B[1] - A[1]) + t * 0.58, h, t, Math.atan2(B[1] - A[1], B[0] - A[0]));
  }
  function capTop(GS, m, c, y) { GS.g(m).face(hexPts(c[0], c[1]).map(p => [p[0], y, p[1]]), [0, 1, 0]); }

  function houseSite() {
    const cells = new Map();
    for (let q = -18; q <= 18; q++) for (let r = -18; r <= 18; r++) {
      const d = hexDist(q, r); if (d > 16) continue;
      const x = hx(q, r), z = hz(q, r);
      let g = 1 + Math.floor((Math.sin(x / 9) + Math.cos(z / 7.5 + 0.5) + 2) * 0.8 * smooth(9, 15, d));
      cells.set(K(q, r), { q, r, x, z, g, top: "a:grass", tree: d > 9 && hash2(q * 7 + 3, r * 13 + 1) < 0.08 });
    }
    const foot = []; for (const c of cells.values()) if (hexDist(c.q, c.r) <= 1) foot.push([c.q, c.r]);
    const { inF, zone } = ringOf(foot, MARGIN);
    const G0 = 1, H = 3, edges = outerEdges(foot, inF);
    const door = edges.find(([c, d]) => d === 1 && c[0] === 0 && c[1] === 1) || edges[0];
    const pieces = [];
    for (const c of foot) pieces.push({ name: "Floor", cost: { stone: 2 }, draw: GS => capTop(GS, "flag", c, G0 + 0.04) });
    for (const s of [0, 1]) for (const e of edges) {
      if (s === 0 && e === door) continue;
      pieces.push({ name: "Wall", cost: { planks: 3 }, draw: GS => edgeBox(GS, "plank", e[0], e[1], G0 + s * H, H, 0.25) });
    }
    for (const c of foot) pieces.push({ name: "Upper floor", cost: { planks: 2 }, draw: GS => { GS.prism("plank", "timber", hexPts(c[0], c[1]), G0 + H - 0.12, G0 + H, { bottom: "plank" }); } });
    // a hipped roof over the footprint's outline: each outer edge sloped up to the ridge point
    const top = G0 + 2 * H, apex = [0, top + 3.2, 0], over = 0.45;
    for (const [c, d] of edges) pieces.push({
      name: "Roof", cost: { planks: 2 }, draw: GS => {
        const A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1);
        const ext = p => { const l = Math.hypot(p[0], p[1]); return [p[0] + p[0] / l * over, top - 0.3, p[1] + p[1] / l * over]; };
        GS.g("shingle").face([ext(A), ext(B), apex], [(A[0] + B[0]) / 2, 1.5, (A[1] + B[1]) / 2]);
      },
    });
    pieces.push({ name: "Door", cost: { planks: 4, iron: 1 }, final: true, draw: GS => { edgeBox(GS, "door", door[0], door[1], G0, 2.4, 0.2); edgeBox(GS, "plank", door[0], door[1], G0 + 2.4, H - 2.4, 0.25); } });
    // the plan's own cells: the house's volume, ground to roof
    const own = new Set(); for (const c of foot) for (let y = G0; y < top + 3; y++) own.add(KB(c[0], c[1], y));
    // scaffolding already up: a stair round the ring to the eaves, a pillar, and a block outside
    const ring2 = [...zone.values()].filter(c => hexDist(c[0], c[1]) === 2).sort((a, b) => Math.atan2(hz(...a), hx(...a)) - Math.atan2(hz(...b), hx(...b)));
    const start = ring2.findIndex(c => c[0] === -2 && c[1] === 2), blocks = [];
    for (let i = 0; i < 6; i++) { const c = ring2[(start - i + ring2.length) % ring2.length]; for (let y = G0; y < G0 + i + 1; y++) blocks.push([c[0], c[1], y, "dirt"]); }
    const pil = ring2[(start + 2) % ring2.length]; for (let y = G0; y < top; y++) blocks.push([pil[0], pil[1], y, "dirt"]);
    const pil2 = ring2[(start + 5) % ring2.length]; for (let y = G0; y < top; y++) blocks.push([pil2[0], pil2[1], y, "dirt"]);
    for (let y = G0; y < G0 + 2; y++) blocks.push([-5, 1, y, "dirt"]);
    const crate = [-2, 5], lamps = [[-9.6, 3.2], [8.8, 6.2], [-5.4, -9.4], [9.8, -5.6]];
    return {
      kind: "house", cells, foot, inF, zone, pieces, own, blocks, crate, lamps, finalName: "door",
      crate0: { planks: 70, stone: 14, iron: 0 }, pack0: { planks: 99, stone: 6, iron: 3, rope: 4, dirt: 46 },
      view: { tx: 0, ty: 3.2, tz: 1, yaw: -0.62, pitch: 0.5, dist: 34 },
    };
  }

  function yardSite() {
    const SL = window.__yards && window.__yards.SL; if (!SL) return null;
    const F = [...SL.basin, ...SL.coping], inBasin = new Set(SL.basin.map(KC));
    const coastX = z => 11.4 + smooth(13, 22, Math.abs(z)) * (2.6 * Math.sin(z / 6.5) + 1.5);
    const cells = new Map();
    for (let q = -30; q <= 30; q++) for (let r = -20; r <= 20; r++) {
      if (hexDist(q, r) > 22) continue;
      const x = hx(q, r), z = hz(q, r), k = K(q, r);
      let g, sea = false, top = "a:grass";
      if (SL.mouthSet.has(k) || (!SL.inside.has(k) && !SL.copingSet.has(k) && x > coastX(z))) { sea = true; g = -Math.round(clamp(2 + (x - coastX(z)) / 2.4, 2, 10)); if (Math.abs(z) < 11 && x > 10) g = Math.min(g, -8); top = "sand"; }
      else if (inBasin.has(k)) { g = FLOOR; top = "a:dirt"; }
      else { g = x > -17 ? 1 : 2; if (x > coastX(z) - W * 1.6 && !SL.copingSet.has(k)) top = "sand"; }
      cells.set(k, { q, r, x, z, g, sea, top, tree: !sea && g >= 1 && x < -26 && hash2(q * 7 + 3, r * 13 + 1) < 0.08 });
    }
    const { inF, zone } = ringOf(F, MARGIN);
    const pieces = [], own = new Set();
    const wallEdges = []; for (const c of SL.basin) for (let d = 0; d < 6; d++) { const n = step(c, d); if (!inBasin.has(KC(n)) && !SL.mouthSet.has(KC(n))) wallEdges.push([c, d]); }
    for (const c of SL.basin) pieces.push({ name: "Dock floor", cost: { stone: 2 }, draw: GS => capTop(GS, "flag", c, FLOOR + 0.04) });
    for (const [c, d] of wallEdges) pieces.push({
      name: "Dock wall", cost: { stone: 3 }, draw: GS => {
        const A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1), [nx, nz] = dvec(d), o = 0.04;
        const a = [A[0] - nx * o, A[1] - nz * o], b = [B[0] - nx * o, B[1] - nz * o];
        GS.g("fieldstone").face([[a[0], FLOOR, a[1]], [b[0], FLOOR, b[1]], [b[0], 1, b[1]], [a[0], 1, a[1]]], [-nx, 0, -nz]);
      },
    });
    for (const c of SL.keel) {
      pieces.push({ name: "Keel block", cost: { planks: 3 }, draw: GS => { const x = hx(...c), z = hz(...c); GS.box("timber", x, FLOOR, z, 0.7, 0.5, 1.6); GS.box("timber", x, FLOOR + 0.5, z, 1.5, 0.5, 0.7); GS.box("timber", x, FLOOR + 1, z, 0.7, 0.4, 1.4); } });
      for (let y = FLOOR; y < FLOOR + 2; y++) own.add(KB(c[0], c[1], y));
    }
    const gateEdges = []; for (const c of SL.basin) for (let d = 0; d < 6; d++) if (SL.mouthSet.has(KC(step(c, d)))) gateEdges.push([c, d]);
    pieces.push({ name: "Gate", cost: { planks: 12, iron: 4 }, final: true, draw: GS => { for (const [c, d] of gateEdges) edgeBox(GS, "plank", c, d, FLOOR, 1 - FLOOR + 0.3, 0.5, -0.1); } });
    for (const c of SL.mouth) for (let y = FLOOR; y < 3; y++) own.add(KB(c[0], c[1], y));
    for (const c of SL.coping) for (let y = 1; y < 3; y++) own.add(KB(c[0], c[1], y));
    // the stair down into the basin, its north row from the landward end, a step a layer
    const row = SL.basin.filter(c => c[1] === SL.r0).sort((a, b) => hx(...a) - hx(...b)), blocks = [];
    for (let i = 0; i < 7; i++) { const c = row[i]; for (let y = FLOOR; y < -i; y++) blocks.push([c[0], c[1], y, "dirt"]); }
    // a pillar on the margin by the pump house's end, and two blocks outside the zone
    const ringCells = [...zone.values()].filter(c => !inF.has(KC(c)));
    const pil = ringCells.sort((a, b) => hx(...a) - hx(...b) || hz(...a) - hz(...b))[Math.floor(ringCells.length * 0.02)];
    for (let y = 1; y < 4; y++) blocks.push([pil[0], pil[1], y, "dirt"]);
    const out = nearestCell(-10, -16); for (let y = 1; y < 3; y++) blocks.push([out[0], out[1], y, "dirt"]);
    const crateC = nearestCell(-20, 6);
    return {
      kind: "yard", cells, foot: F, inF, zone, pieces, own, blocks, crate: crateC, lamps: [[-20.5, -9.5], [-20.5, 9.5], [6, -11.6], [6, 11.6], [-8, -11.6]], finalName: "gate",
      crate0: { planks: 20, stone: 150, iron: 0 }, pack0: { planks: 30, stone: 198, iron: 4, rope: 4, dirt: 40 },
      view: { tx: -4, ty: -2.5, tz: 0, yaw: -0.5, pitch: 0.74, dist: 50 },
    };
  }

  // ================================================================= materials
  // The scaffold look: the placed block's own atlas tile, washed pale, with a round pole down each
  // corner and rope lashing painted into it (texels, not modelled frames).
  const ATL = { dirt: [2, 0], stone: [3, 0] }, SCAF = {}, SCAF_FADE = {};
  function scafTex(base) {
    if (SCAF[base]) return SCAF[base];
    const cv = document.createElement("canvas"); cv.width = cv.height = 32;
    const t = new THREE.CanvasTexture(cv); t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false;
    PBD.atlasURL(PBD.SHEET.fields, ...ATL[base]).then(url => {
      const img = new Image(); img.onload = () => {
        const x = cv.getContext("2d"); x.imageSmoothingEnabled = false; x.drawImage(img, 0, 0);
        x.fillStyle = "rgba(238,226,196,0.5)"; x.fillRect(0, 0, 32, 32);
        const px = (i, j, c) => { x.fillStyle = c; x.fillRect(i, j, 1, 1); };
        // a round pole down each side: dark rim, lit face, a knot now and then
        const POLE = ["#4a3220", "#7a5532", "#a87b4b", "#c08f5a", "#7a5532"];
        for (let j = 0; j < 32; j++) for (let k = 0; k < 5; k++) { const c = (j * 7 + k) % 13 === 0 ? POLE[0] : POLE[k]; px(k, j, c); px(31 - k, j, c); }
        // rope lashing: a band near the top and the bottom, its twist in two shades, wrapped round the poles
        for (const j0 of [3, 25]) for (let i = 0; i < 32; i++) for (let k = 0; k < 3; k++) {
          const onPole = i < 6 || i > 25, tw = (i + k * 2) % 4;
          px(i, j0 + k, k === 2 ? "#6a5030" : tw === 0 ? "#8c6c3c" : onPole ? "#e2c88e" : "#cfae70");
        }
        // a cross-brace of rope between the bands, faint
        for (let i = 6; i < 26; i++) { const a = 6 + Math.round((i - 6) * 19 / 20), b = 25 - Math.round((i - 6) * 19 / 20); px(i, a, "#b8975c"); px(i, b, "#b8975c"); }
        t.needsUpdate = true; need = true;
      }; img.src = url;
    });
    return (SCAF[base] = t);
  }
  const MAT = {};
  function scafMat(base) { return MAT["S" + base] || (MAT["S" + base] = PBD.litMaterial(scafTex(base))); }
  function fadeMat(base) { return SCAF_FADE[base] || (SCAF_FADE[base] = PBD.litMaterial(scafTex(base), 0xffffff, { transparent: true })); }
  const matOf = k => k.startsWith("S:") ? scafMat(k.slice(2)) : PBD.mat(k);
  const GHOST = {};
  const ghostMat = (col, op) => GHOST[col + ":" + op] || (GHOST[col + ":" + op] = new THREE.MeshBasicMaterial({ color: col, transparent: true, opacity: op, depthWrite: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1 }));
  const LAMPMAT = new THREE.MeshBasicMaterial({ color: 0xffd9a0 });
  const OVER = new THREE.MeshBasicMaterial({ color: 0xf0d48c, transparent: true, opacity: 0.1, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  const OVER_EDGE = new THREE.MeshBasicMaterial({ color: 0xf0d48c, transparent: true, opacity: 0.55, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  const LIME = PBD.litMaterial(null, 0xe6e2d2);
  const WATERMAT = PBD.patch(new THREE.MeshStandardMaterial({ vertexColors: true, transparent: true, opacity: 0.86, roughness: 0.25, metalness: 0, side: THREE.DoubleSide }));

  // ================================================================= renderer
  let C3 = null, need = true;
  function init() {
    const canvas = $("kcv");
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x0e1424, 80, 190);
    const camera = new THREE.PerspectiveCamera(50, 1, 0.3, 600);
    const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -44, right: 44, top: 44, bottom: -44, near: 1, far: 300 }); sun.shadow.bias = -0.0006; scene.add(sun, sun.target);
    const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
    const stars = (() => { const n = 900, p = new Float32Array(n * 3); let sd = 41; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.05 + rn() * 1.45; p[3 * i] = Math.cos(a) * Math.cos(e) * 400; p[3 * i + 1] = Math.sin(e) * 400; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 400; } const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3)); const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true })); scene.add(m); return m; })();
    const ground = new THREE.Group(), fixed = new THREE.Group(), plan = new THREE.Group(), ghosts = new THREE.Group(), blocks = new THREE.Group(), fx = new THREE.Group();
    const cursor = new THREE.Mesh(new THREE.BufferGeometry(), ghostMat(0x6fd0e8, 0.4)); cursor.visible = false; cursor.renderOrder = 4;
    scene.add(ground, fixed, plan, ghosts, blocks, fx, cursor);
    C3 = { renderer, scene, camera, sun, hemi, stars, ground, fixed, plan, ghosts, blocks, fx, cursor, canvas, ORB: null, on: false };
    const pts = new Map(); let pair = null, down = null;
    const pairOf = () => { const [a, b] = [...pts.values()]; return { d: Math.hypot(a[0] - b[0], a[1] - b[1]), mx: (a[0] + b[0]) / 2, my: (a[1] + b[1]) / 2 }; };
    const pan = (dx, dy) => { const O = C3.ORB, c = Math.cos(O.yaw), s = Math.sin(O.yaw), k = O.dist * 0.0016; O.tx -= (dx * c + dy * s) * k; O.tz -= (-dx * s + dy * c) * k; };
    canvas.addEventListener("pointerdown", e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY, e.button, e.shiftKey]); pair = pts.size === 2 ? pairOf() : null; down = pts.size === 1 ? { x: e.clientX, y: e.clientY, b: e.button, moved: 0 } : null; });
    canvas.addEventListener("pointermove", e => {
      const p = pts.get(e.pointerId);
      if (!p) { hover(e); return; }
      const dx = e.clientX - p[0], dy = e.clientY - p[1], O = C3.ORB; p[0] = e.clientX; p[1] = e.clientY;
      if (down) down.moved += Math.abs(dx) + Math.abs(dy);
      if (down && down.moved < 6) return;
      if (pts.size >= 2) { const now = pairOf(); if (pair) { if (pair.d > 0 && now.d > 0) O.dist = clamp(O.dist * pair.d / now.d, 8, 140); pan(now.mx - pair.mx, now.my - pair.my); } pair = now; }
      else if (p[2] === 2) pan(dx, dy);
      else { O.yaw -= dx * 0.006; O.pitch = clamp(O.pitch + dy * 0.005, 0.04, 1.45); }
      need = true; C3.cursor.visible = false; $("kghost").hidden = true;
    });
    const up = e => {
      if (down && pts.size === 1 && down.moved < 6 && down.b === 0) { hover(e); click(e.shiftKey); }
      pts.delete(e.pointerId); pair = pts.size === 2 ? pairOf() : null; down = null;
    };
    canvas.addEventListener("pointerup", up); canvas.addEventListener("pointercancel", e => { pts.delete(e.pointerId); down = null; });
    canvas.addEventListener("pointerleave", () => { if (!pts.size) { C3.cursor.visible = false; $("kghost").hidden = true; need = true; } });
    canvas.addEventListener("contextmenu", e => e.preventDefault());
    canvas.addEventListener("wheel", e => { e.preventDefault(); C3.ORB.dist = clamp(C3.ORB.dist * Math.exp(e.deltaY * 0.0012), 8, 140); need = true; }, { passive: false });
    addEventListener("resize", () => { if (TAB === "scaffold") { resize(); need = true; } });
  }
  function resize() { const { renderer, camera, canvas } = C3, w = canvas.clientWidth, h = canvas.clientHeight; renderer.setSize(w, h, false); camera.aspect = w / Math.max(1, h); camera.updateProjectionMatrix(); }
  const clear = grp => { while (grp.children.length) { const o = grp.children.pop(); o.traverse(c => { if (c.geometry && !c.userData.shared) c.geometry.dispose(); }); } };
  const viewFor = (S, canvas) => { const v = { ...S.view }, a = canvas.clientWidth / Math.max(1, canvas.clientHeight); if (a < 1.2) v.dist *= Math.min(1.9, Math.pow(1.35 / a, 0.75)); return v; };

  // ================================================================= one site
  let S = null;
  function makeSite() {
    S = ST.site === "yard" ? yardSite() : houseSite();
    if (!S) { ST.site = "house"; S = houseSite(); }
    S.built = S.pieces.map(() => false);
    S.blk = new Map(); for (const [q, r, y, m] of S.blocks) S.blk.set(KB(q, r, y), { q, r, y, m });
    S.crateStock = { ...S.crate0 }; S.pack = { ...S.pack0 }; S.cleared = false; S.dropped = 0;
    clear(C3.ground); clear(C3.fixed);
    // the ground
    const GS = new PBD.GeoSet(), water = [];
    for (const c of S.cells.values()) {
      const pts = hexPts(c.q, c.r);
      GS.g(c.top).face(pts.map(p => [p[0], c.g, p[1]]), [0, 1, 0], c.top.startsWith("a:") ? PBD.cellUV(c.x, c.z) : null);
      for (let d = 0; d < 6; d++) {
        const n = S.cells.get(KC(step([c.q, c.r], d))); const h2 = n ? n.g : c.g - 4; if (h2 >= c.g) continue;
        const A = corner(c.q, c.r, d), B = corner(c.q, c.r, d + 1), [nx, nz] = dvec(d);
        for (let y = c.g; y > h2 + 1e-3; y -= 1) {
          const depth = c.g - y, sm = c.sea ? (depth < 1 ? "sand" : "a:stone") : c.top === "a:grass" && y === c.g ? "a:grassside" : c.top === "sand" && depth < 1 ? "sand" : depth >= 4 || y <= -3 ? "a:stone" : "a:dirt";
          GS.g(sm).face([[A[0], y - 1, A[1]], [B[0], y - 1, B[1]], [B[0], y, B[1]], [A[0], y, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, y));
        }
      }
      if (c.tree) PBD.tree(GS, pts, c.x, c.z, c.g, (c.q * 31 + c.r * 17) >>> 0, "a:bark", "a:leaves");
      if (c.sea) water.push(c);
    }
    PBD.addMeshes(GS, C3.ground);
    if (water.length) C3.ground.add(waterMesh());
    // the zone overlay: a faint wash on every zone cell's top, a line round its outside, and the
    // footprint's lime line (the set-out's)
    const OG = new PBD.Geo(), EG = new PBD.Geo(), LG = new PBD.Geo();
    for (const c of S.zone.values()) {
      const cell = S.cells.get(KC(c)); if (!cell) continue; const y = cell.g + 0.03;
      if (!S.inF.has(KC(c))) OG.face(hexPts(c[0], c[1]).map(p => [p[0], y, p[1]]), [0, 1, 0]);
      for (let d = 0; d < 6; d++) {
        const n = KC(step(c, d)), A = corner(c[0], c[1], d), B = corner(c[0], c[1], d + 1), [nx, nz] = dvec(d);
        if (!S.zone.has(n)) { const w = 0.16; EG.face([[A[0], y, A[1]], [B[0], y, B[1]], [B[0] - nx * w, y, B[1] - nz * w], [A[0] - nx * w, y, A[1] - nz * w]], [0, 1, 0]); }
        if (S.inF.has(KC(c)) && !S.inF.has(n)) { const w = 0.2, yy = y + 0.005; LG.face([[A[0], yy, A[1]], [B[0], yy, B[1]], [B[0] - nx * w, yy, B[1] - nz * w], [A[0] - nx * w, yy, A[1] - nz * w]], [0, 1, 0]); }
      }
    }
    for (const [g, m] of [[OG, OVER], [EG, OVER_EDGE], [LG, LIME]]) { const mesh = new THREE.Mesh(g.build(2), m); mesh.renderOrder = 2; mesh.receiveShadow = true; C3.fixed.add(mesh); }
    // the supply crate and the lamps
    const lights = [], FG = new PBD.GeoSet();
    const cc = S.cells.get(KC(S.crate)), cx = hx(...S.crate), cz = hz(...S.crate), cg = cc ? cc.g : 1;
    FG.box("boards", cx, cg, cz, 1.3, 0.82, 0.95, 0.4); FG.box("plank", cx, cg + 0.82, cz, 1.36, 0.08, 1.01, 0.4);
    for (const s of [-1, 1]) FG.box("timber", cx + Math.cos(0.4) * s * 0.5, cg + 0.04, cz + Math.sin(0.4) * s * 0.5, 0.1, 0.72, 0.99, 0.4);
    PBD.lampPost(FG, cx - 1.1, cg, cz + 0.3); lights.push({ x: cx - 0.65, y: cg + 2.3, z: cz + 0.3, c: lin(0xffc878), p: 0.8, R: 9 });
    const lm0 = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.12, 0.3, 8), LAMPMAT); lm0.position.set(cx - 0.65, cg + 2.26, cz + 0.3); C3.fixed.add(lm0);
    for (const [x, z] of S.lamps) {
      const c = S.cells.get(KC(nearestCell(x, z))), y = c ? c.g : 1; PBD.lampPost(FG, x, y, z);
      const lm = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.12, 0.3, 8), LAMPMAT); lm.position.set(x + 0.45, y + 2.26, z); C3.fixed.add(lm);
      lights.push({ x: x + 0.45, y: y + 2.3, z, c: lin(0xffc878), p: 0.9, R: 13 });
    }
    PBD.addMeshes(FG, C3.fixed);
    S.lights = lights;
    C3.ORB = viewFor(S, C3.canvas);
    C3.cursor.visible = false;
    drawPlan(); drawBlocks(); applyTime(); hud();
  }
  function waterMesh() {
    const P = [], N = [], Cl = [], deep = lin(0x0d3a5a), shelf = lin(0x1e6a86), shal = lin(0x3a9aa6);
    const push = (p, n, c) => { P.push(p[0], p[1], p[2]); N.push(n[0], n[1], n[2]); Cl.push(c.r, c.g, c.b); };
    for (const c of S.cells.values()) {
      if (!c.sea) continue;
      const col = c.g >= -2 ? shal : c.g >= -6 ? shelf : deep, pts = hexPts(c.q, c.r);
      for (let i = 1; i < 5; i++) for (const k of [0, i + 1, i]) push([pts[k][0], SEA_Y, pts[k][1]], [0, 1, 0], col);
      for (let d = 0; d < 6; d++) {
        const n = S.cells.get(KC(step([c.q, c.r], d))); if (!n || n.sea || n.g >= SEA_Y) continue;
        if (isGateBuilt() ) continue;
        const A = corner(c.q, c.r, d), B = corner(c.q, c.r, d + 1), [nx, nz] = dvec(d), y0 = Math.max(n.g, c.g);
        for (const p of [[A[0], y0, A[1]], [B[0], y0, B[1]], [B[0], SEA_Y, B[1]], [A[0], y0, A[1]], [B[0], SEA_Y, B[1]], [A[0], SEA_Y, A[1]]]) push(p, [nx, 0, nz], col);
      }
    }
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(N, 3)); g.setAttribute("color", new THREE.Float32BufferAttribute(Cl, 3));
    const m = new THREE.Mesh(g, WATERMAT); m.renderOrder = 1; return m;
  }
  const isGateBuilt = () => false;

  // ================================================================= the plan, built and ghost
  function drawPlan() {
    clear(C3.plan); clear(C3.ghosts);
    const B = new PBD.GeoSet(), Gh = new PBD.GeoSet();
    S.pieces.forEach((p, i) => p.draw(S.built[i] ? B : Gh));
    PBD.addMeshes(B, C3.plan);
    PBD.addMeshes(Gh, C3.ghosts, { mat: () => ghostMat(0x6fd0e8, 0.14), cast: () => false });
  }
  // ================================================================= blocks
  function groundTop(q, r) { const c = S.cells.get(K(q, r)); return c ? c.g : -99; }
  function drawBlocks(skip) {
    clear(C3.blocks);
    const GS = new PBD.GeoSet();
    for (const b of S.blk.values()) {
      if (skip && skip.has(b)) continue;
      const scaf = S.zone.has(K(b.q, b.r)) && !b.ordinary, key = scaf ? "S:" + b.m : "a:" + b.m;
      const x = hx(b.q, b.r), z = hz(b.q, b.r), pts = hexPts(b.q, b.r);
      if (!S.blk.has(KB(b.q, b.r, b.y + 1))) GS.g(key).face(pts.map(p => [p[0], b.y + 1, p[1]]), [0, 1, 0], PBD.cellUV(x, z));
      for (let d = 0; d < 6; d++) {
        const n = step([b.q, b.r], d); if (S.blk.has(KB(n[0], n[1], b.y)) || groundTop(n[0], n[1]) > b.y) continue;
        const A = corner(b.q, b.r, d), Bc = corner(b.q, b.r, d + 1), [nx, nz] = dvec(d);
        GS.g(key).face([[A[0], b.y, A[1]], [Bc[0], b.y, Bc[1]], [Bc[0], b.y + 1, Bc[1]], [A[0], b.y + 1, A[1]]], [nx, 0, nz], PBD.sideUV(A, Bc, b.y + 1));
      }
    }
    PBD.addMeshes(GS, C3.blocks, { mat: matOf });
    need = true;
  }
  const scafBlocks = () => [...S.blk.values()].filter(b => S.zone.has(K(b.q, b.r)) && !b.ordinary);

  // ================================================================= aiming and placing
  const ray = new THREE.Raycaster(), mouse = new THREE.Vector2();
  let aim = null;
  function hover(e) {
    if (!S || CR) return;
    const rc = C3.canvas.getBoundingClientRect();
    mouse.set((e.clientX - rc.left) / rc.width * 2 - 1, -(e.clientY - rc.top) / rc.height * 2 + 1);
    ray.setFromCamera(mouse, C3.camera);
    const hits = ray.intersectObjects([...C3.ground.children, ...C3.blocks.children, ...C3.plan.children], false).filter(h => h.face);
    const lab = $("kghost");
    aim = null;
    if (!hits.length) { C3.cursor.visible = false; lab.hidden = true; need = true; return; }
    const h = hits[0], n = h.face.normal, p = h.point.clone().addScaledVector(n, 0.3);
    if (e.shiftKey) { const p2 = h.point.clone().addScaledVector(n, -0.3), [q, r] = nearestCell(p2.x, p2.z), y = Math.floor(p2.y); const b = S.blk.get(KB(q, r, y)); if (b) aim = { q, r, y, remove: b }; }
    if (!aim) { const [q, r] = nearestCell(p.x, p.z); aim = { q, r, y: Math.floor(p.y) }; }
    const { q, r, y } = aim;
    let why = null, label;
    if (aim.remove) label = "Pick up";
    else if (S.own.has(KB(q, r, y))) why = "Plan cell";
    else if (y < groundTop(q, r) || S.blk.has(KB(q, r, y))) why = "Taken";
    else if ((S.pack[BLOCK_ITEM[ST.block]] || 0) <= 0) why = "No blocks";
    label = label || why || (S.zone.has(K(q, r)) ? "Scaffold" : "Block");
    aim.why = why;
    const G = new PBD.Geo(); G.face(hexPts(q, r).map(pp => [pp[0], y + 1.01, pp[1]]), [0, 1, 0]);
    for (let d = 0; d < 6; d++) { const A = corner(q, r, d), B = corner(q, r, d + 1), [nx, nz] = dvec(d); G.face([[A[0], y - 0.01, A[1]], [B[0], y - 0.01, B[1]], [B[0], y + 1.01, B[1]], [A[0], y + 1.01, A[1]]], [nx, 0, nz]); }
    C3.cursor.geometry.dispose(); C3.cursor.geometry = G.build(2);
    C3.cursor.material = why ? ghostMat(0xff6b57, 0.45) : aim.remove ? ghostMat(0xf4c9b8, 0.42) : ghostMat(0x6fd0e8, 0.4);
    C3.cursor.visible = true;
    lab.hidden = false; lab.textContent = label; lab.classList.toggle("bad", !!why);
    lab.style.left = (e.clientX - rc.left + 14) + "px"; lab.style.top = (e.clientY - rc.top + 10) + "px";
    need = true;
  }
  function click() {
    if (!aim || CR) return;
    const { q, r, y } = aim;
    if (aim.remove) { S.blk.delete(KB(q, r, y)); addPack(BLOCK_ITEM[aim.remove.m], 1); }
    else if (!aim.why) { S.blk.set(KB(q, r, y), { q, r, y, m: ST.block }); S.pack[BLOCK_ITEM[ST.block]]--; }
    else { toast(aim.why); return; }
    aim = null; C3.cursor.visible = false; $("kghost").hidden = true;
    drawBlocks(); hud();
  }

  // ================================================================= crate, pack and building
  function need_() { const o = {}; S.pieces.forEach((p, i) => { if (S.built[i]) return; for (const [k, v] of Object.entries(p.cost)) o[k] = (o[k] || 0) + v; }); return o; }
  function addPack(item, n) {
    const used = Object.entries(S.pack).reduce((a, [k, v]) => a + (k === item ? 0 : Math.ceil(v / STACK)), 0);
    const room = Math.max(0, (SLOTS - used) * STACK - (S.pack[item] || 0)), took = Math.min(room, n);
    S.pack[item] = (S.pack[item] || 0) + took; return n - took;
  }
  function deposit() {
    const nd = need_(); let moved = 0;
    for (const k of Object.keys(nd)) { const want = Math.max(0, nd[k] - (S.crateStock[k] || 0)), n = Math.min(want, S.pack[k] || 0); if (n > 0) { S.pack[k] -= n; S.crateStock[k] = (S.crateStock[k] || 0) + n; moved += n; } }
    toast(moved ? `${moved} into the crate` : "Nothing to put in"); hud();
  }
  const canPay = p => Object.entries(p.cost).every(([k, v]) => (S.crateStock[k] || 0) >= v);
  const pay = p => { for (const [k, v] of Object.entries(p.cost)) S.crateStock[k] -= v; };
  function shortOf(p) { const [k, v] = Object.entries(p.cost).find(([k, v]) => (S.crateStock[k] || 0) < v); return `Crate needs ${v - (S.crateStock[k] || 0)} ${ITEMS[k].name.toLowerCase()}`; }
  function buildNext(all) {
    let n = 0;
    for (let i = 0; i < S.pieces.length; i++) {
      const p = S.pieces[i]; if (S.built[i] || p.final) continue;
      if (!canPay(p)) { toast(shortOf(p)); break; }
      pay(p); S.built[i] = true; n++; if (!all) break;
    }
    if (n) { drawPlan(); hud(); }
  }
  const othersDone = () => S.pieces.every((p, i) => p.final || S.built[i]);

  // ================================================================= hammering: the crumble
  let CR = null;
  const CHUNKS = (() => { const out = []; let sd = 7; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647); for (let v = 0; v < 5; v++) { const g = new THREE.IcosahedronGeometry(1, 0).toNonIndexed(), P = g.attributes.position; const seen = new Map(); for (let i = 0; i < P.count; i++) { const k = [P.getX(i), P.getY(i), P.getZ(i)].map(a => a.toFixed(3)).join(); if (!seen.has(k)) seen.set(k, 0.62 + rn() * 0.55); const s = seen.get(k); P.setXYZ(i, P.getX(i) * s, P.getY(i) * s * 0.8, P.getZ(i) * s); } g.computeVertexNormals(); const uv = new Float32Array(P.count * 2); for (let i = 0; i < P.count; i++) { uv[2 * i] = P.getX(i) * 0.5 + 0.5; uv[2 * i + 1] = P.getY(i) * 0.5 + 0.5; } g.setAttribute("uv", new THREE.BufferAttribute(uv, 2)); g.userData.shared = true; out.push(g); } return out; })();
  function hammer(freezeAt) {
    const i = S.pieces.findIndex(p => p.final);
    if (CR || S.built[i] || !othersDone()) return;
    if (!canPay(S.pieces[i])) { toast(shortOf(S.pieces[i])); return; }
    pay(S.pieces[i]); S.built[i] = true; drawPlan();
    const list = scafBlocks(), set = new Set(list);
    CR = { t: 0, list, set, chunks: [], freezeAt, spawned: false, counts: {} };
    for (const b of list) CR.counts[b.m] = (CR.counts[b.m] || 0) + 1;
    // the scaffold on its own mesh, so it shakes while the rest stands
    drawBlocks(set);
    const GS = new PBD.GeoSet();
    for (const b of list) { const x = hx(b.q, b.r), z = hz(b.q, b.r), pts = hexPts(b.q, b.r); GS.g("S:" + b.m).face(pts.map(p => [p[0], b.y + 1, p[1]]), [0, 1, 0], PBD.cellUV(x, z)); for (let d = 0; d < 6; d++) { const n = step([b.q, b.r], d); if (S.blk.has(KB(n[0], n[1], b.y)) && set.has(S.blk.get(KB(n[0], n[1], b.y)))) continue; const A = corner(b.q, b.r, d), B = corner(b.q, b.r, d + 1), [nx, nz] = dvec(d); GS.g("S:" + b.m).face([[A[0], b.y, A[1]], [B[0], b.y, B[1]], [B[0], b.y + 1, B[1]], [A[0], b.y + 1, A[1]]], [nx, 0, nz], PBD.sideUV(A, B, b.y + 1)); } }
    CR.shake = new THREE.Group(); PBD.addMeshes(GS, CR.shake, { mat: matOf }); C3.fx.add(CR.shake);
    $("kgo").disabled = true; hud();
    if (!C3.on) return;
    last = performance.now();
  }
  function spawnChunks() {
    CR.spawned = true; C3.fx.remove(CR.shake); CR.shake.traverse(c => c.geometry && c.geometry.dispose());
    let sd = 3; const rn = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (const b of CR.list) {
      const cx = hx(b.q, b.r), cz = hz(b.q, b.r);
      for (let k = 0; k < 3; k++) {
        const m = new THREE.Mesh(CHUNKS[(k + Math.abs(b.y) + Math.abs(b.q)) % 5], fadeMat(b.m)); const s = 0.26 + rn() * 0.18; m.scale.setScalar(s);
        const a = rn() * 6.283, rr = rn() * 0.7; m.position.set(cx + Math.cos(a) * rr, b.y + 0.3 + rn() * 0.5, cz + Math.sin(a) * rr);
        m.rotation.set(rn() * 6, rn() * 6, rn() * 6); m.castShadow = true;
        m.userData.v = [Math.cos(a) * (0.6 + rn() * 1.2), 0.6 + rn() * 1.8, Math.sin(a) * (0.6 + rn() * 1.2)]; m.userData.w = [rn() * 6 - 3, rn() * 6 - 3, rn() * 6 - 3];
        m.userData.floor = Math.max(groundTop(b.q, b.r), ...[...S.blk.values()].filter(o => !CR.set.has(o) && o.q === b.q && o.r === b.r && o.y < b.y).map(o => o.y + 1)) + s * 0.5;
        C3.fx.add(m); CR.chunks.push(m);
      }
    }
    for (const b of CR.list) S.blk.delete(KB(b.q, b.r, b.y));
  }
  const SHAKE = 0.45, FALL = 1.0, FADE = 0.9;
  function crumbleStep(dt) {
    CR.t += dt; const t = CR.t;
    if (t < SHAKE) { const a = 0.05 * (t / SHAKE); CR.shake.position.set(Math.sin(t * 91) * a, Math.sin(t * 57) * a * 0.5, Math.cos(t * 77) * a); return; }
    if (!CR.spawned) spawnChunks();
    const ft = t - SHAKE;
    for (const m of CR.chunks) {
      const v = m.userData.v; v[1] -= 9.8 * dt;
      m.position.x += v[0] * dt; m.position.y += v[1] * dt; m.position.z += v[2] * dt;
      if (m.position.y < m.userData.floor) { m.position.y = m.userData.floor; v[1] *= -0.25; v[0] *= 0.6; v[2] *= 0.6; m.userData.w = m.userData.w.map(w => w * 0.5); }
      m.rotation.x += m.userData.w[0] * dt; m.rotation.y += m.userData.w[1] * dt; m.rotation.z += m.userData.w[2] * dt;
    }
    const op = 1 - clamp((ft - FALL) / FADE, 0, 1); for (const k in SCAF_FADE) SCAF_FADE[k].opacity = op;
    if (ft >= FALL + FADE) finishCrumble();
  }
  function finishCrumble() {
    if (!CR.spawned) spawnChunks();
    for (const m of CR.chunks) C3.fx.remove(m);
    for (const k in SCAF_FADE) SCAF_FADE[k].opacity = 1;
    let back = 0, dropped = 0;
    for (const [m, n] of Object.entries(CR.counts)) { const left = addPack(BLOCK_ITEM[m], n); back += n - left; dropped += left; }
    S.cleared = true; S.dropped = dropped; CR = null;
    drawBlocks(); hud();
    toast(dropped ? `Scaffolding cleared, ${back} blocks returned, ${dropped} dropped` : `Scaffolding cleared, ${back} blocks returned`, 6000);
  }

  // ================================================================= time of day
  const SUN_NIGHT = new THREE.Vector3(-50, 90, 60), SUN_DAY = new THREE.Vector3(60, 95, 45);
  function applyTime() {
    const { scene, sun, hemi, stars } = C3, c = new THREE.Color(ST.night ? 0x0e1424 : 0x9fc6e2);
    scene.background = c; scene.fog.color.copy(c);
    if (ST.night) { sun.color.set(0x8fa6d8); sun.intensity = 0.1; hemi.intensity = 0.035; hemi.color.set(0x34405a); hemi.groundColor.set(0x1a1a22); }
    else { sun.color.set(0xfff0d8); sun.intensity = 1.4; hemi.intensity = 0.45; hemi.color.set(0xc8dcea); hemi.groundColor.set(0x5a5040); }
    LAMPMAT.color.set(ST.night ? 0xffd9a0 : 0x6a655a); stars.material.opacity = ST.night ? 1 : 0;
    OVER.opacity = ST.night ? 0.06 : 0.12; OVER_EDGE.opacity = ST.night ? 0.32 : 0.6;
    lightsNow(); need = true;
  }
  function lightsNow() { PBD.setLights(S.lights); PBD.LU.uLamp.value = ST.night ? 1.05 : 0; }

  // ================================================================= the loop
  let settle = 0, last = 0;
  { const M = THREE.DefaultLoadingManager, prev = M.onProgress; M.onProgress = (...a) => { need = true; if (prev) prev(...a); }; }
  function frame(now) {
    if (TAB !== "scaffold") { C3.on = false; return; }
    const dt = clamp((now - (last || now)) / 1000, 0, 0.05); last = now;
    if (CR) { if (CR.freezeAt !== undefined) { if (CR.t < CR.freezeAt) { while (CR && CR.t < CR.freezeAt) crumbleStep(1 / 60); } } else crumbleStep(dt); need = true; }
    if (need) settle = 30;
    if (settle > 0) {
      need = false; settle--;
      lightsNow();
      const O = C3.ORB, cp = Math.cos(O.pitch), cam = C3.camera;
      cam.position.set(O.tx + Math.sin(O.yaw) * cp * O.dist, O.ty + Math.sin(O.pitch) * O.dist, O.tz + Math.cos(O.yaw) * cp * O.dist); cam.lookAt(O.tx, O.ty, O.tz);
      C3.sun.target.position.set(O.tx, 0, O.tz); C3.sun.position.set(O.tx, 0, O.tz).add(ST.night ? SUN_NIGHT : SUN_DAY);
      C3.renderer.render(C3.scene, cam);
    }
    requestAnimationFrame(frame);
  }
  let made = null;
  function show() {
    if (!C3) init();
    resize();
    if (made !== ST.site) { made = ST.site; makeSite(); urlSteps(); }
    if (!C3.on) { C3.on = true; last = 0; requestAnimationFrame(frame); }
    need = true;
  }
  // ?site=yard&t=day&built=1 (deposit and build all), &hammer=1 (and hammer), &freeze=0.8 (hold the crumble at 0.8 s)
  let stepsDone = false;
  function urlSteps() {
    if (stepsDone) return; stepsDone = true;
    const Q = new URLSearchParams(location.search);
    for (const k of ["dist", "pitch", "yaw", "tx", "ty", "tz"]) if (Q.has(k)) C3.ORB[k] = +Q.get(k);
    if (Q.get("built") === "1" || Q.has("hammer") || Q.has("freeze")) { deposit(); buildNext(true); }
    if (Q.has("freeze")) hammer(+Q.get("freeze"));
    else if (Q.get("hammer") === "1") { hammer(); finishCrumble(); toast($("ktoast").textContent, 600000); }
  }

  // ================================================================= the panel
  let toastT = 0;
  function toast(s, ms = 3200) { const el = $("ktoast"); el.textContent = s; el.hidden = false; clearTimeout(toastT); toastT = setTimeout(() => { el.hidden = true; }, ms); }
  const row = (k, a, b, short) => `<div class="row"><img src="building/${ITEMS[k].icon}" alt=""><span>${ITEMS[k].name}</span><span class="n${short ? " short" : ""}">${a}</span><span class="have">${b}</span></div>`;
  function hud() {
    $("ksel").value = ST.site; $("kblock").value = ST.block;
    $("ktNight").setAttribute("aria-pressed", ST.night); $("ktDay").setAttribute("aria-pressed", !ST.night);
    if (!S) { $("ktop").textContent = SITES[ST.site]; return; }
    const nd = need_(), built = S.built.filter(Boolean).length, nsc = scafBlocks().length;
    $("ktop").textContent = `${SITES[ST.site]}\nBuilt ${built}/${S.pieces.length}  Scaffold ${nsc}`;
    const keys = [...new Set([...Object.keys(S.crate0), ...Object.keys(nd)])];
    $("kcrate").innerHTML = `<div class="row hd"><span></span><span></span><span class="n">Crate</span><span class="have">Need</span></div>` + keys.map(k => row(k, S.crateStock[k] || 0, nd[k] || 0, (S.crateStock[k] || 0) < (nd[k] || 0))).join("");
    const slots = []; for (const [k, v] of Object.entries(S.pack)) for (let left = v; left > 0; left -= STACK) slots.push([k, Math.min(STACK, left)]);
    while (slots.length < SLOTS) slots.push(null);
    $("kpack").innerHTML = slots.map(sl => sl ? `<div class="kslot" title="${ITEMS[sl[0]].name}"><img src="building/${ITEMS[sl[0]].icon}" alt="${ITEMS[sl[0]].name}"><b>${sl[1]}</b></div>` : `<div class="kslot"></div>`).join("");
    const fin = S.pieces.find(p => p.final), fi = S.pieces.indexOf(fin);
    $("kgo").textContent = S.kind === "yard" ? "Hammer the gate" : "Hammer the door";
    $("kgo").disabled = !!CR || S.built[fi] || !othersDone();
    $("knext").disabled = $("kall").disabled = othersDone();
  }
  $("ksel").addEventListener("change", e => { ST.site = e.target.value; if (C3) { made = ST.site; makeSite(); } else hud(); });
  $("kblock").addEventListener("change", e => { ST.block = e.target.value; });
  $("ktNight").addEventListener("click", () => { ST.night = true; if (S) applyTime(); hud(); });
  $("ktDay").addEventListener("click", () => { ST.night = false; if (S) applyTime(); hud(); });
  $("kdep").addEventListener("click", () => S && deposit());
  $("knext").addEventListener("click", () => S && buildNext(false));
  $("kall").addEventListener("click", () => S && buildNext(true));
  $("kgo").addEventListener("click", () => S && hammer());
  $("kreset").addEventListener("click", () => { if (S && !CR) { makeSite(); $("ktoast").hidden = true; } });
  {
    const box = $("kbuilder"), btn = $("kctl");
    const set = open => { box.classList.toggle("folded", !open); btn.setAttribute("aria-expanded", open); if (C3 && TAB === "scaffold") { resize(); need = true; } };
    set(!matchMedia("(max-width: 640px)").matches);
    btn.addEventListener("click", () => set(box.classList.contains("folded")));
  }
  hud();
  window.__scaffoldShow = show;
  window.__scaffold = { ST, get S() { return S; }, deposit, buildNext, hammer, orb: o => { if (C3) { Object.assign(C3.ORB, o); need = true; } return C3 && C3.ORB; } };
  if (typeof TAB !== "undefined" && TAB === "scaffold") show();
})();
