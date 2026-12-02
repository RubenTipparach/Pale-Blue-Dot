// metropoline.js: M41's METROPOLINE tab (`intro-cutscene` design 24). The city world as the owner
// asked for it, 2026-12-02: "Metropoline should have high tech buildings ... ITs sky should be a
// hazy brown, dense volumetric fog". One 3D view, seen three ways (ORBIT, 1 KM, STREET), DAY and
// NIGHT (night by default: the cutscene comes down on its night side).
//
// - The buildings stand on the game's cells (2.833 m, 1 m layers, 3 m storeys) and each is one
//   lofted form (hexbuild.js): the spire, the glass tower, the hab block, the arcology, and the
//   skyways between them, textured with tools/art/metropoline_art.py's tiles.
// - The ground lies on the 9,600 m sphere (bent in the vertex shader), out to 12 km.
// - The air is a pass after the scene: from the depth buffer each pixel marches its ray through a
//   brown haze, dense near the ground in drifting banks and thin above, lit by the sky by day and
//   from below by the city at night; every lamp near the camera adds its halo along the ray (the
//   closed form of a point light's in-scattering), and the bright windows bloom into the fog.
"use strict";
(function () {
  const W = PBD.W, ROW = PBD.ROW, H = PBD.hash2, v3 = (x, y, z) => new THREE.Vector3(x, y, z), lin = HB.lin;
  const PR = 9600;   // the game's Metropoline (generator 4003)
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x));

  // ---- the city's plan ----------------------------------------------------------------------
  // Density: a core round the origin, satellite cores, and blobs between, cut by avenues along the
  // cells' three directions every 420 m (so the sprawl reads from 1 km up as districts).
  const CORES = [[0, 0, 1.0, 2400], [3400, -1800, 0.8, 1300], [-2900, 2300, 0.75, 1200], [1200, 3600, 0.6, 1000], [-3800, -2600, 0.7, 1100], [4200, 2200, 0.55, 900]];
  const n2 = (x, z, s) => { const fx = x / s, fz = z / s, ix = Math.floor(fx), iz = Math.floor(fz), tx = fx - ix, tz = fz - iz, sx = tx * tx * (3 - 2 * tx), sz = tz * tz * (3 - 2 * tz);
    const a = H(ix, iz), b = H(ix + 1, iz), c = H(ix, iz + 1), d = H(ix + 1, iz + 1); return a + (b - a) * sx + (c - a) * sz + (a - b - c + d) * sx * sz; };
  const density = (x, z) => { let d = 0; for (const [cx, cz, s, r] of CORES) d = Math.max(d, s * Math.exp(-Math.hypot(x - cx, z - cz) / r)); return d * (0.55 + 0.75 * n2(x + 9e3, z, 700)); };
  const DIRS = [[1, 0], [0.5, 0.866], [-0.5, 0.866]];
  const avenue = (x, z, half) => DIRS.some(([dx, dz], i) => { const s = x * -dz + z * dx + i * 130, m = ((s % 420) + 420) % 420; return m < half || m > 420 - half; });
  // the landmarks near the street camera, kept clear of the fill
  const ARCO = [300, -250], SPIRE = [150, 95], TWIN = [[70, -34], [70, 34]], STREET0 = [-150, 7];
  const clearOf = (x, z) => Math.hypot(x - ARCO[0], z - ARCO[1]) < 118 || Math.hypot(x - SPIRE[0], z - SPIRE[1]) < 36 || TWIN.some(([a, b]) => Math.hypot(x - a, z - b) < 30) || Math.abs(z) < 16 || Math.abs(x) < 14;

  // ---- the building types -------------------------------------------------------------------
  // Each a list of sections for HB.loft; every height a whole number of 3 m storeys.
  const T = {
    // the spire: a podium two storeys high, a glass shaft with bronze fins, a chamfer in, an upper
    // shaft, the lit crown, and a tapering needle with an aircraft light
    spire: (h) => [
      { y0: 0, y1: 6, s0: 1, s1: 1, mat: "metro_podium" },
      { y0: 6, y1: h * 0.55, s0: 0.86, s1: 0.8, mat: "metro_glass", fin: "metro_fin", every: 3, ledge: "metro_deck" },
      { y0: h * 0.55, y1: h * 0.55 + 6, s0: 0.8, s1: 0.64, mat: "metro_glass" },
      { y0: h * 0.55 + 6, y1: h * 0.88, s0: 0.64, s1: 0.58, mat: "metro_glass", fin: "metro_fin", every: 3 },
      { y0: h * 0.88, y1: h * 0.88 + 9, s0: 0.58, s1: 0.58, mat: "metro_crown" },
      { y0: h * 0.88 + 9, y1: h, s0: 0.58, s1: 0.12, mat: "metro_fin" },
      { y0: h, y1: h + 36, s0: 0.12, s1: 0.03, mat: "metro_fin" }],
    // the glass tower: a shop storey, a straight glass shaft finned every other edge, a crown
    tower: (h) => [
      { y0: 0, y1: 3, s0: 1, s1: 1, mat: "metro_podium" },
      { y0: 3, y1: h, s0: 0.92, s1: 0.86, mat: "metro_glass", fin: "metro_fin", every: 2, ledge: "metro_deck" },
      { y0: h, y1: h + 6, s0: 0.86, s1: 0.82, mat: "metro_crown" }],
    // the hab block: what most of the city is: shops at the foot, flats above, a fin every sixth edge
    hab: (h) => [
      { y0: 0, y1: 3, s0: 1, s1: 1, mat: "metro_podium" },
      { y0: 3, y1: h, s0: 1, s1: 1, mat: "metro_hab", fin: "metro_fin", every: 6 }],
    // the arcology: ten terraces of five storeys, each leaning in and stepping back onto a garden
    // ledge, bronze spines every eighth edge; on top a glass lantern and its crown
    arco: () => {
      const s = []; let y = 0;
      for (let t = 0; t < 10; t++) { const s0 = 1 - t * 0.078; s.push({ y0: y, y1: y + 15, s0, s1: s0 - 0.02, mat: t ? "metro_terrace" : "metro_podium", fin: "metro_fin", every: 8, ledge: "turf" }); y += 15; }
      s.push({ y0: y, y1: y + 30, s0: 0.2, s1: 0.16, mat: "metro_glass", fin: "metro_fin", every: 4, ledge: "turf" });
      s.push({ y0: y + 30, y1: y + 39, s0: 0.16, s1: 0.16, mat: "metro_crown" });
      s.push({ y0: y + 39, y1: y + 48, s0: 0.16, s1: 0.05, mat: "metro_fin" });
      return s;
    },
  };
  // the prototypes the fill is instanced from: [type, cluster k, height]
  const PROTO = [["hab", 2, 24], ["hab", 3, 36], ["hab", 2, 48], ["hab", 3, 60], ["tower", 3, 90], ["tower", 2, 72], ["tower", 4, 132], ["tower", 3, 168], ["spire", 4, 204], ["spire", 5, 258]];

  // ---- a skyway: a six-sided tube from a to b, glass sides, a deck roof and belly ----------------
  function skyway(mb, a, b, w, h) {
    const dx = b[0] - a[0], dz = b[2] - a[2], L = Math.hypot(dx, dz), tx = dx / L, tz = dz / L, nx = -tz, nz = tx;
    const sec = [[-w / 2, h * 0.45, "metro_tube"], [-w / 3, h, "metro_deck"], [w / 3, h, "metro_tube"], [w / 2, h * 0.45, "metro_tube"], [w / 3, 0, "metro_deck"], [-w / 3, 0, "metro_tube"]];
    const P = (end, s) => [end[0] + nx * s[0], end[1] + s[1], end[2] + nz * s[0]];
    for (let i = 0; i < 6; i++) {
      const s0 = sec[i], s1 = sec[(i + 1) % 6], m = s0[2], mid = [nx * (s0[0] + s1[0]) / 2, (s0[1] + s1[1]) / 2 - h / 2, nz * (s0[0] + s1[0]) / 2];
      const across = Math.hypot(s1[0] - s0[0], s1[1] - s0[1]) / 3, v0 = m === "metro_tube" ? 0 : 0, v1 = m === "metro_tube" ? 1 : across;
      mb.quad(m, P(a, s0), P(b, s0), P(b, s1), P(a, s1), [0, v0], [L / 3, v0], [L / 3, v1], [0, v1], mid);
    }
  }
  // a pylon or a lamp post: one cell's column, tapering
  // a lamp post: one form, the shaft tapering up and flaring into its lit hood
  const lampPost = (mb, x, z) => HB.loft(mb, x, z, 0, [{ y0: 0, y1: 6.3, s0: 0.14, s1: 0.08, mat: "metro_fin" }, { y0: 6.3, y1: 6.8, s0: 0.08, s1: 0.34, mat: "metro_fin" },
    { y0: 6.8, y1: 7.0, s0: 0.34, s1: 0.34, mat: "metro_crown" }, { y0: 7.0, y1: 7.25, s0: 0.34, s1: 0.1, mat: "metro_deck" }], { roof: "metro_deck" });
  const post = (mb, x, z, y1, s0, s1, mat) => HB.loft(mb, x, z, 0, [{ y0: 0, y1, s0, s1, mat }], { roof: "metro_deck" });

  // ---- the orbit view's planet maps ------------------------------------------------------------
  // Equirectangular, the city at u 0.5, v 0.5 (turned to the top of the sphere), painted cell by
  // cell on a hex grid so it reads as the game's mosaic from orbit. Day: umber land, dark seas, the
  // cities' bronze-grey; night: their lights and the lit roads between them.
  function planetMaps() {
    const w = 2048, h = 1024, day = document.createElement("canvas"), night = document.createElement("canvas");
    day.width = night.width = w; day.height = night.height = h;
    const gd = day.getContext("2d"), gn = night.getContext("2d"); gn.fillStyle = "#000"; gn.fillRect(0, 0, w, h);
    const C = [[0.5, 0.5, 1.0, 0.08]]; for (let i = 0; i < 22; i++) C.push([H(i, 31), 0.22 + 0.56 * H(i, 32), 0.45 + 0.5 * H(i, 33), 0.015 + 0.05 * H(i, 34)]);
    const cityAt = (u, v) => { let d = 0; for (const [cu, cv, s, r] of C) { let du = Math.abs(u - cu); du = Math.min(du, 1 - du) * Math.cos((v - 0.5) * Math.PI) * 2; d = Math.max(d, s * Math.exp(-Math.hypot(du, (v - cv)) / r)); } return d * (0.5 + 0.8 * n2(u * 4000, v * 4000, 60)); };
    const cs = 5, rs = cs * 0.866;
    for (let r = 0; r * rs < h + rs; r++) for (let c = 0; c * cs < w + cs; c++) {
      const x = c * cs + (r % 2) * cs / 2, y = r * rs, u = x / w, v = y / h;
      const lat = Math.abs(v - 0.5) * 2, land = n2(u * 3000, v * 1500, 160) * 0.7 + n2(u * 3000, v * 1500, 50) * 0.3;
      const city = cityAt(u, v), ice = lat > 0.86 + 0.06 * H(c, r);
      let col;
      if (ice) col = [196, 182, 164];
      else if (city > 0.3) { const k = 0.75 + 0.35 * H(c, r * 3); col = city > 0.55 ? [70 * k, 66 * k, 64 * k] : [98 * k, 92 * k, 86 * k]; }
      else if (land < 0.36) col = [44, 50, 52];
      else { const k = 0.85 + 0.25 * H(c * 7, r); col = land > 0.62 ? [112 * k, 92 * k, 66 * k] : [136 * k, 110 * k, 76 * k]; }
      gd.fillStyle = `rgb(${col.map(Math.round).join(",")})`;
      gd.beginPath(); for (let i = 0; i < 6; i++) { const a = Math.PI / 6 + i * Math.PI / 3; gd.lineTo(x + cs * 0.6 * Math.cos(a), y + cs * 0.6 * Math.sin(a)); } gd.fill();
      if (!ice && city > 0.22) { const b = clamp((city - 0.22) * 1.8, 0, 1) * (0.5 + 0.5 * H(c, r)); gn.fillStyle = `rgba(255,${170 + 50 * H(r, c) | 0},${90 + 40 * H(c, c + r) | 0},${b.toFixed(2)})`; gn.fillRect(x - 2, y - 2, 3 + (H(c + 1, r) > 0.6), 3); }
    }
    const t = c => { const x = new THREE.CanvasTexture(c); x.encoding = THREE.sRGBEncoding; x.anisotropy = 8; return x; };
    return [t(day), t(night)];
  }

  // ---- the air: the march, the halos and the bloom, after the scene ----------------------------
  const QUAD_V = "varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }";
  const BRIGHT_F = `uniform sampler2D tCol; uniform vec2 uTx; varying vec2 vUv;
void main() { vec3 c = vec3(0.0); for (int i = 0; i < 4; i++) { vec2 o = vec2(float(i - (i / 2) * 2) - 0.5, float(i / 2) - 0.5) * uTx; c += max(texture2D(tCol, vUv + o).rgb - 0.7, 0.0); } gl_FragColor = vec4(c * 0.25, 1.0); }`;
  const BLUR_F = `uniform sampler2D tSrc; uniform vec2 uDir; varying vec2 vUv;
void main() { vec3 c = texture2D(tSrc, vUv).rgb * 0.227;
  c += (texture2D(tSrc, vUv + uDir * 1.385).rgb + texture2D(tSrc, vUv - uDir * 1.385).rgb) * 0.316;
  c += (texture2D(tSrc, vUv + uDir * 3.231).rgb + texture2D(tSrc, vUv - uDir * 3.231).rgb) * 0.070;
  gl_FragColor = vec4(c, 1.0); }`;
  const FOG_F = `uniform sampler2D tCol; uniform sampler2D tDep; uniform sampler2D tBloom;
uniform mat4 uInvProj; uniform mat4 uCamW; uniform vec3 uCam;
uniform float uSpace, uD0, uHS, uD1, uHS2, uMaxD, uTime, uPR, uNight, uBloom, uHalo, uExpo;
uniform vec3 uAmb, uSunDir, uSunCol, uGlow, uSkyH, uSkyZ;
uniform vec4 uLP[${HB.MAXL}]; uniform vec4 uLC[${HB.MAXL}]; uniform int uLN;
varying vec2 vUv;
float h3(vec3 p) { p = fract(p * 0.3183099 + 0.1); p *= 17.0; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float vn(vec3 x) { vec3 i = floor(x), f = fract(x); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(h3(i), h3(i + vec3(1, 0, 0)), f.x), mix(h3(i + vec3(0, 1, 0)), h3(i + vec3(1, 1, 0)), f.x), f.y),
             mix(mix(h3(i + vec3(0, 0, 1)), h3(i + vec3(1, 0, 1)), f.x), mix(h3(i + vec3(0, 1, 1)), h3(i + vec3(1, 1, 1)), f.x), f.y), f.z); }
float fbm(vec3 p) { return 0.55 * vn(p) + 0.3 * vn(p * 2.03 + 7.1) + 0.15 * vn(p * 4.1 + 3.3); }
float hgt(vec3 p) { return p.y + dot(p.xz, p.xz) / (2.0 * uPR); }
float dens(vec3 p) {
  float h = max(hgt(p), 0.0);
  float n = fbm(vec3(p.x * 0.006 + uTime * 0.012, h * 0.018, p.z * 0.006 + uTime * 0.005));
  float banks = smoothstep(0.25, 0.75, n);
  return uD0 * exp(-h / uHS) * (0.2 + 1.8 * banks) + uD1 * exp(-h / uHS2);
}
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
void main() {
  vec3 col = texture2D(tCol, vUv).rgb, bl = texture2D(tBloom, vUv).rgb;
  if (uSpace > 0.5) { gl_FragColor = vec4(pow(aces((col + bl * uBloom) * uExpo), vec3(1.0 / 2.2)), 1.0); return; }
  float d = texture2D(tDep, vUv).x;
  vec4 vp = uInvProj * vec4(vUv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0); vp /= vp.w;
  vec3 wp = (uCamW * vec4(vp.xyz, 1.0)).xyz, rd = normalize(wp - uCam);
  bool sky = d > 0.99999;
  float dist = sky ? uMaxD : min(length(wp - uCam), uMaxD);
  float sd = max(dot(rd, uSunDir), 0.0);
  if (sky) col = mix(uSkyH, uSkyZ, pow(max(rd.y, 0.0), 0.6)) + uSunCol * (pow(sd, 40.0) * 2.0 + pow(sd, 6.0) * 0.3) * (1.0 - uNight);
  float ph = 0.45 + 1.6 * pow(sd, 5.0);
  float T = 1.0; vec3 S = vec3(0.0);
  float j = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  float tp = 0.0;
  for (int i = 0; i < 40; i++) {
    float f = (float(i) + 1.0) / 40.0, t = dist * f * f, ds = t - tp; tp = t;
    vec3 p = uCam + rd * (t - ds * j);
    float s = dens(p), h = max(hgt(p), 0.0);
    vec3 L = uAmb + uSunCol * ph * (1.0 - uNight) * 0.35 + uGlow * exp(-h / 160.0) * exp(-length(p.xz) / 3800.0);
    float a = 1.0 - exp(-s * ds); S += T * a * L; T *= 1.0 - a;
    if (T < 0.002) break;
  }
  vec3 Lh = vec3(0.0);
  for (int i = 0; i < ${HB.MAXL}; i++) { if (i >= uLN) break;
    vec3 lp = uLP[i].xyz - uCam; float tc = dot(lp, rd), hd = max(length(lp - rd * tc), 0.3);
    float I = (atan((dist - tc) / hd) - atan(-tc / hd)) / hd;
    float sl = uD0 * exp(-max(hgt(uLP[i].xyz), 0.0) / uHS) + uD1;
    Lh += uLC[i].rgb * uLC[i].w * sl * I * exp(-sl * length(lp)) * uHalo; }
  vec3 o = col * T + S + Lh + bl * uBloom * (0.3 + 1.4 * (1.0 - T));
  gl_FragColor = vec4(pow(aces(o * uExpo), vec3(1.0 / 2.2)), 1.0);
}`;

  // ---- the view -----------------------------------------------------------------------------
  function make(host) {
    const canvas = host.querySelector("canvas"), ctl = host.querySelector(".controls");
    const R = new THREE.WebGLRenderer({ canvas, antialias: false });
    R.setPixelRatio(Math.min(1.5, devicePixelRatio));
    const scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(55, 16 / 9, 0.3, 60000);
    const U = HB.uniforms(PR);
    const MATS = {};
    const GLOWS = { metro_glass: 0.5, metro_fin: 1, metro_terrace: 0.55, metro_hab: 0.45, metro_podium: 0.85, metro_tube: 1, metro_street: 0.1, metro_crown: 1 };
    const mat = k => MATS[k] || (MATS[k] = HB.litMat(U, PBD.game(k), { glow: GLOWS[k] !== undefined ? PBD.game(k + "_glow") : null, lit: GLOWS[k], rough: k === "metro_glass" ? 0.55 : 0.92 }));
    const city = new THREE.Group(); scene.add(city);
    // the ground, out to 12 km, bent onto the sphere in the shader
    { const g = new THREE.PlaneGeometry(24000, 24000, 240, 240); g.rotateX(-Math.PI / 2); const P = g.attributes.position, uv = g.attributes.uv;
      for (let i = 0; i < P.count; i++) uv.setXY(i, P.getX(i) / 3, P.getZ(i) / 3);
      const m = new THREE.Mesh(g, mat("metro_street")); m.position.y = -0.02; city.add(m); }
    // the landmarks, one builder
    const mb = new HB.MB(), lamps = [], beacons = [];
    const arcoTop = HB.loft(mb, ARCO[0], ARCO[1], 30, T.arco(), { roof: "metro_roof" });
    beacons.push([ARCO[0], arcoTop, ARCO[1]]);
    const sTop = HB.loft(mb, SPIRE[0], SPIRE[1], 6, T.spire(282), { roof: "metro_fin" }); beacons.push([SPIRE[0], sTop, SPIRE[1]]);
    const tw = [HB.loft(mb, TWIN[0][0], TWIN[0][1], 4, T.tower(186), { roof: "metro_roof", rot: 1 }), HB.loft(mb, TWIN[1][0], TWIN[1][1], 4, T.tower(156), { roof: "metro_roof", rot: 1 })];
    beacons.push([TWIN[0][0], tw[0], TWIN[0][1]], [TWIN[1][0], tw[1], TWIN[1][1]]);
    // skyways: three across the avenue between the twins, two from the twins to the spire, one to the arcology
    for (const y of [36, 84, 132]) skyway(mb, [TWIN[0][0], y, TWIN[0][1] + 8], [TWIN[1][0], y, TWIN[1][1] - 8], 7, 4.5);
    skyway(mb, [TWIN[1][0] + 8, 105, TWIN[1][1] + 4], [SPIRE[0] - 12, 105, SPIRE[1] - 6], 6, 4);
    skyway(mb, [TWIN[0][0] + 8, 60, TWIN[0][1] - 4], [ARCO[0] - 70, 60, ARCO[1] + 66], 8, 5);
    // the avenue's elevated way at 27 m, on pylons every 60 m
    skyway(mb, [-1400, 27, 0], [1400, 27, 0], 9, 5);
    for (let x = -1380; x <= 1380; x += 60) if (Math.abs(x - TWIN[0][0]) > 20) post(mb, x, 0, 27, 0.9, 0.7, "metro_fin");
    // lamp posts down both sides of the avenue (z = +-13) and the cross street
    for (let x = -600; x <= 600; x += 21) for (const z of [-13, 13]) { lampPost(mb, x, z); lamps.push({ x, y: 6.9, z: z * 0.92, R: 16, c: lin(0xffc98a), p: 1.4 }); }
    for (let z = -600; z <= 600; z += 21) if (Math.abs(z) > 20) for (const x of [-11, 11]) { lampPost(mb, x, z); lamps.push({ x: x * 0.9, y: 6.9, z, R: 16, c: lin(0xffe2b8), p: 1.2 }); }
    // terrace lamps on the arcology's ledges
    for (let t = 1; t < 10; t++) { const s = 1 - t * 0.078, rr = HB.span(30) * s - 3; for (let i = 0; i < 6; i++) { const a = i / 6 * Math.PI * 2 + t; lamps.push({ x: ARCO[0] + Math.cos(a) * rr, y: t * 15 + 1.2, z: ARCO[1] + Math.sin(a) * rr, R: 14, c: lin(0xffd9a0), p: 1.1 }); } }
    for (const [k, g] of Object.entries(mb.geos())) city.add(new THREE.Mesh(g, mat(k)));
    // the fill: each prototype once, instanced on cluster centres of the cell grid
    const spots = PROTO.map(() => []);
    for (let r = -2440; r <= 2440; r += 8) for (let c = -2120; c <= 2120; c += 11) {
      const cc = c + ((r / 8) % 2 ? 5 : 0), x = W * (cc + 0.5 * PBD.par(r)), z = ROW * r, d = Math.hypot(x, z);
      if (d > 6000 || d < 20) continue;
      // further out every other spot: the fill thins with distance as the fog takes it
      if (d > 1800 && H(cc + 7, r) < Math.min(0.6, (d - 1800) / 5000)) continue;
      const den = density(x, z); if (H(cc, r) > den * 1.3 || den < 0.14) continue;
      if (avenue(x, z, 22) || clearOf(x, z)) continue;
      const pick = H(cc * 3, r * 5), tall = den * (0.35 + 0.9 * H(cc, r * 9));
      let i = tall < 0.42 ? Math.floor(pick * 4) : tall < 0.68 ? (pick < 0.45 ? 3 : 4 + Math.floor(pick * 2)) : (pick < 0.3 ? 4 : 6 + Math.floor(pick * 4));
      i = clamp(i, 0, PROTO.length - 1);
      spots[i].push([x, z, Math.floor(H(r, cc) * 6)]);
    }
    let count = 0;
    PROTO.forEach(([type, k, h], i) => {
      if (!spots[i].length) return; const pb = new HB.MB();
      HB.loft(pb, 0, 0, k, T[type](h), { roof: type === "spire" ? "metro_fin" : "metro_roof" });
      const M4 = new THREE.Matrix4(), Q = new THREE.Quaternion(), Y = v3(0, 1, 0), S = v3(1, 1, 1);
      for (const [key, g] of Object.entries(pb.geos())) {
        const im = new THREE.InstancedMesh(g, mat(key), spots[i].length);
        spots[i].forEach(([x, z, rot], n) => { Q.setFromAxisAngle(Y, rot * Math.PI / 3); M4.compose(v3(x, 0, z), Q, S); im.setMatrixAt(n, M4); });
        im.frustumCulled = false; city.add(im);
      }
      if (type === "spire") spots[i].forEach(([x, z], n) => { if (n % 12 === 0) beacons.push([x, h + 36, z]); });
      count += spots[i].length;
    });
    // aircraft lights on the tall tops: red, steady (they are lamps, not motion)
    { const g = new THREE.BufferGeometry(), p = []; for (const [x, y, z] of beacons) p.push(x, y + 0.5, z);
      g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
      const pts = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xff3a24, size: 3, sizeAttenuation: false }));
      city.add(pts); city.userData.beacons = pts; }

    // ---- orbit: the sphere, the haze and the stars -------------------------------------------
    const orbit = new THREE.Group(); scene.add(orbit); orbit.visible = false;
    const [dayMap, nightMap] = planetMaps();
    const planetM = new THREE.MeshStandardMaterial({ map: dayMap, emissiveMap: nightMap, emissive: new THREE.Color(0xffffff), emissiveIntensity: 1, roughness: 1 });
    const planet = new THREE.Mesh(new THREE.SphereGeometry(PR, 128, 64), planetM); planet.rotation.z = Math.PI / 2; planet.position.y = -PR; orbit.add(planet);
    const hazeU = { uSun: { value: v3(0, 1, 0) }, uNight: { value: 1 }, uCamP: { value: v3() }, uC: { value: v3(0, -PR, 0) } };
    const haze = new THREE.Mesh(new THREE.SphereGeometry(PR * 1.02, 128, 64), new THREE.ShaderMaterial({ uniforms: hazeU, transparent: true, depthWrite: false,
      vertexShader: "varying vec3 vP; void main() { vP = (modelMatrix * vec4(position, 1.0)).xyz; gl_Position = projectionMatrix * viewMatrix * vec4(vP, 1.0); }",
      fragmentShader: `uniform vec3 uSun, uCamP, uC; uniform float uNight; varying vec3 vP;
float h(vec3 p) { return fract(sin(dot(floor(p), vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
float vn(vec3 x) { vec3 i = floor(x), f = fract(x); f = f * f * (3.0 - 2.0 * f); return mix(mix(mix(h(i), h(i + vec3(1,0,0)), f.x), mix(h(i + vec3(0,1,0)), h(i + vec3(1,1,0)), f.x), f.y), mix(mix(h(i + vec3(0,0,1)), h(i + vec3(1,0,1)), f.x), mix(h(i + vec3(0,1,1)), h(i + vec3(1,1,1)), f.x), f.y), f.z); }
void main() { vec3 n = normalize(vP - uC), v = normalize(uCamP - vP); float mu = max(dot(n, v), 0.0);
  float lit = clamp(dot(n, uSun) * 1.4 + 0.15, 0.0, 1.0), path = 1.0 / max(mu, 0.08);
  float blot = 0.55 * vn(n * 9.0) + 0.3 * vn(n * 23.0 + 3.0) + 0.15 * vn(n * 61.0);
  float a = clamp((0.22 + 0.3 * blot) * path * 0.55, 0.0, 0.92);
  vec3 c = vec3(0.62, 0.45, 0.29) * lit * (0.75 + 0.5 * blot) + vec3(0.25, 0.12, 0.04) * uNight * 0.06;
  gl_FragColor = vec4(c, a); }` }));
    haze.position.y = -PR; orbit.add(haze);
    const stars = HB.stars(2500, 150000); stars.material.color.set(0xb0b0b0); orbit.add(stars);
    const sun = new THREE.DirectionalLight(0xffd8a8, 1.4); scene.add(sun); scene.add(sun.target);
    const hemi = new THREE.HemisphereLight(0xb08860, 0x2a2018, 0.9); scene.add(hemi);

    // ---- the pass after ---------------------------------------------------------------------
    const mkRT = (w, h, depth) => { const t = new THREE.WebGLRenderTarget(w, h, { type: THREE.HalfFloatType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, depthBuffer: !!depth });
      if (depth) { t.depthTexture = new THREE.DepthTexture(w, h); t.depthTexture.type = THREE.UnsignedIntType; } return t; };
    let rt = mkRT(4, 4, true), b1 = mkRT(4, 4), b2 = mkRT(4, 4);
    const qs = new THREE.Scene(), qc = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1), quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2)); quad.frustumCulled = false; qs.add(quad);
    const brightM = new THREE.ShaderMaterial({ uniforms: { tCol: { value: null }, uTx: { value: new THREE.Vector2() } }, vertexShader: QUAD_V, fragmentShader: BRIGHT_F, depthTest: false });
    const blurM = new THREE.ShaderMaterial({ uniforms: { tSrc: { value: null }, uDir: { value: new THREE.Vector2() } }, vertexShader: QUAD_V, fragmentShader: BLUR_F, depthTest: false });
    const F = { tCol: null, tDep: null, tBloom: null, uInvProj: new THREE.Matrix4(), uCamW: new THREE.Matrix4(), uCam: v3(), uSpace: 0, uD0: 0.0048, uHS: 130, uD1: 0.00008, uHS2: 1700, uMaxD: 40000, uTime: 0, uPR: PR, uNight: 1, uBloom: 1, uHalo: 3.0, uExpo: 1,
      uAmb: v3(), uSunDir: v3(0, 1, 0), uSunCol: v3(), uGlow: v3(), uSkyH: v3(), uSkyZ: v3(), uLP: U.uLP.value, uLC: U.uLC.value, uLN: 0 };
    const fogU = {}; for (const [k, v] of Object.entries(F)) fogU[k] = { value: v };
    const fogM = new THREE.ShaderMaterial({ uniforms: fogU, vertexShader: QUAD_V, fragmentShader: FOG_F, depthTest: false });
    function pass(m, target) { quad.material = m; R.setRenderTarget(target); R.render(qs, qc); }

    // ---- views, day and night ----------------------------------------------------------------
    const V = { view: "km", night: true, street: { yaw: Math.PI / 2, pitch: 0.22 }, km: { yaw: 0.55, pitch: 0.5, dist: 1.0 }, orbit: { yaw: 0, pitch: 1.0, dist: 3.4 } };
    const SUN_DAY = v3(0.45, 0.5, -0.55).normalize();
    function setNight(n) {
      V.night = n; U.uNightE.value = n ? 1 : 0;
      sun.intensity = n ? 0.04 : 1.25; sun.color.set(n ? 0x9a8aa0 : 0xffc890);
      hemi.intensity = n ? 0.1 : 0.85; hemi.color.set(n ? 0x2a1e16 : 0xc09468); hemi.groundColor.set(n ? 0x6a3c18 : 0x302418);
      planetM.emissiveIntensity = n ? 1.6 : 0; hazeU.uNight.value = n ? 1 : 0;
      fogU.uNight.value = n ? 1 : 0;
      fogU.uAmb.value.set(...(n ? [0.005, 0.0035, 0.0025] : [0.21, 0.12, 0.055]));
      fogU.uGlow.value.set(...(n ? [0.085, 0.042, 0.014] : [0, 0, 0]));
      fogU.uSunCol.value.set(...(n ? [0, 0, 0] : [0.8, 0.5, 0.25]));
      fogU.uSkyH.value.set(...(n ? [0.008, 0.0055, 0.004] : [0.26, 0.15, 0.07]));
      fogU.uSkyZ.value.set(...(n ? [0.003, 0.0022, 0.002] : [0.13, 0.075, 0.035]));
      stars.material.opacity = 1;
      btns.day.classList.toggle("on", !n); btns.night.classList.toggle("on", n);
      const bm = city.userData.beacons.material; bm.color.set(n ? 0xff3a24 : 0x8a3020); bm.size = n ? 2.5 : 2;
    }
    function setView(v) {
      V.view = v; for (const k of ["orbit", "km", "street"]) btns[k].classList.toggle("on", k === v);
      city.visible = v !== "orbit"; orbit.visible = v === "orbit";
      cam.near = v === "street" ? 0.25 : v === "km" ? 2 : 200; cam.far = v === "orbit" ? 300000 : 60000; cam.updateProjectionMatrix();
    }
    const btns = {};
    const btn = (k, label, f) => { const b = document.createElement("button"); b.textContent = label; b.onclick = f; ctl.appendChild(b); btns[k] = b; return b; };
    btn("orbit", "ORBIT", () => setView("orbit")); btn("km", "1 KM", () => setView("km")); btn("street", "STREET", () => setView("street"));
    const gap = document.createElement("span"); gap.style.width = "12px"; ctl.appendChild(gap);
    btn("day", "DAY", () => setNight(false)); btn("night", "NIGHT", () => setNight(true));
    HB.drag(canvas, (dx, dy) => {
      const s = V[V.view];
      if (V.view === "street") { s.yaw -= dx * 0.004; s.pitch = clamp(s.pitch + dy * 0.003, -0.5, 1.2); }
      else { s.yaw -= dx * 0.005; s.pitch = clamp(s.pitch + dy * 0.004, V.view === "km" ? 0.18 : -1.2, V.view === "km" ? 1.25 : 1.4); }
    }, f => { const s = V[V.view]; if (V.view === "street") cam.fov = clamp(cam.fov * f, 25, 80), cam.updateProjectionMatrix(); else s.dist = clamp(s.dist * f, V.view === "km" ? 0.45 : 1.6, V.view === "km" ? 2.2 : 8); });

    function placeCam() {
      if (V.view === "street") { const s = V.street; cam.position.set(STREET0[0], 1.7, STREET0[1]);
        cam.lookAt(cam.position.x + Math.sin(s.yaw) * Math.cos(s.pitch), 1.7 + Math.sin(s.pitch), cam.position.z + Math.cos(s.yaw) * Math.cos(s.pitch)); }
      else if (V.view === "km") { const s = V.km, D = 1000 * s.dist / Math.sin(s.pitch);
        const C = v3(110, 40, -60); cam.position.set(C.x + Math.sin(s.yaw) * Math.cos(s.pitch) * D, C.y + Math.sin(s.pitch) * D, C.z + Math.cos(s.yaw) * Math.cos(s.pitch) * D); cam.lookAt(C); }
      else { const s = V.orbit, D = PR * s.dist, C = v3(0, -PR, 0);
        cam.position.set(Math.sin(s.yaw) * Math.cos(s.pitch) * D, -PR + Math.sin(s.pitch) * D, Math.cos(s.yaw) * Math.cos(s.pitch) * D); cam.lookAt(C); }
    }
    function nearLamps() {
      const p = cam.position, l = lamps.map(L => [L, (L.x - p.x) ** 2 + (L.y - p.y) ** 2 + (L.z - p.z) ** 2]).sort((a, b) => a[1] - b[1]).slice(0, HB.MAXL).map(a => a[0]);
      HB.setLights(U, l); fogU.uLN.value = V.view === "orbit" ? 0 : U.uLN.value;
    }
    let W0 = 0, H0 = 0;
    function size() {
      const w = Math.max(2, Math.floor(canvas.clientWidth * R.getPixelRatio())), h = Math.max(2, Math.floor(canvas.clientHeight * R.getPixelRatio()));
      if (w === W0 && h === H0) return; W0 = w; H0 = h;
      R.setSize(canvas.clientWidth, canvas.clientHeight, false); cam.aspect = w / h; cam.updateProjectionMatrix();
      rt.dispose(); b1.dispose(); b2.dispose(); rt = mkRT(w, h, true); b1 = mkRT(w >> 2, h >> 2); b2 = mkRT(w >> 2, h >> 2);
    }
    let running = false, t0 = performance.now();
    function draw(now) {
      size(); placeCam(); nearLamps();
      const t = (now - t0) / 1000, orb = V.view === "orbit";
      // the sun: by day high in the haze; at night behind the planet, so its night side faces you
      const sd = V.night ? v3(-0.2, -0.6, -0.78).normalize() : SUN_DAY;
      if (orb) { const toCam = cam.position.clone().sub(v3(0, -PR, 0)).normalize(); const side = v3(0, 1, 0).cross(toCam).normalize();
        sd.copy(V.night ? toCam.clone().multiplyScalar(-0.85).addScaledVector(side, 0.55) : toCam.clone().multiplyScalar(0.55).addScaledVector(side, 0.6).add(v3(0, 0.3, 0))).normalize(); }
      sun.position.copy(sd).multiplyScalar(orb ? PR * 4 : 4000); sun.target.position.set(0, orb ? -PR : 0, 0);
      sun.intensity = V.night ? (orb ? 1.4 : 0.04) : (orb ? 1.6 : 1.25); if (orb) sun.color.set(0xfff0d8); else sun.color.set(V.night ? 0x9a8aa0 : 0xffc890);
      hemi.intensity = orb ? 0.02 : (V.night ? 0.1 : 0.85);
      hazeU.uSun.value.copy(sd); hazeU.uCamP.value.copy(cam.position);
      R.setRenderTarget(rt); R.render(scene, cam);
      brightM.uniforms.tCol.value = rt.texture; brightM.uniforms.uTx.value.set(1 / W0, 1 / H0); pass(brightM, b1);
      for (const s of [1, 2.5]) {
        blurM.uniforms.tSrc.value = b1.texture; blurM.uniforms.uDir.value.set(s / b1.width, 0); pass(blurM, b2);
        blurM.uniforms.tSrc.value = b2.texture; blurM.uniforms.uDir.value.set(0, s / b1.height); pass(blurM, b1);
      }
      cam.updateMatrixWorld();
      Object.assign(fogU.tCol, { value: rt.texture }); fogU.tDep.value = rt.depthTexture; fogU.tBloom.value = b1.texture;
      fogU.uInvProj.value.copy(cam.projectionMatrixInverse); fogU.uCamW.value.copy(cam.matrixWorld); fogU.uCam.value.copy(cam.position);
      fogU.uSpace.value = orb ? 1 : 0; fogU.uTime.value = t; fogU.uSunDir.value.copy(sd);
      fogU.uBloom.value = orb ? 0.35 : (V.night ? 0.9 : 0.25); fogU.uExpo.value = 1.0;
      fogU.uMaxD.value = V.view === "street" ? 9000 : 40000;
      pass(fogM, null);
    }
    function loop(now) { if (!running) return; draw(now); requestAnimationFrame(loop); }
    setView("km"); setNight(true);
    const api = { start() { if (running) return; running = true; requestAnimationFrame(loop); }, stop() { running = false; }, setView, setNight, count: () => count, _V: V };
    window.metroView = api;
    return api;
  }
  window.METRO = { make };
})();
