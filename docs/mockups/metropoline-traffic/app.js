// app.js: M42 Metropoline Traffic. One renderer, one 3D view: each tab's scene is made when the tab
// first opens and only the open tab's scene draws. Tabs: four lineups (a landing deck on a tower
// top, the craft hovering over their pads) and the Traffic scene (a grid of avenues between towers,
// the craft flying the grid: one direction per height layer, climb shafts at the nodes).
// The owner's picks per craft (variant, colours, size, verdict, note) live in the page's db,
// collection "craft", one document per craft id.
"use strict";
(function () {
  const $ = id => document.getElementById(id);
  const { DESIGNS, build, look, variants, canvasTex } = window.CRAFT;
  const FAMS = { shuttles: "Shuttles", cars: "Flying cars", cargo: "Couriers and haulers", freighters: "Freighters" };
  const TABS = ["shuttles", "cars", "cargo", "freighters", "traffic"];
  const state = { tab: "shuttles", night: false, picks: {}, sel: {}, dirty: null, turning: false, playing: true, lanes: true };
  const tex = {}; // the game's textures
  let glbMeshes = null;

  // ---- the renderer -----------------------------------------------------------------------------
  const view = $("view");
  const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
  renderer.outputEncoding = THREE.sRGBEncoding;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  view.appendChild(renderer.domElement);
  const camera = new THREE.PerspectiveCamera(40, 1, 0.3, 6000);
  const controls = new THREE.OrbitControls(camera, renderer.domElement);
  controls.maxPolarAngle = Math.PI * 0.495;
  function resize() {
    const w = view.clientWidth, hgt = view.clientHeight;
    renderer.setSize(w, hgt, false); camera.aspect = w / Math.max(1, hgt); camera.updateProjectionMatrix();
  }
  new ResizeObserver(resize).observe(view);

  function gameTex(name, repeat) {
    const t = new THREE.TextureLoader().load("metropoline-traffic/game/" + name + ".png?v=1");
    t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.encoding = THREE.sRGBEncoding;
    if (repeat) { t.wrapS = t.wrapT = THREE.RepeatWrapping; } else t.flipY = false;
    return t;
  }
  for (const n of ["metro_glass", "metro_glass_glow", "metro_hab", "metro_hab_glow", "metro_deck", "metro_roof"]) tex[n] = gameTex(n, true);
  tex.ship = gameTex("metro_ship", false); tex.shipGlow = gameTex("metro_ship_glow", false);

  // the game's five ships from the baked file, each centred on its own origin as the game flies it
  const glbReady = new Promise(res => {
    new THREE.GLTFLoader().load("metropoline-traffic/game/metropoline_ships.gltf.json", g => {
      glbMeshes = {};
      g.scene.traverse(o => { if (o.isMesh) glbMeshes[o.name] = o.geometry; });
      res();
    }, undefined, e => { console.warn("glb", e); res(); });
  });

  // ---- light, sky and haze: one look for every scene ---------------------------------------------
  const glowMats = []; // { mat, day, night }
  function litMat(map, glow, opt = {}) {
    const m = new THREE.MeshStandardMaterial({ map, roughness: opt.rough ?? .85, metalness: opt.metal ?? .1 });
    if (glow) { m.emissiveMap = glow; m.emissive = new THREE.Color(0xffffff); glowMats.push({ mat: m, day: opt.day ?? 0, night: opt.night ?? 1 }); m.emissiveIntensity = state.night ? (opt.night ?? 1) : (opt.day ?? 0); }
    return m;
  }
  function makeWorld(scene, span) {
    const sun = new THREE.DirectionalLight(0xffc890, 1.3);
    sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); sun.shadow.bias = -0.0004; sun.shadow.normalBias = 0.03;
    const sc = sun.shadow.camera; sc.left = sc.bottom = -span; sc.right = sc.top = span; sc.near = 1; sc.far = span * 6;
    sun.position.set(span * 1.2, span * 2, span * .8); scene.add(sun); scene.add(sun.target);
    const hemi = new THREE.HemisphereLight(0xc09468, 0x302418, .85); scene.add(hemi);
    const fog = new THREE.Fog(0xa8835c, span * .8, span * 9); scene.fog = fog;
    return { sun, hemi, fog, lamps: [] };
  }
  function applyTime(w) {
    const n = state.night;
    w.sun.intensity = n ? .05 : 1.3; w.sun.color.set(n ? 0x9a8aa0 : 0xffc890);
    w.hemi.intensity = n ? .3 : .85; w.hemi.color.set(n ? 0x2a1e16 : 0xc09468); w.hemi.groundColor.set(n ? 0x5a3418 : 0x302418);
    const sky = n ? 0x170f0b : 0xa8835c; w.fog.color.set(sky); w.scene.background = new THREE.Color(sky);
    for (const l of w.lamps) l.intensity = n ? l.userData.on : 0;
    for (const g of glowMats) g.mat.emissiveIntensity = n ? g.night : g.day;
    if (w.onTime) w.onTime(n);
  }

  // a tower: four walls with the game's façade at its own scale (12 m a tile across, 24 m up), a roof
  function towerGeo(list) {
    const pos = [], uv = [], nrm = [], idx = [];
    const quad = (a, b, c, d, n, uw, vh, u0 = 0) => {
      const i = pos.length / 3;
      pos.push(...a, ...b, ...c, ...d); nrm.push(...n, ...n, ...n, ...n);
      uv.push(u0, 0, u0 + uw, 0, u0 + uw, vh, u0, vh); idx.push(i, i + 1, i + 2, i, i + 2, i + 3);
    };
    for (const [x, z, w, d, y0, y1] of list) {
      const X0 = x - w / 2, X1 = x + w / 2, Z0 = z - d / 2, Z1 = z + d / 2, vh = (y1 - y0) / 24, u0 = ((x * 7 + z * 3) % 5) / 5;
      quad([X0, y0, Z1], [X1, y0, Z1], [X1, y1, Z1], [X0, y1, Z1], [0, 0, 1], w / 12, vh, u0);
      quad([X1, y0, Z0], [X0, y0, Z0], [X0, y1, Z0], [X1, y1, Z0], [0, 0, -1], w / 12, vh, u0);
      quad([X1, y0, Z1], [X1, y0, Z0], [X1, y1, Z0], [X1, y1, Z1], [1, 0, 0], d / 12, vh, u0);
      quad([X0, y0, Z0], [X0, y0, Z1], [X0, y1, Z1], [X0, y1, Z0], [-1, 0, 0], d / 12, vh, u0);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(idx); return g;
  }
  function roofGeo(list, rep) {
    const pos = [], uv = [], nrm = [], idx = [];
    for (const [x, z, w, d, , y1] of list) {
      const i = pos.length / 3;
      pos.push(x - w / 2, y1, z + d / 2, x + w / 2, y1, z + d / 2, x + w / 2, y1, z - d / 2, x - w / 2, y1, z - d / 2);
      nrm.push(0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0);
      uv.push((x - w / 2) / rep, (z + d / 2) / rep, (x + w / 2) / rep, (z + d / 2) / rep, (x + w / 2) / rep, (z - d / 2) / rep, (x - w / 2) / rep, (z - d / 2) / rep);
      idx.push(i, i + 1, i + 2, i, i + 2, i + 3);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(idx); return g;
  }
  let rs = 1; const rnd = () => (rs = (Math.imul(rs, 1664525) + 1013904223) >>> 0) / 4294967296;
  function addTowers(scene, list) {
    const glass = list.filter((_, i) => i % 3 !== 2), hab = list.filter((_, i) => i % 3 === 2);
    const gm = litMat(tex.metro_glass, tex.metro_glass_glow, { rough: .55, metal: .3, day: .05, night: .42 });
    const hm = litMat(tex.metro_hab, tex.metro_hab_glow, { day: .03, night: .4 });
    const a = new THREE.Mesh(towerGeo(glass), gm), b = new THREE.Mesh(towerGeo(hab), hm);
    const r = new THREE.Mesh(roofGeo(list, 3), litMat(tex.metro_roof));
    for (const m of [a, b, r]) { m.receiveShadow = true; scene.add(m); }
  }
  // a glow sprite for running lights and lamp heads
  const dotTex = (() => {
    const c = document.createElement("canvas"); c.width = c.height = 32; const g = c.getContext("2d");
    const gr = g.createRadialGradient(16, 16, 0, 16, 16, 16); gr.addColorStop(0, "rgba(255,255,255,1)"); gr.addColorStop(.25, "rgba(255,255,255,.7)"); gr.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = gr; g.fillRect(0, 0, 32, 32); return new THREE.CanvasTexture(c);
  })();
  const poolTex = (() => {
    const c = document.createElement("canvas"); c.width = c.height = 64; const g = c.getContext("2d");
    const gr = g.createRadialGradient(32, 32, 0, 32, 32, 32); gr.addColorStop(0, "rgba(255,200,140,.38)"); gr.addColorStop(.5, "rgba(255,170,100,.18)"); gr.addColorStop(1, "rgba(255,160,90,0)");
    g.fillStyle = gr; g.fillRect(0, 0, 64, 64); return new THREE.CanvasTexture(c);
  })();

  // ---- a craft in the world ---------------------------------------------------------------------
  // returns a group: mesh (nose along +x), running-light sprites; rebuilt when its look changes
  const built = {}; // id -> { key, b }
  function craftParts(d) {
    const lk = look(d, state.picks[d.id]);
    const key = [lk.variant, lk.hull, lk.accent, lk.light].join("|");
    if (built[d.id] && built[d.id].key === key) return { lk, b: built[d.id].b };
    const b = build(d, lk, glbMeshes);
    if (b.game) b.mat = litMat(tex.ship, tex.shipGlow, { rough: .7, metal: .2, day: .15, night: 1.4 });
    else b.mat = litMat(b.map, b.glow, { rough: .6, metal: .25, day: .15, night: 1.4 });
    b.geo.computeBoundingBox();
    built[d.id] = { key, b };
    return { lk, b };
  }
  function craftObject(d) {
    const { lk, b } = craftParts(d);
    const g = new THREE.Group();
    const m = new THREE.Mesh(b.geo, b.mat); m.castShadow = true; m.receiveShadow = true;
    const bb = b.geo.boundingBox;
    m.position.set(-(bb.min.x + bb.max.x) / 2, -bb.min.y, 0);
    g.add(m);
    // running lights at the hull's widest point, red to port and green to starboard
    const pa = b.geo.attributes.position; let best = 0, bi = 0;
    for (let i = 0; i < pa.count; i++) if (Math.abs(pa.getZ(i)) > best) { best = Math.abs(pa.getZ(i)); bi = i; }
    const lx = pa.getX(bi) + m.position.x, ly = pa.getY(bi) + m.position.y;
    const len = bb.max.x - bb.min.x, s = Math.max(.25, Math.min(2.2, len * .03));
    for (const [z, col] of [[best + .05, 0x46ff78], [-best - .05, 0xff4034]]) {
      const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: dotTex, color: col, blending: THREE.AdditiveBlending, depthWrite: false, fog: false }));
      sp.position.set(lx, ly, z); sp.scale.setScalar(s); sp.userData.nav = true; g.add(sp);
    }
    g.userData = { d, len, height: bb.max.y - bb.min.y, width: 2 * best, mesh: m };
    g.scale.setScalar(lk.size);
    setNavVisible(g);
    return g;
  }
  function setNavVisible(g) { g.traverse(o => { if (o.userData && o.userData.nav) o.visible = state.night; }); }

  // ---- the lineups ------------------------------------------------------------------------------
  const scenes = {};
  function padTex() {
    const c = document.createElement("canvas"); c.width = c.height = 64; const g = c.getContext("2d");
    g.clearRect(0, 0, 64, 64); g.strokeStyle = "rgba(208,160,80,.5)"; g.lineWidth = 2;
    g.beginPath(); for (let i = 0; i <= 6; i++) { const a = i / 6 * Math.PI * 2 + Math.PI / 6; g.lineTo(32 + Math.cos(a) * 29, 32 + Math.sin(a) * 29); } g.stroke();
    g.fillStyle = "rgba(208,160,80,.6)"; for (let i = 0; i < 6; i++) { const a = i / 6 * Math.PI * 2 + Math.PI / 6; g.fillRect(32 + Math.cos(a) * 24 - 1, 32 + Math.sin(a) * 24 - 1, 2, 2); }
    const t = new THREE.CanvasTexture(c); t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; return t;
  }
  function lineup(fam) {
    const list = DESIGNS.filter(d => d.fam === fam);
    const scene = new THREE.Scene();
    const objs = list.map(craftObject);
    // a row, side by side, noses toward the viewer (+z)
    const gap = fam === "cars" ? 3 : fam === "freighters" ? 10 : 6;
    let x = 0; const xs = [];
    for (const o of objs) { const w = Math.max(o.userData.width, o.userData.len * .45) * o.scale.x; xs.push(x + w / 2); x += w + gap; }
    const rowW = x - gap, maxLen = Math.max(...objs.map(o => o.userData.len * o.scale.x));
    const span = Math.max(rowW, maxLen) * .8 + 20;
    const w = makeWorld(scene, span); w.scene = scene;
    // the deck: a tower's roof, the game's deck plates
    const deckW = rowW + 60, deckD = maxLen * 1.8 + 50;
    const dt = gameTex("metro_deck", true); dt.repeat.set(deckW / 3, deckD / 3);
    const deck = new THREE.Mesh(new THREE.BoxGeometry(deckW, 4, deckD), litMat(dt)); deck.position.y = -2; deck.receiveShadow = true; scene.add(deck);
    // the tower under it and the city round it
    rs = fam.length * 977;
    const towers = [[0, 0, deckW * .9, deckD * .9, -400, -4]];
    for (let i = 0; i < 46; i++) {
      const a = rnd() * Math.PI * 2, r = Math.max(deckW, deckD) * (.75 + rnd() * 2.2);
      const tw = 18 + rnd() * 30;
      towers.push([Math.cos(a) * r, -Math.sin(a) * r - deckD * .2, tw, tw * (.7 + rnd() * .6), -400, -60 + rnd() * (rnd() < .3 ? 260 : 120)]);
    }
    addTowers(scene, towers);
    const pt = padTex();
    objs.forEach((o, i) => {
      o.position.set(xs[i] - rowW / 2, 0, 0); o.rotation.y = -Math.PI / 2;
      const hover = Math.max(1.2, o.userData.height * .6) * o.scale.x;
      o.userData.hover = hover; o.position.y = hover; o.userData.home = o.position.clone();
      scene.add(o);
      const L = o.userData.len * o.scale.x;
      const pad = new THREE.Mesh(new THREE.PlaneGeometry(L * 1.15, L * 1.15), new THREE.MeshStandardMaterial({ map: pt, transparent: true, depthWrite: false, roughness: 1 }));
      pad.rotation.x = -Math.PI / 2; pad.position.set(o.position.x, .02, 0); scene.add(pad);
      // two lamps per pad, warm pools at night; a lamp head, a post of fin metal
      for (const sx of [-1, 1]) {
        const lx = o.position.x + sx * Math.max(o.userData.width * o.scale.x * .55 + 1, L * .3), lz = -L * .5;
        const postH = Math.min(9, 2.4 + L * .08);
        const post = new THREE.Mesh(new THREE.CylinderGeometry(.09, .16, postH, 8), litMat(tex.metro_deck)); post.position.set(lx, postH / 2, lz); post.castShadow = true; scene.add(post);
        const head = new THREE.Sprite(new THREE.SpriteMaterial({ map: dotTex, color: 0xffc98a, blending: THREE.AdditiveBlending, depthWrite: false }));
        head.position.set(lx, postH + .1, lz); head.scale.setScalar(.9); head.userData.nav = true; scene.add(head);
        const l = new THREE.PointLight(0xffc98a, 0, Math.max(14, L * 1.1), 1.6); l.position.set(lx, postH, lz); l.userData.on = 2.2; scene.add(l); w.lamps.push(l);
      }
      // the craft's own light on the deck under it
      const ul = new THREE.PointLight(new THREE.Color(look(o.userData.d, state.picks[o.userData.d.id]).light), 0, Math.max(6, L * .5), 2);
      ul.position.set(0, -.5, 0); ul.userData.on = 1.2; o.add(ul); w.lamps.push(ul); o.userData.under = ul;
    });
    const sc = { scene, w, objs, list, fam, rowW, maxLen };
    w.onTime = n => { scene.traverse(o => { if (o.userData && o.userData.nav) o.visible = n; }); };
    applyTime(w);
    return sc;
  }
  function frameAll(sc) {
    const r = (Math.max(sc.rowW * .8, sc.maxLen * 1.1) + 4) * Math.max(1, 1.5 / camera.aspect);
    camera.position.set(r * .35, r * .5, r * 1.25); controls.target.set(0, sc.maxLen * .1, 0); controls.update();
  }
  function frameOne(sc, o) {
    const L = o.userData.len * o.scale.x * Math.max(1, 1.2 / camera.aspect);
    controls.target.set(o.position.x, o.position.y + o.userData.height * .4 * o.scale.x, o.position.z);
    camera.position.set(o.position.x + L * .75, o.position.y + L * .42, o.position.z + L * 1.05); controls.update();
  }
  function refreshCraft(sc, d) {
    const i = sc.objs.findIndex(o => o.userData.d === d); if (i < 0) return;
    const old = sc.objs[i], o = craftObject(d);
    o.position.copy(old.userData.home); o.rotation.copy(old.rotation);
    const hover = Math.max(1.2, o.userData.height * .6) * o.scale.x; o.position.y = hover; o.userData.home = o.position.clone();
    const ul = old.userData.under; old.remove(ul); o.add(ul); ul.color.set(look(d, state.picks[d.id]).light); o.userData.under = ul;
    sc.scene.remove(old); sc.scene.add(o); sc.objs[i] = o;
    o.traverse(c => { if (c.userData && c.userData.nav) c.visible = state.night; });
  }

  // ---- the traffic scene: Metropoline's grid ------------------------------------------------------
  // Nodes every P m on both axes; avenues run along x and z between the blocks. Each band holds four
  // layers, one direction each (+x, -x, +z, -z). A craft flies its layer to a node; to turn it enters
  // the node's climb shaft, climbs or drops to the new direction's layer, and leaves along it.
  const P = 120, NODES = 3, AVE = 48; // nodes -3..3, avenues 48 m across
  const BANDS = {
    low: { ys: [26, 32, 38, 44], speed: 26, fams: ["cars"], ids: ["drone"] },
    mid: { ys: [66, 74, 82, 90], speed: 20, fams: ["shuttles", "cargo"], ids: [] },
    high: { ys: [176, 190, 204, 218], speed: 12, fams: ["freighters"], ids: [] },
  };
  const DIRS = [[1, 0], [-1, 0], [0, 1], [0, -1]];
  const DIRNAME = ["east", "west", "north", "south"];
  const LAYER_COL = [0xffbe68, 0x70dece, 0xff8a5a, 0xb8c8ff];
  function traffic() {
    const scene = new THREE.Scene();
    const span = P * NODES;
    const w = makeWorld(scene, span * 1.2); w.scene = scene;
    w.fog.near = span * .6; w.fog.far = span * 4.2;
    const st = gameTex("metro_street", true); st.repeat.set(span, span);
    const stg = gameTex("metro_street_glow", true); stg.repeat.copy(st.repeat);
    const ground = new THREE.Mesh(new THREE.PlaneGeometry(span * 3, span * 3), litMat(st, stg, { day: 0, night: .25 }));
    ground.rotation.x = -Math.PI / 2; ground.receiveShadow = true; scene.add(ground);
    // towers in the blocks: kept under the high band, a few landmarks through it, set back from the avenues
    rs = 4004; const towers = [];
    for (let i = -NODES - 2; i < NODES + 2; i++) for (let j = -NODES - 2; j < NODES + 2; j++) {
      const cx = (i + .5) * P, cz = (j + .5) * P, blk = P - AVE;
      const n = rnd() < .5 ? 1 : 4;
      if (n === 1) { const tw = blk * (.6 + rnd() * .35); towers.push([cx, cz, tw, tw * (.8 + rnd() * .2), 0, rnd() < .07 ? 300 + rnd() * 60 : 70 + rnd() * 90]); }
      else for (const [ox, oz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { const tw = blk * .42; towers.push([cx + ox * blk * .25, cz + oz * blk * .25, tw * (.7 + rnd() * .3), tw * (.7 + rnd() * .3), 0, 24 + rnd() * 110]); }
    }
    addTowers(scene, towers);
    // street-lamp pools along every avenue, and their heads
    const pools = []; for (let k = -NODES - 1; k <= NODES + 1; k++) for (let t = -span * 1.3; t <= span * 1.3; t += 24) for (const s of [-AVE / 2 + 4, AVE / 2 - 4]) { pools.push([k * P + s, t]); pools.push([t, k * P + s]); }
    const poolM = new THREE.MeshBasicMaterial({ map: poolTex, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, fog: true });
    const poolI = new THREE.InstancedMesh(new THREE.PlaneGeometry(22, 22).rotateX(-Math.PI / 2), poolM, pools.length);
    const headI = new THREE.InstancedMesh(new THREE.PlaneGeometry(1.4, 1.4), new THREE.MeshBasicMaterial({ map: dotTex, color: 0xffc98a, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }), pools.length);
    const mm = new THREE.Matrix4();
    pools.forEach(([x, z], i) => { mm.makeTranslation(x, .05, z); poolI.setMatrixAt(i, mm); mm.makeTranslation(x, 7, z); headI.setMatrixAt(i, mm); });
    headI.onBeforeRender = (r, s, cam) => { headI.quaternion.copy(cam.quaternion); };
    scene.add(poolI); scene.add(headI);
    // the lanes: faint lines down every avenue at each layer, coloured by direction, and the shafts'
    // beacons at every node, one per layer
    const lanePos = [], laneCol = [], beac = [], beacCol = [];
    for (const band of Object.values(BANDS)) band.ys.forEach((y, li) => {
      const c = new THREE.Color(LAYER_COL[li]);
      for (let k = -NODES; k <= NODES; k++) {
        if (li < 2) { lanePos.push(-span, y, k * P, span, y, k * P); } else { lanePos.push(k * P, y, -span, k * P, y, span); }
        laneCol.push(c.r, c.g, c.b, c.r, c.g, c.b);
      }
      for (let i = -NODES; i <= NODES; i++) for (let j = -NODES; j <= NODES; j++) { beac.push(i * P, y, j * P); beacCol.push(c.r, c.g, c.b); }
    });
    const lg = new THREE.BufferGeometry(); lg.setAttribute("position", new THREE.Float32BufferAttribute(lanePos, 3)); lg.setAttribute("color", new THREE.Float32BufferAttribute(laneCol, 3));
    const lanes = new THREE.LineSegments(lg, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: .28, depthWrite: false }));
    const bg = new THREE.BufferGeometry(); bg.setAttribute("position", new THREE.Float32BufferAttribute(beac, 3)); bg.setAttribute("color", new THREE.Float32BufferAttribute(beacCol, 3));
    const beacons = new THREE.Points(bg, new THREE.PointsMaterial({ map: dotTex, size: 2.2, vertexColors: true, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }));
    // the shafts themselves: a thin column of light at each node through the bands
    const shaftPos = [];
    for (let i = -NODES; i <= NODES; i++) for (let j = -NODES; j <= NODES; j++) for (const band of Object.values(BANDS)) shaftPos.push(i * P, band.ys[0] - 3, j * P, i * P, band.ys[3] + 3, j * P);
    const sg = new THREE.BufferGeometry(); sg.setAttribute("position", new THREE.Float32BufferAttribute(shaftPos, 3));
    const shafts = new THREE.LineSegments(sg, new THREE.LineBasicMaterial({ color: 0xffe2b8, transparent: true, opacity: .35, depthWrite: false }));
    const guides = new THREE.Group(); guides.add(lanes, beacons, shafts); scene.add(guides);

    // the craft: each band's designs, cloned and set flying
    rs = 77; const agents = [];
    const counts = { cars: 150, shuttles: 34, cargo: 44, freighters: 14 };
    for (const [bk, band] of Object.entries(BANDS)) {
      const pool = DESIGNS.filter(d => band.fams.includes(d.fam) || band.ids.includes(d.id)).filter(d => !(bk === "mid" && d.id === "drone"));
      const n = band.fams.reduce((a, f) => a + counts[f], 0) + (band.ids.length ? 30 : 0);
      for (let i = 0; i < n; i++) {
        const d = pool[Math.floor(rnd() * pool.length)];
        const o = craftObject(d);
        const dir = Math.floor(rnd() * 4), ni = Math.floor(rnd() * (2 * NODES + 1)) - NODES, nj = Math.floor(rnd() * (2 * NODES + 1)) - NODES;
        const a = { o, d, band, dir, node: [ni, nj], t: rnd(), state: "lane", next: null, y: band.ys[dir], speed: band.speed * (.85 + rnd() * .3), yaw: 0 };
        if (!inGrid(ni + DIRS[dir][0], nj + DIRS[dir][1])) a.dir = dir ^ 1;
        a.y = band.ys[a.dir]; a.yaw = yawOf(a.dir); planNext(a);
        o.traverse(c => { if (c.isMesh) c.castShadow = false; if (c.isSprite) c.scale.multiplyScalar(3.5); });
        scene.add(o); agents.push(a);
      }
    }
    const sc = { scene, w, agents, guides, span };
    w.onTime = n => { poolI.visible = headI.visible = n; for (const a of agents) a.o.traverse(o => { if (o.userData && o.userData.nav) o.visible = n; }); };
    applyTime(w);
    step(sc, 0);
    return sc;
  }
  const inGrid = (i, j) => Math.abs(i) <= NODES && Math.abs(j) <= NODES;
  const yawOf = dir => Math.atan2(-DIRS[dir][1], DIRS[dir][0]);
  // at the node ahead: carry on, or turn (one of the other three ways that stays on the grid)
  function planNext(a) {
    const [i, j] = a.node, ti = i + DIRS[a.dir][0], tj = j + DIRS[a.dir][1];
    const ahead = inGrid(ti + DIRS[a.dir][0], tj + DIRS[a.dir][1]);
    if (ahead && rnd() > .3) { a.next = a.dir; return; }
    const opts = [0, 1, 2, 3].filter(k => k !== a.dir && inGrid(ti + DIRS[k][0], tj + DIRS[k][1]));
    a.next = opts[Math.floor(rnd() * opts.length)];
  }
  function step(sc, dt) {
    for (const a of sc.agents) {
      const [i, j] = a.node;
      if (a.state === "lane") {
        const turning = a.next !== a.dir;
        // ease into the node when it will turn there
        const slow = turning ? Math.max(.25, Math.min(1, (1 - a.t) * 3)) : 1;
        a.t += dt * a.speed * slow / P;
        if (a.t >= 1) {
          a.node = [i + DIRS[a.dir][0], j + DIRS[a.dir][1]]; a.t = 0;
          if (turning) { a.state = "shaft"; a.y0 = a.y; a.yaw0 = a.yaw; a.s = 0; }
          else planNext(a);
        }
      } else {
        // in the node's shaft: climb or drop to the new layer, turning on the spot
        const ty = a.band.ys[a.next], dy = ty - a.y0, dur = Math.max(1.2, Math.abs(dy) / 6);
        a.s = Math.min(1, a.s + dt / dur);
        const e = a.s * a.s * (3 - 2 * a.s);
        a.y = a.y0 + dy * e;
        let dyaw = yawOf(a.next) - a.yaw0; dyaw = Math.atan2(Math.sin(dyaw), Math.cos(dyaw));
        a.yaw = a.yaw0 + dyaw * Math.min(1, e * 1.4);
        if (a.s >= 1) { a.dir = a.next; a.state = "lane"; a.t = 0; a.yaw = yawOf(a.dir); planNext(a); }
      }
      const [ni, nj] = a.node, dd = DIRS[a.dir];
      const x = (ni + (a.state === "lane" ? dd[0] * a.t : 0)) * P, z = (nj + (a.state === "lane" ? dd[1] * a.t : 0)) * P;
      a.o.position.set(x, a.y - a.o.userData.height * a.o.scale.x * .5, z);
      a.o.rotation.y = a.yaw;
    }
  }
  const VIEWS = {
    avenue: [[-P * 1.9, 46, 12], [P * .5, 52, 0]],
    node: [[P * .75, 118, 14], [0, 58, 0]],
    above: [[P * 2.6, P * 3.2, P * 3.0], [0, 40, 0]],
  };
  function trafficView(k) { const [p, t] = VIEWS[k]; camera.position.set(...p); controls.target.set(...t); controls.update(); }

  // ---- the UI -----------------------------------------------------------------------------------
  let active = null;
  function openTab(t) {
    if (!TABS.includes(t)) t = "shuttles";
    state.tab = t;
    for (const b of document.querySelectorAll("nav.tabs button")) b.setAttribute("aria-selected", b.dataset.tab === t ? "true" : "false");
    $("panel-craft").hidden = t === "traffic"; $("panel-traffic").hidden = t !== "traffic";
    if (!scenes[t]) scenes[t] = t === "traffic" ? traffic() : lineup(t);
    active = scenes[t];
    applyTime(active.w);
    camera.far = t === "traffic" ? 6000 : 4000; camera.updateProjectionMatrix();
    if (t === "traffic") trafficView("avenue");
    else { renderList(); const o = active.objs.find(o => o.userData.d.id === state.sel[t]); o ? frameOne(active, o) : frameAll(active); }
    if (location.hash.slice(1) !== t) history.replaceState(null, "", "#" + t);
  }
  function renderList() {
    const fam = state.tab, ul = $("craft-list"); ul.textContent = "";
    for (const d of DESIGNS.filter(d => d.fam === fam)) {
      const b = document.createElement("button"); b.type = "button"; b.className = "chip";
      b.setAttribute("aria-pressed", state.sel[fam] === d.id ? "true" : "false");
      b.textContent = d.name;
      const pk = state.picks[d.id];
      if (d.game) { const s = document.createElement("span"); s.className = "badge"; s.textContent = "in game"; b.appendChild(s); }
      if (pk && pk.verdict) { const s = document.createElement("span"); s.className = "v v-" + pk.verdict; s.textContent = pk.verdict; b.appendChild(s); }
      b.addEventListener("click", () => select(d.id));
      ul.appendChild(b);
    }
    renderEditor();
  }
  function select(id) {
    state.sel[state.tab] = id === state.sel[state.tab] ? null : id;
    state.dirty = null; state.turning = false; $("turn").setAttribute("aria-pressed", "false");
    const o = active.objs.find(o => o.userData.d.id === state.sel[state.tab]);
    for (const x of active.objs) x.rotation.y = -Math.PI / 2;
    o ? frameOne(active, o) : frameAll(active);
    renderList();
  }
  function current() { return DESIGNS.find(d => d.id === state.sel[state.tab]); }
  function renderEditor() {
    const d = current(); $("editor").hidden = !d; $("pick-hint").hidden = !!d;
    if (!d) return;
    const lk = state.dirty && state.dirty.id === d.id ? state.dirty.lk : look(d, state.picks[d.id]);
    $("e-name").textContent = d.name; $("e-role").textContent = d.role;
    $("e-game").hidden = !d.game;
    const seg = $("e-variant"); seg.textContent = "";
    for (const [k, label] of variants(d)) {
      const b = document.createElement("button"); b.type = "button"; b.textContent = label; b.setAttribute("aria-pressed", lk.variant === k ? "true" : "false");
      b.addEventListener("click", () => change(d, { variant: k })); seg.appendChild(b);
    }
    $("e-variant-row").hidden = variants(d).length < 2;
    const gameLook = d.game && lk.variant === "game";
    for (const k of ["hull", "accent", "light"]) { $("e-" + k).value = lk[k]; $("e-" + k).disabled = gameLook; }
    $("e-colours-note").hidden = !gameLook;
    $("e-size").value = lk.size; $("e-size-v").textContent = Math.round(lk.size * 100) + "%";
    $("e-len").textContent = (d.st[d.st.length - 1][0] * lk.size).toFixed(1) + " m";
    for (const b of document.querySelectorAll("#e-verdict button")) b.setAttribute("aria-pressed", lk.verdict === b.dataset.v ? "true" : "false");
    if (document.activeElement !== $("e-note")) $("e-note").value = lk.note;
    $("e-save").disabled = !(state.dirty && state.dirty.id === d.id);
  }
  function change(d, patch) {
    const base = state.dirty && state.dirty.id === d.id ? state.dirty.lk : look(d, state.picks[d.id]);
    const lk = Object.assign({}, base, patch);
    state.dirty = { id: d.id, lk };
    // preview: the scene shows the unsaved look
    const saved = state.picks[d.id]; state.picks[d.id] = lk;
    if (scenes[d.fam]) refreshCraft(scenes[d.fam], d);
    state.picks[d.id] = saved;
    if (!saved) delete state.picks[d.id];
    if ("size" in patch && active.objs) { const o = active.objs.find(o => o.userData.d === d); if (o) frameOne(active, o); }
    renderEditor(); setStatus("Not saved yet");
  }
  for (const k of ["hull", "accent", "light"]) $("e-" + k).addEventListener("input", e => current() && change(current(), { [k]: e.target.value }));
  $("e-size").addEventListener("input", e => current() && change(current(), { size: +e.target.value }));
  $("e-note").addEventListener("input", e => current() && change(current(), { note: e.target.value }));
  for (const b of document.querySelectorAll("#e-verdict button")) b.addEventListener("click", () => {
    const d = current(); if (!d) return; const lk = state.dirty && state.dirty.id === d.id ? state.dirty.lk : look(d, state.picks[d.id]);
    change(d, { verdict: lk.verdict === b.dataset.v ? "" : b.dataset.v });
  });
  $("e-reset").addEventListener("click", () => {
    const d = current(); if (!d) return;
    change(d, { hull: d.hull, accent: d.accent, light: d.light, size: 1, variant: d.game ? "game" : "a" });
  });

  // ---- saving: the page's db ---------------------------------------------------------------------
  let db = null;
  function setStatus(s) { $("e-status").textContent = s; }
  $("e-save").addEventListener("click", async () => {
    const d = current(); if (!d || !state.dirty) return;
    const lk = state.dirty.lk;
    const data = { hull: lk.hull, accent: lk.accent, light: lk.light, size: lk.size, variant: lk.variant, verdict: lk.verdict, note: String(lk.note || "").slice(0, 2000), updatedAt: new Date().toISOString() };
    if (!db) { setStatus("Can't save here. Open the published page, signed in."); return; }
    setStatus("Saving...");
    try { await db.collection("craft").doc(d.id).set(data); state.picks[d.id] = data; state.dirty = null; setStatus("Saved"); renderList(); }
    catch (e) { setStatus("Not saved: " + (e && e.code === "not_granted" ? "you can view this page but not edit it" : "try again")); }
  });
  (async () => {
    try { db = window.claude && window.claude.use ? await window.claude.use("db") : null; } catch (e) { db = null; }
    if (!db) return;
    db.collection("craft").onSnapshot(s => {
      for (const doc of s.docs) state.picks[doc.id] = doc.data();
      for (const d of DESIGNS) if (scenes[d.fam] && !(state.dirty && state.dirty.id === d.id)) refreshCraft(scenes[d.fam], d);
      if (state.tab !== "traffic") renderList();
    }, () => {});
  })();

  // ---- day and night, turn, traffic controls -----------------------------------------------------
  function setNight(n) {
    state.night = n;
    $("t-day").setAttribute("aria-pressed", n ? "false" : "true"); $("t-night").setAttribute("aria-pressed", n ? "true" : "false");
    if (active) applyTime(active.w);
  }
  $("t-day").addEventListener("click", () => setNight(false));
  $("t-night").addEventListener("click", () => setNight(true));
  $("turn").addEventListener("click", () => { state.turning = !state.turning; $("turn").setAttribute("aria-pressed", state.turning ? "true" : "false"); });
  $("lineup").addEventListener("click", () => { state.sel[state.tab] = null; for (const x of active.objs) x.rotation.y = -Math.PI / 2; frameAll(active); renderList(); });
  $("play").addEventListener("click", () => { state.playing = !state.playing; $("play").textContent = state.playing ? "Pause" : "Play"; $("play").setAttribute("aria-pressed", state.playing ? "true" : "false"); });
  $("lanes").addEventListener("click", () => { state.lanes = !state.lanes; $("lanes").setAttribute("aria-pressed", state.lanes ? "true" : "false"); if (scenes.traffic) scenes.traffic.guides.visible = state.lanes; });
  for (const b of document.querySelectorAll("[data-view]")) b.addEventListener("click", () => trafficView(b.dataset.view));
  for (const b of document.querySelectorAll("nav.tabs button")) b.addEventListener("click", () => openTab(b.dataset.tab));
  window.addEventListener("hashchange", () => openTab(location.hash.slice(1)));
  renderer.domElement.addEventListener("click", e => {
    if (!active || !active.objs) return;
    const r = renderer.domElement.getBoundingClientRect();
    const ray = new THREE.Raycaster(); ray.setFromCamera({ x: (e.clientX - r.left) / r.width * 2 - 1, y: -(e.clientY - r.top) / r.height * 2 + 1 }, camera);
    const hit = ray.intersectObjects(active.objs.map(o => o.userData.mesh))[0];
    if (hit) { const o = active.objs.find(o => o.userData.mesh === hit.object); if (o && state.sel[state.tab] !== o.userData.d.id) select(o.userData.d.id); }
  });

  // the info modal: closes with its ✕, Esc or a tap outside
  const modal = $("modal");
  $("info").addEventListener("click", () => modal.showModal());
  $("mclose").addEventListener("click", () => modal.close());
  modal.addEventListener("click", e => { if (e.target === modal) modal.close(); });

  let last = performance.now();
  function frame(now) {
    const dt = Math.min(.05, (now - last) / 1000); last = now;
    if (active) {
      if (active.agents && state.playing) step(active, dt);
      if (state.turning && active.objs) { const o = active.objs.find(o => o.userData.d.id === state.sel[state.tab]); if (o) o.rotation.y += dt * .5; }
      renderer.render(active.scene, camera);
    }
    requestAnimationFrame(frame);
  }
  // test hooks for the screenshot script
  window.M42 = { openTab, setNight, select, trafficView, frameAll: () => frameAll(active), step: s => active && active.agents && step(active, s), state };
  glbReady.then(() => { resize(); openTab(location.hash.slice(1)); requestAnimationFrame(frame); });
})();
