// hexbuild.js: what M41's METROPOLINE and GARDEN RINGS tabs share (`intro-cutscene` design 24, 25).
//
// - MB, a mesh builder: triangles by material name, flat normals turned outward (real creases: a
//   building's faces meet at hard edges), UVs given per vertex in tiles.
// - outline(k): the outline of a cluster of the game's cells, every cell within k steps of one
//   cell (2.833 m flat to flat, pointy in x z as the game lays them). A building stands on it, so
//   its walls zigzag along the cells' own edges.
// - loft(): one fitted form up an outline: sections from y0 to y1, scaled about the centre at their
//   foot and head, so a taper or a chamfer is the same faces carried on, not a box stood on a box.
// - litMat(): the game's look on a material: the pixel texture nearest, the lamps' block light per
//   pixel (towns.html's falloff), a night switch on the emissive (lit windows), a tile-by-tile hash
//   so not every window of a tile repeat is lit alike, the foot of a wall darker, and optionally the
//   ground bent onto the planet (y drops by d^2 / 2R) so a flat city lies on a 9,600 m world.
"use strict";
(function () {
  const HB = {};
  const W = PBD.W, RH = PBD.R, ROW = PBD.ROW;

  // ---- the mesh builder -------------------------------------------------------------------
  class MB {
    constructor() { this.G = {}; }
    g(m) { return this.G[m] || (this.G[m] = { p: [], n: [], u: [] }); }
    // a triangle; `out` is a direction its face should look along (flipped to it), or null
    tri(m, a, b, c, ua, ub, uc, out) {
      let ex = b[0] - a[0], ey = b[1] - a[1], ez = b[2] - a[2], fx = c[0] - a[0], fy = c[1] - a[1], fz = c[2] - a[2];
      let nx = ey * fz - ez * fy, ny = ez * fx - ex * fz, nz = ex * fy - ey * fx; const l = Math.hypot(nx, ny, nz); if (l < 1e-9) return;
      nx /= l; ny /= l; nz /= l;
      if (out && nx * out[0] + ny * out[1] + nz * out[2] < 0) { [b, c] = [c, b]; [ub, uc] = [uc, ub]; nx = -nx; ny = -ny; nz = -nz; }
      const G = this.g(m);
      for (const [p, u] of [[a, ua], [b, ub], [c, uc]]) { G.p.push(p[0], p[1], p[2]); G.n.push(nx, ny, nz); G.u.push(u[0], u[1]); }
    }
    quad(m, a, b, c, d, ua, ub, uc, ud, out) { this.tri(m, a, b, c, ua, ub, uc, out); this.tri(m, a, c, d, ua, uc, ud, out); }
    geos() {
      const out = {};
      for (const [k, G] of Object.entries(this.G)) {
        const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.Float32BufferAttribute(G.p, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(G.n, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(G.u, 2));
        g.computeBoundingSphere(); out[k] = g;
      }
      return out;
    }
  }
  HB.MB = MB;

  // ---- a cluster of cells and its outline ---------------------------------------------------
  const OUT = {};
  HB.outline = k => {
    if (OUT[k]) return OUT[k];
    const key = (x, z) => Math.round(x * 1000) + "," + Math.round(z * 1000), edges = new Map();
    for (let q = -k; q <= k; q++) for (let r = -k; r <= k; r++) {
      if (Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) > k) continue;
      const cx = W * (q + r / 2), cz = ROW * r, C = [];
      for (let i = 0; i < 6; i++) { const a = Math.PI / 6 + i * Math.PI / 3; C.push([cx + RH * Math.cos(a), cz + RH * Math.sin(a)]); }
      for (let i = 0; i < 6; i++) { const a = C[i], b = C[(i + 1) % 6], mk = key((a[0] + b[0]) / 2, (a[1] + b[1]) / 2); if (edges.has(mk)) edges.delete(mk); else edges.set(mk, [a, b]); }
    }
    const next = new Map(); for (const [a, b] of edges.values()) next.set(key(a[0], a[1]), [a, b]);
    const pts = [], first = next.values().next().value; let cur = first;
    do { pts.push(cur[0]); cur = next.get(key(cur[1][0], cur[1][1])); } while (cur && cur !== first && pts.length < 100000);
    return (OUT[k] = pts);
  };
  // the half-width of a k cluster across its flats, metres
  HB.span = k => (k + 0.5) * W;

  // ---- a lofted building ------------------------------------------------------------------
  // secs: [{ y0, y1, s0, s1, mat, fin, every, ledge }]: walls in `mat` (every `every`th edge in
  // `fin`), and where a section starts narrower than the last ended, a ledge in `ledge`. o.roof caps
  // the top; o.rot turns the outline by sixths. Texture: one tile a 3 m storey, 3 m across.
  HB.loft = (mb, cx, cz, k, secs, o = {}) => {
    const base = HB.outline(k), N = base.length, rot = (o.rot || 0) * Math.PI / 3, cr = Math.cos(rot), sr = Math.sin(rot);
    const ring = s => base.map(p => [cx + (p[0] * cr - p[1] * sr) * s, cz + (p[0] * sr + p[1] * cr) * s]);
    let prev = null;
    for (const s of secs) {
      const r0 = ring(s.s0), r1 = ring(s.s1);
      if (prev && prev.s - s.s0 > 1e-4) {
        const lm = s.ledge || "metro_deck";
        for (let i = 0; i < N; i++) { const a = prev.r[i], b = prev.r[(i + 1) % N], c = r0[(i + 1) % N], d = r0[i];
          mb.quad(lm, [a[0], s.y0, a[1]], [b[0], s.y0, b[1]], [c[0], s.y0, c[1]], [d[0], s.y0, d[1]], [a[0] / 3, a[1] / 3], [b[0] / 3, b[1] / 3], [c[0] / 3, c[1] / 3], [d[0] / 3, d[1] / 3], [0, 1, 0]); }
      }
      let u = 0;
      for (let i = 0; i < N; i++) {
        const a0 = r0[i], b0 = r0[(i + 1) % N], a1 = r1[i], b1 = r1[(i + 1) % N], len = Math.hypot(b0[0] - a0[0], b0[1] - a0[1]);
        const m = s.fin && i % (s.every || 3) === 0 ? s.fin : s.mat, out = [(a0[0] + b0[0]) / 2 - cx, 0, (a0[1] + b0[1]) / 2 - cz];
        mb.quad(m, [a0[0], s.y0, a0[1]], [b0[0], s.y0, b0[1]], [b1[0], s.y1, b1[1]], [a1[0], s.y1, a1[1]], [u / 3, s.y0 / 3], [(u + len) / 3, s.y0 / 3], [(u + len) / 3, s.y1 / 3], [u / 3, s.y1 / 3], out);
        u += len;
      }
      prev = { s: s.s1, r: r1, y: s.y1 };
    }
    if (o.roof && prev) for (let i = 0; i < N; i++) { const a = prev.r[i], b = prev.r[(i + 1) % N];
      mb.tri(o.roof, [cx, prev.y, cz], [a[0], prev.y, a[1]], [b[0], prev.y, b[1]], [cx / 3, cz / 3], [a[0] / 3, a[1] / 3], [b[0] / 3, b[1] / 3], [0, 1, 0]); }
    return prev ? prev.y : 0;
  };

  // ---- the material -------------------------------------------------------------------------
  // U: shared uniforms { uPR, uLP, uLC, uLN, uNightE } (HB.uniforms makes a set); o.glow: the
  // tile's _glow twin is its emissive; o.lit: the share of tiles whose windows are lit.
  HB.MAXL = 24;
  HB.uniforms = (PR) => {
    const U = { uPR: { value: PR }, uLP: { value: [] }, uLC: { value: [] }, uLN: { value: 0 }, uNightE: { value: 1 } };
    for (let i = 0; i < HB.MAXL; i++) { U.uLP.value.push(new THREE.Vector4()); U.uLC.value.push(new THREE.Vector4()); }
    return U;
  };
  HB.setLights = (U, list) => { const l = list.slice(0, HB.MAXL); l.forEach((L, i) => { U.uLP.value[i].set(L.x, L.y, L.z, L.R); U.uLC.value[i].set(L.c.r, L.c.g, L.c.b, L.p); }); U.uLN.value = l.length; };
  HB.litMat = (U, map, o = {}) => {
    const m = new THREE.MeshStandardMaterial({ map, color: o.color || 0xffffff, roughness: o.rough ?? 0.92, metalness: 0, side: o.side || THREE.FrontSide,
      emissive: new THREE.Color(o.glow ? 0xffffff : 0x000000), emissiveMap: o.glow || null, transparent: !!o.opacity, opacity: o.opacity || 1, depthWrite: !o.opacity });
    const lit = o.lit ?? 1, bend = o.bend !== false, foot = o.foot ?? 40;
    m.onBeforeCompile = sh => {
      Object.assign(sh.uniforms, U); sh.uniforms.uLit = { value: lit };
      sh.vertexShader = sh.vertexShader.replace("#include <common>", "#include <common>\nuniform float uPR; varying vec3 vWP;")
        .replace("#include <project_vertex>", `vec4 wpos = vec4(transformed, 1.0);
#ifdef USE_INSTANCING
wpos = instanceMatrix * wpos;
#endif
wpos = modelMatrix * wpos;
${bend ? "wpos.y -= dot(wpos.xz, wpos.xz) / (2.0 * uPR);" : ""}
vWP = wpos.xyz;
vec4 mvPosition = viewMatrix * wpos;
gl_Position = projectionMatrix * mvPosition;`);
      sh.fragmentShader = sh.fragmentShader.replace("#include <common>", `#include <common>
varying vec3 vWP; uniform vec4 uLP[${HB.MAXL}]; uniform vec4 uLC[${HB.MAXL}]; uniform int uLN; uniform float uNightE; uniform float uLit; uniform float uPR;`)
        .replace("#include <emissivemap_fragment>", `#include <emissivemap_fragment>
{ vec2 cellT = floor(vUv + 1e-3) + floor(vWP.xz * 0.043) * 17.0;
  float hs = fract(sin(dot(cellT, vec2(12.9898, 78.233))) * 43758.5453);
  totalEmissiveRadiance *= uNightE * step(hs, uLit) * (0.75 + 0.5 * fract(hs * 7.13)); }`)
        .replace("#include <aomap_fragment>", `#include <aomap_fragment>
{ vec3 wn = normalize((vec4(normal, 0.0) * viewMatrix).xyz);
  float hgt = ${bend ? "vWP.y + dot(vWP.xz, vWP.xz) / (2.0 * uPR)" : "1e4"};
  float ao = mix(1.0, mix(0.45, 1.0, smoothstep(0.0, ${foot.toFixed(1)}, hgt)), 1.0 - abs(wn.y));
  reflectedLight.indirectDiffuse *= ao; reflectedLight.directDiffuse *= mix(1.0, ao, 0.5);
  vec3 blk = vec3(0.0);
  for (int i = 0; i < ${HB.MAXL}; i++) { if (i >= uLN) break;
    vec3 d = uLP[i].xyz - vWP; float d2 = dot(d, d), R2 = uLP[i].w * uLP[i].w; if (d2 >= R2) continue;
    float nd = dot(wn, d * inversesqrt(max(d2, 1e-4))); if (nd < -0.1) continue;
    float f = 1.0 - d2 / R2; f *= f; blk += uLC[i].rgb * uLC[i].w * f * (0.3 + 0.7 * max(nd, 0.0)); }
  reflectedLight.indirectDiffuse += blk * uNightE * material.diffuseColor; }`);
    };
    m.customProgramCacheKey = () => "hb-" + bend + "-" + foot;
    return m;
  };

  // drag to turn, wheel or pinch to zoom; nothing turns on its own
  HB.drag = (canvas, onTurn, onZoom) => {
    const pts = new Map(); let pinch = 0;
    canvas.addEventListener("pointerdown", e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY]); });
    canvas.addEventListener("pointermove", e => { const p = pts.get(e.pointerId); if (!p) return;
      if (pts.size === 2) { p[0] = e.clientX; p[1] = e.clientY; const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) onZoom(pinch / d); pinch = d; return; }
      onTurn(e.clientX - p[0], e.clientY - p[1]); p[0] = e.clientX; p[1] = e.clientY; });
    const up = e => { pts.delete(e.pointerId); pinch = 0; }; canvas.addEventListener("pointerup", up); canvas.addEventListener("pointercancel", up);
    canvas.addEventListener("wheel", e => { e.preventDefault(); onZoom(e.deltaY > 0 ? 1.12 : 0.89); }, { passive: false });
  };
  HB.stars = (n, r) => {
    const g = new THREE.BufferGeometry(), p = [];
    for (let i = 0; i < n; i++) { const a = PBD.hash2(i, 3) * Math.PI * 2, b = Math.acos(PBD.hash2(i, 4) * 2 - 1); p.push(Math.sin(b) * Math.cos(a) * r, Math.cos(b) * r, Math.sin(b) * Math.sin(a) * r); }
    g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
    return new THREE.Points(g, new THREE.PointsMaterial({ color: 0xffffff, size: 1.6, sizeAttenuation: false, transparent: true, depthWrite: false }));
  };
  HB.lin = h => new THREE.Color(h).convertSRGBToLinear();
  window.HB = HB;
})();
