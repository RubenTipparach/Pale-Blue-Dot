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
  // the state: wind from (compass degrees, north = -z), its speed, the windmill's facing (twelfths from +x
  // toward +z), the water mill's clutch, the pump's order and the dock's water (layers above its floor)
  const SH = { view: 0, from: 240, v: 10, face: 4, shaft: true, pump: "shut", water: 2.4, turnT: 0, cap: 0, pieces: null, gaxis: 0, gface: 4, dl: 0, remove: false };
  const FLOOR = -4, FULL = 3.5;
  const COMPASS = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
  const nameOf = deg => COMPASS[Math.round(((deg % 360) + 360) % 360 / 22.5) % 16];
  const fromVec = () => { const a = SH.from * Math.PI / 180; return [Math.sin(a), -Math.cos(a)]; };
  const faceVec = (k = SH.face) => { const a = k * Math.PI / 6; return [Math.cos(a), Math.sin(a)]; };
  const bearing = ([x, z]) => ((Math.atan2(x, -z) * 180 / Math.PI) + 360) % 360;
  // a windmill's facing share for facing k (twelfths)
  const facing = k => { const f = fromVec(), s = faceVec(k), c = f[0] * s[0] + f[1] * s[1]; return { fs: Math.max(0, c), off: Math.acos(clamp(c, -1, 1)) * 180 / Math.PI }; };
  // one shaft network's numbers (design 15.5): what its sources make, what reaches its machines after the
  // rubbing of every shaft cell and gearbox in it, capped, and the one share its pumps run at
  function netNumbers(S, N) {
    const ws = windShare(SH.v); let wind = 0, water = 0;
    for (const i of N.sources) { const p = SH.pieces[i];
      if (p.k === "windmill") wind += (S.mills[0] && S.mills[0].i === i && SH.turnT > 0) ? 0 : R.shaftKW * ws * facing(p.face).fs;
      else if (p.k === "wheel") water += R.rated;
      else if (p.k === "mill") water += SH.shaft ? R.rated : 0; }
    const made = wind + water;
    const eff = Math.pow(1 - R.lossCell, N.shafts) * Math.pow(1 - R.lossGear, N.gears), sent = Math.min(R.cap, made * eff);
    const pumps = SH.pump === "drain" && SH.water > 0.001 ? N.pumps.length : 0, dem = pumps * R.pumpKW, share = dem > 0 ? steps(sent / dem) : 1;
    return { made, wind, water, eff, sent, dem, share, pumps, cells: sent > 0.01 ? pumps * R.pumpCells * share : 0, shafts: N.shafts, gears: N.gears };
  }
  // what the readout shows: the network of the first pump house (else of the first windmill)
  function solve() {
    const S = SCENES.shafts, m0 = S && S.mills[0], fc = m0 ? facing(SH.face) : { fs: 0, off: 0 }, ws = windShare(SH.v), turning = SH.turnT > 0;
    const wKW = m0 && !turning ? R.shaftKW * ws * fc.fs : 0;
    let n = { made: 0, wind: 0, water: 0, eff: 1, sent: 0, dem: 0, share: 1, pumps: 0, cells: 0, shafts: 0, gears: 0 }, cells = 0;
    if (S && S.nets) {
      const pick = (S.pumps[0] && S.netOf(S.pumps[0].i)) ?? (m0 && S.netOf(m0.i)) ?? [...S.nets.keys()][0];
      for (const [id, N] of S.nets) { const v = netNumbers(S, N); cells += v.cells; if (id === pick) n = v; }
    }
    const draining = SH.pump === "drain" && SH.water > 0.001;
    return { ws, fs: fc.fs, off: fc.off, wKW, mKW: n.water, turning, draining, ...n, cells, mill: steps(ws * fc.fs) };
  }

  // ---------------------------------------------------------------- the pieces
  let SY = 3.3;                                 // the shafts' height, a layer above the rise
  const BOX = 1.16;                             // a gearbox's reach from its cell's centre: its shafts start here
  const RY = 0.88;                              // its bearing yokes, from the centre
  const SR = 0.12;                              // a shaft's radius
  const dirOf = (a, b) => { const dx = b[0] - a[0], dz = b[1] - a[1], L = Math.hypot(dx, dz); return [dx / L, dz / L]; };
  const Yv = new T.Vector3(0, 1, 0), V3 = (x, y, z) => new T.Vector3(x, y, z);
  // A bevel gear: N cogs on a cone of half-angle alpha whose apex is the gearbox's centre, its outer face d1
  // along its axle (local y), face width w. Pitch radius r1 = d1 tan(alpha); cogs reach tip, gaps reach root.
  // The cog's height is set across the pitch cone (h, and a clearance of 0.01 m under the other's tips), so
  // in the radius it is h / cos(alpha): a flat crown's cogs run long across its face, a pinion's are short.
  function bevelSpec(alpha, d1, w, N) { const r1 = d1 * Math.tan(alpha), P = 2 * Math.PI / N, h = Math.min(0.035, r1 * P * 0.4), c = Math.cos(alpha); return { alpha, d1, w, N, r1, P, tip: r1 + h / 2 / c, root: r1 - (h / 2 + 0.01) / c }; }
  // one solid: the toothed outline extruded and drawn in toward the apex, so every cog runs along the cone.
  // A cog k is centred at azimuth k P (azimuth = atan2(z, x) in the gear's own frame), flanks from 0.3 P at
  // the root to 0.18 P at the tip: a cog is narrower than a gap, so two meshed gears never bind.
  function bevelGeo(G) {
    const sh = new T.Shape();
    for (let k = 0; k < G.N; k++) { const c = k * G.P;
      [[c - 0.3 * G.P, G.root], [c - 0.18 * G.P, G.tip], [c + 0.18 * G.P, G.tip], [c + 0.3 * G.P, G.root]].forEach(([a, r], i) => { const x = r * Math.cos(a), y = r * Math.sin(a); if (k === 0 && i === 0) sh.moveTo(x, y); else sh.lineTo(x, y); }); }
    sh.closePath();
    const g = new T.ExtrudeGeometry(sh, { depth: G.w, bevelEnabled: false, curveSegments: 1, steps: 1 }), p = g.attributes.position;
    for (let i = 0; i < p.count; i++) { const d = G.d1 - p.getZ(i), f = d / G.d1; p.setXYZ(i, p.getX(i) * f, d, p.getY(i) * f); }
    g.computeVertexNormals(); planarUV(g, 1); return crease(g, 30);
  }
  // a meshing pair at one gearbox: outward axes a and b, cogs NA and NB, the outer faces at slant rho from
  // the apex. The cones' half-angles sum to the angle between the axles and their pitch radii are in the
  // ratio of the cogs, so the pitch cones touch along one line, p, and nowhere else.
  function pairSpec(a, b, NA, NB, rho, w) {
    const phi = a.angleTo(b), k = NA / NB, aA = Math.atan2(k * Math.sin(phi), 1 + k * Math.cos(phi)), aB = phi - aA;
    const n = b.clone().sub(a.clone().multiplyScalar(a.dot(b))).normalize(), p = a.clone().multiplyScalar(Math.cos(aA)).add(n.multiplyScalar(Math.sin(aA)));
    // w is the cogs' length along the contact line: each face is w cos(alpha) deep along its axle, so the
    // crown's cogs are a band round its rim and the pinion's run its length
    return { p, A: bevelSpec(aA, rho * Math.cos(aA), w * Math.cos(aA), NA), B: bevelSpec(aB, rho * Math.cos(aB), w * Math.cos(aB), NB) };
  }
  // B's turn for A's: the two cones' surfaces move together where they touch (A's cog in B's gap)
  const meshRate = (sA, a, b, p) => { const ca = V3().crossVectors(a, p), cb = V3().crossVectors(b, p), m = ca.clone().normalize(); return sA * ca.dot(m) / cb.dot(m); };
  // a gear on its axle in a gearbox, phased so that `feature` (0, a cog's centre; P / 2, a gap's) lies on p
  function gearOn(S, x, z, o, G, axle, feature, p) {
    const grp = new T.Group(); grp.position.set(x, SY, z); grp.quaternion.setFromUnitVectors(Yv, o); S.group.add(grp);
    const spin = new T.Group(); grp.add(spin);
    put(spin, bevelGeo(G), E("plank"));
    put(spin, lathe([[0.095, axle[0]], [0.1, axle[0] + 0.02], [0.1, axle[1]]], 1, 14), E("timber"));
    const pl = p.clone().applyQuaternion(grp.quaternion.clone().invert()), beta0 = feature - Math.atan2(pl.z, pl.x);
    spin.rotation.y = beta0;
    return { grp, spin, o: o.clone(), G, beta0, axle };
  }
  // a block with a half-round notch the shaft lies in (radius 0.13 for a 0.12 shaft): bottom at yb, top at the
  // shaft's axis; `o` the shaft's direction, `half` its half-width across, `depth` along the shaft
  function notchBlock(parent, x, z, yb, o, half, depth) {
    const h = SY - yb, sh = new T.Shape();
    sh.moveTo(-half, 0); sh.lineTo(half, 0); sh.lineTo(half, h); sh.lineTo(0.13, h); sh.absarc(0, h, 0.13, 0, Math.PI, true); sh.lineTo(-half, h); sh.closePath();
    const g = new T.ExtrudeGeometry(sh, { depth, bevelEnabled: false, curveSegments: 10 }); g.translate(0, 0, -depth / 2); planarUV(g, 1);
    const m = put(parent, crease(g, 40), E("timber"), x, yb, z);
    const n = V3(-o[1], 0, o[0]); m.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(n, Yv, V3(o[0], 0, o[1]))); return m;
  }
  // a shaft's own piece: a round timber shaft from a to b at SY, iron bands on its skin at each cell edge
  function shaftRun(S, a, b, cells) {
    const [ux, uz] = dirOf(a, b), L = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const g = new T.Group(); g.position.set(a[0], SY, a[1]); g.quaternion.setFromUnitVectors(Yv, new T.Vector3(ux, 0, uz)); S.group.add(g);
    const spin = new T.Group(); g.add(spin);
    put(spin, lathe([[SR - 0.004, 0], [SR, 0.02], [SR, L - 0.02], [SR - 0.004, L]], 1, 16), E("timber"));
    for (const t of cells) put(spin, lathe([[SR, t - 0.05], [SR + 0.022, t - 0.04], [SR + 0.022, t + 0.04], [SR, t + 0.05]], 0.5, 16), E("iron"));
    return { g, spin, a, b, u: [ux, uz], mid: [a[0] + (b[0] - a[0]) / 2, a[1] + (b[1] - a[1]) / 2] };
  }
  // a trestle: two raked legs to a cross beam well under the shaft, a brace, and on the beam a notched
  // bearing block the shaft lies in
  function trestle(S, x, z, u, tag) {
    const p = [-u[1], u[0]], g0 = S.gAt(x, z), top = SY - 0.2;
    for (const s of [-1, 1]) boardBetween(S.group, E("timber"), [x + p[0] * s * 0.72, g0, z + p[1] * s * 0.72], [x + p[0] * s * 0.2, top - 0.12, z + p[1] * s * 0.2], 0.14, 0.13, 1, [u[0], 0, u[1]]);
    boardBetween(S.group, E("timber"), [x - p[0] * 0.4, top, z - p[1] * 0.4], [x + p[0] * 0.4, top, z + p[1] * 0.4], 0.22, 0.12, 1);
    const yb = g0 + (top - g0) * 0.42;
    boardBetween(S.group, E("plank"), [x - p[0] * 0.55, yb, z - p[1] * 0.55], [x + p[0] * 0.55, yb, z + p[1] * 0.55], 0.16, 0.05, 2);
    notchBlock(S.group, x, z, top, u, 0.18, 0.2);
    S.solids.push({ tags: ["trestle:" + x.toFixed(1)], a: V3(x - p[0] * 0.4, top - 0.06, z - p[1] * 0.4), b: V3(x + p[0] * 0.4, top - 0.06, z + p[1] * 0.4), r: 0.07 });
    S.solids.push({ tags: ["trestle:" + x.toFixed(1), tag], a: V3(x - p[0] * 0.18, top - 0.08, z - p[1] * 0.18), b: V3(x + p[0] * 0.18, top - 0.08, z + p[1] * 0.18), r: 0.08 });
  }
  // A gearbox (design 15.3): the owner's "gears arranged in a hexagon pattern", in the frame he liked
  // ("This structure made sense"): a hexagonal tower of six corner posts from the ground to a boarded lid
  // under a shingle cap, a boarded deck on the posts below the shafts, open on every side. On the deck the
  // crown wheel's axle stands in a step bearing; round the crown, a pinion on each side that has a shaft.
  // A side with a shaft has a rail between its two posts and a notched pillow block on it, so the shaft comes
  // in square through the middle of the opening, lies in its bearing and ends in its pinion; never a post.
  const RC = 1.2;                               // the tower's corner radius (and side length)
  // o.mid: another gearbox stands above (no lid: beams and a collar carry the upright shaft up);
  // o.through: one stands below (the deck has a hole and a collar the upright shaft goes down through)
  function towerFrame(S, x, z, sides, g0, yd, tag, o = {}) {
    const grp = new T.Group(); grp.position.set(x, 0, z); S.group.add(grp);
    const ap = RC * Math.cos(Math.PI / 6), y1 = SY + 0.95, pr = RC * 0.95;
    const C = [0, 1, 2, 3, 4, 5].map(k => { const a = (k * 60 + 30) * Math.PI / 180; return [Math.cos(a) * pr, Math.sin(a) * pr]; });
    for (const [cx, cz] of C) { put(grp, rbox(0.15, y1 - g0 + 0.04, 0.15, 0.035, 1), E("timber"), cx, g0, cz, { ry: -Math.atan2(cz, cx) });
      S.solids.push({ tags: [tag], a: V3(x + cx, g0, z + cz), b: V3(x + cx, y1, z + cz), r: 0.1 }); }
    for (let k = 0; k < 6; k++) { const a = C[k], b = C[(k + 1) % 6];
      boardBetween(grp, E("timber"), [a[0], yd - 0.08, a[1]], [b[0], yd - 0.08, b[1]], 0.12, 0.12, 1);
      boardBetween(grp, E("timber"), [a[0], y1, a[1]], [b[0], y1, b[1]], 0.12, 0.12, 1);
      for (const y of [yd - 0.14, y1 - 0.06]) S.solids.push({ tags: [tag], a: V3(x + a[0], y, z + a[1]), b: V3(x + b[0], y, z + b[1]), r: 0.085 }); }
    const slab = (r, h, k, y) => { const g = crease(new T.CylinderGeometry(r, r, h, 6), 40); g.translate(0, h / 2, 0); planarUV(g, 2); put(grp, g, E(k), 0, y, 0); };
    const collar = y => put(grp, lathe([[0.105, 0], [0.24, 0], [0.26, 0.03], [0.26, 0.11], [0.24, 0.14], [0.105, 0.14]], 0.5, 18), E("timber"), 0, y, 0);
    if (o.through) {
      // the deck the upright shaft goes down through: boards with a round hole, a collar round it
      const sh = new T.Shape(); for (let k = 0; k < 6; k++) { const a = (k * 60 + 30) * Math.PI / 180; sh[k ? "lineTo" : "moveTo"](Math.cos(a) * (RC - 0.02), Math.sin(a) * (RC - 0.02)); } sh.closePath();
      const h = new T.Path(); h.absarc(0, 0, 0.11, 0, Math.PI * 2, true); sh.holes.push(h);
      const g = new T.ExtrudeGeometry(sh, { depth: 0.08, bevelEnabled: false, curveSegments: 16 }); g.rotateX(Math.PI / 2); g.translate(0, 0.08, 0); planarUV(g, 2); put(grp, crease(g, 40), E("boards"), 0, yd - 0.08, 0);
      collar(yd);
    } else {
      slab(RC - 0.02, 0.08, "boards", yd - 0.08);                 // the deck the crown stands on
      // the crown's step bearing on the deck
      put(grp, lathe([[0, 0], [0.2, 0], [0.22, 0.03], [0.22, 0.09], [0.13, 0.11], [0, 0.11]], 0.5, 18), E("timber"), 0, yd, 0);
      S.solids.push({ tags: [tag, o.ctag || "crown:" + tag], a: V3(x, yd, z), b: V3(x, yd + 0.11, z), r: 0.22 });
    }
    if (o.mid) {
      // no lid: two beams from opposite posts to a collar that holds the upright shaft on its way up
      for (const k of [0, 3]) { const c = C[k], l = Math.hypot(c[0], c[1]); boardBetween(grp, E("timber"), [c[0], y1, c[1]], [c[0] / l * 0.25, y1, c[1] / l * 0.25], 0.14, 0.12, 1);
        S.solids.push({ tags: [tag], a: V3(x + c[0], y1 - 0.06, z + c[1]), b: V3(x + c[0] / l * 0.3, y1 - 0.06, z + c[1] / l * 0.3), r: 0.08 }); }
      collar(y1 - 0.13);
    } else {
      slab(RC + 0.08, 0.09, "boards", y1); slab(RC - 0.02, 0.08, "shingle", y1 + 0.09);
      put(grp, lathe([[0.7, 0], [0.4, 0.32], [0.08, 0.5], [0, 0.52]], 2, 6), matDS(E("shingle")), 0, y1 + 0.17, 0, { ry: Math.PI / 6 });
    }
    // braces under the deck where the legs are long
    if (yd - g0 > 1.0) for (const k of [0, 2, 4]) { const a = C[k], b = C[(k + 1) % 6]; boardBetween(grp, E("plank"), [a[0] * 1.06, g0 + 0.3, a[1] * 1.06], [b[0] * 1.06, yd - 0.3, b[1] * 1.06], 0.12, 0.05, 2); }
    // a rail and a pillow block on each side with a shaft
    for (const [o, line] of sides) { const n = [-o[1], o[0]], cx = o[0] * ap, cz = o[1] * ap, h = RC / 2 - 0.02;
      boardBetween(grp, E("timber"), [cx - n[0] * h, SY - 0.2, cz - n[1] * h], [cx + n[0] * h, SY - 0.2, cz + n[1] * h], 0.16, 0.13, 1);
      notchBlock(grp, cx, cz, SY - 0.2, o, 0.17, 0.16);
      S.solids.push({ tags: [tag, line], a: V3(x + cx - n[0] * h, SY - 0.27, z + cz - n[1] * h), b: V3(x + cx + n[0] * h, SY - 0.27, z + cz + n[1] * h), r: 0.09 });
      S.solids.push({ tags: [tag, line], a: V3(x + cx - n[0] * 0.17, SY - 0.12, z + cz - n[1] * 0.17), b: V3(x + cx + n[0] * 0.17, SY - 0.12, z + cz + n[1] * 0.17), r: 0.08 }); }
    S.decks.push({ x, z, yd, tag, bearing: o.through ? yd + 0.14 : yd + 0.11, lid: o.mid ? y1 - 0.14 : y1 });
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

  // ---------------------------------------------------------------- pieces: what the player sets down
  // A piece is { k, q, r } and, by kind, a layer L (a shaft's axis is at L + 0.3 m), an axis a (0 to 2: a pair
  // of opposite sides) or a facing (twelfths). The shaft networks are derived from the pieces every time one is
  // set or taken: never stored apart from them (design 15.5).
  const KINDS = ["windmill", "wheel", "shaft", "gearbox", "trestle", "pump"];
  const NAME = { windmill: "Windmill", wheel: "Water wheel", shaft: "Wooden shaft", gearbox: "Gearbox", trestle: "Trestle", pump: "Pump house", mill: "Water mill", hand: "Hand" };
  const dirV = k => { const [dq, dr] = DIRS[((k % 6) + 6) % 6], x = W * (dq + dr / 2), z = ROW * dr, l = Math.hypot(x, z); return [x / l, z / l]; };
  const REACH = { windmill: 1.3, wheel: 1.0, pump: 1.66, mill: 1.45 };
  function defaultPieces() {
    const P = [{ k: "windmill", q: -5, r: -3, face: 4 }, { k: "gearbox", q: -5, r: -2, L: 6 }, { k: "gearbox", q: -5, r: -2, L: 3 }];
    const run = (cells, a) => cells.forEach(([q, r]) => P.push({ k: "shaft", q, r, L: 3, a }, { k: "trestle", q, r, L: 3 }));
    run([[-4, -2], [-3, -2], [-2, -2], [-1, -2], [0, -2]], 0); P.push({ k: "gearbox", q: 1, r: -2, L: 3 });
    run([[2, -2], [3, -2]], 0); P.push({ k: "pump", q: 4, r: -2 });
    run([[2, -3], [3, -4], [4, -5]], 2); P.push({ k: "gearbox", q: 5, r: -6, L: 3 }, { k: "mill", q: 6, r: -6 });
    return P;
  }
  const sockL = (S, p) => p.k === "windmill" ? S.H(p.q, p.r) + 1 : p.k === "wheel" ? 1 : p.k === "pump" ? 3 : p.k === "mill" ? 3 : p.L;
  // the pump takes its shaft at any layer from 1 to 3 over its ground; every other piece at its one layer
  const sockOK = (S, p, L) => p.k === "pump" ? L >= 1 && L <= 3 : sockL(S, p) === L;
  const offers = (p, k) => p.k === "shaft" || p.k === "wheel" ? k % 3 === p.a : p.k === "mill" ? k === 3 : p.k !== "trestle";
  const isLink = p => p.k === "shaft" || p.k === "gearbox";
  // the joins: two pieces in neighbouring cells meet when each offers the side facing the other, at one
  // layer, and one of them is a shaft or a gearbox; two gearboxes in one cell join by an upright shaft
  function joins(S, P) {
    const at = new Map(); P.forEach((p, i) => { const c = key(p.q, p.r); if (!at.has(c)) at.set(c, []); at.get(c).push(i); });
    const J = [], V = [];
    P.forEach((p, i) => { if (p.k === "trestle") return; const L = sockL(S, p);
      for (let k = 0; k < 6; k++) { if (!offers(p, k)) continue; const [dq, dr] = DIRS[k];
        for (const j of at.get(key(p.q + dq, p.r + dr)) || []) { const q = P[j]; if (j <= i || q.k === "trestle" || !offers(q, (k + 3) % 6) || !(isLink(p) || isLink(q))) continue; if (p.k === "pump" ? !sockOK(S, p, sockL(S, q)) : !sockOK(S, q, L)) continue; J.push([i, k, j]); } } });
    for (const list of at.values()) { const g = list.filter(i => P[i].k === "gearbox").sort((a, b) => P[a].L - P[b].L); for (let n = 1; n < g.length; n++) V.push([g[n], g[n - 1]]); }
    return { J, V, at };
  }
  const nearDock = (S, q, r) => { for (let dq = -2; dq <= 2; dq++) for (let dr = -2; dr <= 2; dr++) if (hexDist(dq, dr) <= 2 && S.dock(q + dq, r + dr)) return true; return false; };
  const dockDir = (S, q, r) => { let best = null, bd = 1e9; for (let dq = -2; dq <= 2; dq++) for (let dr = -2; dr <= 2; dr++) if (hexDist(dq, dr) <= 2 && S.dock(q + dq, r + dr)) { const dx = hx(q + dq, r + dr) - hx(q, r), dz = hz(q + dq, r + dr) - hz(q, r), d = Math.hypot(dx, dz); if (d < bd) { bd = d; best = [dx / d, dz / d]; } } return best || [0, 1]; };
  // why a piece cannot go where it is aimed (the write-up's rules), or "" when it can
  function why(S, P, g) {
    if (hexDist(g.q, g.r) > 12) return "Too far out";
    const H = S.H(g.q, g.r), here = P.filter(p => p.q === g.q && p.r === g.r), riv = S.isRiver(g.q, g.r), dk = S.dock(g.q, g.r);
    if (g.k === "windmill") return riv || dk ? "Needs dry ground" : here.length ? "Cell taken" : "";
    if (g.k === "wheel") return !riv ? "Needs moving water" : here.length ? "Cell taken" : "";
    if (g.k === "pump") return riv || dk || H !== 0 ? "Needs level ground" : here.length ? "Cell taken" : !nearDock(S, g.q, g.r) ? "Needs to be beside the dock" : "";
    if (here.some(p => ["windmill", "wheel", "pump", "mill"].includes(p.k))) return "Cell taken";
    if (g.k === "trestle") { const sh = here.find(p => p.k === "shaft"); return !sh ? "Goes under a shaft" : here.some(p => p.k === "trestle" && p.L === sh.L) ? "Already has one" : ""; }
    const Hc = dk ? 0 : Math.max(H, 0);
    if (g.k === "gearbox") {
      if (dk) return "Not in the dock"; if (g.L < Hc + 1) return "In the ground";
      if (here.some(p => p.k === "shaft")) return "A shaft runs here";
      const gb = here.filter(p => p.k === "gearbox"); if (gb.some(p => p.L === g.L)) return "Cell taken"; if (gb.length >= 2) return "Two gearboxes at most";
      const near = gb.find(p => Math.abs(p.L - g.L) < 2); return near ? (near.L < g.L ? "Too close to the gearbox below" : "Too close to the gearbox above") : "";
    }
    // a level shaft
    if (g.L < Hc) return "In the ground";
    if (here.some(p => p.k === "gearbox")) return "A gearbox stands here";
    if (here.some(p => p.k === "shaft")) return "Cell taken";
    for (let k = 0; k < 6; k++) { const [dq, dr] = DIRS[k], nb = P.find(p => p.k === "shaft" && p.q === g.q + dq && p.r === g.r + dr && p.L === g.L);
      if (nb && nb.a === k % 3 && g.a !== k % 3) return "A turn needs a gearbox"; }
    for (const k of [g.a, g.a + 3]) { const [dq, dr] = DIRS[k];
      for (let t = 0; t <= 2; t++) { const q = g.q + dq * t, r = g.r + dr * t;
        if (S.H(q, r) === g.L || P.some(p => p.q === q && p.r === r && ((p.k === "trestle" || p.k === "gearbox") && p.L === g.L || ["windmill", "wheel", "pump", "mill"].includes(p.k) && sockOK(S, p, g.L)))) return ""; } }
    return "Needs a support";
  }
  // a bare water wheel (design 15.4, recommendation taken: the water mill's wheel without its house and
  // dynamo, shaft only): set in a river cell, its axle along one of the cell's three axes at layer 1, on a
  // notched bearing on a trestle at each end; the river turns it
  function waterWheel(S, x, z, a) {
    const d = dirV(a), n = [-d[1], d[0]], y = 1.3, grp = new T.Group(); grp.position.set(x, y, z); grp.quaternion.setFromUnitVectors(Yv, V3(d[0], 0, d[1])); S.group.add(grp);
    const spin = new T.Group(); grp.add(spin);
    for (const s of [-0.5, 0.5]) { put(spin, new T.TorusGeometry(1.7, 0.08, 8, 44), E("millwheel"), 0, s, 0, { rx: Math.PI / 2 }); put(spin, new T.TorusGeometry(0.42, 0.07, 8, 22), E("iron"), 0, s, 0, { rx: Math.PI / 2 });
      for (let i = 0; i < 6; i++) { const t = i / 6 * Math.PI * 2; boardBetween(spin, E("millwheel"), [Math.cos(t) * 0.42, s, Math.sin(t) * 0.42], [Math.cos(t) * 1.65, s, Math.sin(t) * 1.65], 0.09, 0.09, 0.5, [0, 1, 0]); } }
    for (let i = 0; i < 12; i++) { const t = i / 12 * Math.PI * 2; put(spin, rbox(0.62, 1.12, 0.07, 0.02, 0.5), E("millwheel"), Math.cos(t) * 1.45, -0.56, Math.sin(t) * 1.45, { ry: -t }); }
    put(spin, lathe([[0.1, -1.0], [0.1, 1.0]], 1, 14), E("timber"));
    const keep = SY; SY = y;
    for (const s of [-1, 1]) { const px = x + d[0] * 0.85 * s, pz = z + d[1] * 0.85 * s;
      for (const t of [-1, 1]) boardBetween(S.group, E("timber"), [px + n[0] * t * 0.7, -1, pz + n[1] * t * 0.7], [px + n[0] * t * 0.18, y - 0.32, pz + n[1] * t * 0.18], 0.14, 0.13, 1, [d[0], 0, d[1]]);
      boardBetween(S.group, E("timber"), [px - n[0] * 0.4, y - 0.2, pz - n[1] * 0.4], [px + n[0] * 0.4, y - 0.2, pz + n[1] * 0.4], 0.2, 0.12, 1);
      notchBlock(S.group, px, pz, y - 0.2, d, 0.17, 0.14); }
    SY = keep;
    return { spin, d };
  }
  // the pump house turned so its suction side faces the dock
  function pumpAt(S, x, z, to) {
    const holder = new T.Group(); holder.position.set(x, 0, z); holder.rotation.y = Math.atan2(to[0], to[1]); S.group.add(holder);
    const prev = S.group, n0 = S.lights.length; S.group = holder; const ph = pumpHouse(S, 0, 0); S.group = prev;
    holder.updateMatrixWorld(true);
    for (let k = n0; k < S.lights.length; k++) { const L = S.lights[k], v = V3(L.x, L.y, L.z).applyMatrix4(holder.matrixWorld); L.x = v.x; L.y = v.y; L.z = v.z; }
    ph.ry = holder.rotation.y; return ph;
  }
// A dev check, to the console only: nothing placed passes through anything else, and every pair of gears
// keeps a cog in a gap at every phase it turns through. Runs whenever a piece is set or taken.
  const makeCheck = S => () => {
    const out = [], seg = (p, a, b) => { const ab = b.clone().sub(a), t = clamp(p.clone().sub(a).dot(ab) / Math.max(1e-9, ab.lengthSq()), 0, 1); return p.distanceTo(a.clone().addScaledVector(ab, t)); };
    const share = (x, y) => x.tags.some(t => y.tags.includes(t));
    const capD = (A, B) => { let m = 1e9; for (let i = 0; i <= 24; i++) { const p = A.a.clone().lerp(A.b, i / 24); m = Math.min(m, seg(p, B.a, B.b)); } for (let i = 0; i <= 24; i++) { const p = B.a.clone().lerp(B.b, i / 24); m = Math.min(m, seg(p, A.a, A.b)); } return m; };
    const caps = [...S.solids, ...S.lines];
    for (let i = 0; i < caps.length; i++) for (let j = i + 1; j < caps.length; j++) { const A = caps[i], B = caps[j]; if (share(A, B)) continue; const d = capD(A, B); if (d < A.r + B.r) out.push(`${A.tags[0]} touches ${B.tags[0]} (${d.toFixed(3)} < ${(A.r + B.r).toFixed(3)})`); }
    S.group.updateMatrixWorld(true);
    // each gear's envelope: its cog tips round both faces, against every other piece
    const gears = S.boxes.flatMap(b => [b.crown, ...b.pins]);
    for (const g of gears) { const G = g.G, pts = [];
      for (const d of [G.d1, G.d1 - G.w]) for (let k = 0; k < 72; k++) { const a = k / 72 * Math.PI * 2, f = d / G.d1; pts.push(V3(G.tip * f * Math.cos(a), d, G.tip * f * Math.sin(a)).applyMatrix4(g.grp.matrixWorld)); }
      for (const C of caps) { if (share(g, C)) continue; const d = Math.min(...pts.map(p => seg(p, C.a, C.b))); if (d < C.r) out.push(`${g.tags[0]} touches ${C.tags[0]} (${d.toFixed(3)})`); }
    }

    // gears in one box that do not mesh (pinion and pinion) keep clear of each other
    const env = g => { const G = g.G, pts = []; for (const d of [G.d1, G.d1 - G.w]) for (let k = 0; k < 72; k++) { const a = k / 72 * Math.PI * 2, f = d / G.d1; pts.push(V3(G.tip * f * Math.cos(a), d, G.tip * f * Math.sin(a)).applyMatrix4(g.grp.matrixWorld)); } return pts; };
    for (const b of S.boxes) for (let i = 0; i < b.pins.length; i++) for (let j = i + 1; j < b.pins.length; j++) { const P = env(b.pins[i]), Q = env(b.pins[j]); let m = 1e9; for (const p of P) for (const q of Q) m = Math.min(m, p.distanceTo(q)); if (m < 0.03) out.push(`${b.tag}: pinions ${i} and ${j} touch (${m.toFixed(3)})`); }
    // every gear stands clear of its tower's deck and lid, and the crown clear of its step bearing
    for (const b of S.boxes) { const D = S.decks.find(d => d.tag === b.tag); for (const g of [b.crown, ...b.pins]) { const ys = env(g).map(p => p.y), lo = Math.min(...ys), hi = Math.max(...ys);
      if (lo < (g === b.crown ? D.bearing + 0.02 : D.yd)) out.push(`${g.tags[0]} reaches its deck or bearing`); if (hi > D.lid - 0.05) out.push(`${g.tags[0]} reaches its lid`); } }
    // cogs: A's cog tips must sit in B's gaps (and B's in A's) at every phase
    const inside = (pt, g) => { const v = pt.clone().applyMatrix4(g.spin.matrixWorld.clone().invert()), G = g.G; if (v.y < G.d1 - G.w || v.y > G.d1) return false; const f = v.y / G.d1, r = Math.hypot(v.x, v.z) / f; if (r >= G.tip) return false; if (r < G.root) return true;
      const P = G.P, ph = ((Math.atan2(v.z, v.x) % P) + P) % P, off = Math.min(ph, P - ph), half = (0.3 + (0.18 - 0.3) * (r - G.root) / (G.tip - G.root)) * P; return off < half; };
    const tips = g => { const G = g.G, pts = []; for (let k = 0; k < G.N; k++) for (const da of [-0.17, 0, 0.17]) for (const d of [G.d1 - G.w + 0.004, G.d1 - G.w / 2, G.d1 - 0.004]) { const a = (k + da) * G.P, f = d / G.d1; pts.push(V3(G.tip * 0.995 * f * Math.cos(a), d, G.tip * 0.995 * f * Math.sin(a)).applyMatrix4(g.spin.matrixWorld)); } return pts; };
    const keep = S.drive.map(([o]) => o.rotation.y), phases = [0, 0.11, 0.37, 0.73, 1.9, 4.2, 9.7];
    for (const t of phases) { for (const [o, b0, r] of S.drive) o.rotation.y = b0 + t * r; S.group.updateMatrixWorld(true);
      for (const P of S.pairs) { const n1 = tips(P.A).filter(p => inside(p, P.B)).length, n2 = tips(P.B).filter(p => inside(p, P.A)).length; if (n1 + n2) out.push(`${P.tag}: ${n1 + n2} cog points inside the other gear at phase ${t}`); } }
    S.drive.forEach(([o], i) => o.rotation.y = keep[i]); S.group.updateMatrixWorld(true);
    console.info(out.length ? `[shafts check] ${out.length} overlaps:\n` + out.join("\n") : `[shafts check] no overlaps: ${SH.pieces.length} placed, ${caps.length} parts, ${gears.length} gears, ${phases.length} phases`);
    return out;
  };

  // Rebuild every placed piece and derive the networks from them: joins, union-find, each network's shaft
  // cells and gearboxes, and how fast each shaft and gear turns for one unit of its network's speed.
  const crownAx = V3(0, -1, 0), NC = 36, NP = 12, RHO = 0.75, WG = 0.14;
  function rebuild(S) {
    if (S.built) { S.root.remove(S.built); S.built.traverse(o => { if (o.geometry) o.geometry.dispose(); }); }
    const Bg = new T.Group(); S.built = Bg; S.group = Bg;
    S.lights.length = S.baseLights; S.tags.length = S.baseTags;
    S.solids = []; S.lines = []; S.decks = []; S.boxes = []; S.pairs = []; S.drive = []; S.mills = []; S.pumps = []; S.millHouse = null; S.plab = [];
    const P = SH.pieces, { J, V } = joins(S, P), nb = P.map(() => []);
    J.forEach(([i, k, j]) => { nb[i].push([k, j]); nb[j].push([(k + 3) % 6, i]); });
    const up = P.map(() => null), down = P.map(() => null); V.forEach(([hi, lo]) => { up[lo] = hi; down[hi] = lo; });
    const uf = P.map((_, i) => i), f = i => uf[i] === i ? i : (uf[i] = f(uf[i])), un = (a, b) => { a = f(a); b = f(b); if (a !== b) uf[Math.max(a, b)] = Math.min(a, b); };
    J.forEach(([i, , j]) => un(i, j)); V.forEach(([a, b]) => un(a, b));
    S.netOf = i => f(i);
    const partner = (i, k) => { const e = nb[i].find(([kk]) => kk === k); return e ? e[1] : null; };
    const objs = P.map(() => ({})), stubs = [];
    const L = (text, x, y, z, i) => { const t = S.tags.length; label(S, text, x, y, z); S.plab.push([t, i]); };
    P.forEach((p, i) => {
      const x = hx(p.q, p.r), z = hz(p.q, p.r);
      if (p.k === "windmill") { const g0 = S.H(p.q, p.r), wm = windmill(S, x, g0, z); if (!S.mills.length) p.face = SH.face; else if (p.face == null) p.face = 4;
        wm.cap.rotation.y = Math.PI / 2 - p.face * Math.PI / 6; if (!S.mills.length) SH.cap = wm.cap.rotation.y; S.mills.push({ i, p, wm, sails: 0 }); L("", x, g0 + 10.2, z, i); }
      else if (p.k === "wheel") { objs[i] = waterWheel(S, x, z, p.a); L("", x, 3.6, z, i); }
      else if (p.k === "pump") { const ph = pumpAt(S, x, z, dockDir(S, p.q, p.r)); S.pumps.push({ i, ph }); L("", x, 6.6, z, i); }
      else if (p.k === "mill") { const MZ = z, RX = S.riverX(MZ), MX = RX - 4.9; S.millHouse = { i, m: K.waterMill(S, MX, 0, MZ, RX - 1.2, -0.35) }; L("", MX, 6.2, MZ, i); }
      else if (p.k === "trestle") { const sh = P.find(s => s.k === "shaft" && s.q === p.q && s.r === p.r && s.L === p.L); SY = p.L + 0.3; trestle(S, x, z, dirV(sh ? sh.a : 0), "S" + P.indexOf(sh)); }
      else if (p.k === "shaft") {
        SY = p.L + 0.3; const d = dirV(p.a), tags = ["S" + i], ends = [];
        for (const [k, s] of [[p.a, 1], [p.a + 3, -1]]) { const j = partner(i, k % 6); let reach = W / 2 - 0.04;
          if (j != null) { const q = P[j]; if (q.k === "shaft") { reach = W / 2; tags.push("S" + j); } else if (q.k === "gearbox") { reach = W - BOX; tags.push("L" + j + ":" + ((k + 3) % 6)); } else { reach = W - REACH[q.k]; tags.push("P" + j); } }
          ends.push(reach * s); }
        const a = [x + d[0] * ends[1], z + d[1] * ends[1]], b = [x + d[0] * ends[0], z + d[1] * ends[0]], len = ends[0] - ends[1];
        const bands = partner(i, p.a) != null && P[partner(i, p.a)].k === "shaft" ? [len - 0.06] : [];
        const run = shaftRun(S, a, b, bands); objs[i] = { spin: run.spin, d };
        S.lines.push({ tags, a: V3(a[0], SY, a[1]), b: V3(b[0], SY, b[1]), r: SR }); L("", x, SY + 0.7, z, i);
      }
      else if (p.k === "gearbox") {
        SY = p.L + 0.3; const tag = "t" + i, cell = "C" + key(p.q, p.r), sides = nb[i].map(([k, j]) => [dirV(k), "L" + i + ":" + k]);
        const specs = (sides.length ? sides : [[[1, 0]]]).map(([o]) => pairSpec(crownAx, V3(o[0], 0, o[1]), NC, NP, RHO, WG)), C = specs[0].A, low = C.d1 + 0.22;
        const g0 = down[i] != null ? P[down[i]].L + 0.3 + 0.95 : Math.max(S.H(p.q, p.r), S.isRiver(p.q, p.r) ? -1 : 0);
        const n0 = S.solids.length;
        towerFrame(S, x, z, sides, g0, SY - low, tag, { mid: up[i] != null, through: down[i] != null, ctag: cell });
        const extra = up[i] != null || down[i] != null ? ["V" + key(p.q, p.r)] : []; for (let k = n0; k < S.solids.length; k++) S.solids[k].tags.push(...extra);
        // the crown's axle: down to its step bearing, or on down through the deck to the crown below
        const reachDown = down[i] != null ? (SY - (P[down[i]].L + 0.3)) + C.d1 - C.w - 0.01 : low;
        const crown = gearOn(S, x, z, crownAx, C, [C.d1 - C.w + 0.01, reachDown], 0, specs[0].p); crown.tags = ["c" + i, cell];
        S.lines.push({ tags: [cell], a: V3(x, SY - C.d1, z), b: V3(x, SY - reachDown, z), r: 0.1 });
        const pins = new Map();
        nb[i].forEach(([k, j], n) => { const g = gearOn(S, x, z, V3(...[dirV(k)[0], 0, dirV(k)[1]]), specs[n].B, [specs[n].B.d1 - specs[n].B.w + 0.01, BOX], specs[n].B.P / 2, specs[n].p);
          g.tags = ["g" + i + ":" + k, "L" + i + ":" + k]; g.p = specs[n].p; pins.set(k, g);
          S.lines.push({ tags: ["L" + i + ":" + k], a: V3(x, SY, z).addScaledVector(g.o, g.axle[0]), b: V3(x, SY, z).addScaledVector(g.o, BOX), r: 0.1 });
          // a stub out to a piece that is not a shaft
          const q = P[j]; if (q.k !== "shaft" && (q.k !== "gearbox" || j > i)) { const o = dirV(k), r2 = q.k === "gearbox" ? BOX : REACH[q.k], a = [x + o[0] * BOX, z + o[1] * BOX], b = [x + o[0] * (W - r2), z + o[1] * (W - r2)];
            const run = shaftRun(S, a, b, []); stubs.push({ spin: run.spin, i, k }); S.lines.push({ tags: ["L" + i + ":" + k, q.k === "gearbox" ? "L" + j + ":" + ((k + 3) % 6) : "P" + j], a: V3(a[0], SY, a[1]), b: V3(b[0], SY, b[1]), r: SR }); } });
        objs[i] = { crown, pins }; S.boxes.push({ x, z, crown, pins: [...pins.values()], tag, i });
        L("", x, SY + 1.9, z, i);
      }
    });
    S.pairs = S.boxes.flatMap(b => b.pins.map(g => ({ A: b.crown, B: g, p: g.p, tag: g.tags[0] })));
    // how fast each piece turns about its own axis, per unit of its network's speed: a shaft's turn is a
    // vector along its axis; at a gearbox it turns a pinion, the pinion the crown, the crown the others
    const omega = P.map(() => null), seen = P.map(() => false), Vx = o => V3(o[0], 0, o[1]);
    const setBox = (i, crownRate) => { const b = objs[i]; b.crown.rate = crownRate; for (const g of b.pins.values()) g.rate = meshRate(crownRate, b.crown.o, g.o, g.p); };
    const fromSide = (i, k, w) => { const p = P[i];
      if (p.k === "shaft" || p.k === "wheel") omega[i] = w.clone();
      else if (p.k === "gearbox") { const b = objs[i], g = b.pins.get(k); if (!g) return; g.rate = w.dot(g.o); setBox(i, meshRate(g.rate, g.o, b.crown.o, g.p)); g.rate = w.dot(g.o); } };
    const sideOmega = (i, k) => { const p = P[i]; if (p.k === "shaft" || p.k === "wheel") return omega[i]; if (p.k === "gearbox") { const g = objs[i].pins.get(k); return g ? g.o.clone().multiplyScalar(g.rate) : null; } return null; };
    P.forEach((p, s0) => {
      if (seen[s0] || !["shaft", "wheel", "gearbox"].includes(p.k)) return;
      if (p.k === "gearbox") setBox(s0, 1); else omega[s0] = Vx(dirV(p.a));
      seen[s0] = true; const queue = [s0];
      while (queue.length) { const i = queue.shift();
        for (const [k, j] of nb[i]) { if (seen[j] || !["shaft", "wheel", "gearbox"].includes(P[j].k)) continue; const w = sideOmega(i, k); if (!w) continue; fromSide(j, (k + 3) % 6, w); seen[j] = true; queue.push(j); }
        for (const j of [up[i], down[i]]) if (j != null && !seen[j]) { setBox(j, objs[i].crown.rate); seen[j] = true; queue.push(j); } }
    });
    P.forEach((p, i) => { const net = f(i), o = objs[i];
      if ((p.k === "shaft" || p.k === "wheel") && omega[i]) S.drive.push([o.spin, 0, omega[i].dot(Vx(o.d)), net]);
      if (p.k === "gearbox") { S.drive.push([o.crown.spin, o.crown.beta0, o.crown.rate || 0, net]); for (const g of o.pins.values()) S.drive.push([g.spin, g.beta0, g.rate || 0, net]); } });
    for (const s of stubs) { const g = objs[s.i].pins.get(s.k); S.drive.push([s.spin, 0, g.rate || 0, f(s.i)]); }
    // each network's pieces
    S.nets = new Map();
    const net = i => { const id = f(i); if (!S.nets.has(id)) S.nets.set(id, { sources: [], pumps: [], shafts: 0, gears: 0 }); return S.nets.get(id); };
    P.forEach((p, i) => { if (p.k === "trestle") return; const N = net(i);
      if (p.k === "shaft") N.shafts++; else if (p.k === "gearbox") N.gears++; else if (p.k === "pump") { if (nearDock(S, p.q, p.r)) N.pumps.push(i); } else N.sources.push(i); });
    V.forEach(([hi, lo]) => net(hi).shafts += P[hi].L - P[lo].L);
    S.group = S.root; S.root.add(Bg);
    if (CUR === S) { $("tags").innerHTML = S.tags.map((t, i) => `<div class="tag3d ${t.cls}" id="tg${i}">${t.text}</div>`).join(""); }
    SY = 3.3;
    if (S.tagText) S.tagText(solve());
    if (S.check) S.check();
  }
  // ---------------------------------------------------------------- the scene
  function build() {
    const S = newScene("shafts"); S.spins = []; S.solids = []; S.lines = []; S.decks = []; S.etherLight = true; S.lookOnly = true;
    const N = 13, riverX = z => 16 + 1.6 * Math.sin(z / 8);
    const isRiver = (q, r) => Math.abs(hx(q, r) - riverX(hz(q, r))) < 2.6;
    const WQ = -5, WR = -3;
    // the windmill's rise (design 15.3a, the elevation): a plateau three layers over the shafts' ground, the
    // drop's tower in the one low cell at its edge
    const rise = (q, r) => { const d = hexDist(q - WQ, r - WR); return q === -5 && r === -2 ? 2 : d <= 1 ? 5 : d <= 2 ? 2 : d === 3 ? 1 : 0; };
    const dock = (q, r) => r >= 0 && r <= 3 && hx(q, r) > 1 && hx(q, r) < 11.6;
    const H = (q, r) => isRiver(q, r) ? -1 : dock(q, r) ? FLOOR : rise(q, r);
    S.isRiver = isRiver; S.dock = dock; S.riverX = riverX;
    ground(S, N, H, (q, r, h) => h === FLOOR ? E("stone") : (h === 0 && Math.hypot(hx(q, r) - 6, hz(q, r) + 4.5) < 5) ? E("cobble") : null);
    // the dock's walls are dressed stone, not earth: a stone skin over the earth sides round the basin
    { const G = new PBD.Geo();
      for (let q = -N; q <= N; q++) for (let r = -N; r <= N; r++) { if (hexDist(q, r) > N || !dock(q, r)) continue;
        for (let k = 0; k < 6; k++) { const nq = q + DIRS[k][0], nr = r + DIRS[k][1]; if (dock(nq, nr)) continue; const h2 = isRiver(nq, nr) ? -1 : 0;
          const A = corner(q, r, k), B = corner(q, r, k + 1), a = k * Math.PI / 3 + Math.PI, f = 0.02, ca = Math.cos(a) * f, sa = Math.sin(a) * f;
          G.face([[A[0] + ca, FLOOR, A[1] + sa], [B[0] + ca, FLOOR, B[1] + sa], [B[0] + ca, h2, B[1] + sa], [A[0] + ca, h2, A[1] + sa]], [Math.cos(a), 0, Math.sin(a)]); } }
      const m = new T.Mesh(G.build(2), mat(E("fieldstone"))); m.receiveShadow = true; S.group.add(m); }
    S.pick = S.group.children.slice();
    river(S, N, isRiver, -0.35); S.pick.push(S.group.children[S.group.children.length - 1]);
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

    // the streaks of the wind
    { const sm = new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.3, depthWrite: false, side: T.DoubleSide, fog: true });
      const sg = new T.PlaneGeometry(1.8, 0.045); S.streaks = [];
      for (let i = 0; i < 80; i++) { const m = new T.Mesh(sg, sm); m.userData.p = [(H2(i, 3) - 0.5) * 64, 1.5 + H2(i, 5) * 11, (H2(i, 7) - 0.5) * 56]; m.userData.k = 0.7 + H2(i, 11) * 0.6; S.group.add(m); S.streaks.push(m); }
      S.streakMat = sm; }
    S.dockLab = S.tags.length; label(S, "", 6.2, 0.6, 6.5);
    finish(S);
    S.root = S.group; S.baseLights = S.lights.length; S.baseTags = S.tags.length;
    // the ghost of the piece in hand: green where it can go, red with the reason where it cannot
    S.ghost = new T.Group(); S.root.add(S.ghost);
    S.ghostMat = new T.MeshBasicMaterial({ color: 0x7fdc8a, transparent: true, opacity: 0.42, depthWrite: false });
    S.check = makeCheck(S);
    S.cam = { tx: -2, ty: 3, tz: -2, dist: 46, yaw: 0.35, pitch: 0.52 };
    const G1 = [hx(-5, -2), hz(-5, -2)], J = [hx(1, -2), hz(1, -2)], G3 = [hx(5, -6), hz(5, -6)], PX = hx(4, -2), PZ = hz(4, -2);
    S.views = [["The whole site", S.cam], ["Gearbox at the junction", { tx: J[0], ty: 3.2, tz: J[1], dist: 5.6, yaw: 0.25, pitch: 0.55 }],
      ["The drop at the windmill", { tx: G1[0], ty: 4.7, tz: G1[1], dist: 11, yaw: 1.15, pitch: 0.22 }], ["Gearbox at the water mill", { tx: G3[0], ty: 3.2, tz: G3[1], dist: 5.6, yaw: -1.2, pitch: 0.5 }],
      ["Pump house", { tx: PX, ty: 1.5, tz: PZ + 1, dist: 12, yaw: 0.7, pitch: 0.4 }]];
    S.cam = S.views[SH.view][1];
    S.hot = [["e:icon-windmill", "Windmill", 1], ["e:icon-water-mill", "Water wheel", 2], ["e:icon-planks", "Wooden shaft", 24], ["e:icon-wheel", "Gearbox", 6], ["e:icon-crate", "Trestle", 24], ["e:icon-water-bucket", "Pump house", 1], ["g:hand", "Hand"]];
    S.sel = 6;

    let acc = 0;
    S.ang = new Map();
    S.anim.push((t, dt) => {
      // the first windmill's cap turning (design 15.1: a turn takes turn_s, sails standing)
      const m0 = S.mills[0], want = Math.PI / 2 - SH.face * Math.PI / 6;
      if (m0 && SH.turnT > 0) { SH.turnT = Math.max(0, SH.turnT - dt); const f = 1 - SH.turnT / R.turnS; m0.wm.cap.rotation.y = SH.cap + (want - SH.cap) * (f * f * (3 - 2 * f)); if (SH.turnT === 0) { SH.cap = want; m0.p.face = SH.face; } }
      const n = solve(), ws = windShare(SH.v);
      for (const m of S.mills) { const fs = facing(m.p.face).fs; m.sails += dt * 1.4 * ws * fs * (SH.v / 9) * (m === m0 && SH.turnT > 0 ? 0 : 1); m.wm.sails.rotation.z = -m.sails; }
      if (S.millHouse) S.millHouse.m.spin.rotation.z -= dt * 0.9;
      S.water.offset.y -= dt * 0.18 * 1.2;
      // every shaft and gear of a network turns together, at a speed set by what that network makes
      const speed = new Map(); for (const [id, N] of S.nets) speed.set(id, 3.2 * Math.min(1, netNumbers(S, N).sent / 3));
      for (const [id, w] of speed) S.ang.set(id, (S.ang.get(id) || 0) + dt * w);
      for (const [o, b0, r, id] of S.drive) o.rotation.y = b0 + (S.ang.get(id) || 0) * r;
      // the dock: drained by the pumps that have power, flooded by its sluices
      if (n.draining) SH.water = Math.max(0, SH.water - n.cells * dt / S.dockCells);
      if (SH.pump === "flood") SH.water = Math.min(FULL, SH.water + R.floodCells * dt / S.dockCells);
      S.dockWater.position.y = FLOOR + SH.water; S.dockWater.visible = SH.water > 0.02; S.dockTex.offset.x += dt * 0.01;
      const f = fromVec();
      for (const pp of S.pumps) { const v = S.nets.get(S.netOf(pp.i)), nn = v ? netNumbers(S, v) : { cells: 0, share: 0 }, on = n.draining && nn.cells > 0;
        pp.ph.fs.rotation.z = -(S.ang.get(S.netOf(pp.i)) || 0) * (on ? 0.8 : 0); pp.ph.fm.opacity = on ? 0.35 + 0.5 * nn.share : 0; pp.ph.ft.offset.y -= dt * 1.4;
        pp.ph.vane.rotation.y = Math.atan2(f[1], -f[0]) + Math.PI - pp.ph.ry; }
      const dx = -f[0], dz = -f[1], sp = Math.max(0.6, SH.v) * 0.8, rot = -Math.atan2(dz, dx);
      S.streakMat.opacity = (ST.night ? 0.08 : 0.28) * Math.min(1, SH.v / 6);
      for (const m of S.streaks) { const p = m.userData.p; p[0] += dx * sp * m.userData.k * dt; p[2] += dz * sp * m.userData.k * dt; if (p[0] > 32) p[0] -= 64; if (p[0] < -32) p[0] += 64; if (p[2] > 28) p[2] -= 56; if (p[2] < -28) p[2] += 56; m.position.set(p[0], p[1] + Math.sin(t * 1.3 + p[0]) * 0.2, p[2]); m.rotation.set(0, rot, 0); }
      acc += dt; if (acc > 0.2) { acc = 0; S.tagText(n); if (S.upd) S.upd(n); }
    });
    const pct = v => Math.round(v * 100) + "%";
    S.tagText = n => {
      const set = (i, s) => { if (!S.tags[i]) return; S.tags[i].text = s; const el = $("tg" + i); if (el) el.textContent = s; };
      for (const [ti, i] of S.plab) { const p = SH.pieces[i], N = S.nets.get(S.netOf(i)), v = N ? netNumbers(S, N) : null, turning = v && v.sent > 0.01 ? (v.dem > 0 ? "Turning " + pct(v.share) : "Turning, no load") : "Still";
        if (p.k === "windmill") { const fc = facing(p.face), ws = windShare(SH.v), m0 = S.mills[0] && S.mills[0].i === i; set(ti, m0 && SH.turnT > 0 ? "Windmill: turning the cap" : fc.fs <= 0 ? `Windmill: wind ${pct(ws)}, side on` : `Windmill: wind ${pct(ws)}, facing ${pct(fc.fs)}, ${(R.shaftKW * ws * fc.fs).toFixed(1)} kW`); }
        else if (p.k === "mill") set(ti, SH.shaft ? `Water mill: clutch on the shaft, ${R.rated.toFixed(1)} kW` : "Water mill: clutch on the line");
        else if (p.k === "wheel") set(ti, `Water wheel: ${R.rated.toFixed(1)} kW`);
        else if (p.k === "pump") set(ti, !nearDock(S, p.q, p.r) ? "Pump house" : SH.pump === "drain" ? (SH.water <= 0.001 ? "Pump: dock dry" : v && v.sent > 0.01 ? `Pump ${pct(v.share)}, ${(R.pumpCells * v.share).toFixed(1)} cells a second` : "Pump: by hand") : SH.pump === "flood" ? "Pump house: flooding" : "Pump house: shut");
        else if (p.k === "gearbox") set(ti, "Gearbox: " + turning);
        else if (p.k === "shaft") set(ti, `Shaft: ${turning}, ${v ? v.sent.toFixed(1) : "0.0"} of ${v ? v.dem.toFixed(1) : "0.0"} kW`); }
      set(S.dockLab, `Dock: ${Math.round(SH.water * S.dockCells)} of ${Math.round(FULL * S.dockCells)} water cells`);
    };
    S.status = () => { const n = solve(); return `shafts | wind ${nameOf(SH.from)} ${SH.v} m/s | windmill ${n.wKW.toFixed(1)} kW | water ${n.mKW.toFixed(1)} kW | ${n.sent.toFixed(1)} kW on the shafts | pump ${SH.pump === "drain" ? pct(n.share) : SH.pump}`; };
    if (!SH.pieces) SH.pieces = defaultPieces();
    SCENES.shafts = S;   // solve() reads the scene while it is first built
    rebuild(S);
    initInput();
    return S;
  }

  // ---------------------------------------------------------------- building: pick, aim, set, take
  const tool = () => { const S = SCENES.shafts; return S ? (KINDS[S.sel] || "hand") : "hand"; };
  let aimCell = null;
  // the layer a shaft or gearbox goes at: the layer of a neighbour that offers this cell a side, else three
  // layers over the ground; Up and Down move it
  function autoL(S, q, r, k) {
    const P = SH.pieces;
    if (k === "gearbox") { const gb = P.filter(p => p.k === "gearbox" && p.q === q && p.r === r); if (gb.length) return Math.max(...gb.map(p => p.L)) + 3; }
    for (let d = 0; d < 6; d++) { const [dq, dr] = DIRS[d]; for (const p of P) if (p.q === q + dq && p.r === r + dr && p.k !== "trestle" && offers(p, (d + 3) % 6)) return sockL(S, p); }
    return (S.dock(q, r) ? 0 : Math.max(S.H(q, r), 0)) + 3;
  }
  function ghostPiece(S, q, r) {
    const k = tool(); if (k === "hand") return null; const g = { k, q, r };
    if (k === "shaft" || k === "gearbox") g.L = autoL(S, q, r, k) + SH.dl;
    if (k === "trestle") { const sh = SH.pieces.find(p => p.k === "shaft" && p.q === q && p.r === r); g.L = sh ? sh.L : 0; }
    if (k === "shaft" || k === "wheel") g.a = SH.gaxis;
    if (k === "windmill") g.face = SH.gface;
    return g;
  }
  function drawGhost(S) {
    const G = S.ghost; while (G.children.length) { const c = G.children.pop(); if (c.geometry) c.geometry.dispose(); }
    const k = tool(); $("held").style.color = "";
    if (!aimCell || (k === "hand" && !SH.remove)) { if (CUR === S) $("held").textContent = NAME[k] || ""; return; }
    const [q, r] = aimCell, x = hx(q, r), z = hz(q, r), H = S.H(q, r), add = (geo, px, py, pz, o = {}) => { const m = new T.Mesh(geo, S.ghostMat); m.position.set(px, py, pz); if (o.ry != null) m.rotation.y = o.ry; if (o.q) m.quaternion.copy(o.q); G.add(m); return m; };
    const base = Math.max(H, -0.35) + 0.04;
    add(new T.CylinderGeometry(1.55, 1.55, 0.06, 6), x, base, z);
    if (SH.remove) { S.ghostMat.color.set(0xff6b57); $("held").textContent = "Remove: click a piece"; return; }
    const g = ghostPiece(S, q, r), msg = why(S, SH.pieces, g); S.aimOK = !msg; S.aim = g;
    S.ghostMat.color.set(msg ? 0xff6b57 : 0x7fdc8a);
    $("held").textContent = NAME[k] + (g.L != null && k !== "trestle" ? `, layer ${g.L}` : "") + (msg ? ": " + msg : ""); $("held").style.color = msg ? "#ff9a8a" : "";
    const qa = d => new T.Quaternion().setFromUnitVectors(Yv, V3(d[0], 0, d[1]));
    if (k === "shaft") add(new T.CylinderGeometry(SR + 0.03, SR + 0.03, W, 12), x, g.L + 0.3, z, { q: qa(dirV(g.a)) });
    else if (k === "gearbox") add(new T.CylinderGeometry(RC, RC, 1.41, 6), x, g.L + 0.3 + 0.245, z);
    else if (k === "trestle") add(new T.BoxGeometry(0.3, Math.max(0.2, g.L + 0.1 - H), 1.4), x, (g.L + 0.1 + H) / 2, z, { ry: -Math.atan2(dirV(0)[1], dirV(0)[0]) });
    else if (k === "windmill") { add(new T.CylinderGeometry(1.1, 1.4, 9, 12), x, H + 4.5, z); const d = faceVec(g.face); add(new T.BoxGeometry(0.25, 0.25, 2.4), x + d[0] * 1.6, H + 8, z + d[1] * 1.6, { ry: Math.atan2(d[0], d[1]) }); }
    else if (k === "wheel") { const m = add(new T.TorusGeometry(1.7, 0.12, 6, 24), x, 1.3, z); m.quaternion.setFromUnitVectors(V3(0, 0, 1), V3(dirV(g.a)[0], 0, dirV(g.a)[1])); }
    else if (k === "pump") add(new T.BoxGeometry(3.3, 4.2, 3.3), x, H + 2.1, z);
  }
  function aimAt(e) {
    const S = SCENES.shafts, cv = $("cv"), b = cv.getBoundingClientRect(), rc = new T.Raycaster();
    rc.setFromCamera({ x: (e.clientX - b.left) / b.width * 2 - 1, y: -(e.clientY - b.top) / b.height * 2 + 1 }, camera);
    const hit = rc.intersectObjects(S.pick)[0];
    aimCell = hit ? cellAt(hit.point.x - (hit.face ? hit.face.normal.x * 0.05 : 0), hit.point.z - (hit.face ? hit.face.normal.z * 0.05 : 0)) : null;
    drawGhost(S);
  }
  function placeHere() {
    const S = SCENES.shafts; if (!aimCell) return;
    if (SH.remove || tool() === "hand") { if (SH.remove) removeHere(); return; }
    const g = ghostPiece(S, ...aimCell); if (why(S, SH.pieces, g)) return;
    SH.pieces.push(g); if (g.k === "windmill" && !S.mills.length) SH.face = g.face; rebuild(S); drawGhost(S); if (S.upd) S.upd();
  }
  function removeHere() {
    const S = SCENES.shafts; if (!aimCell) return; const [q, r] = aimCell, P = SH.pieces, here = P.map((p, i) => [p, i]).filter(([p]) => p.q === q && p.r === r);
    if (!here.length) return; const g = ghostPiece(S, q, r), wantL = g && g.L != null ? g.L : 99;
    here.sort(([a], [b]) => (a.k === "trestle") - (b.k === "trestle") || Math.abs((a.L ?? 99) - wantL) - Math.abs((b.L ?? 99) - wantL));
    P.splice(here[0][1], 1); rebuild(S); drawGhost(S); if (S.upd) S.upd();
  }
  function rotateGhost(d) { if (tool() === "windmill") SH.gface = ((SH.gface + d) % 12 + 12) % 12; else SH.gaxis = ((SH.gaxis + d) % 3 + 3) % 3; drawGhost(SCENES.shafts); }
  function layerGhost(d) { SH.dl += d; drawGhost(SCENES.shafts); }
  function pickTool(i) { const S = SCENES.shafts; S.sel = i; SH.remove = false; SH.dl = 0; hotbar(); drawGhost(S); if (S.side) S.side(); }
  let inputReady = false;
  function initInput() {
    if (inputReady) return; inputReady = true;
    const cv = $("cv"); let down = null;
    cv.addEventListener("pointerdown", e => { if (ST.tab === "shafts") down = [e.clientX, e.clientY, e.button]; });
    cv.addEventListener("pointermove", e => { if (ST.tab === "shafts" && e.pointerType === "mouse") aimAt(e); });
    cv.addEventListener("pointerup", e => { if (ST.tab !== "shafts" || !down) return; const moved = Math.hypot(e.clientX - down[0], e.clientY - down[1]), btn = down[2]; down = null; if (moved > 6) return;
      aimAt(e); if (btn === 2) removeHere(); else if (btn === 0) placeHere(); });
    cv.addEventListener("wheel", e => { if (ST.tab !== "shafts" || !e.shiftKey || tool() === "hand") return; e.preventDefault(); e.stopImmediatePropagation(); rotateGhost(Math.sign(e.deltaY || e.deltaX)); }, { capture: true, passive: false });
    $("hotbar").addEventListener("click", () => { if (ST.tab === "shafts") { SH.remove = false; SH.dl = 0; drawGhost(SCENES.shafts); if (SCENES.shafts.side) SCENES.shafts.side(); } });
    window.addEventListener("keydown", e => { if (ST.tab !== "shafts" || (e.target.closest && e.target.closest("input,select,textarea"))) return;
      if (e.key >= "1" && e.key <= "7") pickTool(+e.key - 1);
      else if (e.key === "r" || e.key === "R") rotateGhost(e.shiftKey ? -1 : 1);
      else if (e.key === "PageUp" || e.key === "]") layerGhost(1); else if (e.key === "PageDown" || e.key === "[") layerGhost(-1);
      else if (e.key === "Escape") pickTool(6); });
  }
  function resetPieces(empty) { const S = SCENES.shafts; SH.pieces = empty ? [] : defaultPieces(); SH.face = 4; SH.turnT = 0; SH.water = 2.4; rebuild(S); drawGhost(S); if (S.upd) S.upd(); }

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
    const views = S.views.map((v, i) => `<option value="${i}">${v[0]}</option>`).join("");
    el.innerHTML = `<div class="field"><label for="sView" style="font-family:var(--display);letter-spacing:.1em;text-transform:uppercase;font-size:11.5px;color:var(--muted)">Look closer</label><select id="sView" style="font:15px var(--body);color:var(--ink);background:var(--raise);border:1px solid var(--line);border-radius:4px;padding:6px">${views}</select></div>
      <div class="field"><span>Build</span><p class="keys" style="margin:0">Pick a piece in the hotbar (1 to 6). Click to set it, right-click to take it, R turns it.</p>
        <div class="seg" style="grid-template-columns:repeat(4,1fr)"><button class="btn" id="bRot">Rotate</button><button class="btn" id="bUp">Up</button><button class="btn" id="bDn">Down</button><button class="btn" id="bRm" aria-pressed="${SH.remove}">Remove</button></div>
        <div class="seg"><button class="btn" id="bReset">Reset</button><button class="btn" id="bClear">Clear</button></div></div>
      <div class="field"><span>Wind</span>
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
      $("sNet").innerHTML = `<div>Made ${n.made.toFixed(1)} kW, ${n.sent.toFixed(1)} after rubbing (${Math.round(n.eff * 100)}%: ${n.shafts} shaft cells, ${n.gears} gearboxes), cap 8</div>
        <div class="sdbar" aria-hidden="true"><i class="sup" style="width:${n.sent / mx * 100}%"></i><i class="dem" style="width:${n.dem / mx * 100}%"></i></div>
        <div>Pump asks ${n.dem.toFixed(1)} kW &middot; share <b style="color:${sh >= 1 ? "var(--ok)" : sh > 0 ? "var(--amber)" : "var(--warn)"}">${n.dem > 0 ? (n.sent > 0.01 ? Math.round(sh * 100) + "%" : "by hand") : "idle"}</b></div>
        <div>${n.draining ? n.cells.toFixed(1) + " cells a second out" : SH.pump === "flood" ? "Flooding" : SH.water <= 0.001 ? "Dock dry" : "Pump off"} &middot; ${Math.round(SH.water * S.dockCells)} water cells left</div>`;
      status();
    };
    const turn = d => { if (SH.turnT > 0 || !S.mills[0]) return; SH.cap = S.mills[0].wm.cap.rotation.y; SH.face = ((SH.face + d) % 12 + 12) % 12; SH.turnT = R.turnS; history.replaceState(null, "", "#" + hashFor()); upd(); };
    $("sView").value = SH.view; $("sView").addEventListener("change", e => { SH.view = +e.target.value; S.cam = S.views[SH.view][1]; Object.assign(ORB, S.cam); placeCam(); history.replaceState(null, "", "#" + hashFor()); });
    $("sL").addEventListener("click", () => turn(1)); $("sR").addEventListener("click", () => turn(-1));
    $("sFrom").addEventListener("input", e => { SH.from = +e.target.value; history.replaceState(null, "", "#" + hashFor()); upd(); });
    $("sV").addEventListener("input", e => { SH.v = +e.target.value; history.replaceState(null, "", "#" + hashFor()); upd(); });
    for (const [id, v] of [["sShaft", true], ["sLine", false]]) $(id).addEventListener("click", () => { SH.shaft = v; history.replaceState(null, "", "#" + hashFor()); side(el); });
    for (const b of el.querySelectorAll("[data-pump]")) b.addEventListener("click", () => { SH.pump = b.dataset.pump; history.replaceState(null, "", "#" + hashFor()); side(el); });
    $("bRot").addEventListener("click", () => rotateGhost(1)); $("bUp").addEventListener("click", () => layerGhost(1)); $("bDn").addEventListener("click", () => layerGhost(-1));
    $("bRm").addEventListener("click", () => { SH.remove = !SH.remove; $("bRm").setAttribute("aria-pressed", SH.remove); drawGhost(S); });
    $("bReset").addEventListener("click", () => resetPieces(false)); $("bClear").addEventListener("click", () => resetPieces(true));
    upd(); S.upd = upd; S.side = () => side(el);
  }

  // ---------------------------------------------------------------- the notes, for the info modal
  const NOTES = {
    shafts: `<section><div class="sec-head"><div class="eyebrow">Shafts &middot; openspec/changes/early-power, design 15</div><h2>Shafts, gearboxes and a windmill that faces the wind</h2>
      <p class="lede">The owner, 2026-12-03: "timber born has these gear + wood tube that transfers energy, we could use something like this to transfer energy to water pumps", then "windmills subject to wind currents /speed/direction", then "yea, windmills can be rotated for max efficiency". A windmill on a rise and a water mill on the river drive wooden shafts on trestles, through three gearboxes, to the pump house of a small dry dock. Everything below that is not a quote is a <b>recommendation taken (ask only with screenshots)</b>: the numbers, the hex rules, the keys and the recipes.</p></div>
      <div class="cards">
        <div class="card"><h3>The windmill faces a way</h3><p>Twelve ways, a twelfth of a turn apart: the six sides of its cell and the six corners. Placed, its sails face where the player looks, snapped to a twelfth; Shift and the wheel turn the ghost, as a stair's. After, the panel's Turn left and Turn right turn the cap on its curb, 2 s a turn, sails standing. R is not used: it is the walk-or-fly key.</p></div>
        <div class="card"><h3>Wind speed and direction</h3><p>The game's wind already has a direction: the atmosphere's surface wind, with its trade winds and storms, the same on every machine. The mill keeps a minute's mean of its speed (the wind share: nothing below 3 m/s, full from 8, furled above 20) and of its direction. Facing share = cos of the angle off the wind, 0 side on or behind. Output = 3.0 kW &times; wind share &times; facing share.</p></div>
        <div class="card"><h3>Shafts on the hex grid</h3><p>A wooden shaft is a block through one cell, along one of its three axes (a pair of opposite sides) or up. So a run goes cell to cell along the six neighbour directions, 2.833 m a cell, iron couplings at the cell edges. A turn, a step up or down, or a split needs a gearbox. A pentagon has no opposite sides: only a gearbox goes there.</p></div>
        <div class="card"><h3>Trestles</h3><p>A shaft must rest on a support within 2 cells: solid ground under it, a trestle, a gearbox, a mill or a pump. A trestle is a post a layer tall, stacked; the shaft lies in a half-round notch on its beam. Recipes: 2 shafts from a log and planks; 2 trestles from a log and planks; a gearbox from 4 planks, 2 wooden gears and an axle.</p></div>
        <div class="card" style="grid-column:1/-1"><h3>The gearbox: gears in a hexagon</h3><p>The owner: "I dont really understand how these gears work visually", "the problem is that I can see, and they are intersecting", "ideal gear setup: gears arranged in a hexagon pattern", and "just one attached to the shaft". So a gearbox is built round its hex cell: a crown wheel (36 cogs) lies flat in the middle, and a pinion (12 cogs) faces each side that has a shaft, on a stub axle that lies in a notched bearing on a rail across that side. A side with no shaft has no gear. The frame is the tower the owner liked ("This structure made sense"): six corner posts to a boarded lid and shingle cap, the crown's axle in a step bearing on a boarded deck, open on every side, each shaft coming in through the middle of a side between two posts. Each pinion meshes the crown only, at the same speed as its shaft; a turn goes shaft, pinion, crown, pinion, shaft. The cones share their tip at the cell's centre, so they touch along one line, cog in gap, and the page checks that nothing passes through anything at seven phases (the console says so). Look closer picks a gearbox.</p>
          <svg viewBox="0 0 440 360" role="img" aria-label="Top view of the junction gearbox: a crown wheel in the middle of a hexagonal ring, three pinions on the sides with shafts, arrows showing which way each turns" style="width:100%;max-width:560px;height:auto;background:rgba(5,15,20,.6);border:1px solid var(--line)">
            <g transform="translate(220,190)" font-family="Barlow,system-ui,sans-serif" font-size="12" fill="#a89d86">
              <polygon points="${[0, 1, 2, 3, 4, 5].map(k => { const a = (k * 60 + 30) * Math.PI / 180; return (Math.cos(a) * 118).toFixed(1) + "," + (Math.sin(a) * 118).toFixed(1); }).join(" ")}" fill="none" stroke="#8d6a3a" stroke-width="10" stroke-linejoin="round"/>
              <circle r="62" fill="#3a2c1a" stroke="#c89a5a" stroke-width="2"/>
              ${Array.from({ length: 36 }, (_, k) => { const a = k * 10 * Math.PI / 180; return `<line x1="${(Math.cos(a) * 50).toFixed(1)}" y1="${(Math.sin(a) * 50).toFixed(1)}" x2="${(Math.cos(a) * 62).toFixed(1)}" y2="${(Math.sin(a) * 62).toFixed(1)}" stroke="#c89a5a" stroke-width="3"/>`; }).join("")}
              <circle r="8" fill="#8fc3d8"/>
              <path d="M 0 -32 A 32 32 0 1 1 -30 -11" fill="none" stroke="#8fc3d8" stroke-width="2.5"/><path d="M -30 -11 l 1 -10 m -1 10 l 9 -5" stroke="#8fc3d8" stroke-width="2.5" fill="none"/>
              ${[[180, "windmill run, in"], [0, "to the pump"], [-60, "to the water mill"]].map(([deg, t]) => { const a = deg * Math.PI / 180, c = Math.cos(a), s = Math.sin(a), q = (r, w) => `${(c * r - s * w).toFixed(1)},${(s * r + c * w).toFixed(1)}`;
                return `<line x1="${(c * 92).toFixed(1)}" y1="${(s * 92).toFixed(1)}" x2="${(c * 165).toFixed(1)}" y2="${(s * 165).toFixed(1)}" stroke="#c89a5a" stroke-width="9" stroke-linecap="round"/>
                  <polygon points="${q(60, -12)} ${q(60, 12)} ${q(92, 22)} ${q(92, -22)}" fill="#5a4026" stroke="#f0b43c" stroke-width="2"/>
                  <path d="M ${q(140, -14)} A 14 7 0 1 0 ${q(140, 14)}" fill="none" stroke="#8fc3d8" stroke-width="2"/>
                  <text x="${(c * (s < -0.2 ? 120 : 150)).toFixed(1)}" y="${(s * 150 + (s < -0.2 ? -14 : -18)).toFixed(1)}" text-anchor="middle" fill="#ece4d2">${t}</text>`; }).join("")}
              <text x="0" y="86" text-anchor="middle">crown wheel, 36 cogs</text><text x="-76" y="44" text-anchor="middle" fill="#f0b43c">pinion, 12 cogs</text>
              <text x="0" y="150" text-anchor="middle">no shaft on the other three sides: no gear</text>
            </g></svg></div>
        <div class="card" style="grid-column:1/-1"><h3>Up and down: the drop</h3><p>The owner: "Is there like an elevation transfer?", then "Sounds good". The windmill stands on a rise three layers over the shafts' ground. Its shaft runs level into a gearbox at the rise's edge; that gearbox's crown wheel turns an upright shaft (its own axle) down through a bearing in its deck and a collar between, into the crown of a second gearbox stacked under it, whose pinion turns the level shaft on to the junction. Both crowns turn with the upright shaft. Two gearboxes cost 3% each and the drop's three layers count as three shaft cells. Look closer: The drop at the windmill.</p>
          <svg viewBox="0 0 440 300" role="img" aria-label="Side view of the drop: the windmill's level shaft into the upper gearbox's pinion, its crown and the upright shaft down to the lower gearbox's crown, whose pinion drives the level shaft on" style="width:100%;max-width:520px;height:auto;background:rgba(5,15,20,.6);border:1px solid var(--line)">
            <g font-family="Barlow,system-ui,sans-serif" font-size="12" fill="#ece4d2">
              <path d="M0 120 H150 V280 H440" fill="none" stroke="#6a8f4a" stroke-width="3"/><text x="10" y="112" fill="#a89d86">the rise</text>
              ${[[70, "upper gearbox, layer 6"], [190, "lower gearbox, layer 3"]].map(([y, t]) => `<rect x="170" y="${y - 40}" width="110" height="78" fill="none" stroke="#8d6a3a" stroke-width="4"/><text x="290" y="${y - 22}">${t}</text>
                <rect x="190" y="${y + 6}" width="70" height="10" fill="#c89a5a"/><polygon points="196,${y + 6} 254,${y + 6} 244,${y - 2} 206,${y - 2}" fill="#5a4026" stroke="#f0b43c" stroke-width="1.5"/>`).join("")}
              <line x1="225" y1="80" x2="225" y2="190" stroke="#c89a5a" stroke-width="8"/>
              <line x1="40" y1="70" x2="196" y2="70" stroke="#c89a5a" stroke-width="9" stroke-linecap="round"/><text x="40" y="60">from the windmill</text>
              <line x1="254" y1="190" x2="420" y2="190" stroke="#c89a5a" stroke-width="9" stroke-linecap="round"/><text x="330" y="212">on to the junction</text>
              <path d="M210 135 a15 6 0 1 0 30 0" fill="none" stroke="#8fc3d8" stroke-width="2"/><text x="236" y="140" fill="#8fc3d8">the upright shaft turns both crowns</text>
            </g></svg></div>
        <div class="card" style="grid-column:1/-1"><h3>Build it yourself</h3><p>The owner: "Show mockup. Let me place pieces down". Pick a piece in the hotbar (keys 1 to 6): windmill, water wheel, shaft, gearbox, trestle, pump house. A ghost follows the pointer, snapped to the hex cells, green where it can go and red with the reason where it cannot: a level shaft runs along one of its cell's three axes (R, Shift and the wheel, or Rotate turn it); a turn, a change of height or a split needs a gearbox; a shaft needs a support within 2 cells; two gearboxes stacked in a cell (two or more layers apart) are joined by an upright shaft; a windmill faces one of twelve ways; a pump house goes beside the dock and takes its shaft 1 to 3 layers up. Up and Down move the layer. Click sets it, right-click (or Remove) takes it. Every piece set or taken rebuilds the networks: what turns, the losses, the share and the pump. Reset brings back this site; Clear leaves the river and the dock. The water wheel here is the mill's wheel alone, shaft only, 6 kW (recommendation taken).</p></div>
        <div class="card"><h3>One rule, like the line's</h3><p>Shafts, gearboxes and trestles are stored blocks; the network is derived from them in record-id order and never saved; it never joins the electric line. Each tick: supply after rubbing (0.5% a shaft cell, 3% a gearbox, for the whole network) and capped at 8 kW, over what its machines ask, in twentieths. Every shaft and gear turns together.</p></div>
        <div class="card"><h3>The water mill's clutch</h3><p>The wheel drives its dynamo or a shaft, never both: Line (the default, every mill built before) or Shaft, set in its panel beside the sluice. The sluice stops both.</p></div>
        <div class="card"><h3>The dock pump</h3><p>The pump house asks 2.0 kW while it drains and takes 4 water cells a second at full share; its share comes from the shafts that reach its wall. No shaft, or no wind and the wheel on the line: it is pumped by hand, as the shipyard says.</p></div>
        <div class="card"><h3>Old worlds</h3><p>A windmill from before has no facing and keeps turning itself to the wind until a player turns it once. A water mill with no clutch is on the line. New blocks and fields only: no save changes.</p></div>
      </div>
      <div class="tbl"><table><thead><tr><th>This tab</th><th>Wind</th><th>Facing</th><th>Windmill</th><th>Wheel</th><th>After rubbing</th><th>Share</th><th>Pump</th></tr></thead><tbody>
        <tr><td>As it opens</td><td class="num">10 m/s, 100%</td><td class="num">30\u00b0 off, 87%</td><td class="num">2.6 kW</td><td class="num">6.0 kW</td><td class="num">8.6 &times; 0.829 = 7.13</td><td class="num">100%</td><td class="num">4.0 cells/s</td></tr>
        <tr><td>Clutch on the line, 6 m/s, 60\u00b0 off</td><td class="num">6 m/s, 60%</td><td class="num">60\u00b0 off, 50%</td><td class="num">0.9 kW</td><td class="num">0</td><td class="num">0.75</td><td class="num">35%</td><td class="num">1.4 cells/s</td></tr>
        <tr><td>Then turned head on</td><td class="num">6 m/s, 60%</td><td class="num">0\u00b0, 100%</td><td class="num">1.8 kW</td><td class="num">0</td><td class="num">1.49</td><td class="num">70%</td><td class="num">2.8 cells/s</td></tr>
        <tr><td>Side on</td><td class="num">any</td><td class="num">90\u00b0, 0%</td><td class="num">0</td><td class="num">0</td><td class="num">0</td><td class="num">&ndash;</td><td class="num">by hand</td></tr></tbody></table></div>
      <div class="cards"><div class="card"><h3>Later, not this change</h3><p>A tail vane that turns a windmill to the wind by itself; iron shafts with a bigger cap, with M20's tier II.</p></div>
        <div class="card"><h3>The art</h3><p>The settlement set's timber, planks, boards, iron, fieldstone, shingle, thatch and stone, sampled nearest, at the manifest's scale; the sailcloth and millwheel textures of tools/art/early_power_art.py. The gears are bevel gears of planks, one solid each with its cogs; no Timberborn art is used. The hotbar's shaft, gearbox and trestle icons are stand-ins (planks, the wheel, the crate) until their own are drawn.</p></div></div></section>`,
  };

  // the hash flags (#shafts-line-drain-f5-w270-v6-night)
  const flags = tab => tab !== "shafts" ? "" : (SH.shaft ? "" : "-line") + (SH.pump !== "shut" ? "-" + SH.pump : "") + (SH.face !== 4 ? "-f" + SH.face : "") + (SH.from !== 240 ? "-w" + SH.from : "") + (SH.v !== 10 ? "-v" + SH.v : "") + (SH.view ? "-view" + SH.view : "");
  function read(tab, parts) {
    SH.shaft = !parts.includes("line"); SH.pump = parts.includes("drain") ? "drain" : parts.includes("flood") ? "flood" : "shut";
    const num = (p, d) => { const s = parts.find(x => new RegExp("^" + p + "\\d+$").test(x)); return s ? +s.slice(p.length) : d; };
    SH.face = clamp(num("f", 4), 0, 11); SH.view = clamp(num("view", 0), 0, 4); SH.from = clamp(num("w", 240), 0, 359); SH.v = clamp(num("v", 10), 0, 25);
    const sc = SCENES && SCENES.shafts; if (sc) { sc.cam = sc.views[SH.view][1]; SH.turnT = 0; if (sc.mills[0]) { SH.cap = sc.mills[0].wm.cap.rotation.y = Math.PI / 2 - SH.face * Math.PI / 6; sc.mills[0].p.face = SH.face; } }
  }
  // for a script (or a test) to build as a player would: the same rules, or the reason it is refused
  const tryPlace = g => { const S = SCENES.shafts; if (g.k === "trestle" && g.L == null) { const sh = SH.pieces.find(p => p.k === "shaft" && p.q === g.q && p.r === g.r); g.L = sh ? sh.L : 0; } const m = why(S, SH.pieces, g); if (!m) { SH.pieces.push(g); rebuild(S); if (S.upd) S.upd(); } return m; };
  window.SHAFTS = { build, side, NOTES, flags, read, SH, solve, rebuild, pickTool, resetPieces, tryPlace, TABS: ["shafts"] };
})();
