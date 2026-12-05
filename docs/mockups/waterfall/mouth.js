// The Mouth tab of the waterfall look mockup (openspec/changes/rivers-reach-the-sea, design 9.4; CLAUDE.md,
// "Waterfalls are designed in a mockup first"). The owner, 2026-12-05, on a version 17 world at --at 13.620 8.303:
// "where river meets ocean can be done better".
//
// The scene is the owner's mouth as the generator makes it, measured (design 9.2): a river on a plateau at +18 m
// that falls into a sea-level canyon in four flat pools (+18, +10, +5, +3), the fall's spill running down the
// canyon's slot as flowing water on the sea's layer (drawn 0.91 m down to 0.07 m over the sea), and the bay.
// Cells are the game's: 2.833 m flat to flat, 1 m layers. The water is drawn by the Look tab's port of the game's
// shader (water.wgsl at dc0c5cb, `waterMaterial`), unchanged for "today"; the proposed terms are added in their own
// block, and only run when their toggle is on. Needs waterfall.js (PBDFallsCore) and three.js r128 before it.
(function () {
"use strict";
const {HW, HR, DIRS, cx, cz, cornerXZ, sideN, key, hexDist, groundMesh, waterMaterial, splashPoints, rainLines, lampMesh} = window.PBDFallsCore;
const GRID = 28;
const DEEP = -14;
// The spill as the game draws it at the owner's mouth (design 9.2), from the fall's foot to its tip, metres over the sea.
const SPILL = [0.91, 0.69, 0.55, 0.42, 0.30, 0.17, 0.07];
// How fast a top's waves stream (water_flow.rs: PAN_K * clamp(slope / PAN_SLOPE, 0.35, 1.5) / SHADER_FLOW).
const panOf = slope => 1.6 * Math.min(1.5, Math.max(0.35, slope / 0.12)) / 0.35;
const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

// ---------------- the world for a variant ----------------
// variant: "today" (the four pools), "onefall" (one fall into the canyon), "rapids" (the drop as rapids);
// estuary: the mouth's bed widened and shallowed, its banks stepped down to the beach (a3).
function world(variant, estuary) {
  const water = new Map();
  const put = (q, r, level, flat, spill, flowS) => water.set(key(q, r), {q, r, level, flat, spill, flowS});
  let footQ;
  if (variant === "onefall") {
    for (let q = -26; q <= -4; q++) put(q, 0, 18, true, false, 0);
    footQ = -3;
  } else if (variant === "rapids") {
    for (let q = -26; q <= -5; q++) { const L = Math.min(18, -q - 4); put(q, 0, L, L === 18, false, L === 18 ? 0 : panOf(1 / HW)); }
    footQ = -4;
  } else {
    for (let q = -26; q <= -8; q++) put(q, 0, 18, true, false, 0);
    put(-7, 0, 10, true, false, 0); put(-6, 0, 10, true, false, 0); put(-5, 0, 5, true, false, 0); put(-4, 0, 3, true, false, 0);
    footQ = -3;
  }
  // The spill: flowing water on the sea's layer from the foot to the bay, levels falling a step a cell.
  const n = 4 - footQ;
  for (let i = 0; i < n; i++) {
    const level = n === SPILL.length ? SPILL[i] : SPILL[0] + (SPILL[SPILL.length - 1] - SPILL[0]) * i / (n - 1);
    put(footQ + i, 0, level, false, true, panOf(0.84 / (n * HW)));
  }
  const widthAt = q => !estuary ? 0 : q < -1 ? 0 : q < 1 ? 1 : 2;     // the estuary's half width, cells
  const wallAt = q => q <= -1 ? 20 : [14, 9, 5, 2][q];
  function ground(q, r) {
    if (hexDist(q, r) > GRID) return null;
    const w = water.get(key(q, r));
    if (w) {
      if (w.spill) return estuary && q >= 0 ? -1 : (q === footQ ? -5 : -3);
      return Math.floor(w.level) - 2;
    }
    if (q >= -1 && q <= 3 && Math.abs(r) <= 4) {
      // The canyon's mouth.
      const half = widthAt(q);
      if (Math.abs(r) <= half) return -1;                                          // the estuary's shallows
      if (!estuary && Math.abs(r) === 1) return 1;                                 // the measured sand banks
      const wall = wallAt(q);
      // With the estuary, banks stepped down to the beach a layer a cell instead of the canyon's cliff.
      return estuary ? Math.min(wall, Math.abs(r) - half) : wall;
    }
    // The canyon's floor beside the river: a layer over its water (sand banks beside the spill).
    const beside = Math.abs(r) === 1 && water.get(key(q, 0));
    if (beside) return beside.spill ? 1 : Math.ceil(beside.level) + 1;
    // The coast: a cliff of the plateau, a strip of beach under it, the sea shelving off.
    const x = cx(q, r), z = cz(r);
    if (x < 9) return 20;
    if (x < 14 && Math.abs(z) > 7) return 1;
    return x < 22 ? -2 : -5;
  }
  const isSea = (q, r) => { if (water.has(key(q, r))) return false; const g = ground(q, r); return g !== null && g < 0; };
  return {water, ground, isSea, footQ};
}

// ---------------- the water's mesh: the game's mesher, on these cells ----------------
function waterGeometry(W) {
  const A = {position: [], aRest: [], aFaceN: [], aKind: [], aFroth: [], aPath: [], aTop: [], aFlowN: [], aFlow: [], aSky: []};
  function vert(p, faceN, kind, froth, path, top, flowN, flow, sky) {
    A.position.push(...p); A.aRest.push(...p); A.aFaceN.push(...faceN); A.aKind.push(kind); A.aFroth.push(froth);
    A.aPath.push(...path); A.aTop.push(top); A.aFlowN.push(...flowN); A.aFlow.push(...flow); A.aSky.push(sky);
  }
  // A corner's height (water_flow.rs corner_level, drawn_corner): a still pool is flat; flowing water is the mean of
  // the flowing cells round the corner; on the sea's layer a corner the sea's open top touches is at the sea's level
  // (design 9.3, a1, built).
  function cornerH(c, i) {
    if (c.flat) return c.level;
    const ns = [DIRS[(i + 5) % 6], DIRS[i]].map(([dq, dr]) => [c.q + dq, c.r + dr]);
    if (c.spill && ns.some(([q, r]) => W.isSea(q, r))) return 0;
    let s = c.level, n = 1;
    for (const [q, r] of ns) {
      const w = W.water.get(key(q, r));
      if (w && !w.flat && Math.abs(w.level - c.level) <= 1.01) { s += w.level; n++; }
    }
    return s / n;
  }
  const feet = [];
  // A hex top, its six triangles each cut N x N, heights from its corners. On a top, aTop carries the depth of
  // water under it: the game reads that from its depth buffer, this page from the cells.
  function cap(q, r, hs, depth, flow, N) {
    const hc = hs.reduce((a, b) => a + b, 0) / 6, C = [cx(q, r), cz(r)];
    for (let i = 0; i < 6; i++) {
      const a = cornerXZ(q, r, i), b = cornerXZ(q, r, (i + 1) % 6), ha = hs[i], hb = hs[(i + 1) % 6];
      const P = (u, v) => { const w = 1 - u - v; return [C[0] * w + a[0] * u + b[0] * v, hc * w + ha * u + hb * v, C[1] * w + a[1] * u + b[1] * v]; };
      const emit = p => vert(p, [0, 1, 0], 0, 0, [p[0], p[2], -99], depth, [1, 0, 0], flow, 1);
      for (let j = 0; j < N; j++) for (let k = 0; k < N - j; k++) {
        const p00 = P(j / N, k / N), p10 = P((j + 1) / N, k / N), p01 = P(j / N, (k + 1) / N);
        emit(p00); emit(p01); emit(p10);
        if (k < N - j - 1) { const p11 = P((j + 1) / N, (k + 1) / N); emit(p10); emit(p01); emit(p11); }
      }
    }
  }
  // The sea's own top over every open sea cell.
  for (let q = -GRID; q <= GRID; q++) for (let r = -GRID; r <= GRID; r++)
    if (W.isSea(q, r)) cap(q, r, Array(6).fill(0), -W.ground(q, r), [0, 0, 0], 1);
  for (const c of W.water.values()) {
    const hs = Array.from({length: 6}, (_, i) => cornerH(c, i));
    cap(c.q, c.r, hs, c.level - W.ground(c.q, c.r), [c.flowS, 0, 0], 4);
    // The sides (Luanti's drawLiquidSides): down to lower water (a fall, its froth by layer: 1 on the lip's and the
    // foot's layers, 0.55 between), or over lower ground (a still face).
    for (let i = 0; i < 6; i++) {
      const nq = c.q + DIRS[i][0], nr = c.r + DIRS[i][1];
      const a = cornerXZ(c.q, c.r, i), b = cornerXZ(c.q, c.r, (i + 1) % 6);
      const eA = hs[i], eB = hs[(i + 1) % 6];
      const w = W.water.get(key(nq, nr));
      let bA, bB, kind;
      if (w) {
        const nh = j => cornerH(w, j);
        bA = nh((i + 4) % 6); bB = nh((i + 3) % 6);
        if (eA <= bA + 0.05 && eB <= bB + 0.05) continue;
        kind = Math.max(eA - bA, eB - bB) >= 0.9 ? 2 : 3;
        if (kind === 2) feet.push({cR: [cx(nq, nr), cz(nr)], poolY: w.level, H: (eA + eB) / 2 - w.level, flow: sideN(i)});
      } else {
        let g = W.ground(nq, nr); if (g === null) g = DEEP;
        if (W.isSea(nq, nr)) g = 0;
        if (g >= Math.max(eA, eB) - 0.01) continue;
        bA = Math.min(eA, Math.max(g, -3)); bB = Math.min(eB, Math.max(g, -3)); kind = 3;
        if (Math.max(eA - bA, eB - bB) < 0.01) continue;
      }
      const n = sideN(i), lipTop = Math.max(eA, eB);
      const lipLayer = Math.floor(lipTop - 1e-3), footLayer = Math.floor(Math.max(bA, bB) + 1e-3);
      const rows = Math.max(1, Math.ceil(Math.max(eA - bA, eB - bB) / 0.2));
      for (let k = 0; k < rows; k++) {
        const t0 = k / rows, t1 = (k + 1) / rows;
        const yA0 = eA + (bA - eA) * t0, yB0 = eB + (bB - eB) * t0, yA1 = eA + (bA - eA) * t1, yB1 = eB + (bB - eB) * t1;
        const layer = Math.floor((yA0 + yA1) / 2);
        const froth = kind === 2 ? ((layer === lipLayer || layer === footLayer) ? 1 : 0.55) : 0.5;
        const V = (p, y) => vert([p[0], y, p[1]], [n[0], 0, n[1]], kind, froth, [p[0], p[1], kind === 2 ? lipTop - y : -99], lipTop, [n[0], 0, n[1]], [0, 0, 0], 1);
        V(a, yA1); V(b, yB1); V(b, yB0); V(a, yA1); V(b, yB0); V(a, yA0);
      }
    }
  }
  // The open sea past the cells: one sheet at the sea's level, a hair under the cells' own tops.
  const S = 320, y = -0.02;
  for (const [x, z] of [[-S, -S], [S, S], [S, -S], [-S, -S], [-S, S], [S, S]]) vert([x + 40, y, z], [0, 1, 0], 0, 0, [x, z, -99], 8, [1, 0, 0], [0, 0, 0], 1);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(A.position, 3));
  for (const [k, n] of [["aRest", 3], ["aFaceN", 3], ["aKind", 1], ["aFroth", 1], ["aPath", 3], ["aTop", 1], ["aFlowN", 3], ["aFlow", 3], ["aSky", 1]])
    g.setAttribute(k, new THREE.Float32BufferAttribute(A[k], n));
  return {g, feet};
}

// ---------------- the proposed terms, added to the game's water fragment ----------------
// Run only when their toggles are on; off, the shader is the Look tab's port, the game's today.
const MOUTH_UNIFORMS = `uniform float uMouth; uniform float uWhite; uniform vec3 uFoot; uniform vec3 uTip;`;
const MOUTH_GLSL = `
        // ---- the depth under a top: the game reads it from its depth buffer, this page from the cells (aTop on a
        // top). The same terms as above, with the real depth in place of the Look tab's fixed 0.35 m.
        if (vKind < 0.5 && vTop > 0.0) {
          depth_under = vTop;
          path_len = vTop/max(dot(look, radial), 0.15);
          albedo = mix(SHALLOW, DEEP, smoothstep(0.0, SHALLOW_DEPTH, depth_under));
          transmitted = mix(albedo*water_lit, scene, exp(-(ABSORB + TURBID)*path_len));
        }
        // ---- proposed (rivers-reach-the-sea 9.4): where a river meets the sea ----
        if (horizontal > 0.5 && vKind < 0.5 && (uMouth > 0.5 || uWhite > 0.5)) {
          vec2 ax = vec2(1.0, 0.0), across_ax = vec2(0.0, 1.0);
          vec2 rel = vP.xz - uTip.xz;
          float past = dot(rel, ax);                   // metres out past the spill's tip, into the sea
          float side = dot(rel, across_ax);
          float down = dot(vP.xz - uFoot.xz, ax);      // metres down the spill from the last fall's foot
          if (uMouth > 0.5) {
            // The plume: the river's water fanning out from the tip, as wide as a quarter of how far it has come.
            float out_ = max(past, 0.0);
            float fan = exp(-pow(side/(2.5 + 0.5*out_), 2.0));
            // (Up the coast from the tip, past the canyon's sides, is the sea's own water.)
            float fresh = past < 0.0 ? step(abs(side), 4.0) : exp(-out_/24.0)*fan;
            // Where that water goes: down the spill, then out and spreading, slowing as it goes.
            vec2 dir = past < 0.0 ? ax : normalize(ax*(6.0 + out_) + across_ax*side);
            float speed = past < 0.0 ? 1.4 : 1.4*exp(-out_/26.0) + 0.12;
            // The churn under the foot, carried in streaks down the spill and out across the seam: the fall
            // froth's own noise (gnoise3, its octaves and threshold), read in a frame that moves with the water.
            float churnW = down < -1.2 ? 0.0 : (0.9*exp(-max(down, 0.0)/7.0) + 0.35)*fresh;
            float along = dot(vP.xz, dir), acr = dot(vP.xz, vec2(-dir.y, dir.x));
            vec3 sp = vec3(along*0.9 - uTime*speed*0.9, acr*2.6, uTime*0.22);
            float nz = gnoise3(sp)*0.5 + gnoise3(sp*2.3)*0.3 + 0.5;
            foam = max(foam, clamp(smoothstep(0.46, 0.76, nz)*churnW, 0.0, 0.85));
            // The river's own water, a little silted, blending into the sea's over the plume.
            vec3 freshT = mix(vec3(0.050, 0.088, 0.052)*water_lit, scene, exp(-(ABSORB + 0.30)*path_len));
            transmitted = mix(transmitted, freshT, 0.8*fresh);
          }
          if (uWhite > 0.5) {
            // Rapids: a sloped top streaming fast is white water, streaked down its flow.
            float rapid = smoothstep(4.0, 6.5, length(vFlow));
            vec2 dir = normalize(vFlow.xz + vec2(1e-4, 0.0));
            vec3 sp = vec3(dot(vP.xz, dir)*0.8 - uTime*2.4, dot(vP.xz, vec2(-dir.y, dir.x))*2.4, uTime*0.3);
            float nz = gnoise3(sp)*0.5 + gnoise3(sp*2.3)*0.3 + 0.5;
            foam = max(foam, clamp((smoothstep(0.40, 0.72, nz)*0.8 + 0.1)*rapid, 0.0, 0.85));
          }
        }
        vec3 color = mix(mix(transmitted, reflected, fresnel), FOAM_COL*water_lit, foam);`;
function mouthMaterial(U) {
  const m = waterMaterial(U);
  const head = "uniform vec3 uOpen; uniform float uNight; uniform float uRain; uniform float uSunI;";
  const mixLine = "vec3 color = mix(mix(transmitted, reflected, fresnel), FOAM_COL*water_lit, foam);";
  if (m.fragmentShader.indexOf(head) < 0 || m.fragmentShader.indexOf(mixLine) < 0) throw new Error("the water shader moved");
  m.fragmentShader = m.fragmentShader.replace(head, head + "\n      " + MOUTH_UNIFORMS).replace(mixLine, MOUTH_GLSL);
  Object.assign(m.uniforms, {uMouth: {value: 0}, uWhite: {value: 0}, uFoot: {value: new THREE.Vector3()}, uTip: {value: new THREE.Vector3()}});
  return m;
}

window.PBDMouth = function (canvas) {
  const renderer = new THREE.WebGLRenderer({canvas, antialias: false, preserveDrawingBuffer: true});
  renderer.autoClear = false;
  // Lamps: two on the beach by the mouth, one on the plateau by the falls' lip.
  const LAMPS = [[cx(3, 2), 2, cz(2)], [cx(3, -2), 2, cz(-2)], [cx(-7, 1), 20, cz(1)]];
  const U = {uSunDir: {value: new THREE.Vector3()}, uSunCol: {value: new THREE.Vector3()}, uAmb: {value: new THREE.Vector3()},
    uLampPos: {value: LAMPS.map(([x, y, z]) => new THREE.Vector3(x, y + 2.55, z))}, uLampCol: {value: LAMPS.map(() => new THREE.Vector3(1.0, 0.62, 0.30).multiplyScalar(2.2))}, uLampOn: {value: 0}};
  const opaque = new THREE.Scene(), waterScene = new THREE.Scene(), fx = new THREE.Scene();
  const skyMat = new THREE.ShaderMaterial({side: THREE.BackSide, depthWrite: false, uniforms: Object.assign({uNight: {value: 0}}, U),
    vertexShader: `varying vec3 vD; void main() { vD = position; vec4 p = projectionMatrix*viewMatrix*vec4(position + cameraPosition, 1.0); gl_Position = p.xyww; }`,
    fragmentShader: `uniform float uNight; varying vec3 vD;
      uniform vec3 uSunDir; uniform vec3 uSunCol;
      vec3 skyRad(vec3 d, float night) { float h = clamp(d.y, -0.2, 1.0);
        vec3 day = mix(vec3(0.55, 0.66, 0.78), vec3(0.20, 0.38, 0.72), smoothstep(0.0, 0.7, h));
        vec3 nite = mix(vec3(0.010, 0.014, 0.026), vec3(0.003, 0.005, 0.014), smoothstep(0.0, 0.7, h)); return mix(day, nite, night); }
      vec3 toSrgb(vec3 c) { c = c/(1.0 + 0.08*c); return pow(clamp(c, 0.0, 1.0), vec3(1.0/2.2)); }
      void main() { vec3 d = normalize(vD); vec3 c = skyRad(d, uNight); float s = max(dot(d, uSunDir), 0.0);
        c += uSunCol*pow(s, 400.0)*4.0*(1.0 - uNight); gl_FragColor = vec4(toSrgb(c), 1.0); }`});
  const sky = new THREE.Mesh(new THREE.SphereGeometry(400, 24, 12), skyMat); sky.frustumCulled = false; sky.renderOrder = -1; opaque.add(sky);
  // The deep sea's floor past the cells, so the far water has something under it.
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(900, 900), new THREE.MeshBasicMaterial({color: 0x1d2a2a}));
  floor.rotation.x = -Math.PI / 2; floor.position.y = DEEP; opaque.add(floor);
  const lamps = LAMPS.map(([x, y, z]) => { const m = lampMesh(x, y, z); opaque.add(m); return m; });
  const wmat = mouthMaterial(U);
  // The body frame at the owner's place (13.620 8.303, as --at takes it).
  const lat = 13.620 * Math.PI / 180, lon = 8.303 * Math.PI / 180;
  const up = new THREE.Vector3(Math.cos(lat) * Math.cos(lon), Math.sin(lat), Math.cos(lat) * Math.sin(lon));
  const east = new THREE.Vector3(0, 1, 0).cross(up).normalize(), north = up.clone().cross(east);
  wmat.uniforms.uM.value.set(north.x, up.x, east.x, north.y, up.y, east.y, north.z, up.z, east.z);
  wmat.uniforms.uRp.value = 4800;
  const rain = rainLines(U); fx.add(rain);
  const camera = new THREE.PerspectiveCamera(55, 1, 0.05, 900);
  let copyTex = null, copyW = 0, copyH = 0;
  const S = {variant: "today", estuary: false, mouth: false, white: false, night: false, rain: false, splash: true, running: true};
  let groundM = null, water = null, splashes = [], built = "";
  function rebuild() {
    const id = S.variant + "/" + S.estuary;
    if (id === built) return;
    built = id;
    const W = world(S.variant, S.estuary);
    if (groundM) { opaque.remove(groundM); groundM.geometry.dispose(); groundM.material.dispose(); }
    groundM = groundMesh(U, {top: W.ground, grid: GRID, deep: DEEP}); opaque.add(groundM);
    const {g, feet} = waterGeometry(W);
    if (water) { waterScene.remove(water); water.geometry.dispose(); }
    water = new THREE.Mesh(g, wmat); water.frustumCulled = false; waterScene.add(water);
    for (const p of splashes) { fx.remove(p); p.geometry.dispose(); p.material.dispose(); }
    splashes = feet.filter(F => F.H >= 1.5).map(F => {
      const p = splashPoints(F, U); p.material.uniforms.uFoot.value.set(F.cR[0], F.poolY, F.cR[1]); fx.add(p); return p;
    });
    wmat.uniforms.uFoot.value.set(cx(W.footQ, 0), 0, 0);
    wmat.uniforms.uTip.value.set(cx(3, 0) + HW / 2, 0, 0);
    resize(); lighting();
  }
  function lighting() {
    if (!S.night) {
      U.uSunDir.value.set(0.45, 0.78, 0.43).normalize(); U.uSunCol.value.set(1.0, 0.96, 0.9); U.uAmb.value.set(0.30, 0.34, 0.40); U.uLampOn.value = 0;
    } else {
      U.uSunDir.value.set(0.3, 0.75, -0.4).normalize(); U.uSunCol.value.set(0.020, 0.026, 0.050); U.uAmb.value.set(0.010, 0.013, 0.026); U.uLampOn.value = 1;
    }
    const open = U.uSunCol.value.clone().multiplyScalar(Math.max(U.uSunDir.value.y, 0)).add(U.uAmb.value).multiplyScalar(S.night ? 1 : 0.82);
    wmat.uniforms.uOpen.value.copy(open); wmat.uniforms.uNight.value = S.night ? 1 : 0; wmat.uniforms.uSunI.value = S.night ? 0 : 1;
    skyMat.uniforms.uNight.value = S.night ? 1 : 0;
    for (const p of splashes) { p.material.uniforms.uOpen.value.copy(open); p.visible = S.splash; }
    rain.material.uniforms.uOpen.value.copy(open);
    for (const l of lamps) l.userData.bulb.color.set(S.night ? 0xffd28a : 0x443322);
  }
  function apply() {
    rebuild();
    const u = wmat.uniforms; u.uRain.value = S.rain ? 1 : 0; u.uMouth.value = S.mouth ? 1 : 0; u.uWhite.value = S.white && S.variant === "rapids" ? 1 : 0;
    rain.visible = S.rain; lighting();
  }
  function resize() {
    const w = canvas.clientWidth, h = canvas.clientHeight; if (!w || !h) return;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2)); renderer.setSize(w, h, false);
    camera.aspect = w / h; camera.updateProjectionMatrix();
    const sz = renderer.getDrawingBufferSize(new THREE.Vector2());
    if (sz.x !== copyW || sz.y !== copyH) {
      if (copyTex) copyTex.dispose();
      copyW = sz.x; copyH = sz.y;
      copyTex = new THREE.DataTexture(new Uint8Array(copyW * copyH * 3), copyW, copyH, THREE.RGBFormat);
      copyTex.minFilter = copyTex.magFilter = THREE.NearestFilter; copyTex.generateMipmaps = false; copyTex.needsUpdate = true;
      wmat.uniforms.uScene.value = copyTex; wmat.uniforms.uRes.value.set(copyW, copyH);
    }
    for (const p of splashes) p.material.uniforms.uPx.value = sz.y / (2 * Math.tan(camera.fov * Math.PI / 360));
  }
  // ---- the view: orbit about a target; drag to turn, wheel or pinch to come closer. Nothing moves on its own.
  const V = {target: new THREE.Vector3(), yaw: 0, pitch: -0.7, dist: 10};
  function place() {
    const d = new THREE.Vector3(Math.cos(V.pitch) * Math.cos(V.yaw), Math.sin(V.pitch), Math.cos(V.pitch) * Math.sin(V.yaw));
    camera.position.copy(V.target).addScaledVector(d, -V.dist); camera.lookAt(V.target);
    rain.material.uniforms.uCenter.value.copy(camera.position);
  }
  function view(eye, yawDeg, pitchDeg, dist) {
    V.yaw = yawDeg * Math.PI / 180; V.pitch = pitchDeg * Math.PI / 180; V.dist = dist;
    const d = new THREE.Vector3(Math.cos(V.pitch) * Math.cos(V.yaw), Math.sin(V.pitch), Math.cos(V.pitch) * Math.sin(V.yaw));
    V.target.set(...eye).addScaledVector(d, dist); place();
  }
  // A view from an eye toward a point.
  function viewAt(eye, at) {
    const d = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]], dist = Math.hypot(...d);
    V.yaw = Math.atan2(d[2], d[0]); V.pitch = Math.asin(d[1] / dist); V.dist = dist; V.target.set(...at); place();
  }
  const VIEWS = {
    owner: () => viewAt([25, 1.6, 3], [-12, 7, 0]),        // standing in the sea, as the owner did, up the canyon
    seam: () => viewAt([20, 9, 3], [2, 0, 0]),             // down onto the spill's tip, where it meets the sea
    falls: () => viewAt([4, 4, 0.5], [-18, 11, 0]),        // in the slot, up at the falls
    above: () => viewAt([62, 48, 52], [-6, 0, 0]),
  };
  const ptrs = new Map(); let pinch0 = 0;
  canvas.addEventListener("pointerdown", e => { canvas.setPointerCapture(e.pointerId); ptrs.set(e.pointerId, [e.clientX, e.clientY]); if (ptrs.size === 2) { const [a, b] = [...ptrs.values()]; pinch0 = Math.hypot(a[0] - b[0], a[1] - b[1]); } });
  canvas.addEventListener("pointermove", e => {
    if (!ptrs.has(e.pointerId)) return; const [px, py] = ptrs.get(e.pointerId); ptrs.set(e.pointerId, [e.clientX, e.clientY]);
    if (ptrs.size === 1) { V.yaw += (e.clientX - px) * 0.006; V.pitch = Math.max(-1.45, Math.min(0.6, V.pitch - (e.clientY - py) * 0.006)); place(); }
    else if (ptrs.size === 2) { const [a, b] = [...ptrs.values()]; const d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch0 > 0) { V.dist = Math.max(2, Math.min(140, V.dist * pinch0 / d)); place(); } pinch0 = d; }
  });
  const up_ = e => { ptrs.delete(e.pointerId); pinch0 = 0; };
  canvas.addEventListener("pointerup", up_); canvas.addEventListener("pointercancel", up_);
  canvas.addEventListener("wheel", e => { e.preventDefault(); V.dist = Math.max(2, Math.min(140, V.dist * Math.exp(e.deltaY * 0.001))); place(); }, {passive: false});
  let simT = 0, raf = 0, last = performance.now();
  function frame(now) {
    raf = requestAnimationFrame(frame);
    const dt = Math.min(0.1, (now - last) / 1000); last = now;
    if (S.running) simT += dt;
    draw();
  }
  function draw() {
    wmat.uniforms.uTime.value = simT * 0.75;
    for (const p of splashes) p.material.uniforms.uTime.value = simT;
    rain.material.uniforms.uTime.value = simT;
    renderer.clear();
    renderer.render(opaque, camera);
    renderer.copyFramebufferToTexture(new THREE.Vector2(0, 0), copyTex);
    renderer.render(waterScene, camera);
    renderer.render(fx, camera);
  }
  resize(); VIEWS.owner(); apply();
  window.addEventListener("resize", resize);
  return {
    S, apply, resize, views: VIEWS,
    start() { if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); } },
    stop() { cancelAnimationFrame(raf); raf = 0; },
    setTime(sec) { simT = sec; draw(); },
  };
};
})();
