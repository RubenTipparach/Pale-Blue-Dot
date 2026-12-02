// rings.js: M41's GARDEN RINGS tab (`intro-cutscene` design 25). The owner, 2026-12-02: "mockup
// the torus garden stations please": Solaria's orbital gardens, hoop habitats round the green world.
//
// - The hex torus. A torus takes a tiling of hexagons with no pentagons (its Euler characteristic
//   is 0), so its surface is the game's cell grid wrapped both ways: N cells round the ring by M
//   rows round the tube, M even so the half-cell offset of odd rows closes. Cells are the game's
//   2.833 m and 1 m layers. Everything is built flat on that grid (x round the ring, z round the
//   tube, y up off the floor) and then carried onto the torus, vertex by vertex.
// - Gravity is the spin, so the floor is the tube's outer side and up is toward the axis. The
//   gardens (raised beds, a water channel, terraces, trees) fill the floor; the walls are the
//   station's skin with its lit windows; the glazing over the gardens faces the axis, under
//   structural hoops; six spokes run to the hub and its dock.
// - The ring turns at the rate that gives 1 g on the floor (that is the world moving it, which the
//   page allows); inside, the camera turns with it, so the planet and stars go round the glazing.
"use strict";
(function () {
  const W = PBD.W, ROW = PBD.ROW, H = PBD.hash2, v3 = (x, y, z) => new THREE.Vector3(x, y, z), lin = HB.lin;
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
  // the torus: N round the ring, M round the tube (even), its radii from the cell
  const RR = 240, N = Math.round(2 * Math.PI * RR / W), M = 54, Rt = M * ROW / (2 * Math.PI), R0 = N * W / (2 * Math.PI);
  const OMEGA = Math.sqrt(9.81 / (R0 + Rt));   // 1 g on the floor
  const LX = N * W, LZ = M * ROW;
  const SPREAD = { inner: 2 * Math.PI * (R0 - Rt) / N, mid: W, outer: 2 * Math.PI * (R0 + Rt) / N, ratio: (R0 + Rt) / (R0 - Rt) };
  // Solaria (the game's, intro_worlds.ron) and the stations' orbit
  const PS = 4800, ORB = 7600, NST = 12;

  // carry a flat point onto the torus: x round the ring, z round the tube, y up off the floor
  const warp = (x, y, z) => { const th = 2 * Math.PI * x / LX, ph = 2 * Math.PI * z / LZ, t = Rt - y, rho = R0 + t * Math.cos(ph); return [rho * Math.cos(th), t * Math.sin(ph), rho * Math.sin(th)]; };
  // the warp's handedness (its Jacobian's sign): if it mirrors, every triangle's winding flips
  const MIRROR = (() => { const p = warp(1, 0.5, 0.3), a = warp(1.001, 0.5, 0.3), b = warp(1, 0.501, 0.3), c = warp(1, 0.5, 0.301);
    const A = [a[0] - p[0], a[1] - p[1], a[2] - p[2]], B = [b[0] - p[0], b[1] - p[1], b[2] - p[2]], C = [c[0] - p[0], c[1] - p[1], c[2] - p[2]];
    return (A[0] * (B[1] * C[2] - B[2] * C[1]) - A[1] * (B[0] * C[2] - B[2] * C[0]) + A[2] * (B[0] * C[1] - B[1] * C[0])) < 0; })();
  function warpGeo(g) {
    const P = g.attributes.position, U = g.attributes.uv;
    for (let i = 0; i < P.count; i++) { const q = warp(P.getX(i), P.getY(i), P.getZ(i)); P.setXYZ(i, q[0], q[1], q[2]); }
    if (MIRROR) for (let i = 0; i < P.count; i += 3) { for (const A of [P, U]) { const s = A.itemSize, a = A.array; for (let k = 0; k < s; k++) { const t = a[(i + 1) * s + k]; a[(i + 1) * s + k] = a[(i + 2) * s + k]; a[(i + 2) * s + k] = t; } } }
    g.computeVertexNormals(); g.computeBoundingSphere(); return g;
  }

  // ---- materials -----------------------------------------------------------------------------
  const YG = 0xe2ff5a;   // Solaria's yellow-green, tinting the game's grass and leaves
  const REP = { ring_hull: 3, ring_glass: 3, iron: 1, still_water: 2, plank: 2, stone: 2, timber: 1, turf: 2, meadow: 2, whitewash: 2 };
  const ATL = { "a:grass": [0, 0], "a:path": [3, 2], "a:dirt": [2, 0], "a:leaves": [0, 2], "a:bark": [2, 1], "a:grassside": [1, 0] };
  function mats(U) {
    const M = {};
    return k => M[k] || (M[k] = (() => {
      if (k === "lampglass") return new THREE.MeshBasicMaterial({ color: 0xffd9a0 });
      const map = ATL[k] ? PBD.atlas(PBD.SHEET.fields, ...ATL[k]) : PBD.game(k);
      if (k === "ring_glass") return HB.litMat(U, map, { bend: false, opacity: 1, side: THREE.DoubleSide, rough: 0.2 });
      if (k === "lampglass") { const m = new THREE.MeshBasicMaterial({ color: 0xffd9a0 }); return m; }
      const tint = k === "a:grass" || k === "a:leaves" || k === "meadow" || k === "turf" ? YG : k === "still_water" ? 0x9ee6d8 : 0xffffff;
      return HB.litMat(U, map, { bend: false, color: tint, glow: k === "ring_hull" ? PBD.game("ring_hull_glow") : null, lit: 0.7, side: k === "a:leaves" ? THREE.DoubleSide : THREE.FrontSide });
    })());
  }

  // ---- the station, flat on its grid, then carried round ------------------------------------
  // a slab of the skin, tessellated a cell at a time so it bends with the torus
  function slab(GS, m, x0, x1, z0, z1, y0, y1, faces = "tb") {
    const nx = Math.max(1, Math.ceil((x1 - x0) / W)), nz = Math.max(1, Math.ceil((z1 - z0) / ROW)), dx = (x1 - x0) / nx, dz = (z1 - z0) / nz, r = REP[m] || 2;
    const uv = p => [p[0] / r, p[2] / r];
    for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) {
      const a = x0 + i * dx, b = a + dx, c = z0 + j * dz, d = c + dz;
      if (faces.includes("t")) GS.g(m).face([[a, y1, c], [b, y1, c], [b, y1, d], [a, y1, d]], [0, 1, 0], uv);
      if (faces.includes("b")) GS.g(m).face([[a, y0, c], [b, y0, c], [b, y0, d], [a, y0, d]], [0, -1, 0], uv);
    }
    // the ends across x (a hoop's two faces), and across z (a beam's)
    if (faces.includes("x")) for (let j = 0; j < nz; j++) { const c = z0 + j * dz, d = c + dz, sv = p => [p[2] / r, p[1] / r];
      GS.g(m).face([[x0, y0, c], [x0, y0, d], [x0, y1, d], [x0, y1, c]], [-1, 0, 0], sv); GS.g(m).face([[x1, y0, c], [x1, y0, d], [x1, y1, d], [x1, y1, c]], [1, 0, 0], sv); }
    if (faces.includes("z")) for (let i = 0; i < nx; i++) { const a = x0 + i * dx, b = a + dx, sv = p => [p[0] / r, p[1] / r];
      GS.g(m).face([[a, y0, z0], [b, y0, z0], [b, y1, z0], [a, y1, z0]], [0, 0, -1], sv); GS.g(m).face([[a, y0, z1], [b, y0, z1], [b, y1, z1], [a, y1, z1]], [0, 0, 1], sv); }
  }
  // the gardens: rows |j| <= FLOOR; the walls to |j| <= WALL; the glazing beyond
  const FLOOR = 8, WALL = 15;
  function station(detail) {
    const GS = new PBD.GeoSet(), lamps = [];
    if (detail) {
      for (let j = -FLOOR; j <= FLOOR; j++) for (let i = 0; i < N; i++) {
        const x = W * (i + 0.5 * PBD.par(j)), z = ROW * j, a = Math.abs(j), cross = i % 14 === 0, k = H(i * 3, j + 40);
        if (j === 0 && !cross) { KITS.column(GS, "still_water", "a:dirt", x, z, -2, -0.35); continue; }   // the channel
        if (a === 1 || cross) { KITS.column(GS, "a:path", "a:dirt", x, z, -2, 0); if (a === 1 && i % 8 === 4 && j === 1) { PBD.lampPost(GS, x, 0, z + 0.6); GS.box("lampglass", x + 0.45, 2.12, z + 0.6, 0.2, 0.32, 0.2); lamps.push({ p: [x + 0.45, 2.3, z + 0.6], R: 9, c: lin(0xffd9a0), p0: 1.3 }); } continue; }
        if (a <= 6) {   // raised beds of plank, a layer up, every third a crop bed at the path's level
          const bed = Math.floor(i / 3) % 3 !== 1, y = bed ? 1 : 0;
          KITS.column(GS, bed ? (k > 0.55 ? "meadow" : "a:grass") : "turf", bed ? "plank" : "a:dirt", x, z, -2, y);
          if (bed && k > 0.86) PBD.tree(GS, KITS.hexPts(x, z), x, z, y, i * 31 + j, "a:bark", "a:leaves");
          continue;
        }
        // the terraces up the walls: two layers of dressed stone, lawns and trees on them
        const y = a === 7 ? 2 : 3;
        KITS.column(GS, k > 0.5 ? "turf" : "a:grass", "stone", x, z, -2, y);
        if (k > 0.8) PBD.tree(GS, KITS.hexPts(x, z), x, z, y, i * 17 + j, "a:bark", "a:leaves");
      }
    } else slab(GS, "turf", 0, LX, -ROW * (FLOOR + 0.5), ROW * (FLOOR + 0.5), 0, 1.5, "t");
    // the walls: the skin, two and a half metres thick, windows inside and out; under the gardens
    // the same skin outside, so the soil sits in the hull
    for (const s of [-1, 1]) slab(GS, "ring_hull", 0, LX, s < 0 ? -ROW * (WALL + 0.5) : ROW * (FLOOR + 0.5), s < 0 ? -ROW * (FLOOR + 0.5) : ROW * (WALL + 0.5), -2.5, 0);
    slab(GS, "ring_hull", 0, LX, -ROW * (FLOOR + 0.5), ROW * (FLOOR + 0.5), -2.5, -2.5, "b");
    // the glazing over the gardens, round the inner side of the tube
    slab(GS, "ring_glass", 0, LX, ROW * (WALL + 0.5), LZ - ROW * (WALL + 0.5), 0, 0, "t");
    // the structural hoops round the tube every 36 cells, and the two rim beams along the glazing's edges
    for (let i = 0; i < N; i += 36) { const x = i * W; slab(GS, "iron", x - 0.6, x + 0.6, -ROW * (WALL + 0.5), ROW * (WALL + 0.5), -3.6, -2.5, "tbx"); slab(GS, "iron", x - 0.6, x + 0.6, ROW * (WALL + 0.5), LZ - ROW * (WALL + 0.5), -1.1, 0, "tbx"); slab(GS, "iron", x - 0.6, x + 0.6, ROW * (WALL + 0.5), LZ - ROW * (WALL + 0.5), 0.05, 0.6); }
    for (const zc of [ROW * (WALL + 0.5), LZ - ROW * (WALL + 0.5)]) slab(GS, "iron", 0, LX, zc - 0.8, zc + 0.8, -3.2, 0.4, "tbz");
    return { GS, lamps };
  }
  // the hub and its dock, the six spokes: in the station's own frame (y its axis)
  function hubAndSpokes(GS2) {
    const mb = new HB.MB();
    HB.loft(mb, 0, 0, 6, [{ y0: -16, y1: -12, s0: 0.6, s1: 1, mat: "iron" }, { y0: -12, y1: 12, s0: 1, s1: 1, mat: "ring_hull", fin: "iron", every: 4 }, { y0: 12, y1: 16, s0: 1, s1: 0.55, mat: "iron" },
      { y0: 16, y1: 30, s0: 0.42, s1: 0.42, mat: "ring_hull", fin: "iron", every: 3 }, { y0: 30, y1: 34, s0: 0.42, s1: 0.6, mat: "iron" }, { y0: 34, y1: 36, s0: 0.6, s1: 0.6, mat: "iron" }], { roof: "iron" });
    const tube = (a, b, w) => { const dx = b[0] - a[0], dz = b[2] - a[2], L = Math.hypot(dx, dz), nx = -dz / L, nz = dx / L;
      const sec = [[-w / 2, 0], [-w / 4, w * 0.43], [w / 4, w * 0.43], [w / 2, 0], [w / 4, -w * 0.43], [-w / 4, -w * 0.43]];
      for (let i = 0; i < 6; i++) { const s0 = sec[i], s1 = sec[(i + 1) % 6], P = (e, s) => [e[0] + nx * s[0], e[1] + s[1], e[2] + nz * s[0]];
        mb.quad(i % 3 === 1 ? "iron" : "ring_hull", P(a, s0), P(b, s0), P(b, s1), P(a, s1), [0, 0], [L / 3, 0], [L / 3, 1], [0, 1], [nx * (s0[0] + s1[0]), (s0[1] + s1[1]), nz * (s0[0] + s1[0])]); } };
    for (let k = 0; k < 6; k++) { const a = k * Math.PI / 3 + Math.PI / 6, c = Math.cos(a), s = Math.sin(a); tube([c * 15, 0, s * 15], [c * (R0 - Rt * 0.7), 0, s * (R0 - Rt * 0.7)], 6); }
    return mb.geos();
  }
  function build(group, U, detail) {
    const mat = mats(U), st = station(detail);
    for (const [k, g] of Object.entries(st.GS.G)) { const m = new THREE.Mesh(warpGeo(g.build(REP[k] || 2)), mat(k)); m.frustumCulled = !detail; group.add(m); }
    for (const [k, g] of Object.entries(hubAndSpokes())) group.add(new THREE.Mesh(g, mat(k)));
    return st.lamps.map(L => ({ local: v3(...warp(...L.p)), R: L.R, c: L.c, p: L.p0 }));
  }

  // ---- Solaria from orbit -------------------------------------------------------------------
  // Painted cell by cell on a hex grid, as the game's planet reads from orbit: purple seas, the
  // green world's yellow-green lowlands and darker forest, pale beaches and white poles; at night
  // the faint warm lights of its garden towns.
  function solariaMaps() {
    const w = 2048, h = 1024, day = document.createElement("canvas"), night = document.createElement("canvas");
    day.width = night.width = w; day.height = night.height = h;
    const gd = day.getContext("2d"), gn = night.getContext("2d"); gn.fillStyle = "#000"; gn.fillRect(0, 0, w, h);
    const n2 = (x, z, s) => { const fx = x / s, fz = z / s, ix = Math.floor(fx), iz = Math.floor(fz), tx = fx - ix, tz = fz - iz, sx = tx * tx * (3 - 2 * tx), sz = tz * tz * (3 - 2 * tz);
      const a = H(ix, iz), b = H(ix + 1, iz), c = H(ix, iz + 1), d = H(ix + 1, iz + 1); return a + (b - a) * sx + (c - a) * sz + (a - b - c + d) * sx * sz; };
    const cs = 5, rs = cs * 0.866;
    for (let r = 0; r * rs < h + rs; r++) for (let c = 0; c * cs < w + cs; c++) {
      const x = c * cs + (r % 2) * cs / 2, y = r * rs, lat = Math.abs(y / h - 0.5) * 2;
      const n = n2(x, y, 150) * 0.65 + n2(x, y, 40) * 0.25 + n2(x, y, 12) * 0.1, k = 0.88 + 0.2 * H(c, r);
      let col;
      if (lat > 0.88 + 0.05 * H(c, r)) col = [236, 244, 240];
      else if (n < 0.44) col = n < 0.36 ? [64, 38, 92] : [112, 72, 140];   // the game's purple sea (design 23y)
      else if (n < 0.47) col = [196, 176, 206];
      else if (n > 0.66) col = [60 * k, 124 * k, 44 * k];
      else col = [150 * k, 196 * k, 64 * k];
      gd.fillStyle = `rgb(${col.map(Math.round).join(",")})`;
      gd.beginPath(); for (let i = 0; i < 6; i++) { const a = Math.PI / 6 + i * Math.PI / 3; gd.lineTo(x + cs * 0.6 * Math.cos(a), y + cs * 0.6 * Math.sin(a)); } gd.fill();
      if (n >= 0.47 && lat < 0.8 && H(c * 5, r) > 0.93) { gn.fillStyle = "rgba(255,214,150,.8)"; gn.fillRect(x - 1, y - 1, 2, 2); }
    }
    const t = c => { const x = new THREE.CanvasTexture(c); x.encoding = THREE.sRGBEncoding; x.anisotropy = 8; return x; };
    return [t(day), t(night)];
  }

  // ---- the view -----------------------------------------------------------------------------
  function make(host) {
    const canvas = host.querySelector("canvas"), ctl = host.querySelector(".controls");
    const R = new THREE.WebGLRenderer({ canvas, antialias: true, logarithmicDepthBuffer: true });
    R.outputEncoding = THREE.sRGBEncoding; R.setPixelRatio(Math.min(1.5, devicePixelRatio));
    const scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(55, 16 / 9, 0.2, 400000);
    scene.background = new THREE.Color(0x000000);
    const U = HB.uniforms(1e12);
    // Solaria and its air
    const [sDay, sNight] = solariaMaps(), planetM = new THREE.MeshStandardMaterial({ map: sDay, emissiveMap: sNight, emissive: new THREE.Color(0xffffff), emissiveIntensity: 0, roughness: 1 });
    const planet = new THREE.Mesh(new THREE.SphereGeometry(PS, 128, 64), planetM); scene.add(planet);
    const airU = { uSun: { value: v3(1, 0, 0) }, uCamP: { value: v3() } };
    const air = new THREE.Mesh(new THREE.SphereGeometry(PS * 1.03, 96, 48), new THREE.ShaderMaterial({ uniforms: airU, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending,
      vertexShader: "varying vec3 vP; void main() { vP = (modelMatrix * vec4(position, 1.0)).xyz; gl_Position = projectionMatrix * viewMatrix * vec4(vP, 1.0); }",
      fragmentShader: "uniform vec3 uSun, uCamP; varying vec3 vP; void main() { vec3 n = normalize(vP), v = normalize(uCamP - vP); float f = pow(1.0 - max(dot(n, v), 0.0), 3.0); float l = clamp(dot(n, uSun) * 1.3 + 0.2, 0.0, 1.0); gl_FragColor = vec4(vec3(0.35, 0.65, 1.0) * f * l * 1.4, 1.0); }" }));
    scene.add(air);
    const stars = HB.stars(3000, 300000); scene.add(stars);
    const sun = new THREE.DirectionalLight(0xfff4d8, 2.0); scene.add(sun); scene.add(sun.target);
    const hemi = new THREE.HemisphereLight(0xcfe8ff, 0x3a5030, 0.35); scene.add(hemi);
    // the stations: twelve far ones on the orbit; station 0 also has its full garden, shown close
    const roots = [], spins = [];
    for (let s = 0; s < NST; s++) {
      const a = s / NST * Math.PI * 2, root = new THREE.Group(); root.position.set(Math.cos(a) * ORB, 0, Math.sin(a) * ORB); root.rotation.z = 0.12;   // a little tilted to the equator
      const spin = new THREE.Group(); root.add(spin); scene.add(root); roots.push(root); spins.push(spin);
    }
    const far = new THREE.Group(); build(far, U, false);
    for (let s = 1; s < NST; s++) spins[s].add(far.clone());
    const near = new THREE.Group(), farMine = far.clone(); spins[0].add(near); spins[0].add(farMine);
    const lamps = build(near, U, true);
    const lampM = near.children.find(m => m.material && m.material.isMeshBasicMaterial);

    const V = { view: "close", night: false, orbit: { yaw: 0.9, pitch: 0.42, dist: 26000 }, close: { yaw: 0.35, pitch: 0.3, dist: 560 }, inside: { yaw: 0, pitch: 0.42 } };
    const btns = {}, btn = (k, label, f) => { const b = document.createElement("button"); b.textContent = label; b.onclick = f; ctl.appendChild(b); btns[k] = b; };
    btn("orbit", "ORBIT", () => setView("orbit")); btn("close", "STATION", () => setView("close")); btn("inside", "INSIDE", () => setView("inside"));
    const gap = document.createElement("span"); gap.style.width = "12px"; ctl.appendChild(gap);
    btn("day", "DAY", () => setNight(false)); btn("night", "NIGHT", () => setNight(true));
    function setView(v) { V.view = v; for (const k of ["orbit", "close", "inside"]) btns[k].classList.toggle("on", k === v); near.visible = v !== "orbit"; farMine.visible = v === "orbit"; }
    function setNight(n) { V.night = n; U.uNightE.value = n ? 1 : 0; planetM.emissiveIntensity = n ? 1 : 0; lampM.material.color.set(n ? 0xffd9a0 : 0x6a5a40); btns.day.classList.toggle("on", !n); btns.night.classList.toggle("on", n); }
    HB.drag(canvas, (dx, dy) => { const s = V[V.view]; s.yaw -= dx * (V.view === "inside" ? 0.004 : 0.005); s.pitch = clamp(s.pitch + dy * 0.004, V.view === "inside" ? -0.6 : -1.3, 1.35); },
      f => { const s = V[V.view]; if (V.view === "inside") { cam.fov = clamp(cam.fov * f, 25, 85); cam.updateProjectionMatrix(); } else s.dist = clamp(s.dist * f, V.view === "orbit" ? 9000 : 380, V.view === "orbit" ? 60000 : 4000); });
    function size() { const w = canvas.clientWidth, h = canvas.clientHeight; R.setSize(w, h, false); cam.aspect = w / h; cam.updateProjectionMatrix(); }
    window.addEventListener("resize", size);
    let running = false; const t0 = performance.now();
    const X0 = W * 30, Z0 = ROW * 1, wM = new THREE.Matrix4(), tmp = v3();
    function draw(now) {
      const t = (now - t0) / 1000;
      spins.forEach((s, i) => { s.rotation.y = -OMEGA * t + i * 0.37; });
      scene.updateMatrixWorld(true);
      // the sun: by day on the stations' side; at night behind Solaria, the station in its shadow
      const sd = V.night ? v3(-1, 0.25, -0.35).normalize() : v3(0.55, 0.45, 0.7).normalize();
      sun.position.copy(sd).multiplyScalar(60000); sun.target.position.set(0, 0, 0); airU.uSun.value.copy(sd);
      sun.intensity = V.night ? 0 : 2.0; hemi.intensity = V.night ? 0.03 : 0.35;
      if (V.view === "inside") {
        const s = V.inside, p = v3(...warp(X0, 1.7, Z0)), f = v3(...warp(X0 + 1, 1.7, Z0)).sub(p).normalize(), up = v3(...warp(X0, 2.7, Z0)).sub(p).normalize(), right = f.clone().cross(up).normalize();
        const dir = f.clone().multiplyScalar(Math.cos(s.yaw)).addScaledVector(right, Math.sin(s.yaw)).multiplyScalar(Math.cos(s.pitch)).addScaledVector(up, Math.sin(s.pitch));
        wM.copy(spins[0].matrixWorld); p.applyMatrix4(wM); dir.transformDirection(wM); up.transformDirection(wM);
        cam.position.copy(p); cam.up.copy(up); cam.lookAt(tmp.copy(p).add(dir)); cam.near = 0.2;
      } else {
        const s = V[V.view], C = V.view === "orbit" ? v3(0, 0, 0) : roots[0].position.clone();
        // the close view looks back toward Solaria, so the planet stands behind the station
        const base = V.view === "close" ? Math.atan2(roots[0].position.x, roots[0].position.z) : 0;
        cam.up.set(0, 1, 0); cam.position.set(C.x + Math.sin(s.yaw + base) * Math.cos(s.pitch) * s.dist, C.y + Math.sin(s.pitch) * s.dist, C.z + Math.cos(s.yaw + base) * Math.cos(s.pitch) * s.dist); cam.lookAt(C); cam.near = V.view === "orbit" ? 20 : 1;
      }
      cam.updateProjectionMatrix(); airU.uCamP.value.copy(cam.position);
      // the garden's lamps, where the spin has them now, nearest first
      const lw = lamps.map(L => { const q = L.local.clone().applyMatrix4(spins[0].matrixWorld); return { x: q.x, y: q.y, z: q.z, R: L.R, c: L.c, p: L.p, d: q.distanceToSquared(cam.position) }; }).sort((a, b) => a.d - b.d);
      HB.setLights(U, V.view === "orbit" ? [] : lw);
      R.render(scene, cam);
    }
    function loop(now) { if (!running) return; draw(now); requestAnimationFrame(loop); }
    setView("close"); setNight(false); size();
    const api = { start() { if (running) return; running = true; size(); requestAnimationFrame(loop); }, stop() { running = false; }, setView, setNight, SPREAD, N, M, Rt, R0, OMEGA };
    window.ringsView = api;
    return api;
  }
  // the far station alone, for the cutscene's pass over Solaria (by day: its windows unlit)
  const far = () => { const g = new THREE.Group(), U = HB.uniforms(1e12); U.uNightE.value = 0; build(g, U, false); return g; };
  window.RINGS = { make, far, SPREAD, N, M, Rt, R0, OMEGA, warp };
})();
