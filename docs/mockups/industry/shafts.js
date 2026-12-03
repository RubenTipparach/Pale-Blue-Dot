// M20's SHAFTS tab (industry.html#shafts): openspec/changes/early-power, design 15.
//
// The owner, 2026-12-03: "timber born has these gear + wood tube that transfers energy, we could use
// something like this to transfer energy to water pumps", "windmills subject to wind currents
// /speed/direction", "yea, windmills can be rotated for max efficiency". Everything else here is a
// recommendation taken (ask only with screenshots).
//
// One more scene in the page's one renderer, made when the tab first opens. A windmill on a rise and a
// water mill on the river drive wooden shafts on trestles through three gearboxes to the pump house of a
// small dry dock; the dock drains at the pump's share. The game's settlement textures (timber, plank,
// boards, iron, fieldstone, shingle, thatch, stone) sampled nearest; sails and wheel cloth from
// tools/art/early_power_art.py. The sails, the wheel, the shafts and the gears turn because the wind and
// the river turn them; nothing turns in a calm with the wheel on the line. At night the pump house, the
// mills' windows and the dock's lamp posts light what is near them.
(function () {
  "use strict";
  const T = THREE, K = EARLY.KIT, E = n => "e:" + n;
  const { rbox, lathe, put, matDS, boardBetween, crease, planarUV, river, ground, label } = K;

  // ---------------------------------------------------------------- the rule (design 15)
  const R = { cutIn: 3, full: 8, furl: 20, shaftKW: 3.0, rated: 6.0, fullFlow: 1.2, lossCell: 0.005, lossGear: 0.03, cap: 8.0, steps: 20, pumpKW: 2.0, pumpCells: 4.0, floodCells: 6.0, turnS: 2.0 };
  const windShare = v => v < R.cutIn || v > R.furl ? 0 : v < R.full ? (v - R.cutIn) / (R.full - R.cutIn) : 1;
  const steps = f => Math.floor(clamp(f, 0, 1) * R.steps + 1e-9) / R.steps;
  // the network on this page: 10 shaft cells, 3 gearboxes
  const NSHAFT = 10, NGEAR = 3, EFF = Math.pow(1 - R.lossCell, NSHAFT) * Math.pow(1 - R.lossGear, NGEAR);
  // the state: wind from (compass degrees, north = -z), its speed, the windmill's facing (twelfths from +x
  // toward +z), the water mill's clutch, the pump's order and the dock's water (layers above its floor)
  const SH = { from: 240, v: 10, face: 4, shaft: true, pump: "shut", water: 2.4, turnT: 0, cap: 0 };
  const FLOOR = -4, FULL = 3.5;
  const COMPASS = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
  const nameOf = deg => COMPASS[Math.round(((deg % 360) + 360) % 360 / 22.5) % 16];
  const fromVec = () => { const a = SH.from * Math.PI / 180; return [Math.sin(a), -Math.cos(a)]; };
  const faceVec = (k = SH.face) => { const a = k * Math.PI / 6; return [Math.cos(a), Math.sin(a)]; };
  const bearing = ([x, z]) => ((Math.atan2(x, -z) * 180 / Math.PI) + 360) % 360;
  function solve() {
    const f = fromVec(), s = faceVec(), cosA = f[0] * s[0] + f[1] * s[1], off = Math.acos(clamp(cosA, -1, 1)) * 180 / Math.PI;
    const ws = windShare(SH.v), fs = Math.max(0, cosA), turning = SH.turnT > 0;
    const wKW = turning ? 0 : R.shaftKW * ws * fs, mKW = SH.shaft ? R.rated * clamp(1.2 / R.fullFlow, 0, 1) : 0;
    const made = wKW + mKW, sent = Math.min(R.cap, made * EFF);
    const draining = SH.pump === "drain" && SH.water > 0.001, dem = draining ? R.pumpKW : 0;
    const share = dem > 0 ? steps(sent / dem) : 1;
    return { ws, fs, off, wKW, mKW, made, sent, dem, share, turning, draining, cells: draining ? R.pumpCells * share : 0, mill: steps(ws * fs) };
  }

  // ---------------------------------------------------------------- the pieces
  const SY = 3.3;                               // the shafts' height, a layer above the rise
  const BOX = 0.62;                             // half a gearbox
  const dirOf = (a, b) => { const dx = b[0] - a[0], dz = b[1] - a[1], L = Math.hypot(dx, dz); return [dx / L, dz / L]; };
  const Yv = new T.Vector3(0, 1, 0);
  // a peg gear: one toothed board, turned about its own axle (local y), planks
  function gearGeo(r, teeth, depth) {
    const sh = new T.Shape();
    for (let i = 0; i <= teeth * 4; i++) { const a = i / (teeth * 4) * Math.PI * 2, k = i % 4, rr = k === 1 || k === 2 ? r : r * 0.84; if (i === 0) sh.moveTo(rr * Math.cos(a), rr * Math.sin(a)); else sh.lineTo(rr * Math.cos(a), rr * Math.sin(a)); }
    const hole = new T.Path(); hole.absarc(0, 0, 0.07, 0, Math.PI * 2, true); sh.holes.push(hole);
    const g = new T.ExtrudeGeometry(sh, { depth, bevelEnabled: true, bevelThickness: 0.015, bevelSize: 0.015, bevelSegments: 1, curveSegments: 4 });
    g.translate(0, 0, -depth / 2); g.rotateX(-Math.PI / 2); planarUV(g, 1); return crease(g, 35);
  }
  // a shaft's own piece: a round timber shaft from a to b at SY, couplings at each cell edge, all turning
  function shaftRun(S, a, b, cells) {
    const [ux, uz] = dirOf(a, b), L = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const g = new T.Group(); g.position.set(a[0], SY, a[1]); g.quaternion.setFromUnitVectors(Yv, new T.Vector3(ux, 0, uz)); S.group.add(g);
    const spin = new T.Group(); g.add(spin);
    put(spin, lathe([[0.115, 0], [0.12, 0.05], [0.12, L - 0.05], [0.115, L]], 1, 14), E("timber"));
    for (const t of cells) put(spin, new T.TorusGeometry(0.135, 0.04, 8, 18), E("iron"), 0, t, 0, { rx: Math.PI / 2 });
    S.spins.push(spin); return { g, spin, mid: [a[0] + (b[0] - a[0]) / 2, a[1] + (b[1] - a[1]) / 2], u: [ux, uz] };
  }
  // a trestle: two raked legs to a cap under the shaft, a brace between, an iron strap round the shaft
  function trestle(S, x, z, u) {
    const p = [-u[1], u[0]], g0 = S.gAt(x, z), top = SY - 0.13;
    for (const s of [-1, 1]) boardBetween(S.group, E("timber"), [x + p[0] * s * 0.72, g0, z + p[1] * s * 0.72], [x + p[0] * s * 0.14, top, z + p[1] * s * 0.14], 0.14, 0.13, 1, [u[0], 0, u[1]]);
    boardBetween(S.group, E("timber"), [x - p[0] * 0.38, top + 0.01, z - p[1] * 0.38], [x + p[0] * 0.38, top + 0.01, z + p[1] * 0.38], 0.22, 0.12, 1);
    const yb = g0 + (top - g0) * 0.42;
    boardBetween(S.group, E("plank"), [x - p[0] * 0.55, yb, z - p[1] * 0.55], [x + p[0] * 0.55, yb, z + p[1] * 0.55], 0.16, 0.05, 2);
    const ring = put(S.group, new T.TorusGeometry(0.15, 0.035, 8, 18), E("iron"), x, SY, z); ring.quaternion.setFromUnitVectors(new T.Vector3(0, 0, 1), new T.Vector3(u[0], 0, u[1]));
  }
  // a gearbox: a timber frame on stilts round two crossing peg gears, a boarded floor and lid.
  // axes: the shaft directions that meet it ([ux, uz], or "up" for a vertical shaft)
  function gearbox(S, x, z, axes, o = {}) {
    const g0 = o.g0 != null ? o.g0 : S.gAt(x, z), y0 = SY - BOX, y1 = SY + BOX, grp = new T.Group(); grp.position.set(x, 0, z); S.group.add(grp);
    // a hexagonal frame, its flat sides to the six neighbours, so a shaft meets a side square on
    const rc = BOX + 0.08, C = [0, 1, 2, 3, 4, 5].map(k => [Math.sin(k * Math.PI / 3) * rc, Math.cos(k * Math.PI / 3) * rc]);
    for (const [cx, cz] of C) put(grp, rbox(0.15, y1 - g0 + 0.04, 0.15, 0.04, 1), E("timber"), cx * 0.93, g0, cz * 0.93);
    for (let k = 0; k < 6; k++) { const a = C[k], b = C[(k + 1) % 6];
      boardBetween(grp, E("timber"), [a[0] * 0.93, y0 + 0.02, a[1] * 0.93], [b[0] * 0.93, y0 + 0.02, b[1] * 0.93], 0.11, 0.11, 1);
      boardBetween(grp, E("timber"), [a[0] * 0.93, y1, a[1] * 0.93], [b[0] * 0.93, y1, b[1] * 0.93], 0.11, 0.11, 1); }
    const slab = (r, h, k, y) => { const g = crease(new T.CylinderGeometry(r, r, h, 6), 40); g.translate(0, h / 2, 0); planarUV(g, 2); put(grp, g, E(k), 0, y, 0); };
    slab(rc - 0.04, 0.06, "boards", y0 - 0.03); slab(rc + 0.14, 0.09, "boards", y1); slab(rc + 0.05, 0.08, "shingle", y1 + 0.09);
    if (g0 < y0 - 1.0) for (const k of [0, 3]) { const a = C[k], b = C[k + 1]; boardBetween(grp, E("plank"), [a[0] * 0.93, g0 + 0.4, a[1] * 0.93], [b[0] * 0.93, y0 - 0.2, b[1] * 0.93], 0.12, 0.05, 2); }
    // each axle runs from the side its shaft meets to the middle (spans), a gear on its inner end
    axes.forEach((ax, i) => {
      const [lo, hi] = (o.spans && o.spans[i]) || [-BOX, BOX];
      const ag = new T.Group(); ag.position.set(0, SY, 0); grp.add(ag);
      ag.quaternion.setFromUnitVectors(Yv, new T.Vector3(ax[0], 0, ax[1]));
      const sp = new T.Group(); ag.add(sp);
      const gy = lo >= 0 ? 0.16 : hi <= 0 ? -0.16 : (i ? -0.16 : 0.16);
      put(sp, gearGeo(i ? 0.32 : 0.42, i ? 9 : 12, 0.09), E("plank"), 0, gy, 0);
      put(sp, lathe([[0.075, -0.06], [0.11, -0.05], [0.11, 0.05], [0.075, 0.06]], 0.5, 12), E("iron"), 0, gy, 0);
      put(sp, lathe([[0.1, lo], [0.1, hi]], 1, 12), E("timber"));
      S.spins.push(sp); sp.userData.ratio = i ? 1.35 : 1;
    });
    return { x, z };
  }
  // a gabled roof over a w x d box from y0, ridge along x, h high
  function gable(parent, w, d, y0, h, k) {
    const a = w / 2 + 0.25, b = d / 2 + 0.3, P = [-a, y0, -b, a, y0, -b, a, y0 + h, 0, -a, y0 + h, 0, -a, y0, b, a, y0, b], tri = [0, 3, 2, 0, 2, 1, 4, 5, 2, 4, 2, 3], pos = [], uv = [];
    tri.forEach(i => { pos.push(P[i * 3], P[i * 3 + 1], P[i * 3 + 2]); uv.push(P[i * 3] / 2, Math.hypot(P[i * 3 + 1] - y0, Math.abs(P[i * 3 + 2]) - b) / 2); });
    const rg = new T.BufferGeometry(); rg.setAttribute("position", new T.Float32BufferAttribute(pos, 3)); rg.setAttribute("uv", new T.Float32BufferAttribute(uv, 2)); rg.computeVertexNormals(); put(parent, rg, matDS(E(k)));
    const c = w / 2, e = d / 2, gp = [-c, y0, -e, -c, y0, e, -c, y0 + h * (e / b), 0, c, y0, e, c, y0, -e, c, y0 + h * (e / b), 0], gg = new T.BufferGeometry();
    gg.setAttribute("position", new T.Float32BufferAttribute(gp, 3)); gg.setAttribute("uv", new T.Float32BufferAttribute([gp[2] / 2, gp[1] / 2, gp[5] / 2, gp[4] / 2, 0, gp[7] / 2, gp[11] / 2, gp[10] / 2, gp[14] / 2, gp[13] / 2, 0, gp[16] / 2], 2)); gg.computeVertexNormals(); put(parent, gg, matDS(E("plank")));
  }
  // The windmill (early-power design 4, 15.1): the tower stands, the cap turns on its curb with the
  // sails. Returns the cap (its y rotation is the facing) and the sails.
  function windmill(S, x, y, z) {
    const g = new T.Group(); g.position.set(x, y, z); S.group.add(g);
    put(g, lathe([[0, -0.8], [1.42, -0.8], [1.42, 0.5], [1.36, 1.0], [1.25, 1.25], [0, 1.25]], 2), E("fieldstone"));
    put(g, lathe([[1.24, 0], [1.2, 0.6], [1.05, 4.0], [0.92, 6.4], [0, 6.42]], 2), E("shingle"), 0, 1.2, 0);
    put(g, rbox(0.82, 1.55, 0.22, 0.05, 1), E("timber"), 0, 1.2, 1.12);
    put(g, rbox(0.62, 1.38, 0.12, 0.03, 2), E("plank"), 0, 1.25, 1.2);
    for (const yy of [3.2, 5.2]) put(g, rbox(0.42, 0.5, 0.16, 0.04, 1), "glow:m:tex_window#ffc070", 0, yy, 1.06 - (yy - 3.2) * 0.06);
    put(g, lathe([[1.0, 0], [1.06, 0.04], [1.06, 0.14], [1.0, 0.18], [0, 0.18]], 1, 24), E("timber"), 0, 7.45, 0);
    const cap = new T.Group(); cap.position.set(0, 7.55, 0); g.add(cap);
    put(cap, lathe([[1.0, 0], [1.16, 0.1], [1.14, 0.55], [1.0, 1.1], [0.76, 1.55], [0.4, 1.82], [0, 1.9]], 2), matDS(E("thatch")));
    put(cap, new T.CylinderGeometry(0.14, 0.18, 1.3, 14), E("iron"), 0, 0.5, 0.95, { rx: Math.PI / 2 });
    // the tail pole the cap is turned by, down the back to a wheel at the curb
    boardBetween(cap, E("timber"), [0, 0.6, -0.9], [0, -7.0, -4.0], 0.16, 0.16, 1, [1, 0, 0]);
    const sails = new T.Group(); sails.position.set(0, 0.5, 1.6); cap.add(sails);
    put(sails, lathe([[0, -0.3], [0.32, -0.25], [0.36, 0], [0.32, 0.25], [0, 0.3]], 1, 14), E("iron"), 0, 0, 0, { rx: Math.PI / 2 });
    for (let i = 0; i < 4; i++) {
      const arm = new T.Group(); arm.rotation.z = Math.PI / 2 * i + 0.35; sails.add(arm);
      put(arm, rbox(0.18, 4.7, 0.14, 0.04, 1), E("timber"), 0, 0.1, 0.05);
      const sg = new T.BufferGeometry(), L0 = 0.9, L1 = 4.6, w0 = 0.6, w1 = 1.15;
      sg.setAttribute("position", new T.Float32BufferAttribute([0.1, L0, 0, w0, L0, -0.03, w1, L1, -0.06, 0.1, L1, 0], 3));
      sg.setAttribute("uv", new T.Float32BufferAttribute([0, L0 / 2, w0 / 2, L0 / 2, w1 / 2, L1 / 2, 0, L1 / 2], 2)); sg.setIndex([0, 1, 2, 0, 2, 3]); sg.computeVertexNormals();
      put(arm, sg, matDS(E("sailcloth")), 0, 0, 0.12);
    }
    S.lights.push({ x: x + 0.9, y: y + 3.4, z: z + 1.4, c: lin(0xffb060), p: 1.0, R: 4.2 });
    return { g, cap, sails };
  }
  // the pump house of the dock: fieldstone below, planks above, a gable of shingle, lit windows, the
  // pump's flywheel on its north wall, a spout to the river, a vane on the ridge
  function pumpHouse(S, x, z) {
    const g = new T.Group(); g.position.set(x, 0, z); S.group.add(g);
    put(g, rbox(3.3, 1.7, 3.3, 0.08, 2), E("fieldstone"));
    put(g, rbox(3.1, 2.0, 3.1, 0.06, 2), E("plank"), 0, 1.7, 0);
    put(g, rbox(3.35, 0.15, 3.35, 0.05, 1), E("timber"), 0, 1.62, 0);
    gable(g, 3.1, 3.1, 3.7, 1.45, "shingle");
    for (const [wx, wz, ry] of [[0.8, 1.56, 0], [-0.8, 1.56, 0], [1.56, 0, Math.PI / 2]]) put(g, rbox(0.56, 0.62, 0.1, 0.03, 1), "glow:m:tex_window#ffc070", wx, 2.35, wz, { ry });
    put(g, rbox(0.95, 1.55, 0.14, 0.04, 2), E("plank"), 0, 0.02, 1.68);
    S.lights.push({ x: x, y: 2.6, z: z + 2.4, c: lin(0xffc070), p: 1.0, R: 4.6 }, { x: x + 2.3, y: 2.6, z: z, c: lin(0xffc070), p: 0.8, R: 3.6 });
    // the flywheel on the north wall, turned by the shaft through the house
    const fw = new T.Group(); fw.position.set(-0.4, 2.0, -1.85); g.add(fw); const fs = new T.Group(); fw.add(fs);
    put(fs, new T.TorusGeometry(0.62, 0.08, 8, 30), E("millwheel"));
    for (let i = 0; i < 6; i++) { const sp = put(fs, rbox(0.06, 1.2, 0.06, 0.02, 0.5), E("timber"), 0, -0.6, 0); sp.rotation.z = i * Math.PI / 3; }
    put(fs, lathe([[0, -0.1], [0.12, -0.08], [0.12, 0.08], [0, 0.1]], 0.5, 12), E("iron"), 0, 0, 0, { rx: Math.PI / 2 });
    // the spout: a plank trough out of the east wall to the river, and the water it pours
    const sp0 = [x + 1.66, 1.1, z - 0.6], sp1 = [x + 4.3, 0.85, z - 0.6];
    boardBetween(S.group, E("plank"), sp0, sp1, 0.42, 0.05, 2);
    for (const s of [-1, 1]) boardBetween(S.group, E("plank"), [sp0[0], sp0[1] + 0.14, sp0[2] + s * 0.21], [sp1[0], sp1[1] + 0.14, sp1[2] + s * 0.21], 0.05, 0.18, 2, [0, 0, s]);
    const ft = freshTex(E("riverwater")); ft.repeat.set(0.3, 1);
    const fm = PBD.litMaterial(ft, 0xffffff, { transparent: true, opacity: 0, depthWrite: false, side: T.DoubleSide });
    const fall = new T.Mesh(new T.PlaneGeometry(0.34, 1.25), fm); fall.position.set(sp1[0] + 0.05, 0.25, sp1[2]); fall.rotation.y = Math.PI / 2; S.group.add(fall);
    const run = new T.Mesh(new T.PlaneGeometry(2.6, 0.34), fm); run.rotation.x = -Math.PI / 2; run.rotation.z = -0.1; run.position.set((sp0[0] + sp1[0]) / 2, 1.0, sp0[2]); S.group.add(run);
    // the suction pipe: out of the south wall, over the coping, down into the dock
    const pp = [[x + 0.7, 0.9, z + 1.6], [x + 0.7, 0.9, z + 3.6], [x + 0.7, -0.4, z + 4.0], [x + 0.7, -3.7, z + 4.1]];
    put(S.group, new T.TubeGeometry(new T.CatmullRomCurve3(pp.map(p => new T.Vector3(...p)), false, "catmullrom", 0.1), 20, 0.13, 10, false), E("timber"));
    // the vane on the ridge: the wind turns it
    const vane = new T.Group(); vane.position.set(x + 0.9, 5.15, z); S.group.add(vane);
    put(S.group, lathe([[0.04, 0], [0.03, 0.55], [0, 0.56]], 0.5, 8), E("iron"), x + 0.9, 5.05, z);
    const ash = new T.Shape(); ash.moveTo(0.55, 0); ash.lineTo(0.3, 0.12); ash.lineTo(0.3, 0.04); ash.lineTo(-0.35, 0.04); ash.lineTo(-0.55, 0.2); ash.lineTo(-0.5, 0); ash.lineTo(-0.55, -0.2); ash.lineTo(-0.35, -0.04); ash.lineTo(0.3, -0.04); ash.lineTo(0.3, -0.12); ash.closePath();
    const ag = new T.ExtrudeGeometry(ash, { depth: 0.03, bevelEnabled: false }); ag.translate(0, 0, -0.015); ag.rotateX(-Math.PI / 2); planarUV(ag, 0.5);
    put(vane, ag, E("iron"), 0, 0.5, 0);
    return { g, fs, fm, ft, vane, socket: [x - 1.66, z] };
  }

  // ---------------------------------------------------------------- the scene
  function build() {
    const S = newScene("shafts"); S.spins = []; S.etherLight = true; S.lookOnly = true;
    const N = 13, riverX = z => 16 + 1.6 * Math.sin(z / 8);
    const isRiver = (q, r) => Math.abs(hx(q, r) - riverX(hz(q, r))) < 2.6;
    const WQ = -5, WR = -3;
    const rise = (q, r) => { const d = hexDist(q - WQ, r - WR); return d <= 1 ? 2 : d <= 3 ? 1 : 0; };
    const dock = (q, r) => r >= 0 && r <= 3 && hx(q, r) > 1 && hx(q, r) < 11.6;
    const H = (q, r) => isRiver(q, r) ? -1 : dock(q, r) ? FLOOR : rise(q, r);
    ground(S, N, H, (q, r, h) => h === FLOOR ? E("stone") : (h === 0 && Math.hypot(hx(q, r) - 6, hz(q, r) + 4.5) < 5) ? E("cobble") : null);
    // the dock's walls are dressed stone, not earth: a stone skin over the earth sides round the basin
    { const G = new PBD.Geo();
      for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) { if (hexDist(q, r) > N || !dock(q, r)) continue;
        for (let k = 0; k < 6; k++) { const nq = q + DIRS[k][0], nr = r + DIRS[k][1]; if (dock(nq, nr)) continue; const h2 = isRiver(nq, nr) ? -1 : 0;
          const A = corner(q, r, k), B = corner(q, r, k + 1), a = k * Math.PI / 3 + Math.PI, f = 0.02, ca = Math.cos(a) * f, sa = Math.sin(a) * f;
          G.face([[A[0] + ca, FLOOR, A[1] + sa], [B[0] + ca, FLOOR, B[1] + sa], [B[0] + ca, h2, B[1] + sa], [A[0] + ca, h2, A[1] + sa]], [Math.cos(a), 0, Math.sin(a)]); } }
      const m = new T.Mesh(G.build(2), mat(E("fieldstone"))); m.receiveShadow = true; S.group.add(m); }
    river(S, N, isRiver, -0.35);
    // the dock's water: one sheet over its cells, lowered as the pump takes it
    { const t = freshTex(E("riverwater")), G = new PBD.Geo(); let n = 0;
      for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) if (hexDist(q, r) <= N && dock(q, r)) { n++; G.face(hexPts(q, r).map(p => [p[0], 0, p[1]]), [0, 1, 0], p => [p[0] / 4, p[2] / 4]); }
      S.dockWater = new T.Mesh(G.build(4), PBD.litMaterial(t, 0xd8e8ff, { transparent: true, opacity: 0.86, depthWrite: false })); S.dockWater.receiveShadow = true; S.group.add(S.dockWater); S.dockTex = t; S.dockCells = n; }
    // the gate: a timber caisson across the dock's river end
    { const gx = 12.35, z0 = -1.4, z1 = 8.9; put(S.group, rbox(0.5, 4.6, z1 - z0, 0.06, 2), E("plank"), gx, FLOOR, (z0 + z1) / 2);
      for (const zz of [z0 + 0.4, (z0 + z1) / 2, z1 - 0.4]) put(S.group, rbox(0.62, 4.75, 0.26, 0.05, 1), E("timber"), gx, FLOOR, zz); }
    // a hull on keel blocks in the dock
    { const hull = new T.Group(); hull.position.set(6.2, FLOOR + 0.55, 3.7); S.group.add(hull);
      const hg = lathe([[0, 0], [0.13, 0.005], [0.2, 0.05], [0.225, 0.15], [0.232, 0.21], [0.212, 0.21], [0.205, 0.15], [0.182, 0.065], [0.12, 0.035], [0, 0.035]], 0.09, 24); hg.scale(2.15 * 6.8, 6.8, 6.8);
      put(hull, crease(hg, 50), E("plank"));
      for (const dx of [-2.4, -0.8, 0.8, 2.4]) put(S.group, rbox(0.5, 0.55, 1.1, 0.05, 1), E("timber"), 6.2 + dx, FLOOR, 3.7); }
    const GS = new PBD.GeoSet();
    for (const [q, r] of [[-3, 8], [-6, 9], [-10, 6], [-12, 3], [-9, -9], [-4, -9], [-1, 9], [-12, 10], [2, -11], [-7, 11], [-2, 6]]) { const h = H(q, r); if (h >= 0 && !dock(q, r)) treeAt(GS, q, r, h); }
    // lamp posts round the dock's coping, at the pump house and at the junction
    for (const [x, z] of [[1.3, -1.6], [11.0, -1.9], [0.0, 9.2], [10.4, 9.4], [-2.2, -2.6], [-17.0, 0.8]]) lampPost(S, GS, x, S.gAt(x, z), z);
    addMeshes(GS, S.group);

    // the windmill on its rise, facing SH.face
    const WX = hx(WQ, WR), WZ = hz(WQ, WR); S.wind = windmill(S, WX, 2, WZ);
    S.wind.cap.rotation.y = Math.PI / 2 - SH.face * Math.PI / 6; SH.cap = S.wind.cap.rotation.y;
    // the water mill on the east bank's west side, its axle's landward end coming out of the house's west wall
    const MZ = hz(5, -6), RX = riverX(MZ), MX = RX - 5.2;
    S.mill = K.waterMill(S, MX, 0, MZ, RX - 1.2, -0.35);
    // the pump house beside the dock, its socket on the west wall
    const PQ = [4, -2], PX = hx(...PQ), PZ = hz(...PQ); S.pump = pumpHouse(S, PX, PZ);

    // the network on the hex grid: three runs, three gearboxes
    const c = (q, r) => [hx(q, r), hz(q, r)];
    const G1 = c(-5, -2), J = c(1, -2), G3 = c(5, -6);
    const dE = [1, 0], dM = dirOf(J, G3);
    const u0 = dirOf([hx(WQ, WR), hz(WQ, WR)], G1);
    S.boxes = [gearbox(S, ...G1, [u0, dE], { g0: 2, spans: [[-BOX, 0.2], [-0.05, BOX]] }), gearbox(S, ...J, [dE, dM], { spans: [[-BOX, BOX], [0.05, BOX]] }), gearbox(S, ...G3, [dM, [-1, 0]], { spans: [[-BOX, 0.2], [-BOX, -0.05]] })];
    // the windmill's stub: from its tower foot into the first gearbox
    const stub = shaftRun(S, [WX + u0[0] * 1.3, WZ + u0[1] * 1.3], [G1[0] - u0[0] * BOX, G1[1] - u0[1] * BOX], []);
    const runs = [
      { a: G1, b: J, n: 5, name: "w" },   // the windmill's run, 5 cells
      { a: J, b: G3, n: 3, name: "m" },   // the water mill's, 3 cells
      { a: J, b: [PX, PZ], n: 2, name: "p", end: 1.66 },  // the trunk to the pump house, 2 cells
    ];
    S.runs = runs.map(o => {
      const u = dirOf(o.a, o.b), L = Math.hypot(o.b[0] - o.a[0], o.b[1] - o.a[1]);
      const a = [o.a[0] + u[0] * BOX, o.a[1] + u[1] * BOX], b = [o.b[0] - u[0] * (o.end || BOX), o.b[1] - u[1] * (o.end || BOX)];
      const edges = []; for (let i = 0; i <= o.n; i++) { const t = W / 2 + i * W - BOX; if (t > 0.05 && t < Math.hypot(b[0] - a[0], b[1] - a[1]) - 0.05) edges.push(t); }
      const R0 = shaftRun(S, a, b, edges);
      for (let i = 1; i <= o.n; i++) { const t = i * W, x = o.a[0] + u[0] * t, z = o.a[1] + u[1] * t; if (t < L - 1.0) trestle(S, x, z, u); }
      return { ...R0, name: o.name };
    });
    // the water mill's own stub, from its west wall into the third gearbox
    shaftRun(S, [MX - 2.5, MZ], [G3[0] + BOX, G3[1]], []);
    // the mill's axle continues through the house to the wheel: it turns with the wheel
    S.stubs = [stub];

    // the wind: streaks that drift downwind, and the vane
    { const sm = new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.3, depthWrite: false, side: T.DoubleSide, fog: true });
      const sg = new T.PlaneGeometry(1.8, 0.045); S.streaks = [];
      for (let i = 0; i < 80; i++) { const m = new T.Mesh(sg, sm); m.userData.p = [(H2(i, 3) - 0.5) * 64, 1.5 + H2(i, 5) * 9, (H2(i, 7) - 0.5) * 56]; m.userData.k = 0.7 + H2(i, 11) * 0.6; S.group.add(m); S.streaks.push(m); }
      S.streakMat = sm; }

    // labels, shown only for what the view is on (CLAUDE.md, "Controls never cover the view")
    const L = (text, x, y, z) => { const i = S.tags.length; label(S, text, x, y, z); return i; };
    S.lab = {
      wind: L("", WX, 12.2, WZ), mill: L("", MX, 6.2, MZ), pump: L("", PX, 6.6, PZ),
      g1: L("", G1[0], SY + 1.3, G1[1]), j: L("", J[0], SY + 1.3, J[1]), g3: L("", G3[0], SY + 1.3, G3[1]),
      rw: L("", S.runs[0].mid[0], SY + 0.7, S.runs[0].mid[1]), rm: L("", S.runs[1].mid[0], SY + 0.7, S.runs[1].mid[1]), rp: L("", S.runs[2].mid[0], SY + 0.7, S.runs[2].mid[1]),
      dock: L("", 6.2, 0.6, 6.5),
    };
    finish(S);
    S.cam = { tx: -2, ty: 2, tz: -2, dist: 44, yaw: 0.35, pitch: 0.52 };

    let acc = 0, ang = 0, sails = 0, wheel = 0;
    S.anim.push((t, dt) => {
      // the cap turning (design 15.1: a turn takes turn_s, sails standing)
      const want = Math.PI / 2 - SH.face * Math.PI / 6;
      if (SH.turnT > 0) { SH.turnT = Math.max(0, SH.turnT - dt); const f = 1 - SH.turnT / R.turnS; S.wind.cap.rotation.y = SH.cap + (want - SH.cap) * (f * f * (3 - 2 * f)); if (SH.turnT === 0) SH.cap = want; }
      const n = solve();
      sails += dt * 1.4 * n.ws * n.fs * (SH.v / 9) * (n.turning ? 0 : 1); S.wind.sails.rotation.z = -sails;
      wheel += dt * 0.9; S.mill.spin.rotation.z = -wheel;
      S.water.offset.y -= dt * 0.18 * 1.2;
      // every shaft and gear turns together, at a speed set by what drives them
      const w = 3.2 * Math.min(1, n.sent / 3); ang += dt * w;
      for (const s of S.spins) s.rotation.y = ang * (s.userData.ratio || 1);
      S.pump.fs.rotation.z = -ang * (n.draining ? n.share : 0) * 0.8;
      // the dock: drained at the pump's rate, flooded by its sluices
      if (n.draining) SH.water = Math.max(0, SH.water - n.cells * dt / S.dockCells);
      if (SH.pump === "flood") SH.water = Math.min(FULL, SH.water + R.floodCells * dt / S.dockCells);
      S.dockWater.position.y = FLOOR + SH.water; S.dockWater.visible = SH.water > 0.02; S.dockTex.offset.x += dt * 0.01;
      S.pump.fm.opacity = n.draining ? 0.35 + 0.5 * n.share : 0; S.pump.ft.offset.y -= dt * 1.4;
      // the vane and the streaks follow the wind
      const f = fromVec(); S.pump.vane.rotation.y = Math.atan2(f[1], -f[0]) + Math.PI;
      const dx = -f[0], dz = -f[1], sp = Math.max(0.6, SH.v) * 0.8, rot = -Math.atan2(dz, dx);
      S.streakMat.opacity = (ST.night ? 0.08 : 0.28) * Math.min(1, SH.v / 6);
      for (const m of S.streaks) { const p = m.userData.p; p[0] += dx * sp * m.userData.k * dt; p[2] += dz * sp * m.userData.k * dt; if (p[0] > 32) p[0] -= 64; if (p[0] < -32) p[0] += 64; if (p[2] > 28) p[2] -= 56; if (p[2] < -28) p[2] += 56; m.position.set(p[0], p[1] + Math.sin(t * 1.3 + p[0]) * 0.2, p[2]); m.rotation.set(0, rot, 0); }
      acc += dt; if (acc > 0.2) { acc = 0; S.tagText(n); if (S.upd) S.upd(n); }
    });
    const pct = v => Math.round(v * 100) + "%";
    S.tagText = n => {
      const set = (i, s) => { S.tags[i].text = s; const el = $("tg" + i); if (el) el.textContent = s; };
      const turning = n.sent > 0.01 ? (n.dem > 0 ? "Turning " + pct(n.share) : "Turning, no load") : "Still";
      set(S.lab.wind, n.turning ? "Windmill: turning the cap" : n.fs <= 0 ? `Windmill: wind ${pct(n.ws)}, side on` : `Windmill: wind ${pct(n.ws)}, facing ${pct(n.fs)}, ${n.wKW.toFixed(1)} kW`);
      set(S.lab.mill, SH.shaft ? `Water mill: clutch on the shaft, ${n.mKW.toFixed(1)} kW` : "Water mill: clutch on the line");
      set(S.lab.pump, SH.pump === "drain" ? (SH.water <= 0.001 ? "Pump: dock dry" : n.sent > 0.01 ? `Pump ${pct(n.share)}, ${n.cells.toFixed(1)} cells a second` : "Pump: by hand") : SH.pump === "flood" ? "Pump house: flooding" : "Pump house: shut");
      for (const k of ["g1", "j", "g3"]) set(S.lab[k], "Gearbox: " + turning);
      for (const k of ["rw", "rm", "rp"]) set(S.lab[k], `Shaft: ${turning}, ${n.sent.toFixed(1)} of ${n.dem.toFixed(1)} kW`);
      set(S.lab.dock, `Dock: ${Math.round(SH.water * S.dockCells)} of ${Math.round(FULL * S.dockCells)} water cells`);
    };
    S.status = () => { const n = solve(); return `shafts | wind ${nameOf(SH.from)} ${SH.v} m/s | windmill ${n.wKW.toFixed(1)} kW | wheel ${n.mKW.toFixed(1)} kW | ${n.sent.toFixed(1)} kW on the shafts | pump ${SH.pump === "drain" ? pct(n.share) : SH.pump}`; };
    S.hot = [["e:icon-windmill", "Windmill", 1], ["e:icon-wheel", "Gearbox", 4], ["e:icon-planks", "Wooden shaft", 16], ["e:icon-crate", "Trestle", 12], ["e:icon-water-mill", "Water mill", 1], ["g:hand", "Hand"]];
    S.sel = 2;
    S.tagText(solve());
    return S;
  }

  // ---------------------------------------------------------------- the side panel
  function rose(n) {
    const f = SH.from * Math.PI / 180, fb = bearing(faceVec()) * Math.PI / 180, c = 60, r = 46;
    const pt = (a, rr) => [(c + Math.sin(a) * rr).toFixed(1), (c - Math.cos(a) * rr).toFixed(1)];
    const [ax, ay] = pt(f, r), [bx, by] = pt(f, 12), [sx, sy] = pt(fb, 34), [tx, ty] = pt(fb + Math.PI, 20);
    return `<svg viewBox="0 0 120 120" width="120" height="120" role="img" aria-label="Wind from ${nameOf(SH.from)}, sails facing ${nameOf(bearing(faceVec()))}">
      <circle cx="60" cy="60" r="${r}" fill="rgba(5,15,20,.7)" stroke="rgba(140,191,189,.5)"/>
      ${["N", "E", "S", "W"].map((l, i) => { const [x, y] = pt(i * Math.PI / 2, r - 9); return `<text x="${x}" y="${(+y + 4).toFixed(1)}" text-anchor="middle" font-family="VT323,monospace" font-size="14" fill="#a89d86">${l}</text>`; }).join("")}
      <line x1="${ax}" y1="${ay}" x2="${bx}" y2="${by}" stroke="#8fc3d8" stroke-width="3" stroke-linecap="round"/>
      <circle cx="${ax}" cy="${ay}" r="4" fill="#8fc3d8"/>
      <line x1="${tx}" y1="${ty}" x2="${sx}" y2="${sy}" stroke="${n.fs > 0 ? "#f0b43c" : "#ff6b57"}" stroke-width="4" stroke-linecap="round"/>
      <circle cx="${sx}" cy="${sy}" r="6" fill="none" stroke="${n.fs > 0 ? "#f0b43c" : "#ff6b57"}" stroke-width="2"/></svg>`;
  }
  function side(el) {
    const S = CUR;
    el.innerHTML = `<div class="field"><span>Wind</span>
        <label for="sFrom" class="keys">From <b id="sFv"></b></label><input type="range" id="sFrom" min="0" max="345" step="15" value="${SH.from}">
        <label for="sV" class="keys">Speed <b id="sVv"></b> m/s</label><input type="range" id="sV" min="0" max="25" step="1" value="${SH.v}"></div>
      <div class="field"><span>Windmill</span>
        <div style="display:grid;grid-template-columns:120px 1fr;gap:8px;align-items:center"><div id="sRose"></div><div class="sd" id="sFace"></div></div>
        <div class="seg"><button class="btn" id="sL" aria-label="Turn left">&#9664; Turn left</button><button class="btn" id="sR" aria-label="Turn right">Turn right &#9654;</button></div></div>
      <div class="field"><span>Water mill clutch</span><div class="seg"><button class="btn" id="sShaft" aria-pressed="${SH.shaft}">Shaft</button><button class="btn" id="sLine" aria-pressed="${!SH.shaft}">Line</button></div></div>
      <div class="field"><span>Dock pump</span><div class="seg" style="grid-template-columns:repeat(3,1fr)">${["shut", "flood", "drain"].map(k => `<button class="btn" data-pump="${k}" aria-pressed="${SH.pump === k}">${k[0].toUpperCase() + k.slice(1)}</button>`).join("")}</div></div>
      <div class="field"><span>The shafts</span><div class="sd" id="sNet"></div></div>
      <p class="keys">Look at a shaft, a gearbox or a mill to read it.</p>`;
    const upd = (n = solve()) => {
      $("sFv").textContent = `${nameOf(SH.from)} ${SH.from}\u00b0`; $("sVv").textContent = SH.v;
      $("sRose").innerHTML = rose(n);
      const fb = Math.round(bearing(faceVec()));
      $("sFace").innerHTML = `<div>Sails face ${nameOf(fb)} ${fb}\u00b0</div><div>${Math.round(n.off)}\u00b0 off the wind</div><div>Wind <b>${Math.round(n.ws * 100)}%</b> &middot; facing <b style="color:${n.fs > 0.8 ? "var(--ok)" : n.fs > 0 ? "var(--amber)" : "var(--warn)"}">${n.turning ? "turning" : Math.round(n.fs * 100) + "%"}</b></div><div>${n.wKW.toFixed(1)} of 3.0 kW</div>`;
      const mx = Math.max(n.sent, n.dem, 0.1), sh = n.share;
      $("sNet").innerHTML = `<div>Made ${n.made.toFixed(1)} kW, ${n.sent.toFixed(1)} after rubbing (${Math.round(EFF * 100)}%), cap 8</div>
        <div class="sdbar" aria-hidden="true"><i class="sup" style="width:${n.sent / mx * 100}%"></i><i class="dem" style="width:${n.dem / mx * 100}%"></i></div>
        <div>Pump asks ${n.dem.toFixed(1)} kW &middot; share <b style="color:${sh >= 1 ? "var(--ok)" : sh > 0 ? "var(--amber)" : "var(--warn)"}">${n.dem > 0 ? (n.sent > 0.01 ? Math.round(sh * 100) + "%" : "by hand") : "idle"}</b></div>
        <div>${n.draining ? n.cells.toFixed(1) + " cells a second out" : SH.pump === "flood" ? "Flooding" : SH.water <= 0.001 ? "Dock dry" : "Pump off"} &middot; ${Math.round(SH.water * S.dockCells)} water cells left</div>`;
      status();
    };
    const turn = d => { if (SH.turnT > 0) return; SH.cap = S.wind.cap.rotation.y; SH.face = ((SH.face + d) % 12 + 12) % 12; SH.turnT = R.turnS; history.replaceState(null, "", "#" + hashFor()); upd(); };
    $("sL").addEventListener("click", () => turn(1)); $("sR").addEventListener("click", () => turn(-1));
    $("sFrom").addEventListener("input", e => { SH.from = +e.target.value; history.replaceState(null, "", "#" + hashFor()); upd(); });
    $("sV").addEventListener("input", e => { SH.v = +e.target.value; history.replaceState(null, "", "#" + hashFor()); upd(); });
    for (const [id, v] of [["sShaft", true], ["sLine", false]]) $(id).addEventListener("click", () => { SH.shaft = v; history.replaceState(null, "", "#" + hashFor()); side(el); });
    for (const b of el.querySelectorAll("[data-pump]")) b.addEventListener("click", () => { SH.pump = b.dataset.pump; history.replaceState(null, "", "#" + hashFor()); side(el); });
    upd(); S.upd = upd;
  }

  // ---------------------------------------------------------------- the notes, for the info modal
  const NOTES = {
    shafts: `<section><div class="sec-head"><div class="eyebrow">Shafts &middot; openspec/changes/early-power, design 15</div><h2>Shafts, gearboxes and a windmill that faces the wind</h2>
      <p class="lede">The owner, 2026-12-03: "timber born has these gear + wood tube that transfers energy, we could use something like this to transfer energy to water pumps", then "windmills subject to wind currents /speed/direction", then "yea, windmills can be rotated for max efficiency". A windmill on a rise and a water mill on the river drive wooden shafts on trestles, through three gearboxes, to the pump house of a small dry dock. Everything below that is not a quote is a <b>recommendation taken (ask only with screenshots)</b>: the numbers, the hex rules, the keys and the recipes.</p></div>
      <div class="cards">
        <div class="card"><h3>The windmill faces a way</h3><p>Twelve ways, a twelfth of a turn apart: the six sides of its cell and the six corners. Placed, its sails face where the player looks, snapped to a twelfth; Shift and the wheel turn the ghost, as a stair's. After, the panel's Turn left and Turn right turn the cap on its curb, 2 s a turn, sails standing. R is not used: it is the walk-or-fly key.</p></div>
        <div class="card"><h3>Wind speed and direction</h3><p>The game's wind already has a direction: the atmosphere's surface wind, with its trade winds and storms, the same on every machine. The mill keeps a minute's mean of its speed (the wind share: nothing below 3 m/s, full from 8, furled above 20) and of its direction. Facing share = cos of the angle off the wind, 0 side on or behind. Output = 3.0 kW &times; wind share &times; facing share.</p></div>
        <div class="card"><h3>Shafts on the hex grid</h3><p>A wooden shaft is a block through one cell, along one of its three axes (a pair of opposite sides) or up. So a run goes cell to cell along the six neighbour directions, 2.833 m a cell, iron couplings at the cell edges. A turn, a step up or down, or a split needs a gearbox. A pentagon has no opposite sides: only a gearbox goes there.</p></div>
        <div class="card"><h3>Trestles and gearboxes</h3><p>A shaft must rest on a support within 2 cells: solid ground under it, a trestle, a gearbox, a mill or a pump. A trestle is a post a layer tall, stacked. A gearbox joins every side of its cell and the cell above and below, two crossing peg gears in a timber frame. Recipes: 2 shafts from a log and planks; 2 trestles from a log and planks; a gearbox from 4 planks, 2 wooden gears and an axle.</p></div>
        <div class="card"><h3>One rule, like the line's</h3><p>Shafts, gearboxes and trestles are stored blocks; the network is derived from them in record-id order and never saved; it never joins the electric line. Each tick: supply after rubbing (0.5% a shaft cell, 3% a gearbox, for the whole network) and capped at 8 kW, over what its machines ask, in twentieths. Every shaft and gear turns together.</p></div>
        <div class="card"><h3>The water mill's clutch</h3><p>The wheel drives its dynamo or a shaft, never both: Line (the default, every mill built before) or Shaft, set in its panel beside the sluice. The sluice stops both.</p></div>
        <div class="card"><h3>The dock pump</h3><p>The pump house asks 2.0 kW while it drains and takes 4 water cells a second at full share; its share comes from the shafts that reach its wall. No shaft, or no wind and the wheel on the line: it is pumped by hand, as the shipyard says.</p></div>
        <div class="card"><h3>Old worlds</h3><p>A windmill from before has no facing and keeps turning itself to the wind until a player turns it once. A water mill with no clutch is on the line. New blocks and fields only: no save changes.</p></div>
      </div>
      <div class="tbl"><table><thead><tr><th>This tab</th><th>Wind</th><th>Facing</th><th>Windmill</th><th>Wheel</th><th>After rubbing</th><th>Share</th><th>Pump</th></tr></thead><tbody>
        <tr><td>As it opens</td><td class="num">10 m/s, 100%</td><td class="num">30\u00b0 off, 87%</td><td class="num">2.6 kW</td><td class="num">6.0 kW</td><td class="num">8.6 &times; 0.868 = 7.46</td><td class="num">100%</td><td class="num">4.0 cells/s</td></tr>
        <tr><td>Clutch on the line, 6 m/s, 60\u00b0 off</td><td class="num">6 m/s, 60%</td><td class="num">60\u00b0 off, 50%</td><td class="num">0.9 kW</td><td class="num">0</td><td class="num">0.78</td><td class="num">35%</td><td class="num">1.4 cells/s</td></tr>
        <tr><td>Then turned head on</td><td class="num">6 m/s, 60%</td><td class="num">0\u00b0, 100%</td><td class="num">1.8 kW</td><td class="num">0</td><td class="num">1.56</td><td class="num">75%</td><td class="num">3.0 cells/s</td></tr>
        <tr><td>Side on</td><td class="num">any</td><td class="num">90\u00b0, 0%</td><td class="num">0</td><td class="num">0</td><td class="num">0</td><td class="num">&ndash;</td><td class="num">by hand</td></tr></tbody></table></div>
      <div class="cards"><div class="card"><h3>Later, not this change</h3><p>A tail vane that turns a windmill to the wind by itself; iron shafts with a bigger cap, with M20's tier II.</p></div>
        <div class="card"><h3>The art</h3><p>The settlement set's timber, planks, boards, iron, fieldstone, shingle, thatch and stone, sampled nearest, at the manifest's scale; the sailcloth and millwheel textures of tools/art/early_power_art.py. The gears are planks cut to a toothed board; no Timberborn art is used. The hotbar's shaft, gearbox and trestle icons are stand-ins (planks, the wheel, the crate) until their own are drawn.</p></div></div></section>`,
  };

  // the hash flags (#shafts-line-drain-f5-w270-v6-night)
  const flags = tab => tab !== "shafts" ? "" : (SH.shaft ? "" : "-line") + (SH.pump !== "shut" ? "-" + SH.pump : "") + (SH.face !== 4 ? "-f" + SH.face : "") + (SH.from !== 240 ? "-w" + SH.from : "") + (SH.v !== 10 ? "-v" + SH.v : "");
  function read(tab, parts) {
    SH.shaft = !parts.includes("line"); SH.pump = parts.includes("drain") ? "drain" : parts.includes("flood") ? "flood" : "shut";
    const num = (p, d) => { const s = parts.find(x => new RegExp("^" + p + "\\d+$").test(x)); return s ? +s.slice(p.length) : d; };
    SH.face = clamp(num("f", 4), 0, 11); SH.from = clamp(num("w", 240), 0, 359); SH.v = clamp(num("v", 10), 0, 25);
    const sc = SCENES && SCENES.shafts; if (sc) { SH.turnT = 0; SH.cap = sc.wind.cap.rotation.y = Math.PI / 2 - SH.face * Math.PI / 6; }
  }
  window.SHAFTS = { build, side, NOTES, flags, read, SH, solve, TABS: ["shafts"] };
})();
