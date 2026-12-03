// hair-kit.js: the CHARACTER tab's women and its many hairstyles (openspec/changes/player-character,
// design 9 and 10; owner 2026-12-02: "make some mockups for women, too", "need more hair styles too").
// It adds to FK (figure-kit.js, M5's townsperson) without changing anything FK draws today:
// - a Body choice: a woman's torso is the same six-sided lathe as the build's, its profile reshaped
//   (narrower shoulders, a waist, wider hips), registered as its own build key "<build>W";
// - a skirt or a dress instead of trousers: one smooth lathe flaring from the hips, the legs below it
//   in stockings; a dress is the shirt's colour all the way down;
// - lashes and brows: a woman's lash line is heavier and her brow finer;
// - hairstyles, each ONE shell fitted to the block head (a rounded box laid a few millimetres off the
//   head, thickened by the style, its hem sunk into the head so it tapers in) and, where a style has a
//   tail, a bun, a braid or pigtails, one smooth swept form whose root is buried in the shell. No boxes.
//   Strands and curls are painted into a 16 px texture, sampled nearest, tinted by the hair colour.
// The existing styles (crop, bun, braid, bald, the hats) are FK's own and are left as they are.
"use strict";
window.HK = (function () {
  const lin = h => new THREE.Color(h).convertSRGBToLinear();
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
  const sstep = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  const lerp = (a, b, t) => a + (b - a) * t;
  const { HW, HH, HD, HAIR_Y, BUILDS, profAt } = FK;

  // ================================================================ bodies
  // the woman's profile: the build's own radius times a factor along the torso (t 0 the crotch, 1 the neck)
  const WOMAN_K = [[0, 1.04], [0.14, 1.09], [0.3, 1.05], [0.5, 0.86], [0.66, 0.93], [0.76, 0.96], [0.86, 0.85], [0.95, 0.86], [1, 0.9]];
  const kAt = t => { for (let i = 0; i + 1 < WOMAN_K.length; i++) { const [a, ka] = WOMAN_K[i], [b, kb] = WOMAN_K[i + 1]; if (t <= b) return ka + (kb - ka) * (t - a) / (b - a); } return 1; };
  for (const k of Object.keys(BUILDS)) {
    const B = BUILDS[k], ts = [...new Set([...B.prof.map(p => p[0]), ...WOMAN_K.map(p => p[0])])].sort((a, b) => a - b);
    BUILDS[k + "W"] = { w: B.w * 0.97, legs: B.legs + 0.015, prof: ts.map(t => [t, profAt(B.prof, t) * kAt(t)]) };
  }

  // ================================================================ textures: strands and curls, 16 px
  function tex(draw) {
    const cv = document.createElement("canvas"); cv.width = cv.height = 16; const g = cv.getContext("2d"), img = g.createImageData(16, 16);
    let s = 7; const rnd = () => ((s = (s * 16807) % 2147483647) / 2147483647);
    const px = (x, y, v) => { const i = (((y & 15) * 16) + (x & 15)) * 4, c = clamp(Math.round(v * 255), 0, 255); img.data[i] = img.data[i + 1] = img.data[i + 2] = c; img.data[i + 3] = 255; };
    draw(px, rnd); g.putImageData(img, 0, 0);
    const t = new THREE.CanvasTexture(cv); t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false;
    return t;
  }
  // strands run along v: each column its own shade, a few lighter and darker runs
  const STRANDS = tex((px, rnd) => {
    const col = []; for (let x = 0; x < 16; x++) col.push(0.78 + rnd() * 0.16);
    for (let x = 0; x < 16; x++) for (let y = 0; y < 16; y++) px(x, y, col[x] + (rnd() - 0.5) * 0.05);
    for (let k = 0; k < 9; k++) { const x = rnd() * 16 | 0, y0 = rnd() * 16 | 0, l = 3 + (rnd() * 6 | 0), v = rnd() < 0.5 ? 0.7 : 0.96; for (let y = 0; y < l; y++) px(x, y0 + y, v); }
  });
  // curls: little rings, a dark centre and a lit rim, on a mid ground
  const CURLS = tex((px, rnd) => {
    for (let x = 0; x < 16; x++) for (let y = 0; y < 16; y++) px(x, y, 0.72 + (rnd() - 0.5) * 0.06);
    for (const [cx, cy] of [[2, 2], [7, 1], [12, 3], [4, 7], [10, 8], [15, 9], [1, 12], [6, 13], [12, 14]]) {
      for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) { const d = Math.hypot(dx, dy); if (d < 0.8) px(cx + dx, cy + dy, 0.56); else if (d < 2.1) px(cx + dx, cy + dy, dy < 0 ? 0.98 : 0.82); }
    }
  });
  // the braid's plaits: diagonal lobes down v, a dark seam between them
  const PLAIT = tex((px, rnd) => {
    for (let x = 0; x < 16; x++) for (let y = 0; y < 16; y++) {
      const a = ((y + (x < 8 ? x : 15 - x) * 0.6) % 8) / 8, v = a < 0.12 ? 0.55 : 0.8 + 0.16 * Math.sin(a * Math.PI);
      px(x, y, v + (rnd() - 0.5) * 0.05);
    }
  });
  const MC = {};
  const hairMat = (hex, map) => { const k = hex + ":" + map.id; return MC[k] || (MC[k] = PBD.litMaterial(map, lin(hex), { side: THREE.DoubleSide })); };
  const plainMat = hex => MC["p" + hex] || (MC["p" + hex] = PBD.litMaterial(null, lin(hex)));

  // ================================================================ geometry: a grid with smooth normals
  // G[j][i] = [x, y, z, u, v] (rows j, columns i, the last column repeating the first); quads kept where keep(i, j)
  function gridMesh(G, keep, closed = true) {
    const m = G.length, n = G[0].length, pos = [], uv = [], idx = [];
    for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const p = G[j][i]; pos.push(p[0], p[1], p[2]); uv.push(p[3], p[4]); }
    const P = (j, i) => G[j][i];
    for (let j = 0; j + 1 < m; j++) for (let i = 0; i + 1 < n; i++) {
      if (keep && !keep(i, j)) continue;
      const a = j * n + i, b = a + 1, c = a + n, d = c + 1;
      const pa = P(j, i), pb = P(j, i + 1), pc = P(j + 1, i), pd = P(j + 1, i + 1);
      const area = (p, q, r) => { const ux = q[0] - p[0], uy = q[1] - p[1], uz = q[2] - p[2], vx = r[0] - p[0], vy = r[1] - p[1], vz = r[2] - p[2]; return Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx); };
      if (area(pa, pc, pb) > 1e-9) idx.push(a, c, b);
      if (area(pb, pc, pd) > 1e-9) idx.push(b, c, d);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(idx);
    g.computeVertexNormals();
    if (closed) { const N = g.attributes.normal; for (let j = 0; j < m; j++) { const a = j * n, b = a + n - 1, x = N.getX(a) + N.getX(b), y = N.getY(a) + N.getY(b), z = N.getZ(a) + N.getZ(b), l = Math.hypot(x, y, z) || 1; N.setXYZ(a, x / l, y / l, z / l); N.setXYZ(b, x / l, y / l, z / l); } }
    return g;
  }
  // a smooth swept form along control points [x, y, z, r] (Catmull-Rom), its ends closed to a point
  function sweepMesh(ctrl, o = {}) {
    const cp = new THREE.CatmullRomCurve3(ctrl.map(c => new THREE.Vector3(c[0], c[1], c[2]))), cr = ctrl.map(c => c[3]);
    const N = o.samples || 28, seg = o.seg || 12, G = [], rAt = t => { const f = t * (cr.length - 1), i = Math.min(cr.length - 2, Math.floor(f)), u = f - i, s = u * u * (3 - 2 * u); return lerp(cr[i], cr[i + 1], s); };
    let prevN = null, len = 0, last = null;
    for (let k = 0; k <= N; k++) {
      const t = k / N, p = cp.getPoint(t), T = cp.getTangent(t).normalize();
      if (last) len += p.distanceTo(last); last = p;
      let nn = prevN ? prevN.clone() : (Math.abs(T.y) < 0.9 ? new THREE.Vector3(0, 1, 0) : new THREE.Vector3(1, 0, 0));
      nn.sub(T.clone().multiplyScalar(nn.dot(T))).normalize(); prevN = nn; const bn = T.clone().cross(nn);
      let r = rAt(t); if (k === 0 || k === N) r = o.openRoot && k === 0 ? r : 0.0005;
      const ring = [];
      for (let i = 0; i <= seg; i++) {
        const a = i / seg * Math.PI * 2, wob = o.lobes ? 1 + o.lobes * Math.abs(Math.sin(len * o.lobeK + (i % 2) * 0)) : 1;
        const q = p.clone().addScaledVector(nn, Math.cos(a) * r * wob).addScaledVector(bn, Math.sin(a) * r * wob * (o.flat || 1));
        if (o.sway) q.x += o.sway * Math.sin(len * o.lobeK);
        ring.push([q.x, q.y, q.z, i / seg * (o.uRep || 1), len / (o.vRep || 0.12)]);
      }
      G.push(ring);
    }
    return gridMesh(G, null, true);
  }

  // ================================================================ the shell on the block head
  // The head is FK's block: x in +-HW/2, y in 0..HH, z in +-HD/2. Its stand-in for the hair is a rounded box
  // (a superquadric, exponent QN) laid MARGIN off the head; a style says where its hairline is (front, side,
  // back), how thick it is, and how far it hangs below the head at the sides and back.
  const QN = 10, MARGIN = 0.007, CY = HH / 2, QA = [HW / 2 + MARGIN, HH / 2 + MARGIN, HD / 2 + MARGIN];
  function quad(dx, dy, dz) {
    const s = Math.pow(Math.pow(Math.abs(dx / QA[0]), QN) + Math.pow(Math.abs(dy / QA[1]), QN) + Math.pow(Math.abs(dz / QA[2]), QN), -1 / QN);
    const P = [dx * s, CY + dy * s, dz * s], q = [P[0], P[1] - CY, P[2]];
    const n = q.map((c, k) => Math.sign(c) * Math.pow(Math.abs(c / QA[k]), QN - 1) / QA[k]), l = Math.hypot(...n) || 1;
    return { P, N: n.map(c => c / l) };
  }
  const hash = (i, k) => { const s = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return s - Math.floor(s); };
  // a smooth noise round the head, for an irregular hem: theta in radians
  const ring = (th, k, f = 7) => { const x = th / (2 * Math.PI) * f, i = Math.floor(x), u = x - i, s = u * u * (3 - 2 * u); return lerp(hash(((i % f) + f) % f, k), hash((((i + 1) % f) + f) % f, k), s) * 2 - 1; };

  const NC = 56, ND = 30, NH = 18, DOME_END = 0.12;
  // st: { front, side, back (hairline heights), hang (lowest y below the head, sides and back), thick(N, P, th, c),
  //       part (x of a parting, or null), map, jag (hem noise, m) }
  function shell(st) {
    const G = [], cov = [];
    const lineAt = (N, th, P) => {
      const fr = sstep(0.55, 0.93, N[2]), bk = sstep(0.4, 0.9, -N[2]);
      let y = st.side + (st.front - st.side) * fr + (st.back - st.side) * bk;
      if (st.lineFn) y = st.lineFn(y, N, th, fr, bk, P);
      return y + ring(th, 3, 11) * (st.jag ?? 0.012) * (1 - fr * 0.6);
    };
    // dome rows: elevation from the crown down to where the rounded box reaches DOME_END
    const cols = [];
    for (let i = 0; i <= NC; i++) {
      const th = i / NC * Math.PI * 2, c = Math.cos(th), s = Math.sin(th);
      let lo = -1.3, hi = 1.5;
      for (let it = 0; it < 30; it++) { const m = (lo + hi) / 2, d = quad(Math.cos(m) * c, Math.sin(m), Math.cos(m) * s); if (d.P[1] > DOME_END) hi = m; else lo = m; }
      cols.push({ th, c, s, phi0: hi });
    }
    const vtx = (P, N, t, th, extra) => [P[0] + N[0] * t, P[1] + N[1] * t, P[2] + N[2] * t, th / (2 * Math.PI) * (st.uRep || 6), (HH - P[1] + (extra || 0)) / (st.vRep || 0.1)];
    let lowest = DOME_END;
    for (let j = 0; j <= ND; j++) {
      const row = [], crow = [];
      for (const C of cols) {
        const phi = lerp(Math.PI / 2 - 1e-4, C.phi0, j / ND), d = quad(Math.cos(phi) * C.c, Math.sin(phi), Math.cos(phi) * C.s), line = lineAt(d.N, C.th, d.P), cv = d.P[1] - line;
        let t;
        if (cv < 0) t = -MARGIN - 0.008;
        else t = Math.max(0.003, st.thick(d.N, d.P, C.th, cv)) * lerp(0.25, 1, sstep(0, st.hemSoft ?? 0.03, cv));
        row.push(vtx(d.P, d.N, t, C.th)); crow.push(cv >= 0);
        if (j === ND && cv >= 0) lowest = Math.min(lowest, line);
      }
      G.push(row); cov.push(crow);
    }
    // hanging rows below the head: straight down from the dome's last ring, flaring a little and tapering at the end
    if (st.hang < DOME_END - 0.01) {
      const last = G[ND];
      for (let j = 1; j <= NH; j++) {
        const yRow = lerp(DOME_END, st.hang - 0.04, j / NH), row = [], crow = [];
        cols.forEach((C, i) => {
          const d = quad(Math.cos(C.phi0) * C.c, Math.sin(C.phi0), Math.cos(C.phi0) * C.s), line = lineAt(d.N, C.th);
          const end = Math.max(line, st.hang + ring(C.th, 5, 9) * 0.03), y = Math.max(yRow, end), below = DOME_END - y;
          const covered = cov[ND][i] && end < DOME_END;
          const t0 = covered ? Math.max(0.003, st.thick(d.N, [d.P[0], y, d.P[2]], C.th, 1)) : -MARGIN - 0.008;
          const taper = covered ? sstep(0, 0.08, y - end) : 1, flare = 1 + (st.flare ?? 0.35) * below;
          const p = last[i], base = [d.P[0] * flare, y, d.P[2] * flare + (st.drift || 0) * below];
          row.push(vtx(base, d.N, t0 * lerp(0.35, 1, taper), C.th, 0)); crow.push(covered && y > end + 1e-4);
          void p;
        });
        G.push(row); cov.push(crow);
      }
    }
    const keep = (i, j) => cov[j][i] || cov[j][i + 1] || cov[j + 1][i] || cov[j + 1][i + 1];
    return gridMesh(G, keep, true);
  }

  // ================================================================ the styles
  // thick(N, P, th, c): N the rounded box's normal, P the point under the hair, th the angle round the head
  // (pi/2 the front), c how far above the hairline. Heights are the head's (0 its bottom, 0.6 its top);
  // no fringe comes below 0.46, above the highest brow.
  const top = N => sstep(0.3, 0.95, N[1]);
  const front = N => sstep(0.5, 0.95, N[2]);
  const side = (N, k) => sstep(0.5, 0.95, k * N[0]);
  const STYLES = {
    long:     { label: "Long",       wom: 3, man: 1, ears: false, shell: { front: 0.47, side: -0.3, back: -0.42, hang: -0.42, flare: 0.3, drift: -0.12, thick: (N, P, th) => 0.026 + 0.012 * top(N) - 0.018 * top(N) * Math.exp(-Math.pow((P[0]) / 0.018, 2)) * front(N) } },
    ponytail: { label: "Ponytail",   wom: 3, man: 1, shell: { front: 0.5, side: 0.37, back: 0.12, hang: 1, thick: N => 0.018 + 0.006 * top(N) },
                tails: [{ ctrl: [[0, 0.42, -0.2, 0.05], [0, 0.4, -0.3, 0.065], [0, 0.22, -0.36, 0.072], [0, -0.02, -0.33, 0.06], [0, -0.22, -0.29, 0.02]] }] },
    bob:      { label: "Bob",        wom: 3, man: 0, ears: false, shell: { front: 0.46, side: 0.03, back: 0.04, hang: 1, thick: (N, P, th, c) => 0.03 + 0.012 * top(N) + 0.02 * (1 - sstep(0, 0.12, P[1] - 0.03)) * (1 - front(N)) } },
    pigtails: { label: "Pigtails",   wom: 2, man: 0, shell: { front: 0.47, side: 0.37, back: 0.14, hang: 1, thick: (N, P) => 0.02 + 0.006 * top(N) - 0.014 * top(N) * Math.exp(-Math.pow((P[0] ) / 0.016, 2)) * (P[2] > -0.1 ? 1 : 0) },
                tails: [-1, 1].map(s => ({ ctrl: [[s * 0.2, 0.46, -0.13, 0.045], [s * 0.29, 0.42, -0.14, 0.058], [s * 0.35, 0.3, -0.13, 0.062], [s * 0.37, 0.12, -0.11, 0.05], [s * 0.36, -0.04, -0.1, 0.02]] })) },
    sidepart: { label: "Side part",  wom: 1, man: 3, shell: { front: 0.5, side: 0.34, back: 0.1, hang: 1,
                lineFn: (y, N, th, fr) => y - 0.03 * fr * sstep(0, 0.2, -N[0]),
                thick: (N, P) => 0.024 + 0.026 * top(N) * sstep(-0.1, 0.18, P[0]) - 0.02 * top(N) * Math.exp(-Math.pow((P[0] + 0.08) / 0.014, 2)) } },
    curls:    { label: "Curls",      wom: 2, man: 2, ears: false, map: "curls", shell: { front: 0.48, side: 0.06, back: 0.02, hang: 1, jag: 0.03, uRep: 10, vRep: 0.07,
                thick: (N, P, th) => 0.05 + 0.012 * top(N) + 0.014 * ring(th, 9, 13) * (1 - top(N) * 0.5) + 0.01 * Math.sin(P[1] * 60 + th * 3) } },
    afro:     { label: "Afro",       wom: 2, man: 2, ears: false, map: "curls", shell: { front: 0.5, side: 0.24, back: 0.08, hang: 1, jag: 0.02, uRep: 12, vRep: 0.06, hemSoft: 0.06,
                thick: (N, P, th) => 0.04 + 0.09 * sstep(0.1, 0.5, P[1] - 0.1) + 0.012 * ring(th, 11, 15) + 0.008 * Math.sin(P[1] * 50 + th * 5) } },
    mohawk:   { label: "Mohawk",     wom: 0, man: 1, buzz: true, shell: { front: 0.5, side: 0.2, back: 0.2, hang: 1, jag: 0.004, hemSoft: 0.01,
                lineFn: (y, N, th, fr, bk, P) => lerp(y, 1, sstep(0.035, 0.055, Math.abs(P[0]))), thick: (N, P) => 0.004 + 0.12 * Math.exp(-Math.pow((P[0]) / 0.03, 4)) * sstep(0.3, 0.58, P[1]) * (1 - 0.35 * sstep(-0.05, -0.22, P[2])) } },
    buzz:     { label: "Buzz",       wom: 1, man: 3, buzz: true },
    topknot:  { label: "Top knot",   wom: 2, man: 2, shell: { front: 0.5, side: 0.37, back: 0.14, hang: 1, thick: N => 0.018 + 0.006 * top(N) },
                tails: [{ ctrl: [[0, 0.58, -0.04, 0.06], [0, 0.66, -0.05, 0.085], [0, 0.73, -0.05, 0.08], [0, 0.78, -0.05, 0.04], [0, 0.8, -0.05, 0.004]], seg: 14 }] },
    swept:    { label: "Swept back", wom: 1, man: 3, shell: { front: 0.5, side: 0.33, back: 0.08, hang: 1,
                thick: (N, P) => 0.02 + 0.085 * top(N) * sstep(-0.2, 0.22, P[2]) + 0.05 * front(N) * sstep(0.5, 0.6, P[1]) } },
    longbraid:{ label: "Long braid", wom: 2, man: 1, shell: { front: 0.48, side: 0.37, back: 0.12, hang: 1, thick: (N, P) => 0.02 + 0.006 * top(N) - 0.014 * top(N) * Math.exp(-Math.pow((P[0] ) / 0.016, 2)) * (P[2] > -0.1 ? 1 : 0) },
                tails: [{ ctrl: [[0, 0.24, -0.2, 0.06], [0, 0.12, -0.27, 0.06], [0, -0.1, -0.29, 0.052], [0, -0.34, -0.27, 0.044], [0, -0.52, -0.25, 0.03], [0, -0.6, -0.245, 0.006]], braid: true, samples: 44 }] },
  };
  const NEW = Object.keys(STYLES);
  // every style the Hair choice offers: FK's four, then the new ones (a hat is its own row)
  const ALL = [["crop", "Short"], ["bun", "Bun"], ["braid", "Braid"], ["bald", "Bald"], ...NEW.map(k => [k, STYLES[k].label])];
  const BUZZ = { front: 0.5, side: 0.33, back: 0.1, hang: 1, jag: 0.004, hemSoft: 0.01, thick: () => 0.006 };

  // draw a new style onto a built figure's head (FK draws nothing for a style it does not know)
  function dressHair(F, spec) {
    const S = STYLES[spec.hair]; if (!S) return;
    const mesh = (geo, m) => { const o = new THREE.Mesh(geo, m); o.castShadow = true; o.receiveShadow = true; F.head.add(o); return o; };
    const map = S.map === "curls" ? CURLS : STRANDS;
    if (S.buzz) mesh(shell(BUZZ), hairMat(FK.mixHex(spec.hairC, spec.skin, 0.58), STRANDS));
    if (S.shell) mesh(shell(S.shell), hairMat(spec.hairC, map));
    for (const T of S.tails || []) mesh(sweepMesh(T.ctrl, T.braid ? { samples: T.samples, seg: 12, lobes: 0.16, lobeK: 70, sway: 0.006, uRep: 2, vRep: 0.1 } : { samples: T.samples || 28, seg: T.seg || 12, uRep: 3, vRep: 0.14 }), hairMat(spec.hairC, T.braid ? PLAIT : map));
  }

  // ================================================================ dress: a skirt or a dress, lashes and brows
  // one smooth lathe, segs round, from the hips (t of the torso) to the hem
  function skirtGeo(r0, y0, r1, y1, segs = 20) {
    const G = [], rows = 8;
    for (let j = 0; j <= rows; j++) {
      const u = j / rows, y = lerp(y0, y1, u), r = lerp(r0, r1, Math.pow(u, 0.8)), row = [];
      for (let i = 0; i <= segs; i++) { const a = i / segs * Math.PI * 2, wav = 1 + 0.035 * u * Math.sin(a * 7); row.push([Math.cos(a) * r * wav, y, Math.sin(a) * r * wav, i / segs * 4, (y0 - y) / 0.5]); }
      G.push(row);
    }
    return gridMesh(G, null, true);
  }
  // the game's linen, the cloth the shirts are woven of (multiplayer/game/linen.png), tinted
  const LINEN = PBD.game("linen");
  const clothMat = hex => MC["c" + hex] || (MC["c" + hex] = PBD.litMaterial(LINEN, lin(hex), { side: THREE.DoubleSide }));
  function dressBody(F, spec) {
    if (spec.wear === "skirt" || spec.wear === "dress") {
      const B = BUILDS[spec.build], w = B.w, tH = F.torsoH, c = spec.wear === "dress" ? spec.shirt : spec.pants;
      const hipR = profAt(B.prof, 0.14) * w * 1.03, yTop = tH * 0.3, hem = -F.legLen * (spec.wear === "dress" ? 0.62 : 0.5);
      const sk = new THREE.Mesh(skirtGeo(profAt(B.prof, 0.3) * w * 0.98, yTop, Math.max(hipR * 1.32, 0.22), hem), clothMat(c));
      sk.castShadow = true; sk.receiveShadow = true; F.body.add(sk); F.skirt = sk;
      // the legs below it in stockings; a dress is the shirt's colour from the collar to the hem
      const stock = plainMat(spec.stockings || 0x3e3430);
      for (const p of F.legs) p.children[0].material = stock;
      if (spec.wear === "dress") F.body.children[0].material = FK.mat(spec.shirt);
    }
    if (spec.body === "woman") for (const e of F.eyes) {
      e.lash.scale.y = 2.1; e.brow.scale.set(0.86, 0.62, 1);
    }
  }
  // the whole figure: FK's friend, then the new parts
  function figure(spec) {
    const s = Object.assign({}, spec, { build: spec.body === "woman" ? spec.build + "W" : spec.build });
    // a style that hangs over the ears hides them, as a hood does
    if (STYLES[s.hair] && STYLES[s.hair].ears === false) s.ears = false;
    const F = FK.friend(s); dressHair(F, s); dressBody(F, s); return F;
  }

  // ================================================================ the roll, appended after every other
  // A townsperson's look is rolled exactly as today; this roll comes after all of it, so nobody's other
  // features move. Women about half; a woman's beard is rolled off; a new hairstyle and a skirt or a dress
  // from their own weights. (In the game it is gated by the generator version: design 10.)
  const pickW = (rn, list) => { const tot = list.reduce((s, [, w]) => s + w, 0); let x = rn() * tot; for (const [k, w] of list) { if ((x -= w) < 0) return k; } return list[list.length - 1][0]; };
  function rollMore(base, rn) {
    const woman = rn() < 0.5, styleRoll = rn(), wearRoll = rn(), hairOk = base.hair !== "hat";
    const out = { body: woman ? "woman" : "man", wear: "trousers" };
    if (woman) {
      out.beard = "none";
      if (hairOk) out.hair = pickW(() => styleRoll, [...NEW.map(k => [k, STYLES[k].wom]), ["bun", 2], ["braid", 2], ["crop", 1]]);
      out.wear = wearRoll < 0.4 ? "trousers" : wearRoll < 0.75 ? "skirt" : "dress";
    } else if (hairOk && styleRoll < 0.45) out.hair = pickW(() => styleRoll / 0.45, NEW.map(k => [k, STYLES[k].man]));
    return out;
  }
  return { STYLES, NEW, ALL, figure, dressHair, dressBody, rollMore, shell };
})();
