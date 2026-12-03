// rings.js: M41's GARDEN RINGS tab (`intro-cutscene` design 25). The owner, 2026-12-02: "mockup
// the torus garden stations please": Solaria's orbital gardens, hoop habitats round the green world.
// Version 26, the owner the same day: "Ring worlds, instead of being all.curved along the ring. Can
// we have a flat base?"
//
// - A flat deck. The habitat's cross-section is a D: a flat garden deck across the ring's width,
//   the hull's walls rising from its edges and the glazed vault arching over it toward the hub. The
//   deck still bends gently along the ring (spin gravity needs that), but across the width it is
//   flat, so the deck is a band of a cylinder. A cylinder is developable: the game's flat cell grid
//   wraps onto it with no stretch at all, N cells round (N * 2.833 m is its circumference) by the
//   deck's rows across, every cell exactly 2.833 m. (v25's torus floor curved up round the tube,
//   and its cells spread +/-8.8%.)
// - Everything on the deck is built flat on that grid (x round the ring, z across the deck, y up)
//   and then carried onto the cylinder, vertex by vertex. The hull, glazing, ribs and beams are
//   swept round the ring from a cross-section profile, with smooth normals across their curves.
// - The ring turns at the rate that gives 1 g on the deck (that is the world moving it, which the
//   page allows); inside, the camera turns with it, so the planet and stars go round the glazing.
"use strict";
(function () {
  const W = PBD.W, ROW = PBD.ROW, RH = PBD.R, H = PBD.hash2, v3 = (x, y, z) => new THREE.Vector3(x, y, z), lin = HB.lin;
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
  // the deck: N cells round the ring (its radius from the cell), rows |j| <= FLOOR across it
  const RR = 240, N = Math.round(2 * Math.PI * RR / W), LX = N * W, RD = LX / (2 * Math.PI);
  const FLOOR = 9, ROWS = 2 * FLOOR + 1;
  // the cross-section (z across, h up toward the hub): the wall's foot where the edge rows' points
  // go into it, the vault a half-ellipse to its crown, the hull opaque to HW_TOP, glazed above
  const ZD = ROW * FLOOR + RH / 2, HV = 32, HW_TOP = 13, T = 2.5, UNDER = -5, A1 = Math.asin(HW_TOP / HV);
  const OMEGA = Math.sqrt(9.81 / RD);   // 1 g on the deck
  // the cell on the deck, measured off the cylinder: the arc between neighbours, and the chord
  const SPREAD = { arc: 2 * Math.PI * RD / N, chord: 2 * RD * Math.sin(Math.PI / N), row: ROW, width: 2 * ZD, vault: HV, mid: W };
  // Solaria (the game's, intro_worlds.ron) and the stations' orbit
  const PS = 4800, ORB = 7600, NST = 12;

  // carry a flat deck point onto the cylinder: x round the ring, z across (the ring's axis), y up
  const warp = (x, y, z) => { const th = 2 * Math.PI * x / LX, rho = RD - y; return [rho * Math.cos(th), z, rho * Math.sin(th)]; };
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

  // ---- the hull, swept round the ring from its cross-section --------------------------------
  // a point and a normal of the cross-section (z across, h up toward the hub) at ring angle th
  const P3 = (th, z, h) => { const r = RD - h; return [r * Math.cos(th), z, r * Math.sin(th)]; };
  const N3 = (th, nz, nh) => [-nh * Math.cos(th), nz, -nh * Math.sin(th)];
  const TH3 = th => [-Math.sin(th), 0, Math.cos(th)];
  // a sweep builder: triangles by material, smooth per-vertex normals, wound to face them
  class SB {
    constructor() { this.G = {}; }
    g(m) { return this.G[m] || (this.G[m] = { p: [], n: [], u: [] }); }
    // vertices: { p, n, u }
    quad(m, a, b, c, d) { this.tri(m, a, b, c); this.tri(m, a, c, d); }
    tri(m, a, b, c) {
      const e = [b.p[0] - a.p[0], b.p[1] - a.p[1], b.p[2] - a.p[2]], f = [c.p[0] - a.p[0], c.p[1] - a.p[1], c.p[2] - a.p[2]];
      const g = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
      if (Math.hypot(g[0], g[1], g[2]) < 1e-9) return;
      const s = a.n[0] + b.n[0] + c.n[0], t = a.n[1] + b.n[1] + c.n[1], w = a.n[2] + b.n[2] + c.n[2];
      if (g[0] * s + g[1] * t + g[2] * w < 0) [b, c] = [c, b];
      const G = this.g(m); for (const v of [a, b, c]) { G.p.push(...v.p); G.n.push(...v.n); G.u.push(...v.u); }
    }
    geos() {
      const out = {};
      for (const [k, G] of Object.entries(this.G)) { const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.Float32BufferAttribute(G.p, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(G.n, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(G.u, 2));
        g.computeBoundingSphere(); out[k] = g; }
      return out;
    }
  }
  // a cross-section path: [[z, h, nz, nh]...] with its arc length added
  const path = pts => { let s = 0; return pts.map((q, i) => { if (i) s += Math.hypot(q[0] - pts[i - 1][0], q[1] - pts[i - 1][1]); const l = Math.hypot(q[2], q[3]) || 1; return { z: q[0], h: q[1], nz: q[2] / l, nh: q[3] / l, s }; }); };
  // sweep a path all the way round the ring in K steps
  function ringSweep(sb, m, P, K, rep, s0 = 0) {
    for (let k = 0; k < K; k++) {
      const t0 = 2 * Math.PI * k / K, t1 = 2 * Math.PI * (k + 1) / K, u0 = t0 * RD / rep, u1 = t1 * RD / rep;
      for (let i = 0; i + 1 < P.length; i++) { const a = P[i], b = P[i + 1], V = (th, q, u) => ({ p: P3(th, q.z, q.h), n: N3(th, q.nz, q.nh), u: [u, (q.s + s0) / rep] });
        sb.quad(m, V(t0, a, u0), V(t1, a, u1), V(t1, b, u1), V(t0, b, u0)); }
    }
  }
  // a rib along a path at ring angle th: a rounded section, hw either side, standing d off the path
  const SEC = [[-1, 0, -1, 0], [-1, 0.55, -0.8, 0.6], [-0.6, 1, -0.3, 1], [0.6, 1, 0.3, 1], [1, 0.55, 0.8, 0.6], [1, 0, 1, 0]];
  function rib(sb, m, P, th, hw, d, rep = 1) {
    const T3 = TH3(th);
    const at = (q, c) => { const b = P3(th, q.z, q.h), n = N3(th, q.nz, q.nh), l = Math.hypot(c[2], c[3]);
      return { p: [b[0] + n[0] * c[1] * d + T3[0] * c[0] * hw, b[1] + n[1] * c[1] * d + T3[1] * c[0] * hw, b[2] + n[2] * c[1] * d + T3[2] * c[0] * hw],
        n: [(n[0] * c[3] + T3[0] * c[2]) / l, (n[1] * c[3] + T3[1] * c[2]) / l, (n[2] * c[3] + T3[2] * c[2]) / l], u: [c[0] * hw / rep, q.s / rep] }; };
    for (let i = 0; i + 1 < P.length; i++) for (let k = 0; k + 1 < SEC.length; k++)
      sb.quad(m, at(P[i], SEC[k]), at(P[i], SEC[k + 1]), at(P[i + 1], SEC[k + 1]), at(P[i + 1], SEC[k]));
  }
  // the vault's inner surface: a half-ellipse from wall foot to wall foot, a from 0 (the +z wall) to pi
  const vaultAt = (a, off = 0) => { const z = ZD * Math.cos(a), h = HV * Math.sin(a), nz = Math.cos(a) / ZD, nh = Math.sin(a) / HV, l = Math.hypot(nz, nh);
    return [z + nz / l * off, h + nh / l * off, nz / l, nh / l]; };   // the normal points out of the habitat
  const arc = (a0, a1, n, off, inward) => { const o = []; for (let i = 0; i <= n; i++) { const q = vaultAt(a0 + (a1 - a0) * i / n, off); o.push(inward ? [q[0], q[1], -q[2], -q[3]] : q); } return o; };
  function hull(sb, K, ribs) {
    const nA = 10, nG = 24;
    for (const s of [1, -1]) {
      const fl = pts => pts.map(q => [q[0] * s, q[1], q[2] * s, q[3]]);
      // the wall inside: straight up from under the soil to the deck, then the vault's curve to the glazing
      const inner = path(fl([[ZD, -2.5, -1, 0], ...arc(0, A1, nA, 0, true)]));
      ringSweep(sb, "ring_hull", inner, K, 3);
      // outside: down the vault's offset to the foot, a rounded corner, the flat underside to the middle
      const RC = 4, corner = []; for (let i = 0; i <= 6; i++) { const b = i / 6 * Math.PI / 2; corner.push([ZD + T - RC + RC * Math.cos(b), UNDER + RC - RC * Math.sin(b), Math.cos(b), -Math.sin(b)]); }
      const outer = path(fl([...arc(A1, 0, nA, T, false), ...corner, [0, UNDER, 0, -1]]));
      ringSweep(sb, "ring_hull", outer, K, 3);
      // the rim beam along the glazing's edge, a rounded rail capping the wall
      const q = vaultAt(A1, T / 2), rim = []; for (let i = 0; i <= 10; i++) { const b = i / 10 * Math.PI * 2; rim.push([q[0] * s + 1.9 * Math.cos(b), q[1] + 1.9 * Math.sin(b), Math.cos(b), Math.sin(b)]); }
      ringSweep(sb, "iron", path(rim), K, 1);
    }
    // the glazing, one surface over the gardens
    ringSweep(sb, "ring_glass", path(arc(A1, Math.PI - A1, 24, 0, true)), K, 3);
    // the crown spine the spokes land on: a low rounded keel along the vault's top, outside
    const spine = []; for (let i = 0; i <= 8; i++) { const b = i / 8 * Math.PI; spine.push([1.8 * Math.cos(b), HV - 0.3 + 1.5 * Math.sin(b), Math.cos(b) / 1.8, Math.sin(b) / 1.5]); }
    ringSweep(sb, "iron", path(spine), K, 1);
    // the hoops every 36 cells: a rib under the glazing, and one round the hull outside, rim to rim
    if (ribs) for (let i = 0; i < N; i += 36) {
      const th = 2 * Math.PI * i / N;
      rib(sb, "iron", path(arc(A1 * 0.7, Math.PI - A1 * 0.7, 28, 0, true)), th, 0.55, 0.9);
      const RC = 4, o = [...arc(A1, 0, 10, T, false)];
      for (let k = 0; k <= 6; k++) { const b = k / 6 * Math.PI / 2; o.push([ZD + T - RC + RC * Math.cos(b), UNDER + RC - RC * Math.sin(b), Math.cos(b), -Math.sin(b)]); }
      const all = [...o, ...o.slice().reverse().map(q => [-q[0], q[1], -q[2], q[3]])];
      rib(sb, "iron", path(all), th, 0.7, 0.8);
    }
  }

  // ---- the deck, flat on its grid, then carried round ---------------------------------------
  // rows |j| <= FLOOR: the channel, the paths, raised beds, three terraces up to the walls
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
        // the terraces up to the walls: dressed stone two, three and four layers up, lawns and trees
        const y = a - 5;
        KITS.column(GS, k > 0.5 ? "turf" : "a:grass", "stone", x, z, -2, y);
        if (k > (a === 9 ? 0.9 : 0.8)) PBD.tree(GS, KITS.hexPts(x, z), x, z, y, i * 17 + j, "a:bark", "a:leaves");
        // lamps along the top terrace, under the wall
        if (a === 9 && i % 12 === (j > 0 ? 0 : 6)) lamps.push({ p: [x, y + 2.6, z - Math.sign(j) * 0.3], R: 10, c: lin(0xffd9a0), p0: 1.1 });
      }
    } else GS.g("turf").face([[0, 1.5, -ZD], [LX, 1.5, -ZD], [LX, 1.5, ZD], [0, 1.5, ZD]], [0, 1, 0]);
    return { GS, lamps };
  }
  // the hub and its dock, the six spokes: in the station's own frame (y its axis); the spokes widen
  // into the crown spine where they land
  function hubAndSpokes() {
    const mb = new HB.MB();
    HB.loft(mb, 0, 0, 6, [{ y0: -16, y1: -12, s0: 0.6, s1: 1, mat: "iron" }, { y0: -12, y1: 12, s0: 1, s1: 1, mat: "ring_hull", fin: "iron", every: 4 }, { y0: 12, y1: 16, s0: 1, s1: 0.55, mat: "iron" },
      { y0: 16, y1: 30, s0: 0.42, s1: 0.42, mat: "ring_hull", fin: "iron", every: 3 }, { y0: 30, y1: 34, s0: 0.42, s1: 0.6, mat: "iron" }, { y0: 34, y1: 36, s0: 0.6, s1: 0.6, mat: "iron" }], { roof: "iron" });
    const tube = (a, b, w0, w1) => { const dx = b[0] - a[0], dz = b[2] - a[2], L = Math.hypot(dx, dz), nx = -dz / L, nz = dx / L;
      const sec = w => [[-w / 2, 0], [-w / 4, w * 0.43], [w / 4, w * 0.43], [w / 2, 0], [w / 4, -w * 0.43], [-w / 4, -w * 0.43]], S0 = sec(w0), S1 = sec(w1);
      for (let i = 0; i < 6; i++) { const j = (i + 1) % 6, P = (e, s) => [e[0] + nx * s[0], e[1] + s[1], e[2] + nz * s[0]];
        mb.quad(i % 3 === 1 ? "iron" : "ring_hull", P(a, S0[i]), P(b, S1[i]), P(b, S1[j]), P(a, S0[j]), [0, 0], [L / 3, 0], [L / 3, 1], [0, 1], [nx * (S0[i][0] + S0[j][0]), (S0[i][1] + S0[j][1]), nz * (S0[i][0] + S0[j][0])]); } };
    const rEnd = RD - HV - 1.0;
    for (let k = 0; k < 6; k++) { const a = k * Math.PI / 3 + Math.PI / 6, c = Math.cos(a), s = Math.sin(a), at = r => [c * r, 0, s * r];
      tube(at(15), at(rEnd - 10), 6, 6); tube(at(rEnd - 10), at(rEnd), 6, 10);
      // the spoke's foot: its flared end closed by a hex plate seated on the crown spine, so the
      // tube is never seen open from the gardens below (owner, v26: "ring struts missing geometry on bottom")
      const e = at(rEnd), S = [[-5, 0], [-2.5, 4.3], [2.5, 4.3], [5, 0], [2.5, -4.3], [-2.5, -4.3]], nx = -s, nz = c;
      const F = (r, q) => [c * r + nx * q[0], q[1], s * r + nz * q[0]];
      for (let i = 0; i < 6; i++) { const j = (i + 1) % 6;
        mb.tri("iron", e, F(rEnd, S[i]), F(rEnd, S[j]), [0, 0], [1, 0], [1, 1], [c, 0, s]);
        // a skirt from the plate's rim out onto the spine, closing the gap the vault's curve leaves
        const down = q => RD - HV * Math.sqrt(Math.max(0, 1 - (q[1] / ZD) ** 2)) - 0.05;   // to the vault's skin under that point
        mb.quad("iron", F(rEnd, S[i]), F(down(S[i]), S[i]), F(down(S[j]), S[j]), F(rEnd, S[j]), [0, 0], [0.8, 0], [0.8, 1], [0, 1],
          [nx * (S[i][0] + S[j][0]), S[i][1] + S[j][1], nz * (S[i][0] + S[j][0])]); }
      const h = at(15); for (let i = 0; i < 6; i++) { const j = (i + 1) % 6, H = q => [h[0] + nx * q[0] * 0.6, q[1] * 0.6, h[2] + nz * q[0] * 0.6];
        mb.tri("iron", h, H(S[i]), H(S[j]), [0, 0], [1, 0], [1, 1], [-c, 0, -s]); } }
    return mb.geos();
  }
  function build(group, U, detail) {
    const mat = mats(U), st = station(detail), sb = new SB();
    hull(sb, detail ? N : 180, true);
    for (const [k, g] of Object.entries(st.GS.G)) { const m = new THREE.Mesh(warpGeo(g.build(REP[k] || 2)), mat(k)); m.frustumCulled = !detail; group.add(m); }
    for (const [k, g] of Object.entries(sb.geos())) { const m = new THREE.Mesh(g, mat(k)); m.frustumCulled = !detail; group.add(m); }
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
      const a = s / NST * Math.PI * 2, root = new THREE.Group(); root.position.set(Math.cos(a) * ORB, 0, Math.sin(a) * ORB);
      // standing on edge, its axis pointed at Solaria, a wheel with the planet framed through it
      // (owner, v26: "it was more striking when its flipped 90 degrees, with the rings oriented vertical")
      root.quaternion.setFromUnitVectors(v3(0, 1, 0), v3(Math.cos(a), 0, Math.sin(a)));
      const spin = new THREE.Group(); root.add(spin); scene.add(root); roots.push(root); spins.push(spin);
    }
    const far = new THREE.Group(); build(far, U, false);
    for (let s = 1; s < NST; s++) spins[s].add(far.clone());
    const near = new THREE.Group(), farMine = far.clone(); spins[0].add(near); spins[0].add(farMine);
    const lamps = build(near, U, true);
    const lampM = near.children.find(m => m.material && m.material.isMeshBasicMaterial);

    const V = { view: "close", night: false, orbit: { yaw: 0.9, pitch: 0.42, dist: 26000 }, close: { yaw: 0.35, pitch: 0.3, dist: 560 }, inside: { yaw: 0, pitch: 0.2 } };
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
    const api = { start() { if (running) return; running = true; size(); requestAnimationFrame(loop); }, stop() { running = false; }, setView, setNight, SPREAD, N, ROWS, RD, OMEGA };
    window.ringsView = api;
    return api;
  }
  // the far station alone, for the cutscene's pass over Solaria (by day: its windows unlit)
  const far = () => { const g = new THREE.Group(), U = HB.uniforms(1e12); U.uNightE.value = 0; build(g, U, false); return g; };
  window.RINGS = { make, far, SPREAD, N, ROWS, RD, ZD, HV, OMEGA, warp };
})();
