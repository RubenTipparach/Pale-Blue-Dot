// kits.js: M41's planet kits and the saucer's cabin (`intro-cutscene` design 7 and 9), built
// from the game's own pieces: the hex cell, the terrain atlas (fields and lunar sheets), the
// settlement textures, the game's tree, its baked props (power, automation and wall props, the
// Loon) textured from their .ron rows, and new city and alien blocks textured by
// tools/art/city_blocks_art.py. Used by the kit tabs and by the cutscene alike.
"use strict";
(function () {
  const K = {};
  const v3 = (x, y, z) => new THREE.Vector3(x, y, z);
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const H = PBD.hash2;
  K.v3 = v3; K.lin = lin;
  Object.assign(PBD.REP, { city_facade: 3, city_facade_glow: 3, city_panel: 4, city_pad: 4, city_roof: 4, city_vent: 2, solar_panel: 2, alien_panel: 2, basalt: 2, scree: 2, rubble: 2, marblefloor: 2, whitewash: 2, meadow: 2, turf: 2, brickdark: 2 });

  // ---- the hex cell -------------------------------------------------------------------------
  K.cellXZ = (c, r, s = 1) => [PBD.W * s * (c + 0.5 * PBD.par(r)), PBD.ROW * s * r];
  K.hexPts = (x, z, s = 1) => { const p = []; for (let i = 0; i < 6; i++) { const a = Math.PI / 6 + i * Math.PI / 3; p.push([x + PBD.R * s * Math.cos(a), z + PBD.R * s * Math.sin(a)]); } return p; };
  // a cell column: a top in `top`, sides in `side` from y0 to y1
  K.column = (GS, top, side, x, z, y0, y1, s = 1) => {
    const pts = K.hexPts(x, z, s);
    if (top) GS.g(top).face(pts.map(p => [p[0], y1, p[1]]), [0, 1, 0], top.startsWith("a:") ? PBD.cellUV(x, z, 1.7 * PBD.R * s) : null);
    if (side) for (let i = 0; i < 6; i++) { const a = pts[i], b = pts[(i + 1) % 6]; GS.g(side).face([[a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y1, a[1]]], [(a[0] + b[0]) / 2 - x, 0, (a[1] + b[1]) / 2 - z], side.startsWith("a:") ? PBD.sideUV(a, b, y1) : null); }
    return pts;
  };
  // lunar atlas tiles as materials ("l:<x>,<y>")
  const LMAT = {};
  K.lunar = (tx, ty) => LMAT[tx + "," + ty] || (LMAT[tx + "," + ty] = PBD.litMaterial(PBD.atlas(PBD.SHEET.lunar, tx, ty)));
  const matOf = k => k.startsWith("l:") ? K.lunar(...k.slice(2).split(",").map(Number)) : PBD.mat(k);
  K.add = (GS, parent, extra) => PBD.addMeshes(GS, parent, { mat: k => (extra && extra[k]) || matOf(k) });

  // ---- the game's baked props, textured from their .ron rows --------------------------------
  const scenes = {}; let wait = [];
  K.models = cb => {
    if (Object.keys(scenes).length) return cb();
    wait.push(cb); if (wait.length > 1) return;
    const loader = new THREE.GLTFLoader(), files = window.PBD_MODELS || {}; let left = Object.keys(files).length;
    for (const [k, b64] of Object.entries(files)) {
      const bin = atob(b64), buf = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) buf[i] = bin.charCodeAt(i);
      loader.parse(buf.buffer, "", g => { scenes[k] = g.scene; if (--left === 0) { const w = wait; wait = []; w.forEach(f => f()); } }, e => { console.warn("model", k, e); if (--left === 0) { const w = wait; wait = []; w.forEach(f => f()); } });
    }
  };
  const PMAT = {};
  // the nodes of `file` whose names match `re`, as one group with its feet at y 0, centred in x z
  // the turning parts are modelled about their own centre and placed by the game at a pivot
  // (power.rs: HUB for the windmill's sails, AXLE for the water mill's wheel; automation.rs: AXLE for
  // the noria's wheel), so the mockup puts them there too (design 22)
  const PIVOT = { windmill_sails: [0, 4.1, 1.05], windmill_hub: [0, 4.1, 1.05], water_mill_wheel: [1.8, 0.9, 0], water_mill_axle: [1.8, 0.9, 0],
    noria_wheel: [0, 1.9, 0], noria_buckets: [0, 1.9, 0], noria_axle: [0, 1.9, 0] };
  K.prop = (file, re, o = {}) => {
    const src = scenes[file], grp = new THREE.Group(); if (!src) return grp;
    src.updateMatrixWorld(true);
    src.traverse(n => {
      if (!n.isMesh || !re.test(n.name)) return;
      const tex = (window.PBD_MODEL_TEX || {})[n.name] || (n.parent && (window.PBD_MODEL_TEX || {})[n.parent.name]);
      const key = (tex || "loon") + (o.tint || "");
      const mat = tex ? (PMAT[key] || (PMAT[key] = PBD.litMaterial(PBD.game(tex), o.tint || 0xffffff))) : (o.tint ? (PMAT[key] || (PMAT[key] = PBD.patch(Object.assign(n.material.clone(), { color: new THREE.Color(o.tint) })))) : n.material);
      const m = new THREE.Mesh(n.geometry, mat); n.matrixWorld.decompose(m.position, m.quaternion, m.scale); if (PIVOT[n.name]) m.position.add(v3(...PIVOT[n.name])); m.castShadow = m.receiveShadow = true; grp.add(m);
    });
    const box = new THREE.Box3().setFromObject(grp), c = box.getCenter(v3());
    grp.children.forEach(m => { m.position.x -= c.x; m.position.z -= c.z; m.position.y -= box.min.y; });
    const holder = new THREE.Group(); holder.add(grp); if (o.scale) holder.scale.setScalar(o.scale); return holder;
  };

  // ---- planet maps, painted from the atlas's own tiles -------------------------------------
  const TILE = { grass: [4, 0, 0], sand: [4, 1, 1], dirt: [4, 2, 0], stone: [4, 3, 0], leaves: [4, 0, 2], lunar: [7, 0, 0], lunar2: [7, 1, 0], lunar3: [7, 2, 0], lunar4: [7, 3, 0] };
  let ATL = null; const atlWait = [];
  function withAtlas(f) { if (ATL && ATL.complete) return f(); atlWait.push(f); if (ATL) return; ATL = new Image(); ATL.onload = () => atlWait.splice(0).forEach(g => g()); ATL.src = PBD.base + "game/atlas.png"; }
  // tw x th tiles of 32 px; pick(x, y, tw, th) names a tile or a #colour; after(g) paints over
  K.map = (tw, th, pick, after) => {
    const cv = document.createElement("canvas"); cv.width = tw * 32; cv.height = th * 32;
    const tex = new THREE.CanvasTexture(cv); tex.encoding = THREE.sRGBEncoding; tex.magFilter = THREE.NearestFilter; tex.anisotropy = 4;
    withAtlas(() => {
      const g = cv.getContext("2d"); g.imageSmoothingEnabled = false;
      for (let y = 0; y < th; y++) for (let x = 0; x < tw; x++) {
        const t = pick(x, y, tw, th);
        if (t.startsWith("#")) { g.fillStyle = t; g.fillRect(x * 32, y * 32, 32, 32); continue; }
        const [s, tx, ty] = TILE[t]; g.drawImage(ATL, (s % 4) * 128 + tx * 32, Math.floor(s / 4) * 128 + ty * 32, 32, 32, x * 32, y * 32, 32, 32);
      }
      if (after) after(g, cv.width, cv.height);
      tex.needsUpdate = true;
    });
    return tex;
  };
  const n2 = (x, y, s, k = 0) => H(Math.floor(x / s) + 3 + k, Math.floor(y / s) + 9 - k);
  const noise = (x, y) => (n2(x, y, 4) * 0.5 + n2(x, y, 2, 1) * 0.3 + n2(x, y, 1, 2) * 0.2);
  K.MAPS = {
    home: () => K.map(64, 32, (x, y, w, h) => { const lat = Math.abs(y + 0.5 - h / 2) / (h / 2); if (lat > 0.9 - n2(x, y, 1, 4) * 0.06) return "#e6eef2"; const n = noise(x / 2, y / 2) * 0.8 + n2(x, y, 1, 3) * 0.2; return n > 0.6 ? (lat > 0.6 ? "stone" : "grass") : n > 0.55 ? "sand" : n > 0.42 ? "#2a5a8a" : "#1c4270"; }),
    dead: () => K.map(32, 16, (x, y) => ["lunar", "lunar2", "lunar3", "lunar4"][Math.floor(noise(x, y) * 3.99)], g => { for (let i = 0; i < 26; i++) { const x = H(i, 1) * 1024, y = H(i, 2) * 512, r = 8 + H(i, 3) * 30; g.strokeStyle = "rgba(20,16,14,.55)"; g.lineWidth = 3; g.beginPath(); g.arc(x, y, r, 0, 7); g.stroke(); } }),
    city: () => K.map(32, 16, () => "stone", (g, w, h) => { g.fillStyle = "rgba(10,12,20,.82)"; g.fillRect(0, 0, w, h); for (let i = 0; i < 9000; i++) { const x = Math.floor(H(i, 5) * w), y = Math.floor(H(i, 6) * h), lane = (x % 32 < 2 || y % 32 < 2); g.fillStyle = lane ? "#ffcf6a" : H(i, 7) > 0.35 ? "#ffd99a" : "#8ff0c8"; g.fillRect(x, y, lane ? 2 : 1, lane ? 2 : 1); } }),
    cityGlow: () => K.map(32, 16, () => "#000000", (g, w, h) => { for (let i = 0; i < 9000; i++) { const x = Math.floor(H(i, 5) * w), y = Math.floor(H(i, 6) * h), lane = (x % 32 < 2 || y % 32 < 2); g.fillStyle = lane ? "#ffcf6a" : H(i, 7) > 0.35 ? "#ffd99a" : "#8ff0c8"; g.fillRect(x, y, lane ? 2 : 1, lane ? 2 : 1); } }),
    ice: () => K.map(32, 16, (x, y) => { const n = noise(x, y); return n > 0.64 ? "stone" : n > 0.44 ? "#dfe9ef" : n > 0.38 ? "#a9c4d6" : "#c4d6e2"; }, g => { g.strokeStyle = "rgba(90,120,150,.5)"; g.lineWidth = 2; for (let i = 0; i < 40; i++) { let x = H(i, 11) * 1024, y = H(i, 12) * 512; g.beginPath(); g.moveTo(x, y); for (let k = 0; k < 6; k++) { x += (H(i, k + 20) - 0.5) * 90; y += (H(i, k + 30) - 0.5) * 40; g.lineTo(x, y); } g.stroke(); } }),
    green: () => K.map(32, 16, (x, y, w, h) => { const lat = Math.abs(y + 0.5 - h / 2) / (h / 2); if (lat > 0.88) return "#eef6f2"; const n = noise(x, y); return n > 0.58 ? "leaves" : n > 0.5 ? "grass" : n > 0.46 ? "sand" : "#2f8aa0"; }),
  };

  // ---- the saucer's cabin -------------------------------------------------------------------
  // Round, 6 m across under its dome: a ring of twelve wall panels in alien_panel, every other one
  // with a round window; a floor of hex plates; the beam well; the console arc with lit glyphs; a
  // star chart turning above it. Returns { group, lamps, update(t) }.
  K.cabin = () => {
    const g = new THREE.Group(), RAD = 6, N = 12, HT = 3.4;
    const wallM = PBD.litMaterial(PBD.game("alien_panel"), 0xffffff, { side: THREE.DoubleSide });
    for (let i = 0; i < N; i++) {
      const a0 = i / N * Math.PI * 2, a1 = (i + 1) / N * Math.PI * 2, w = 2 * RAD * Math.sin(Math.PI / N), am = (a0 + a1) / 2;
      const sh = new THREE.Shape(); sh.moveTo(-w / 2, 0); sh.lineTo(w / 2, 0); sh.lineTo(w / 2, HT); sh.lineTo(-w / 2, HT); sh.closePath();
      if (i % 2 === 0) { const hole = new THREE.Path(); hole.absarc(0, 1.7, 0.75, 0, Math.PI * 2, true); sh.holes.push(hole); }
      const geo = new THREE.ShapeGeometry(sh, 24); { const uv = geo.attributes.uv, p = geo.attributes.position; for (let k = 0; k < uv.count; k++) uv.setXY(k, p.getX(k) / 2, p.getY(k) / 2); }
      const m = new THREE.Mesh(geo, wallM); m.position.set(Math.cos(am) * RAD * Math.cos(Math.PI / N), 0, Math.sin(am) * RAD * Math.cos(Math.PI / N)); m.lookAt(0, 0, 0); g.add(m);
      if (i % 2 === 0) { const ring = new THREE.Mesh(new THREE.TorusGeometry(0.78, 0.08, 8, 32), PBD.litMaterial(PBD.game("iron"))); ring.position.copy(m.position).add(v3(0, 1.7, 0)); ring.lookAt(0, 1.7, 0); g.add(ring); }
    }
    // the dome overhead, ribbed
    const dome = new THREE.Mesh(new THREE.SphereGeometry(RAD, 36, 14, 0, Math.PI * 2, 0, Math.PI / 2), PBD.litMaterial(PBD.game("alien_panel"), 0xd8e8e0, { side: THREE.BackSide }));
    dome.scale.y = 0.45; dome.position.y = HT; g.add(dome);
    const halo = new THREE.Mesh(new THREE.TorusGeometry(RAD * 0.62, 0.06, 8, 64), new THREE.MeshBasicMaterial({ color: 0x9ff7d0 })); halo.rotation.x = Math.PI / 2; halo.position.y = HT + 1.6; g.add(halo);
    // the floor: hex plates of the game's cell, a size down, and the beam well in its middle
    const GS = new PBD.GeoSet();
    for (let r = -6; r <= 6; r++) for (let c = -6; c <= 6; c++) { const [x, z] = K.cellXZ(c, r, 0.4); const d = Math.hypot(x, z); if (d > RAD || d < 0.9) continue; K.column(GS, (c + r) % 3 ? "city_panel" : "iron", null, x, z, -0.1, H(c, r) * 0.02, 0.38); }
    K.add(GS, g);
    const well = new THREE.Mesh(new THREE.CylinderGeometry(0.85, 0.85, 0.05, 32, 1, true), new THREE.MeshBasicMaterial({ color: 0x9ff7d0, transparent: true, opacity: 0.7, side: THREE.DoubleSide })); well.position.y = 0.0; g.add(well);
    const wellGlow = new THREE.Mesh(new THREE.CircleGeometry(0.85, 32), new THREE.MeshBasicMaterial({ color: 0x9ff7d0, transparent: true, opacity: 0.35 })); wellGlow.rotation.x = -Math.PI / 2; wellGlow.position.y = 0.01; g.add(wellGlow);
    // the console: one curved desk, its top lit with glyphs
    const deskShape = new THREE.Shape(); deskShape.moveTo(0, 0); deskShape.lineTo(0.7, 0); deskShape.lineTo(0.8, 0.9); deskShape.lineTo(0.1, 1.05); deskShape.closePath();
    const desk = new THREE.Mesh(new THREE.LatheGeometry(deskShape.getPoints(4).map(p => new THREE.Vector2(3.4 + p.x, p.y)), 40, -Math.PI * 0.35, Math.PI * 0.7), PBD.litMaterial(PBD.game("alien_panel"), 0xb8c8c0, { side: THREE.DoubleSide }));
    desk.rotation.y = Math.PI; g.add(desk);
    const glyphTex = PBD.game("alien_glyph"); glyphTex.wrapS = glyphTex.wrapT = THREE.RepeatWrapping; glyphTex.repeat.set(10, 1);
    const top = new THREE.Mesh(new THREE.CylinderGeometry(4.15, 3.55, 0.01, 40, 1, true, Math.PI * 0.65, Math.PI * 0.7), new THREE.MeshBasicMaterial({ map: glyphTex, side: THREE.DoubleSide }));
    top.position.y = 0.98; top.scale.set(1, 1, 1); g.add(top);
    // the star chart above the console, turning
    const sg = new THREE.BufferGeometry(), sp = []; for (let i = 0; i < 260; i++) { const a = H(i, 1) * Math.PI * 2, r = 0.2 + H(i, 2) * 0.75, y = (H(i, 3) - 0.5) * 0.25 * (1 - r); sp.push(Math.cos(a) * r, y, Math.sin(a) * r); }
    sg.setAttribute("position", new THREE.Float32BufferAttribute(sp, 3));
    const chart = new THREE.Points(sg, new THREE.PointsMaterial({ color: 0xb8ffe4, size: 3, sizeAttenuation: false, transparent: true, opacity: 0.9, blending: THREE.AdditiveBlending, depthWrite: false }));
    chart.position.set(0, 2.0, -3.6); g.add(chart);
    const lamps = [{ x: 0, y: 3.2, z: 0, R: 9, c: lin(0x9ff7d0), p: 1.3 }, { x: 0, y: 1.4, z: -3.6, R: 4, c: lin(0x9ff7d0), p: 1.6 }, { x: 4, y: 2.6, z: 2, R: 5, c: lin(0xffd9a0), p: 0.7 }, { x: -4, y: 2.6, z: 2, R: 5, c: lin(0xffd9a0), p: 0.7 }];
    return { group: g, lamps, update(t) { chart.rotation.y = t * 0.3; halo.material.color.setHSL(0.42, 0.8, 0.5 + 0.15 * Math.sin(t * 2)); } };
  };

  // ---- the dead world -----------------------------------------------------------------------
  // Lunar regolith cells round craters, basalt and scree sides; a dead town of the game's stone,
  // brick and slate, roofless; dead trees; the game's props fallen and rust-tinted; two beacons
  // still blinking, the only lamps on the world.
  K.dead = () => {
    const g = new THREE.Group(), GS = new PBD.GeoSet(), lamps = [];
    const CR = [[-22, 14, 9], [26, -18, 12], [-8, -30, 6]];
    const hgt = (x, z) => { let y = Math.floor(n2(x, z, 9) * 3); for (const [cx, cz, r] of CR) { const d = Math.hypot(x - cx, z - cz) / r; if (d < 1) y -= Math.round(3 * (1 - d * d)); else if (d < 1.35) y += 1; } return y; };
    const tiles = ["l:0,0", "l:1,0", "l:2,0", "l:3,0"];
    for (let r = -22; r <= 22; r++) for (let c = -22; c <= 22; c++) {
      const [x, z] = K.cellXZ(c, r); if (Math.hypot(x, z) > 58) continue;
      const y = hgt(x, z); K.column(GS, tiles[Math.floor(H(c, r) * 3.99)], H(c * 3, r) > 0.5 ? "basalt" : "scree", x, z, y - 4, y);
      // dead trees: the game's trunk, no leaves, some snapped short
      if (H(c * 7, r * 5) > 0.96 && Math.hypot(x, z) > 12) { const pts = K.hexPts(x, z, 0.2), tall = H(c, r * 3) > 0.5 ? 3.5 : 1.4; GS.prism("bark", "bark", pts, y, y + tall); }
    }
    // the dead town: roofless walls of the game's stone and brick, broken at uneven heights
    const houses = [[4, 6, 0.2, "fieldstone"], [12, 2, -0.4, "brick"], [7, -6, 0.9, "stone"], [-4, -10, 0.3, "brickdark"], [16, -8, 1.3, "fieldstone"]];
    for (const [hx, hz, ang, m] of houses) {
      const y = hgt(hx, hz), L = 6, Wd = 4.5, t = 0.45, ca = Math.cos(ang), sa = Math.sin(ang);
      const walls = [[0, Wd / 2, L, t], [0, -Wd / 2, L, t], [L / 2, 0, t, Wd], [-L / 2, 0, t, Wd]];
      walls.forEach(([ox, oz, sx, sz], i) => {
        const segs = 4; for (let k = 0; k < segs; k++) {
          const f = (k + 0.5) / segs - 0.5, lx = ox + (sx > sz ? f * sx : 0), lz = oz + (sz > sx ? f * sz : 0);
          const wx = hx + lx * ca - lz * sa, wz = hz + lx * sa + lz * ca, top = 0.6 + H(i * 9 + k, hx) * 3.4;
          GS.box(m, wx, y, wz, sx > sz ? sx / segs : t, top, sz > sx ? sz / segs : t, ang);
        }
      });
      // a fallen slate slab and rubble inside
      GS.box("slate", hx + 0.6, y, hz - 0.4, 3, 0.12, 2.2, ang + 0.4);
      GS.prism("rubble", "rubble", K.hexPts(hx - 1, hz + 0.6, 0.35), y, y + 0.5);
    }
    K.add(GS, g);
    const rust = 0x9a7a66;
    K.models(() => {
      const put = (o, x, z, rx, ry, rz, dy = 0) => { o.position.set(x, hgt(x, z) + dy, z); o.rotation.set(rx, ry, rz); g.add(o); };
      put(K.prop("power_props", /^windmill_/, { tint: rust }), -14, -4, 0, 0.6, 1.35, 0.4);
      for (let i = 0; i < 5; i++) put(K.prop("power_props", /^power_pole/, { tint: rust }), -6 + i * 7, 22 - i * 2, 0.0, 0.3, (H(i, 4) - 0.5) * 0.9);
      put(K.prop("power_props", /^water_mill_/, { tint: rust }), 22, 8, 0.15, -0.8, 0.1, -0.6);
      put(K.prop("loon", /^(hull|lining|gunwale|thwart|seat|bow_cap|stern_cap)/, { tint: 0x8a7a6a }), -22, 14, 0.25, 1.2, 0.35, -1.2);
      put(K.prop("automation_props", /^saw_/, { tint: rust }), 10, 4, 0, 1.0, 1.3, 0.3);
    });
    // two beacons on iron masts, a slow red blink
    const bGS = new PBD.GeoSet();
    for (const [bx, bz] of [[0, 0], [18, -12]]) { const y = hgt(bx, bz); bGS.prism("iron", "iron", K.hexPts(bx, bz, 0.07), y, y + 5); lamps.push({ x: bx, y: y + 5.2, z: bz, R: 11, c: lin(0xff4a30), p: 2.2, blink: 1 }); }
    K.add(bGS, g);
    const bulbs = lamps.map(L => { const m = new THREE.Mesh(new THREE.SphereGeometry(0.18, 10, 8), new THREE.MeshBasicMaterial({ color: 0xff4a30 })); m.position.set(L.x, L.y, L.z); g.add(m); return m; });
    return { group: g, lamps, sun: { color: 0xd0502c, dayI: 0.9, dir: v3(-0.6, 0.35, 0.4) }, sky: [0x2a1410, 0x070305],
      update(t) { lamps.forEach((L, i) => { const on = (Math.sin(t * 2.2 + i * 1.7) > 0.2) ? 1 : 0.08; L.p = 2.2 * on; bulbs[i].material.color.setRGB(on, 0.29 * on, 0.19 * on); }); } };
  };

  // ---- the ecumenopolis ---------------------------------------------------------------------
  // New city blocks on the hex cell: towers of facade storeys, podiums, spires, vent stacks,
  // landing pads, skybridges and a maglev rail; and its three tiers: the blocks near, each
  // district merged into one lit mass middling, the night-light map far.
  K.city = () => {
    const g = new THREE.Group(), lamps = [];
    const facade = night => PBD.litMaterial(PBD.game("city_facade"), 0xffffff, { emissiveMap: PBD.game("city_facade_glow"), emissive: new THREE.Color(0xffffff), emissiveIntensity: night ? 1 : 0 });
    const FAC = facade(false);
    const tiers = [new THREE.Group(), new THREE.Group(), new THREE.Group()]; tiers.forEach(t => g.add(t));
    const storeys = (c, r) => { const d = Math.hypot(c, r * 0.87); const core = Math.max(0, 1 - d / 26); return 1 + Math.floor((H(c, r) * 0.6 + core) * 14); };
    // tier 0: every cell a block, out to 30 m from the plaza
    const GS = new PBD.GeoSet();
    for (let r = -14; r <= 14; r++) for (let c = -14; c <= 14; c++) {
      const [x, z] = K.cellXZ(c, r), d = Math.hypot(x, z); if (d > 30) continue;
      const kind = H(c * 5, r * 3), n = storeys(c, r);
      if (d < 4.5) { K.column(GS, "city_pad", "city_panel", x, z, -2, 0.2); continue; }   // the plaza
      if (kind < 0.12) { K.column(GS, "city_pad", "city_panel", x, z, -2, 6); continue; }   // a landing pad on a podium
      if (kind < 0.2) { K.column(GS, "city_roof", "city_vent", x, z, -2, 4 + n); continue; }   // a vent stack
      if (kind < 0.3) { K.column(GS, "city_roof", "city_facade", x, z, -2, 6); continue; }   // a podium
      const top = 3 * n;
      K.column(GS, "city_roof", "city_facade", x, z, -2, top);
      if (n > 9 && kind > 0.8) { K.column(GS, "city_roof", "city_facade", x, z, top, top + 9, 0.62); K.column(GS, "city_panel", "city_panel", x, z, top + 9, top + 16, 0.25); }   // a spire
    }
    PBD.addMeshes(GS, tiers[0], { mat: k => k === "city_facade" ? FAC : matOf(k) });
    // skybridges between neighbouring tall towers, and the maglev on its pillars
    const bGS = new PBD.GeoSet();
    for (let r = -12; r <= 12; r += 2) for (let c = -12; c <= 12; c += 3) {
      const [x, z] = K.cellXZ(c, r), [x2, z2] = K.cellXZ(c + 1, r); if (Math.hypot(x, z) > 28 || Math.hypot(x, z) < 6) continue;
      const y = 3 * Math.min(storeys(c, r), storeys(c + 1, r)) - 4; if (y < 10) continue;
      bGS.box("city_facade", (x + x2) / 2, y, z, PBD.W, 2.4, 1.6);
    }
    for (let i = -10; i <= 10; i++) { const x = i * 3, z = 33; bGS.box("city_panel", x, 9, z, 3.05, 0.5, 1.4); if (i % 3 === 0) bGS.prism("city_panel", "city_panel", K.hexPts(x, z, 0.12), -2, 9); }
    PBD.addMeshes(bGS, tiers[0], { mat: k => k === "city_facade" ? FAC : matOf(k) });
    // tier 1: districts of seven cells merged into one mass each, out to 140 m
    const dGS = new PBD.GeoSet();
    for (let r = -18; r <= 18; r++) for (let c = -18; c <= 18; c++) {
      const [x, z] = K.cellXZ(c, r, 2.6), d = Math.hypot(x, z); if (d < 28 || d > 140) continue;
      const n = 2 + Math.floor(H(c, r * 7) * 8 + Math.max(0, 1 - d / 140) * 6);
      K.column(dGS, "city_roof", "city_facade", x, z, -2, 3 * n, 2.55);
    }
    PBD.addMeshes(dGS, tiers[1], { mat: k => k === "city_facade" ? FAC : matOf(k), cast: () => false });
    // tier 2: the night-light map on the ground out to the horizon
    const cityMap = K.MAPS.city(), glow = K.MAPS.cityGlow(); cityMap.wrapS = cityMap.wrapT = glow.wrapS = glow.wrapT = THREE.RepeatWrapping; cityMap.repeat.set(3, 3); glow.repeat.set(3, 3);
    const far = new THREE.Mesh(new THREE.RingGeometry(130, 900, 64, 4), PBD.litMaterial(cityMap, 0xffffff, { emissiveMap: glow, emissive: new THREE.Color(0xffffff), emissiveIntensity: 0 }));
    far.rotation.x = -Math.PI / 2; far.position.y = 0.2; tiers[2].add(far);
    // street lamps round the plaza, and aircraft lights on the spires
    for (let i = 0; i < 8; i++) { const a = i / 8 * Math.PI * 2; lamps.push({ x: Math.cos(a) * 5, y: 3, z: Math.sin(a) * 5, R: 8, c: lin(0xffd9a0), p: 1.2 }); }
    const tint = [0xffffff, 0x9ff7ff, 0xff9ff0];
    return { group: g, lamps, tiers, sun: { color: 0xd8e4ff, dayI: 1.5, dir: v3(0.5, 0.8, 0.3) }, sky: [0x8fb0d0, 0x060a18],
      setNight(n) { FAC.emissiveIntensity = n ? 1 : 0; far.material.emissiveIntensity = n ? 1 : 0; },
      tintTiers(on) { tiers.forEach((t, i) => t.traverse(o => { if (o.isMesh) { o.material = o.material.clone(); o.material.color.set(on ? tint[i] : 0xffffff); } })); },
      update() {} };
  };

  // ---- the green world ------------------------------------------------------------------------
  // Terraced garden towers of timber and whitewash ringed with the game's leaves; glass domes over
  // orchards; solar canopies; the game's windmills, water mills and noria; aqueduct trestles with
  // their flume; still water channels; a monorail on poles; warm lamps on the terraces.
  K.green = () => {
    const g = new THREE.Group(), GS = new PBD.GeoSet(), lamps = [];
    const water = (c, r) => (Math.abs(r - 3) <= 0 && Math.abs(c) < 20) || (Math.abs(c + 5) <= 0 && r < 3 && r > -18);
    const hgt = (c, r) => water(c, r) ? -1 : Math.floor(n2(c, r, 5) * 2);
    for (let r = -20; r <= 20; r++) for (let c = -20; c <= 20; c++) {
      const [x, z] = K.cellXZ(c, r); if (Math.hypot(x, z) > 56) continue;
      const y = hgt(c, r);
      if (water(c, r)) { K.column(GS, "still_water", "a:grassside", x, z, y - 3, y); continue; }
      const k = H(c * 3, r * 11);
      K.column(GS, k > 0.75 ? "meadow" : "a:grass", "a:grassside", x, z, y - 3, y);
      if (k > 0.93 && Math.hypot(x, z) > 9) PBD.tree(GS, K.hexPts(x, z), x, z, y, c * 31 + r, "a:bark", "a:leaves");
    }
    // garden towers: storeys of whitewash and timber, every one ringed by a terrace of leaves
    const towers = [[10, -10, 7], [-14, -6, 9], [18, 12, 5], [-8, 16, 6]];
    for (const [tx, tz, n] of towers) for (let s = 0; s < n; s++) {
      const y = s * 3, sc = 1.5 - s * 0.08;
      K.column(GS, null, s % 2 ? "timber" : "whitewash", tx, tz, y, y + 3, sc);
      K.column(GS, "a:leaves", "a:leaves", tx, tz, y + 2.6, y + 3, sc + 0.35);
      if (s === n - 1) PBD.tree(GS, K.hexPts(tx, tz, sc), tx, tz, y + 3, tx * 7 + s, "a:bark", "a:leaves");
      if (s % 2 === 0) lamps.push({ x: tx + 2.6, y: y + 2.4, z: tz, R: 6, c: lin(0xffd9a0), p: 1.0 });
    }
    // solar canopies on poles over the fields
    for (let i = 0; i < 6; i++) { const x = -26 + i * 4.2, z = -22; for (const dx of [-1.6, 1.6]) GS.prism("poles", "poles", K.hexPts(x + dx, z, 0.06), 0, 2.4); GS.box("solar_panel", x, 2.4, z, 4, 0.12, 2.6, 0.0); }
    // the monorail on its poles, curving round
    for (let i = 0; i < 28; i++) { const a = i / 28 * Math.PI * 2, x = Math.cos(a) * 40, z = Math.sin(a) * 40; GS.box("city_panel", x, 7, z, 9.2, 0.5, 1.0, a + Math.PI / 2); if (i % 2 === 0) GS.prism("city_panel", "city_panel", K.hexPts(x, z, 0.1), -1, 7); }
    K.add(GS, g);
    // glass domes over orchards
    const glass = new THREE.MeshStandardMaterial({ color: 0xbfe8e0, roughness: 0.1, metalness: 0.2, transparent: true, opacity: 0.28, side: THREE.DoubleSide, depthWrite: false });
    for (const [dx, dz, r] of [[-22, 10, 7], [6, 24, 5]]) {
      const d = new THREE.Mesh(new THREE.SphereGeometry(r, 24, 12, 0, Math.PI * 2, 0, Math.PI / 2), glass); d.position.set(dx, 0, dz); g.add(d);
      const dGS = new PBD.GeoSet(); for (let k = 0; k < 4; k++) { const ax = dx + Math.cos(k * 1.6) * r * 0.45, az = dz + Math.sin(k * 1.6) * r * 0.45; PBD.tree(dGS, K.hexPts(ax, az), ax, az, 0, k * 13 + dx, "a:bark", "a:leaves"); }
      K.add(dGS, g); lamps.push({ x: dx, y: r * 0.6, z: dz, R: r * 1.4, c: lin(0xfff2c0), p: 0.9 });
    }
    K.models(() => {
      const put = (o, x, z, ry, y = 0) => { o.position.set(x, y, z); o.rotation.y = ry; g.add(o); return o; };
      put(K.prop("power_props", /^windmill_/), 26, -20, 0.4); put(K.prop("power_props", /^windmill_/), 32, -8, 0.9);
      put(K.prop("power_props", /^water_mill_/), -14, 8.6, 0, -1);
      put(K.prop("automation_props", /^noria_/), -4, 8.6, Math.PI / 2, -1);
      for (let i = 0; i < 6; i++) { put(K.prop("wall_props", /^aqueduct_trestle/), -30 + i * 3.2, -32, 0); put(K.prop("automation_props", /^flume/), -30 + i * 3.2, -32, 0, 3.3); }
    });
    return { group: g, lamps, sun: { color: 0xfff6c8, dayI: 1.9, dir: v3(0.5, 0.75, 0.35) }, sky: [0x9fd0e8, 0x0b1426], update() {} };
  };

  // ---- the home planet's tiers for the departure (design 8) ---------------------------------
  // R on the gold-standard ladder: 1200 m (level 9). The far tier: cells four to one, from the
  // camp's edge to 700 m, bent onto the sphere; the planet: its painted map and the air's limb.
  // ---- Sequoia (design 14): Tenebris's sister, after M1. Tan sod (Sequoia has no green grass), a
  // green river with silt banks, giant redwoods two cells thick with a bare bole and a rust-red
  // crown, and pale mushrooms whose caps glow. The game's cells, bark, leaves and textures, tinted.
  K.sequoia = () => {
    const g = new THREE.Group(), GS = new PBD.GeoSet(), lamps = [];
    const tint = (name, col, extra) => PBD.litMaterial(PBD.mat(name).map, col, extra || {});
    const M = { "sq:sod": tint("a:path", 0xe8c890), "sq:sodside": tint("a:dirt", 0xd8b890), "sq:water": tint("still_water", 0x86c47e), "sq:silt": tint("sand", 0xb89a74),
      "sq:bark": tint("a:bark", 0xc07a5a), "sq:crown": tint("a:leaves", 0xc0603a, { side: THREE.DoubleSide }), "sq:stalk": tint("plaster", 0xf0e4d8),
      "sq:cap": tint("plaster", 0xe89aaa, { emissive: new THREE.Color(0x5a1e2c) }) };
    const river = (c, r) => Math.abs(r - Math.round(Math.sin(c * 0.22) * 3) - 4) <= 1;
    const bank = (c, r) => !river(c, r) && (river(c, r - 1) || river(c, r + 1));
    const hgt = (c, r) => river(c, r) ? -1 : Math.floor(n2(c, r, 6) * 2);
    const groves = [];
    for (let r = -20; r <= 20; r++) for (let c = -20; c <= 20; c++) {
      const [x, z] = K.cellXZ(c, r); if (Math.hypot(x, z) > 56) continue;
      const y = hgt(c, r);
      if (river(c, r)) { K.column(GS, "sq:water", "sq:silt", x, z, y - 3, y); continue; }
      K.column(GS, bank(c, r) ? "sq:silt" : "sq:sod", "sq:sodside", x, z, y - 3, y);
      const k = H(c * 7, r * 13);
      if (!bank(c, r) && k > 0.955 && Math.hypot(x, z) > 6) groves.push([x, z, y, c * 41 + r]);
      else if (!bank(c, r) && k > 0.9 && k < 0.92) {   // a mushroom, its cap lit
        const h = 1.5 + H(c, r) * 2.5; K.column(GS, null, "sq:stalk", x, z, y, y + h, 0.16); K.column(GS, "sq:cap", "sq:cap", x, z, y + h, y + h + 0.6, 0.62);
        K.column(GS, "sq:cap", null, x, z, y + h, y + h, 0.62); lamps.push({ x, y: y + h - 0.3, z, R: 5, c: lin(0xff9ab0), p: 0.8 });
      }
    }
    // the redwoods: a bole two cells thick, bare for most of its height, then a crown tapering in tiers
    for (const [x, z, y, id] of groves) {
      const tall = 16 + Math.floor(H(id, 3) * 8);
      K.column(GS, null, "sq:bark", x, z, y, y + tall, 0.62);
      [[1.9, 2], [1.6, 2], [1.25, 2], [0.85, 2], [0.45, 1.5]].reduce((yy, [sc, hh]) => { K.column(GS, "sq:crown", "sq:crown", x, z, yy, yy + hh, sc); return yy + hh; }, y + tall - 4);
    }
    K.add(GS, g, M);
    // the river bank where Quo stops (design 17): cell (0, 6), the river at rows 3 to 5, toward -z
    const [px, pz] = K.cellXZ(0, 6);
    return { group: g, lamps, spot: { x: px, y: hgt(0, 6), z: pz }, sun: { color: 0xffe2b8, dayI: 1.6, dir: v3(0.4, 0.8, 0.3) }, sky: [0xc8a078, 0x1c140c], update() {} };
  };

  K.HOME_R = 1200;
  K.homeFar = () => {
    const g = new THREE.Group(), GS = new PBD.GeoSet(), R = K.HOME_R, S = 4;
    for (let r = -40; r <= 40; r++) for (let c = -40; c <= 40; c++) {
      const [x, z] = K.cellXZ(c, r, S), d = Math.hypot(x, z); if (d < 40 || d > 700) continue;
      const drop = Math.sqrt(R * R - d * d) - R, n = noise(c, r), y = drop + Math.floor(n * 4);
      const top = n > 0.62 ? "a:stone" : n > 0.4 ? "a:grass" : n > 0.34 ? "sand" : "still_water";
      K.column(GS, top, "a:grassside", x, z, y - 8, y, S);
    }
    K.add(GS, g);
    return g;
  };

  window.KITS = K;
})();
