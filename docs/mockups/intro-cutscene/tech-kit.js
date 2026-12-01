// tech-kit.js: the vortex of technology's models (`intro-cutscene` design, decision 12), each one
// the model its own mockup builds, copied here with only the code that builds it and that page's
// textures (copies in intro-cutscene/tech/<page>/, the same filenames as the originals):
//   land-transport.html (M38): the early car and the steam train (its tank engine and coach);
//     pixel textures painted in code, as that page paints them;
//   drydock.html: the three-master, from its hex-cell ship builder;
//   hangar.html: the airship (Albatross) and the aeroplanes (Sharky, Dart) from its grid builders;
//   industry.html: the coal plant and the fission plant (its power ladder) and the oil refinery;
//   ship-tiers.html: the rocket (First orbit), a fusion ship of its own parts, the antimatter lander;
//   stations.html: the Meridian Exchange trade ring.
// Each page's lamps, animation, UI and flight code are left out. Every builder sits in its own
// closure so nothing leaks but window.TECH.
//   TECH.ERAS: the eras in the roadmap's order, each with its model ids;
//   TECH.make(id): a THREE.Group, centred on x and z, its base at y = 0, its largest dimension 1;
//   TECH.base: where the PNGs are served from, relative to the page.
"use strict";
(function () {
  const TECH = { base: "intro-cutscene/tech/" };
  const TLOAD = new THREE.TextureLoader(), TCACHE = {};
  // a page's PNG: nearest, no mipmaps, sRGB, repeating
  function png(path, rx = 1, ry = rx) {
    const k = path + "@" + rx + "x" + ry; if (TCACHE[k]) return TCACHE[k];
    const t = TLOAD.load(TECH.base + path);
    t.encoding = THREE.sRGBEncoding; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false;
    t.wrapS = t.wrapT = THREE.RepeatWrapping; t.repeat.set(rx, ry);
    return (TCACHE[k] = t);
  }
  const std = o => new THREE.MeshStandardMaterial(Object.assign({ roughness: 0.9, metalness: 0 }, o));

  // =============================================================================================
  // land-transport.html (M38): the early car and the steam train
  // =============================================================================================
  const LT = (function () {
    const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
    function rng(seed) { let s = (seed >>> 0) || 1; return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; }; }
    function hex2rgb(h) { return [(h >> 16) & 255, (h >> 8) & 255, h & 255]; }
    function paint(w, h, fn, seed) {
      const cv = document.createElement("canvas"); cv.width = w; cv.height = h;
      const g = cv.getContext("2d"), img = g.createImageData(w, h), rnd = rng(seed);
      const px = (x, y, col, f = 1, a = 255) => {
        x = ((x % w) + w) % w; y = ((y % h) + h) % h; const i = (y * w + x) * 4;
        img.data[i] = clamp(col[0] * f, 0, 255); img.data[i + 1] = clamp(col[1] * f, 0, 255); img.data[i + 2] = clamp(col[2] * f, 0, 255); img.data[i + 3] = a;
      };
      fn(px, rnd, w, h);
      g.putImageData(img, 0, 0); return cv;
    }
    const fill = (px, rnd, w, h, col, v) => { for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px(x, y, col, 1 + (rnd() - 0.5) * v); };
    const solid = (hexc, v = 0.08) => (px, rnd, w, h) => fill(px, rnd, w, h, hex2rgb(hexc), v);
    function wheelCap(rim, spoke, hub, nSpokes, open) {
      return (px, rnd, w, h) => {
        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
          const dx = x + 0.5 - w / 2, dy = y + 0.5 - h / 2, d = Math.hypot(dx, dy), a = Math.atan2(dy, dx);
          const sp = Math.abs(((a / (2 * Math.PI) * nSpokes) % 1 + 1) % 1 - 0.5) * 2 * Math.PI * d / nSpokes;
          if (d >= 12.5) px(x, y, hex2rgb(rim), 0.92 + rnd() * 0.12);
          else if (d < 4) px(x, y, hex2rgb(hub), d < 2 ? 0.8 : 1);
          else if (sp > Math.PI * d / nSpokes - 1.1) px(x, y, hex2rgb(spoke), 0.95 + rnd() * 0.1);
          else if (open) px(x, y, [0, 0, 0], 1, 0);
          else px(x, y, hex2rgb(spoke), 0.62);
        }
      };
    }
    // the page's whole table, in its order: a texture's seed is its place in it
    const PAINT = {
      grass(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x5f7f3b), 0.16); for (let i = 0; i < 90; i++) { const x = rnd() * w | 0, y = rnd() * h | 0; px(x, y, hex2rgb(0x7b9b47)); px(x, y + 1, hex2rgb(0x6c8c40)); } for (let i = 0; i < 30; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x4a672e)); },
      dirt(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x7a5b3c), 0.18); for (let i = 0; i < 26; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x9a8468)); },
      scree(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x6a6458), 0.1); for (let i = 0; i < 70; i++) { const x = rnd() * w | 0, y = rnd() * h | 0, c = hex2rgb([0x857d6e, 0x5a544a, 0x777061][rnd() * 3 | 0]); px(x, y, c); px(x + 1, y, c, 0.9); } },
      roaddirt(px, rnd, w, h) {
        fill(px, rnd, w, h, hex2rgb(0x8a6a48), 0.1);
        for (let i = 0; i < 40; i++) { const x = rnd() * w | 0, y = rnd() * h | 0; px(x, y, hex2rgb(0x9c7c56)); px(x + 1, y, hex2rgb(0x9c7c56)); }
        for (let i = 0; i < 14; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(rnd() < 0.5 ? 0x6e5236 : 0xa89272));
      },
      gravel(px, rnd, w, h) {
        fill(px, rnd, w, h, hex2rgb(0x544d43), 0.08);
        for (let i = 0; i < 130; i++) { const x = rnd() * w | 0, y = rnd() * h | 0, col = hex2rgb([0x7d7568, 0x8a8170, 0x6c645a, 0x958a78, 0x75695a][rnd() * 5 | 0]); px(x, y, col, 1.08); px(x + 1, y, col, 1.0); if (rnd() < 0.5) px(x, y + 1, col, 0.86); }
      },
      ballast(px, rnd, w, h) {
        fill(px, rnd, w, h, hex2rgb(0x4a4640), 0.08);
        for (let i = 0; i < 150; i++) { const x = rnd() * w | 0, y = rnd() * h | 0, col = hex2rgb([0x77736a, 0x86807a, 0x625e57, 0x908a80][rnd() * 4 | 0]); px(x, y, col, 1.06); px(x + 1, y, col, 0.95); px(x, y + 1, col, 0.85); }
      },
      plank(px, rnd, w, h) { for (let b = 0; b < 5; b++) { const y0 = Math.round(b * 6.4), f = 0.85 + rnd() * 0.25, cut = rnd() * w | 0; for (let y = y0; y < y0 + 6; y++) for (let x = 0; x < w; x++) { const edge = y === y0 || x === cut; px(x, y, hex2rgb(0x8a6239), edge ? 0.55 : f * (1 + 0.1 * Math.sin((x + b * 7) * 0.9 + y) + (rnd() - 0.5) * 0.08)); } } },
      timber(px, rnd, w, h) { for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px(x, y, hex2rgb(0x5a3a22), 1 + 0.12 * Math.sin(x * 1.3 + Math.sin(y * 0.4) * 2) + (rnd() - 0.5) * 0.1); },
      sleeper(px, rnd, w, h) { for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px(x, y, hex2rgb(0x4a3526), 1 + 0.1 * Math.sin(x * 0.9 + Math.sin(y * 0.7)) + (rnd() - 0.5) * 0.12); },
      boards(px, rnd, w, h) { for (let row = 0; row < 6; row++) { const y0 = Math.round(row * 32 / 6), y1 = Math.round((row + 1) * 32 / 6), cut = rnd() * w | 0, f = 0.85 + rnd() * 0.25; for (let y = y0; y < y1; y++) for (let x = 0; x < w; x++) px(x, y, hex2rgb(0x7b5a39), y === y1 - 1 ? 0.5 : y === y0 ? 1.15 : x === cut ? 0.6 : f * (1 + 0.08 * Math.sin(x * 0.7 + row * 3) + (rnd() - 0.5) * 0.08)); } },
      iron(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x3f3f44), 0.2); },
      rail(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x5a5048), 0.15); for (let x = 0; x < w; x++) { px(x, 0, hex2rgb(0x9a958e)); px(x, 16, hex2rgb(0x9a958e)); } },
      fieldstone(px, rnd, w, h) {
        fill(px, rnd, w, h, hex2rgb(0x57534b), 0.08);
        const cols = [0x8b857a, 0x7a7267, 0x9a9385, 0x857a6c];
        for (let i = 0; i < 16; i++) { const bx = rnd() * w, by = rnd() * h, rx = 3 + rnd() * 4, ry = 2 + rnd() * 3, col = hex2rgb(cols[rnd() * 4 | 0]); for (let y = -7; y <= 7; y++) for (let x = -8; x <= 8; x++) { const q = (x / rx) ** 2 + (y / ry) ** 2; if (q < 1) px((bx + x) | 0, (by + y) | 0, col, (y < 0 ? 1.08 : 0.95) * (1 + (rnd() - 0.5) * 0.08)); } }
      },
      flag(px, rnd, w, h) {
        fill(px, rnd, w, h, hex2rgb(0x6d665a), 0.08);
        for (const [y0, hh] of [[0, 12], [12, 10], [22, 10]]) { let x = (rnd() * 8) | 0; while (x < w + 8) { const ww = 9 + (rnd() * 8 | 0), f = 0.9 + rnd() * 0.2; for (let y = y0 + 1; y < y0 + hh; y++) for (let xx = x + 1; xx < x + ww; xx++) px(xx, y, hex2rgb(0xa89f8b), f * (1 + (rnd() - 0.5) * 0.08)); x += ww; } }
      },
      shingle(px, rnd, w, h) { for (let row = 0; row < 4; row++) { const off = (row % 2) * 4; for (let y = row * 8; y < row * 8 + 8; y++) for (let x = 0; x < w; x++) { const j = (x + off) % 8 === 0 || y === row * 8 + 7; px(x, y, hex2rgb(0x6e4b31), j ? 0.55 : (0.9 + 0.1 * Math.sin(x * 2.1 + row)) * (1 + (rnd() - 0.5) * 0.12)); } } },
      leaves(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x3f6a2c), 0.25); for (let i = 0; i < 60; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x5d8a3a)); },
      bark(px, rnd, w, h) { for (let x = 0; x < w; x++) { const f = 0.8 + rnd() * 0.35; for (let y = 0; y < h; y++) px(x, y, hex2rgb(0x5a4330), f * (1 + (rnd() - 0.5) * 0.15)); } },
      coat(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x7a4a2c), 0.08); for (let i = 0; i < 50; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x8c5834)); for (let i = 0; i < 20; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x64391f)); },
      coatgrey(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x8f8a80), 0.08); for (let i = 0; i < 60; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x6e6a62)); },
      coatdun(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0xa58658), 0.08); for (let i = 0; i < 50; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x8e7148)); },
      mane(px, rnd, w, h) { for (let x = 0; x < w; x++) { const f = 0.8 + rnd() * 0.3; for (let y = 0; y < h; y++) px(x, y, hex2rgb(0x2e2119), f); } },
      hoof: solid(0x2b2520), leather: solid(0x5c3b24, 0.12), cloth: solid(0x9a9078, 0.08),
      skin: solid(0xc99a74, 0.05), hair: solid(0x3b2a1e, 0.1),
      canvas(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0xcfc3a3), 0.06); for (let y = 0; y < h; y += 4) for (let x = 0; x < w; x++) px(x, y, hex2rgb(0xb9ad8e)); },
      sack(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0xa88f63), 0.1); for (let i = 0; i < 40; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x8e774f)); },
      crate(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x8f6d44), 0.1); for (let x = 0; x < w; x++) for (let y = 0; y < h; y++) if (x < 3 || x > 28 || y < 3 || y > 28 || Math.abs(x - y) < 2) px(x, y, hex2rgb(0x6c4e2e), 1); },
      barrel(px, rnd, w, h) { for (let x = 0; x < w; x++) { const f = 0.85 + ((x / 4 | 0) % 2) * 0.12; for (let y = 0; y < h; y++) { const hoop = (y > 4 && y < 7) || (y > 24 && y < 27); px(x, y, hoop ? hex2rgb(0x3b3b3e) : hex2rgb(0x8c5f35), hoop ? 1 : f * (x % 4 === 0 ? 0.7 : 1)); } } },
      coal(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x26252a), 0.3); for (let i = 0; i < 40; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x4a4a52)); },
      green(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x3e5a3a), 0.06); for (let i = 0; i < 12; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x4e6a48)); },
      maroon(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x6e3428), 0.06); for (let i = 0; i < 12; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x80422f)); },
      oxide(px, rnd, w, h) { fill(px, rnd, w, h, hex2rgb(0x8a4a2e), 0.07); for (let i = 0; i < 14; i++) px(rnd() * w | 0, rnd() * h | 0, hex2rgb(0x6e3a24)); },
      black: solid(0x2a2a2c, 0.1), brass: solid(0xa8843e, 0.1), rubber: solid(0x262422, 0.12), red: solid(0x8a3226, 0.06),
      glass: solid(0x1d2a33, 0.05), roof: solid(0x55575a, 0.08), cream: solid(0xd8ccae, 0.05),
      wheel: wheelCap(0x5a3a22, 0x7a5232, 0x3f3f44, 12, true),
      wheelcar: wheelCap(0x262422, 0x8a5e34, 0xa8843e, 10, true),
      disc: wheelCap(0x262422, 0x3f4a44, 0x2a2a2c, 6, false),
      trainwheel: wheelCap(0x3f3f44, 0x8a3226, 0x2a2a2c, 10, false),
    };
    const TEX = {};
    function texture(name) {
      if (TEX[name]) return TEX[name];
      const t = new THREE.CanvasTexture(paint(32, 32, PAINT[name], 1 + Object.keys(PAINT).indexOf(name) * 977));
      t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = THREE.NearestFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.anisotropy = 4;
      return (TEX[name] = t);
    }
    // the page's material, less its lamp patch (the cutscene lights it) and its flat shading
    const MATS = {};
    function M(name, tint, opts) {
      const key = name + "|" + (tint || 0) + "|" + JSON.stringify(opts || {});
      if (MATS[key]) return MATS[key];
      const o = Object.assign({ map: texture(name), roughness: 1, metalness: 0 }, opts || {});
      if (tint) o.color = new THREE.Color(tint);
      const m = new THREE.MeshStandardMaterial(o);
      if (/wheel/.test(name)) m.alphaTest = 0.5;
      return (MATS[key] = m);
    }
    // a lamp's glass, lit (the lamp itself, not the world it lights)
    const glassMat = new THREE.MeshBasicMaterial({ color: 0xffd28a });
    const redGlass = new THREE.MeshBasicMaterial({ color: 0x401010 });
    function boxGeo(w, h, d) {
      const g = new THREE.BoxGeometry(w, h, d), uv = g.attributes.uv;
      const sz = [[d, h], [d, h], [w, d], [w, d], [w, h], [w, h]];
      for (let f = 0; f < 6; f++) for (let k = 0; k < 4; k++) { const i = f * 4 + k; uv.setXY(i, uv.getX(i) * sz[f][0] / 2, uv.getY(i) * sz[f][1] / 2); }
      return g;
    }
    function mesh(par, geo, mat) { const m = new THREE.Mesh(geo, typeof mat === "string" ? M(mat) : mat); m.castShadow = m.receiveShadow = true; par.add(m); return m; }
    function bx(par, mat, w, h, d, x, y, z, rx = 0, ry = 0, rz = 0) { const m = mesh(par, boxGeo(w, h, d), mat); m.position.set(x, y, z); m.rotation.set(rx, ry, rz); return m; }
    function cyl(par, mat, r, h, x, y, z, n = 8, r2) { const g = new THREE.CylinderGeometry(r2 === undefined ? r : r2, r, h, n, 1); g.translate(0, h / 2, 0); const m = mesh(par, g, mat); m.position.set(x, y, z); return m; }
    function cylX(par, mat, r, len, x, y, z, n = 10) { const g = new THREE.CylinderGeometry(r, r, len, n, 1); g.rotateZ(Math.PI / 2); const m = mesh(par, g, mat); m.position.set(x, y, z); return m; }
    function wheel(par, r, wdt, cap, tyre, x, y, z) {
      const g = new THREE.CylinderGeometry(r, r, wdt, 14, 1); g.rotateX(Math.PI / 2);
      const m = new THREE.Mesh(g, [M(tyre), M(cap), M(cap)]); m.castShadow = m.receiveShadow = true;
      m.position.set(x, y, z); par.add(m); m.userData.r = r; return m;
    }
    // carVehicle, less its driver (M5's townsperson) and its lamp specs
    function car() {
      const g = new THREE.Group(), body = "green";
      for (const x of [-1.2, 1.2]) for (const z of [-0.68, 0.68]) wheel(g, 0.38, 0.12, "wheelcar", "rubber", x, 0.38, z);
      bx(g, "black", 3.3, 0.14, 0.9, 0, 0.5, 0);
      bx(g, body, 0.9, 0.5, 0.74, 1.22, 0.84, 0); bx(g, "brass", 0.08, 0.6, 0.72, 1.7, 0.86, 0);
      bx(g, body, 0.18, 0.62, 1.28, 0.7, 0.92, 0);
      bx(g, body, 1.95, 0.58, 1.28, -0.4, 0.88, 0);
      bx(g, "leather", 0.5, 0.18, 1.1, 0.25, 1.1, 0); bx(g, "leather", 0.12, 0.45, 1.1, 0.0, 1.35, 0);
      bx(g, "leather", 0.6, 0.18, 1.1, -0.85, 1.1, 0); bx(g, "leather", 0.12, 0.5, 1.1, -1.18, 1.38, 0);
      bx(g, "brass", 0.04, 0.5, 1.1, 0.68, 1.45, 0);
      for (const [x, z] of [[0.62, 0.6], [0.62, -0.6], [-1.3, 0.6], [-1.3, -0.6]]) bx(g, "black", 0.04, 0.72, 0.04, x, 1.55, z);
      bx(g, "canvas", 2.05, 0.05, 1.3, -0.34, 1.92, 0); bx(g, "black", 2.05, 0.04, 1.32, -0.34, 1.89, 0);
      for (const x of [-1.2, 1.2]) for (const z of [-0.7, 0.7]) bx(g, "black", 0.86, 0.04, 0.26, x, 0.83, z, 0, 0, x > 0 ? -0.15 : 0.15);
      for (const z of [-0.74, 0.74]) bx(g, "black", 1.5, 0.04, 0.22, 0, 0.45, z);
      wheel(g, 0.38, 0.12, "wheelcar", "rubber", -1.78, 0.9, 0).rotation.y = Math.PI / 2;
      for (const z of [-0.45, 0.45]) { cylX(g, "brass", 0.11, 0.2, 1.62, 1.12, z, 8); const gl = new THREE.Mesh(new THREE.BoxGeometry(0.02, 0.16, 0.16), glassMat); gl.position.set(1.73, 1.12, z); g.add(gl); }
      const tl = new THREE.Mesh(new THREE.BoxGeometry(0.04, 0.08, 0.08), redGlass); tl.position.set(-1.72, 0.95, 0.5); g.add(tl);
      return g;
    }
    // locoCar and coachCar, coupled as trainVehicle couples them; the engine's driver left out
    function locoCar() {
      const g = new THREE.Group();
      for (const x of [-1.1, 0, 1.1]) for (const z of [-0.5, 0.5]) wheel(g, 0.42, 0.1, "trainwheel", "iron", x, 0.42, z);
      for (const z of [-0.57, 0.57]) bx(g, "iron", 2.3, 0.06, 0.04, 0, 0.42, z);
      bx(g, "black", 4.8, 0.3, 1.5, 0, 0.75, 0);
      for (const x of [-2.5, 2.5]) { bx(g, "red", 0.12, 0.35, 1.7, x, 0.78, 0); for (const z of [-0.55, 0.55]) cylX(g, "iron", 0.08, 0.2, x + Math.sign(x) * 0.15, 0.78, z, 6); }
      cylX(g, "green", 0.58, 2.6, 0.75, 1.5, 0, 12);
      cylX(g, "black", 0.62, 0.55, 2.2, 1.5, 0, 12);
      cyl(g, "black", 0.15, 0.85, 2.2, 1.95, 0, 8, 0.2);
      cyl(g, "brass", 0.22, 0.45, 0.85, 1.95, 0, 8, 0.16);
      for (const z of [-0.64, 0.64]) bx(g, "green", 2.1, 0.85, 0.36, 0.55, 1.33, z);
      bx(g, "green", 1.45, 1.6, 1.6, -1.55, 1.7, 0);
      for (const z of [-0.81, 0.81]) bx(g, "glass", 0.5, 0.5, 0.02, -1.35, 2.1, z);
      bx(g, "glass", 0.02, 0.4, 0.5, -0.82, 2.15, 0.4); bx(g, "glass", 0.02, 0.4, 0.5, -0.82, 2.15, -0.4);
      bx(g, "roof", 1.65, 0.08, 1.8, -1.55, 2.54, 0);
      bx(g, "coal", 0.5, 0.6, 1.2, -2.25, 1.2, 0);
      const lb = new THREE.Group(); lb.position.set(2.5, 1.55, 0); g.add(lb); bx(lb, "black", 0.18, 0.3, 0.3, 0, 0, 0);
      const gl = new THREE.Mesh(new THREE.BoxGeometry(0.02, 0.18, 0.18), glassMat); gl.position.set(0.1, 0, 0); lb.add(gl);
      return { g, half: 2.55 };
    }
    function coachCar() {
      const g = new THREE.Group();
      for (const x of [-1.5, 1.5]) { for (const dx of [-0.45, 0.45]) for (const z of [-0.5, 0.5]) wheel(g, 0.3, 0.08, "trainwheel", "iron", x + dx, 0.3, z); bx(g, "black", 1.3, 0.2, 1.2, x, 0.42, 0); }
      bx(g, "black", 4.5, 0.2, 1.5, 0, 0.6, 0);
      bx(g, "maroon", 4.4, 1.55, 1.78, 0, 1.47, 0);
      bx(g, "cream", 4.42, 0.1, 1.8, 0, 1.72, 0);
      const rf = new THREE.CylinderGeometry(1.0, 1.0, 4.5, 12, 1, false, 0, Math.PI); rf.rotateZ(Math.PI / 2); rf.scale(1, 0.3, 0.95);
      const rm = mesh(g, rf, M("roof")); rm.position.set(0, 2.24, 0);
      for (const z of [-0.9, 0.9]) for (let k = 0; k < 4; k++) bx(g, "glass", 0.7, 0.5, 0.02, -1.5 + k, 1.75, z);
      for (const x of [-2.27, 2.27]) for (const z of [-0.55, 0.55]) cylX(g, "iron", 0.07, 0.15, x, 0.62, z, 6);
      return { g, half: 2.3 };
    }
    function train() {
      const cars = [locoCar(), coachCar()], g = new THREE.Group();
      let x = 0; cars.forEach((c, k) => { if (k) x -= cars[k - 1].half + 0.35 + c.half; c.g.position.x = x; g.add(c.g); });
      return g;
    }
    return { car, train };
  })();

  // =============================================================================================
  // hangar.html: aircraft and airships from the builder's grid
  // =============================================================================================
  const HG = (function () {
    const G1 = 25, RHO = 1.225, CLMAX = 1.8, WING_M2 = 3, RUNWAY_STALL = 32, COLS = 13, ROWS = 11, MID = 5;
    const MOD = {
      C: { kg: 110, seats: 1 }, F: { kg: 26 }, P: { kg: 125, power: 420, eta: 0.8, sfc: 0.25 }, J: { kg: 130, power: 420, eta: 0.85, sfc: 0.38 },
      W: { kg: 16, wing: WING_M2 }, H: { kg: 8, tail: 1 }, V: { kg: 7 }, R: { kg: 150, power: 450, rotorR: 4.5, eta: 0.45, sfc: 0.32 },
      T: { kg: 14 }, N: { kg: 75, power: 270, rotorR: 2.0, eta: 0.75, sfc: 0.3 }, G: { kg: 12, gear: 1 }, O: { kg: 22, float: 1 },
      E: { kg: 12, fuel: 40 }, K: { kg: 20, hold: 120 }, U: { kg: 25 },
    };
    const CORE = new Set(["C", "F", "P", "J", "R", "V", "T"]), FILL = new Set(["G", "O", "E", "K", "U"]), SLAB = new Set(["W", "H"]);
    const PRESETS = {
      sharky: { livery: { base: "teal", trim: "sunny", shark: true, num: "106", roundel: "dot" }, paint: [[4, 5, "red"]], rows: [
        ".............", "......WWW....", "......WWW....", "....H.WGW....", "....H.FFFFF..", "....VFFCEFFP.",
        "....H.FFFFF..", "....H.WGW....", "......WWW....", "......WWW....", "............."] },
      dart: { livery: { base: "red", trim: "white", shark: true, num: "88", roundel: "sun" }, rows: [
        ".............", "....WW.......", "....WWW......", "...HWWWG.....", "...H.FFFFF...", "..JVFFEECFF..",
        "...H.FFFFF...", "...HWWWG.....", "....WWW......", "....WW.......", "............."] },
    };
    const cellsOf = rows => { const out = []; rows.forEach((r, y) => [...r].forEach((c, x) => { if (c !== ".") out.push({ c, x, y }); })); return out; };
    function hosts(rows) {
      const at = (x, y) => (rows[y] || "")[x] || ".", out = {};
      for (const k of cellsOf(rows)) {
        if (CORE.has(k.c)) { out[k.x + "," + k.y] = "body"; continue; }
        if (SLAB.has(k.c) || k.c === "N") { out[k.x + "," + k.y] = "wing"; continue; }
        const dir = Math.sign(k.y - MID);
        const under = k.c === "O";
        let wing = false;
        if (dir) for (let y = k.y + dir; y >= 0 && y < ROWS; y += dir) { const c = at(k.x, y); if (c === "W" || c === "N") { wing = true; break; } if (c === ".") break; }
        if (wing) { out[k.x + "," + k.y] = "wing"; continue; }
        if (under) { out[k.x + "," + k.y] = wing ? "wing" : "under"; continue; }
        let body = k.y === MID;
        if (!body && dir) for (let y = k.y - dir; y !== MID - dir; y -= dir) { const c = at(k.x, y); if (c === ".") break; if (CORE.has(c) || (y === MID && FILL.has(c))) { body = true; break; } }
        if (!body) body = [[1, 0], [-1, 0]].some(([dx]) => CORE.has(at(k.x + dx, k.y)));
        if (body) { out[k.x + "," + k.y] = "body"; continue; }
        out[k.x + "," + k.y] = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => SLAB.has(at(k.x + dx, k.y + dy))) ? "wing" : "free";
      }
      return out;
    }
    function bodyCols(rows) {
      const h = hosts(rows), cols = {};
      for (const k of cellsOf(rows)) if (h[k.x + "," + k.y] === "body") { const c = cols[k.x] || (cols[k.x] = { min: 99, max: -1 }); c.min = Math.min(c.min, k.y); c.max = Math.max(c.max, k.y); }
      for (const c of Object.values(cols)) { c.n = c.max - c.min + 1; c.w = c.n * 0.95; c.h = 0.55 + 0.45 * Math.min(c.n, 3); c.z = (c.min + c.max + 1) / 2 - MID - 0.5; }
      return cols;
    }
    const thrustOf = d => (2 * RHO * Math.PI * d.rotorR * d.rotorR) ** (1 / 3) * (d.power * 1000) ** (2 / 3) * 0.8;
    // stats, as far as the builder reads it: wing area, floats, rotor thrust
    function stats(rows) {
      const cells = cellsOf(rows), s = { cells: cells.length };
      if (!cells.length) return s;
      const sum = f => cells.reduce((a, k) => a + (MOD[k.c][f] || 0), 0);
      s.S = sum("wing"); s.floats = sum("float"); s.gear = sum("gear");
      const rot = cells.filter(k => MOD[k.c].rotorR);
      s.thrust = rot.reduce((a, k) => a + thrustOf(MOD[k.c]), 0);
      return s;
    }
    function surfaces(rows) {
      const cells = cellsOf(rows), ail = [];
      for (const side of [-1, 1]) {
        const ys = [...new Set(cells.filter(k => k.c === "W" && Math.sign(k.y - MID) === side).map(k => k.y))].sort((a, b) => side * (b - a));
        for (const y of ys.slice(0, 2)) { const row = cells.filter(k => k.c === "W" && k.y === y); const tr = row.reduce((a, k) => k.x < a.x ? k : a); ail.push({ x: tr.x, y, side }); }
      }
      return { ail, elev: cells.filter(k => k.c === "H"), rud: cells.filter(k => k.c === "V") };
    }
    const surfaceAt = rows => { const s = surfaces(rows), m = {}; s.ail.forEach(k => m[k.x + "," + k.y] = "A"); s.elev.forEach(k => m[k.x + "," + k.y] = "E"); s.rud.forEach(k => m[k.x + "," + k.y] = "R"); return m; };
    const craftKind = s => s.S === 0 && s.thrust > 0 ? "heli" : (s.thrust > 0 ? "vtol" : "plane");
    const TRIM_PARTS = new Set(["P", "V", "T", "H", "O"]);
    function slotOf(rows, x, y) { const c = (rows[y] || "")[x]; if (TRIM_PARTS.has(c)) return "trim"; if (c === "W" && ((rows[y + Math.sign(y - MID)] || "")[x] || ".") === ".") return "trim"; return "base"; }
    const pieceColour = (rows, paint, liv, x, y) => (paint && paint[y] && paint[y][x]) || liv[slotOf(rows, x, y)];
    const blankPaint = () => Array.from({ length: ROWS }, () => new Array(COLS).fill(null));
    const presetPaint = p => { const a = blankPaint(); (p.paint || []).forEach(([x, y, c]) => a[y][x] = c); return a; };
    // ---- airships
    const A_COLS = 18, A_MID = 3, AC = 2;
    const RHO_GAS = { helium: 0.17, hydrogen: 0.09 }, SCALE_H = 3300, GAS_FILL = 0.7;
    const AMOD = { Y: { kg: 5, env: true }, C: { kg: 110, env: true, under: true }, E: { kg: 40, power: 30 }, F: { kg: 8 }, B: { kg: 5, water: 40, env: true, under: true }, M: { kg: 6 } };
    const A_TRIM = new Set(["F", "M"]);
    const aSlot = (rows, x, y) => A_TRIM.has((rows[y] || "")[x]) ? "trim" : "base";
    const aColour = (rows, paint, liv, x, y) => (paint && paint[y] && paint[y][x]) || liv[aSlot(rows, x, y)];
    const APRESETS = {
      albatross: { livery: { base: "white", trim: "blue", gas: "helium", num: "12" }, paint: [[7, 3, "blue"], [8, 3, "blue"], [9, 3, "blue"], [10, 3, "blue"], [11, 3, "blue"]], rows: [
        "......E.....E.....", ".F.YYYYYYYYYYYYY..", ".YYYYYYYYYYYYYYYY.", "FFYYYBBCCCCCBBYYYM", ".YYYYYYYYYYYYYYYY.", ".F.YYYYYYYYYYYYY..", "......E.....E....."] },
    };
    function aSections(rows) {
      const cols = {};
      cellsOf(rows).forEach(k => { if (!AMOD[k.c] || !AMOD[k.c].env) return; const c = cols[k.x] || (cols[k.x] = { min: 99, max: -1 }); c.min = Math.min(c.min, k.y); c.max = Math.max(c.max, k.y); });
      const xs = Object.keys(cols).map(Number).sort((a, b) => a - b);
      xs.forEach((x, i) => { const c = cols[x], end = i === 0 || i === xs.length - 1 ? 0.62 : i === 1 || i === xs.length - 2 ? 0.88 : 1; c.w = (c.max - c.min + 1) * AC * end; c.z = ((c.min + c.max + 1) / 2 - A_MID - 0.5) * AC; });
      return { cols, xs };
    }
    function airshipStats(rows) {
      const { cols, xs } = aSections(rows);
      return { wmax: xs.length ? Math.max(...xs.map(x => cols[x].w)) : 0 };
    }
    // ---- geometry and materials
    const OCT_K = 1 / Math.cos(Math.PI / 8);
    const OCT_SIDE = [2, 0, 1, 1, 1, 0, 2, 2];
    function octo(len, w0, h0, w1, h1, caps = [true, true], sided = false) {
      const P = [], U = [];
      const ring = (w, h) => Array.from({ length: 8 }, (_, k) => { const a = Math.PI / 8 + k * Math.PI / 4; return [h / 2 * OCT_K * Math.sin(a), w / 2 * OCT_K * Math.cos(a)]; });
      const r0 = ring(w0, h0), r1 = ring(w1, h1), acc = [0];
      for (let k = 0; k < 8; k++) { const a = r0[k], b = r0[(k + 1) % 8]; acc.push(acc[k] + Math.hypot(a[0] - b[0], a[1] - b[1])); }
      const tri = (a, b, c) => { P.push(...a.p, ...b.p, ...c.p); U.push(...a.u, ...b.u, ...c.u); };
      for (let k = 0; k < 8; k++) {
        const k2 = (k + 1) % 8;
        const A = { p: [0, r0[k][0], r0[k][1]], u: [0, acc[k]] }, B = { p: [0, r0[k2][0], r0[k2][1]], u: [0, acc[k + 1]] };
        const C = { p: [len, r1[k2][0], r1[k2][1]], u: [len, acc[k + 1]] }, D = { p: [len, r1[k][0], r1[k][1]], u: [len, acc[k]] };
        tri(A, D, C); tri(A, C, B);
      }
      for (const [end, r, x] of [[0, r0, 0], [1, r1, len]]) {
        if (!caps[end] || !r[0][1] && !r[0][0]) continue;
        const O = { p: [x, 0, 0], u: [0, 0] };
        for (let k = 0; k < 8; k++) { const k2 = (k + 1) % 8, a = { p: [x, r[k][0], r[k][1]], u: [r[k][1], r[k][0]] }, b = { p: [x, r[k2][0], r[k2][1]], u: [r[k2][1], r[k2][0]] }; if (end === 0) tri(O, a, b); else tri(O, b, a); }
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute(P, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(U, 2));
      if (sided) { for (let k = 0; k < 8; k++) g.addGroup(k * 6, 6, OCT_SIDE[k]); if (P.length / 3 > 48) g.addGroup(48, P.length / 3 - 48, 0); }
      g.computeVertexNormals();
      return g;
    }
    function boxM(w, h, d) { const g = new THREE.BoxGeometry(w, h, d), uv = g.attributes.uv, dims = [[d, h], [d, h], [w, d], [w, d], [w, h], [w, h]]; for (let f = 0; f < 6; f++) for (let i = 0; i < 4; i++) { const j = f * 4 + i; uv.setXY(j, uv.getX(j) * dims[f][0], uv.getY(j) * dims[f][1]); } return g; }
    const T = n => png("hangar/" + n + ".png");
    // the number decal, drawn from digits.png once it has loaded
    const DIGITS = new Image(), digitWait = []; let digitsOK = false;
    DIGITS.onload = () => { digitsOK = true; digitWait.splice(0).forEach(f => f()); };
    let digitsAsked = false;
    const DECALC = {};
    function numberTex(str) {
      if (DECALC["n" + str]) return DECALC["n" + str];
      if (!digitsAsked) { digitsAsked = true; DIGITS.src = TECH.base + "hangar/digits.png"; }
      const c = document.createElement("canvas"); c.width = Math.max(1, str.length) * 5; c.height = 7; const g = c.getContext("2d");
      const t = new THREE.CanvasTexture(c); t.encoding = THREE.sRGBEncoding; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false;
      const draw = () => { [...str].forEach((d, i) => g.drawImage(DIGITS, +d * 5, 0, 5, 7, i * 5, 0, 5, 7)); t.needsUpdate = true; };
      if (digitsOK) draw(); else digitWait.push(draw);
      return (DECALC["n" + str] = t);
    }
    function matSet(make) {
      const C = {};
      return {
        paint: n => C["p" + n] || (C["p" + n] = make({ map: T("paint-" + n), roughness: 0.7 })),
        glass: () => C.glass || (C.glass = make({ map: T("tex-canopy"), roughness: 0.25, metalness: 0.1, emissive: 0x2a5a7a, emissiveIntensity: 0.12 })),
        blade: () => C.blade || (C.blade = make({ map: T("tex-blade"), roughness: 0.8 })),
        tyre: () => C.tyre || (C.tyre = make({ map: T("tex-tyre"), roughness: 1 })),
        iron: () => C.iron || (C.iron = make({ map: T("iron"), roughness: 0.8 })),
        decal: (map, flip) => { const k = "d" + map.uuid + (flip ? "f" : ""); return C[k] || (C[k] = make({ map, alphaTest: 0.5, roughness: 0.7, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 })); },
      };
    }
    let MS = null; const mats = () => MS || (MS = matSet(o => std(o)));
    const planeUV = (w, h, flip) => { const g = new THREE.PlaneGeometry(w, h); if (flip) { const uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setX(i, 1 - uv.getX(i)); } return g; };
    // buildCraft, less its lamps and the builder's hinge marks
    function buildCraft(rows, liv, M, paint) {
      const g = new THREE.Group(), cells = cellsOf(rows);
      if (!cells.length) return g;
      const H = hosts(rows), BC = bodyCols(rows), s = stats(rows), at = (x, y) => (rows[y] || "")[x] || ".";
      const skids = cells.some(k => k.c === "R") && !s.S, floats = s.floats > 0;
      const hasN = cells.some(k => k.c === "N");
      const hMax = Math.max(1, ...Object.values(BC).map(c => c.h));
      const gearH = skids ? 0.6 : floats ? 1.45 : 1.1, yc = gearH + hMax / 2;
      const highWing = floats || hasN, wingY = highWing ? yc + hMax / 2 - 0.22 : yc - hMax / 2 + 0.4, WT = 0.34;
      const X = x => x - 6.5, Z = y => y - 5;
      const add = (geo, mat, x, y, z, rx = 0, ry = 0, rz = 0, parent = g) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.rotation.set(rx, ry, rz); m.castShadow = m.receiveShadow = true; parent.add(m); return m; };
      const trim = M.paint(liv.trim);
      const col = (x, y) => M.paint(pieceColour(rows, paint, liv, x, y)), own = (x, y) => paint && paint[y] && paint[y][x];
      const xs = Object.keys(BC).map(Number).sort((a, b) => a - b);
      const colC = x => cells.some(k => k.x === x && k.c === "C" && H[k.x + "," + k.y] === "body");
      const front = xs.length ? xs[xs.length - 1] : null, back = xs.length ? xs[0] : null;
      const glassNose = front != null && colC(front);
      const size = x => { const c = BC[x]; if (!c) return null; if (cells.some(k => k.x === x && k.c === "P") && BC[x - 1]) return { w: BC[x - 1].w * 0.85, h: BC[x - 1].h * 0.85, z: c.z }; return c; };
      for (const x of xs) {
        const c = size(x), p = size(x - 1), n = size(x + 1);
        const b = p ? { w: (p.w + c.w) / 2, h: (p.h + c.h) / 2 } : { w: c.w * 0.62, h: c.h * 0.62 };
        const f = n ? { w: (n.w + c.w) / 2, h: (n.h + c.h) / 2 } : { w: c.w * (glassNose && x === front ? 0.7 : 0.6), h: c.h * (glassNose && x === front ? 0.72 : 0.6) };
        const len = x === front && glassNose ? 1.35 : 1;
        const ys = cells.filter(k => k.x === x && H[k.x + "," + k.y] === "body").map(k => k.y).sort((a, b) => a - b);
        const mid = ys.includes(MID) ? MID : ys[ys.length >> 1];
        const mat = x === front && glassNose ? M.glass() : [col(x, mid), col(x, ys[0]), col(x, ys[ys.length - 1])];
        add(octo(len, b.w, b.h, f.w, f.h, [!p, !n], Array.isArray(mat)), mat, X(x), yc, c.z);
        Object.assign(BC[x], { bw: b.w, fw: f.w, bh: b.h, fh: f.h });
      }
      for (let i = 0; i < xs.length; i++) {
        const x = xs[i]; if (!colC(x) || (glassNose && x === front) || colC(x - 1)) continue;
        let e = x; while (colC(e + 1) && !(glassNose && e + 1 === front)) e++;
        const c = BC[x], cw = Math.min(1.6, c.w * 0.62), ch = 1.15, len = e - x + 1 + 1.4, y = yc + c.h / 2 + 0.2;
        add(octo(len * 0.55, cw * 0.55, ch * 0.5, cw, ch), M.glass(), X(x) - 0.8, y, c.z, 0, 0, 0);
        add(octo(len * 0.45, cw, ch, cw * 0.62, ch * 0.55), M.glass(), X(x) - 0.8 + len * 0.55, y, c.z);
      }
      const SA = craftKind(s) === "heli" ? {} : surfaceAt(rows);
      const flap = (k, y, t, cut) => {
        const hx = X(k.x) + cut, m = col(k.x, k.y);
        add(boxM(1 - cut, t, 1.0), m, hx + (1 - cut) / 2, y, Z(k.y));
        const pv = new THREE.Group(); pv.position.set(hx, y, Z(k.y)); g.add(pv);
        add(boxM(cut - 0.03, t * 0.72, 0.98), m, -(cut - 0.03) / 2 - 0.03, 0, 0, 0, 0, 0, pv);
      };
      for (const k of cells) {
        const host = H[k.x + "," + k.y], sa = SA[k.x + "," + k.y];
        if (k.c === "W" && sa === "A") flap(k, wingY, WT, 0.42);
        else if (k.c === "W" || (host === "wing" && "GEKUO".includes(k.c))) add(boxM(1.0, WT, 1.0), col(k.x, k.y), X(k.x) + 0.5, wingY, Z(k.y));
        const yH = yc + (skids ? 0.25 : 0.05);
        if (k.c === "H" && sa === "E") flap(k, yH, 0.2, 0.45);
        else if (k.c === "H") add(boxM(1.0, 0.2, 1.0), col(k.x, k.y), X(k.x) + 0.5, yH, Z(k.y));
      }
      const top = x => yc + (BC[x] ? BC[x].h / 2 : 0.5);
      for (const k of cells) {
        const cx = X(k.x) + 0.5, cz = Z(k.y), c = BC[k.x];
        switch (k.c) {
          case "V": case "T": {
            const hh = k.c === "V" ? 1.35 : 1.0, sh = new THREE.Shape(), rud = SA[k.x + "," + k.y] === "R", r0 = rud ? 0.36 : 0;
            sh.moveTo(r0, 0); sh.lineTo(1, 0); sh.lineTo(0.55, hh); sh.lineTo(Math.max(r0, 0.08), hh * 1.04); sh.lineTo(r0, 0);
            const fg = new THREE.ExtrudeGeometry(sh, { depth: 0.22, bevelEnabled: false }); fg.translate(0, 0, -0.11);
            add(fg, col(k.x, k.y), X(k.x), top(k.x) - 0.12, cz);
            if (rud) {
              const pv = new THREE.Group(); pv.position.set(X(k.x) + r0, top(k.x) - 0.12, cz); g.add(pv);
              add(boxM(r0 - 0.03, hh, 0.16), col(k.x, k.y), -(r0 - 0.03) / 2 - 0.03, hh / 2, 0, 0, 0, 0, pv);
            }
            if (k.c === "T") {
              const hub = new THREE.Group(); hub.position.set(cx, top(k.x) + 0.35, cz - (c ? c.w / 2 : 0.5) - 0.3); g.add(hub);
              add(boxM(0.28, 1.7, 0.08), M.blade(), 0, 0, 0, 0, 0, 0, hub); add(boxM(0.3, 0.3, 0.2), M.iron(), 0, 0, 0.06, 0, 0, 0, hub);
            }
            break;
          }
          case "P": {
            const hub = new THREE.Group(); hub.position.set(X(k.x) + 1.0, yc, cz); g.add(hub);
            add(octo(0.6, 0.62, 0.62, 0.12, 0.12), col(k.x, k.y), 0, 0, 0, 0, 0, 0, hub);
            for (let b = 0; b < 3; b++) { const bl = add(boxM(0.1, 1.25, 0.34), M.blade(), 0.18, 0, 0, b * Math.PI * 2 / 3, 0, 0, hub); bl.geometry.translate(0, 0.62, 0); }
            break;
          }
          case "J": {
            const w = c ? c.bw : 0.8, h = c ? c.bh : 0.8;
            add(octo(0.35, w * 0.8, h * 0.8, w * 0.9, h * 0.9), M.blade(), X(k.x) - 0.3, yc, cz);
            break;
          }
          case "G": {
            if (skids) break;
            const host = H[k.x + "," + k.y], attach = host === "wing" ? wingY - WT / 2 : gearH + 0.25;
            add(boxM(0.16, attach - 0.42, 0.16), M.iron(), cx, (attach + 0.42) / 2, cz);
            add(octo(0.32, 0.86, 0.86, 0.86, 0.86), M.tyre(), cx, 0.43, cz + 0.16, 0, Math.PI / 2, 0);
            add(octo(0.36, 0.36, 0.36, 0.36, 0.36), col(k.x, k.y), cx, 0.43, cz + 0.18, 0, Math.PI / 2, 0);
            break;
          }
          case "E": case "K": case "U": {
            const host = H[k.x + "," + k.y];
            if (k.c === "U" || host === "wing") {
              const y = (host === "wing" ? wingY - WT / 2 : gearH + 0.1) - 0.32;
              if (k.c === "E") add(octo(1.1, 0.48, 0.48, 0.3, 0.3), col(k.x, k.y), X(k.x) - 0.05, y, cz);
              else if (k.c === "K") add(boxM(0.85, 0.55, 0.7), col(k.x, k.y), cx, y, cz);
              else { add(boxM(0.8, 0.4, 0.45), col(k.x, k.y), cx, y, cz); add(boxM(0.12, 0.32, 0.32), M.glass(), cx + 0.46, y, cz); }
            }
            break;
          }
        }
      }
      // the livery: shark mouth on the front sides, the number behind the cockpit, roundels on the wings
      const sideFace = (x, side) => { const c = BC[x]; const zb = c.bw / 2, zf = c.fw / 2, mid = (zb + zf) / 2; return { x: X(x) + 0.5, z: c.z + side * (mid + 0.015), ry: (side > 0 ? 0 : Math.PI) + side * Math.atan2(zb - zf, 1), h: Math.min(c.bh, c.fh) * 0.414 }; };
      const decal = (geo, map, x, x0, side, y, flip) => { const f = sideFace(x0, side); const m = new THREE.Mesh(geo, M.decal(map, flip)); m.position.set(x != null ? x : f.x, y, f.z); m.rotation.y = f.ry; m.renderOrder = 1; g.add(m); return f; };
      const wide = xs.filter(x => BC[x].n >= 2);
      if (liv.shark && wide.length) {
        const x = wide[wide.length - 1];
        if (!(glassNose && x === front)) { const f = sideFace(x, 1), hh = Math.min(0.6, f.h * 1.15); for (const side of [-1, 1]) decal(planeUV(hh * 2, hh, side < 0), T("shark-mouth"), null, x, side, yc - 0.02, side < 0); }
      }
      const cockX = xs.filter(colC), numX = cockX.length ? (BC[Math.min(...cockX) - 1] && !(liv.shark && Math.min(...cockX) - 1 === wide[wide.length - 1]) ? Math.min(...cockX) - 1 : Math.max(...cockX) + 1) : null;
      if (liv.num && numX != null && BC[numX] && !(glassNose && numX === front)) {
        const t = numberTex(liv.num), hgt = Math.min(0.55, sideFace(numX, 1).h * 1.3), w = hgt * t.image.width / 7;
        for (const side of [-1, 1]) decal(planeUV(w, hgt, false), t, null, numX, side, yc + 0.02, false);
      }
      const wingCells = cells.filter(k => k.c === "W");
      if (wingCells.length) {
        for (const side of [-1, 1]) {
          const ws = wingCells.filter(k => Math.sign(k.y - MID) === side); if (!ws.length) continue;
          const yOut = side < 0 ? Math.min(...ws.map(k => k.y)) : Math.max(...ws.map(k => k.y)), row = ws.filter(k => k.y === yOut + (Math.abs(yOut - MID) > 1 ? -side : 0));
          const use = row.length ? row : ws.filter(k => k.y === yOut), xm = use.reduce((a, k) => a + k.x, 0) / use.length;
          const m = new THREE.Mesh(new THREE.PlaneGeometry(0.85, 0.85), M.decal(T("roundel-" + liv.roundel), false)); m.rotation.x = -Math.PI / 2; m.position.set(X(xm) + 0.5, wingY + WT / 2 + 0.012, Z(use[0].y)); g.add(m);
        }
      }
      void back; void at; void own; void trim;
      return g;
    }
    const GOND_H = 1.7;
    // buildAirship, less its lamps and spinning props' bookkeeping
    function buildAirship(rows, liv, M, paint) {
      const g = new THREE.Group(), cells = cellsOf(rows).filter(k => AMOD[k.c]);
      if (!cells.length) return g;
      const s = airshipStats(rows), { cols, xs } = aSections(rows);
      const X = x => (x - A_COLS / 2) * AC, Z = y => (y - A_MID) * AC;
      const yb = 0.15 + GOND_H, yc = yb + s.wmax / 2 - 0.35;
      const add = (geo, mat, x, y, z, rx = 0, ry = 0, rz = 0, parent = g) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.rotation.set(rx, ry, rz); m.castShadow = m.receiveShadow = true; parent.add(m); return m; };
      const col = (x, y) => M.paint(aColour(rows, paint, liv, x, y));
      const at = (x, y) => (rows[y] || "")[x] || ".";
      xs.forEach((x, i) => {
        const c = cols[x], p = cols[xs[i - 1]], n = cols[xs[i + 1]];
        const b = p ? (p.w + c.w) / 2 : c.w * 0.45, f = n ? (n.w + c.w) / 2 : c.w * 0.4;
        const ys = []; for (let y = c.min; y <= c.max; y++) if (AMOD[at(x, y)] && AMOD[at(x, y)].env) ys.push(y);
        const mid = ys.includes(A_MID) ? A_MID : ys[ys.length >> 1];
        add(octo(AC, b, b, f, f, [!p, !n], true), [col(x, mid), col(x, ys[0]), col(x, ys[ys.length - 1])], X(x), yc, c.z);
        c.b = b; c.f = f;
      });
      const first = cols[xs[0]], last = cols[xs[xs.length - 1]], wOf = x => cols[x] ? (cols[x].b + cols[x].f) / 2 : (x < xs[0] ? first.b : last.f);
      const gond = cells.filter(k => k.c === "C"), gx = gond.map(k => k.x), front = gx.length ? Math.max(...gx) : null;
      const wm = new THREE.MeshStandardMaterial({ color: 0x3a3020, emissive: 0xffc070, emissiveIntensity: 0.6 });
      for (const k of cells) {
        const cx = X(k.x) + AC / 2, cz = Z(k.y);
        switch (k.c) {
          case "C": {
            add(boxM(AC - 0.04, GOND_H, 1.9), col(k.x, k.y), cx, 0.15 + GOND_H / 2, cz);
            for (const sd of [-1, 1]) { const w = new THREE.Mesh(new THREE.PlaneGeometry(1.5, 0.55), wm); w.position.set(cx, 0.15 + GOND_H * 0.62, cz + sd * 0.96); w.rotation.y = sd > 0 ? 0 : Math.PI; g.add(w); }
            if (k.x === front) add(boxM(0.5, GOND_H * 0.55, 1.6), M.glass(), cx + AC / 2 + 0.2, 0.15 + GOND_H * 0.65, cz);
            for (const dx of [-0.7, 0.7]) add(boxM(0.1, yc - s.wmax / 2 * 0.8 - 0.15 - GOND_H + 0.6, 0.1), M.iron(), cx + dx, 0.15 + GOND_H + 0.2, cz);
            break;
          }
          case "B": add(octo(1.7, 1.0, 1.0, 1.0, 1.0), col(k.x, k.y), cx - 0.85, 0.15 + 0.7, cz); add(boxM(0.1, yb - 0.6, 0.1), M.iron(), cx, yb - 0.1, cz); break;
          case "E": {
            const side = Math.sign(k.y - A_MID) || 1, zc = cz, hull = cols[k.x] || cols[xs[0]];
            add(octo(1.6, 0.75, 0.75, 0.55, 0.55), col(k.x, k.y), cx - 0.8, yc - s.wmax * 0.15, zc);
            const reach = Math.abs(zc - (hull.z + side * wOf(k.x) / 2 * 0.85));
            add(boxM(0.18, 0.18, reach + 0.2), M.iron(), cx, yc - s.wmax * 0.15, zc - side * reach / 2);
            const hub = new THREE.Group(); hub.position.set(cx + 0.95, yc - s.wmax * 0.15, zc); g.add(hub);
            add(octo(0.4, 0.4, 0.4, 0.1, 0.1), M.paint(liv.trim), 0, 0, 0, 0, 0, 0, hub);
            for (let bl = 0; bl < 3; bl++) { const m = add(boxM(0.08, 1.05, 0.3), M.blade(), 0.1, 0, 0, bl * Math.PI * 2 / 3, 0, 0, hub); m.geometry.translate(0, 0.52, 0); }
            break;
          }
          case "F": {
            const w = wOf(k.x) / 2, hcol = cols[k.x] ? cols[k.x].z : 0;
            if (k.y === A_MID) {
              for (const sd of [1, -1]) {
                const sh = new THREE.Shape(), hh = 2.6; sh.moveTo(0.7, 0); sh.lineTo(AC, 0); sh.lineTo(1.2, sd * hh); sh.lineTo(0.7, sd * hh); sh.lineTo(0.7, 0);
                const fg = new THREE.ExtrudeGeometry(sh, { depth: 0.24, bevelEnabled: false }); fg.translate(0, 0, -0.12);
                add(fg, col(k.x, k.y), X(k.x), yc + sd * (w * 0.75), hcol);
                const pv = new THREE.Group(); pv.position.set(X(k.x) + 0.7, yc + sd * (w * 0.75), hcol); g.add(pv);
                add(boxM(0.66, hh, 0.18), col(k.x, k.y), -0.33, sd * hh / 2, 0, 0, 0, 0, pv);
              }
            } else {
              const sd = Math.sign(k.y - A_MID), span = 2.6, z0 = sd * (w * 0.75 + span / 2);
              add(boxM(AC - 0.7, 0.2, span), col(k.x, k.y), X(k.x) + 0.7 + (AC - 0.7) / 2, yc, z0);
              const pv = new THREE.Group(); pv.position.set(X(k.x) + 0.7, yc, z0); g.add(pv);
              add(boxM(0.66, 0.16, span), col(k.x, k.y), -0.33, 0, 0, 0, 0, 0, pv);
            }
            break;
          }
          case "M": add(octo(1.3, 1.3, 1.3, 0.2, 0.2), col(k.x, k.y), X(xs[xs.length - 1]) + AC - 0.1, yc, 0); break;
        }
      }
      const midX = xs[xs.length >> 1], mc = cols[midX];
      if (liv.num && mc) {
        const t = numberTex(liv.num), hgt = Math.min(2.4, mc.w * 0.414 * 0.95), wd = hgt * t.image.width / 7;
        for (const sd of [-1, 1]) { const m = new THREE.Mesh(new THREE.PlaneGeometry(wd, hgt), M.decal(t, false)); m.position.set(X(midX) + AC / 2, yc, mc.z + sd * ((mc.b + mc.f) / 4 + 0.03)); m.rotation.y = sd > 0 ? 0 : Math.PI; m.renderOrder = 1; g.add(m); }
      }
      void G1; void CLMAX; void RUNWAY_STALL; void RHO_GAS; void SCALE_H; void GAS_FILL;
      return g;
    }
    const plane = id => { const p = PRESETS[id]; return buildCraft(p.rows, p.livery, mats(), presetPaint(p)); };
    const airship = () => { const p = APRESETS.albatross; const a = Array.from({ length: 7 }, () => new Array(A_COLS).fill(null)); p.paint.forEach(([x, y, c]) => a[y][x] = c); return buildAirship(p.rows, p.livery, mats(), a); };
    return { plane, airship };
  })();

  // =============================================================================================
  // drydock.html: a ship from her hex cells
  // =============================================================================================
  const DD = (function () {
    const HW = 2.833, HR = HW / Math.sqrt(3);
    const COLS = 12, ROWS = 5, LAYERS = 16, MID = 2;
    const shifted = r => ((r - MID) & 1) !== 0;
    const cellX = (c, r) => HW * (c + (shifted(r) ? 0.5 : 0));
    const cellZ = r => 1.5 * HR * (r - MID);
    const nbrs = (c, r) => shifted(r)
      ? [[c + 1, r], [c - 1, r], [c, r - 1], [c + 1, r - 1], [c, r + 1], [c + 1, r + 1]]
      : [[c + 1, r], [c - 1, r], [c - 1, r - 1], [c, r - 1], [c - 1, r + 1], [c, r + 1]];
    // the blocks' kinds (the page's BLK, less its masses and notes)
    const KIND = { K: "solid", H: "solid", B: "solid", W: "solid", D: "solid", O: "space", C: "space", U: "space", M: "pole", S: "sail", R: "fin", E: "fit", A: "fit", L: "fit", N: "fit", Q: "fit", Y: "mach", T: "mach", Z: "mach", F: "pole", V: "mach", J: "mach", X: "mach", I: "solid", P: "mach", 1: "mach", 2: "fin", G: "fit" };
    const isSolid = k => KIND[k] === "solid";
    const inSet = k => ["space", "pole", "mach"].includes(KIND[k]);
    const blank = () => Array.from({ length: LAYERS }, () => Array.from({ length: ROWS }, () => new Array(COLS).fill(".")));
    function parse(p) { const g = blank(); for (const [k, rows] of Object.entries(p.layers)) rows.forEach((s, r) => [...s].forEach((ch, c) => { g[+k][r][c] = ch; })); return g; }
    const at = (g, c, r, k) => (k < 0 || k >= LAYERS || r < 0 || r >= ROWS || c < 0 || c >= COLS) ? "." : g[k][r][c];
    function cellsOf(g) { const out = []; for (let k = 0; k < LAYERS; k++) for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) if (g[k][r][c] !== ".") out.push({ b: g[k][r][c], c, r, k }); return out; }
    const id = (c, r, k) => c + "," + r + "," + k;
    // hydro()'s decks and sails: which sail cells hang from a mast
    function sails(g) {
      const dCount = Array.from({ length: LAYERS }, (_, k) => g[k].flat().filter(v => v === "D").length);
      const mainDeck = dCount.indexOf(Math.max(...dCount)), sailOK = new Set();
      for (let k = mainDeck + 1; k < LAYERS; k++) {
        const st = []; for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) if (g[k][r][c] === "M") st.push([c, r]);
        const seen = new Set(st.map(([c, r]) => c + "," + r));
        while (st.length) { const [c, r] = st.pop(); for (const [a, b] of nbrs(c, r)) if (at(g, a, b, k) === "S" && !seen.has(a + "," + b)) { seen.add(a + "," + b); sailOK.add(id(a, b, k)); st.push([a, b]); } }
      }
      return { mainDeck, sailOK };
    }
    const SHIPS = {
      threemaster: { layers: {
        0: ["............", "............", "RKKKKKKKKKK.", "............", "............"],
        1: ["............", "..HHHHHHHH..", "RHBMBBMBMBH.", "..HHHHHHHH..", "............"],
        2: ["...HHHHHHH..", ".HHOOWOOOH..", ".HOMOWMOMOH.", ".HHOOWOOOH..", "...HHHHHHH.."],
        3: ["...HHHHHHH..", ".HHOOWOOOH..", ".HOMOWMOMOH.", ".HHOOWOOOH..", "...HHHHHHH.."],
        4: ["...HHHHHHH..", ".HHOOWOOOH..", ".HOMOWMOMOH.", ".HHOOWOOOH..", "...HHHHHHH.."],
        5: ["...DDDDDDD..", ".DDDDDDDDD..", ".DDMDDMUMDD.", ".DDDUDDDDD..", "...DDDDDDD.."],
        6: ["...LNLGLLL..", ".CCCD....C..", ".CCMDAM.MCC.", ".CCC.....C..", "...LLLLLNL.."],
        7: ["............", ".CCCD....C..", ".CCM..M.MCC.", ".CCC.....C..", "............"],
        8: ["......S.S...", ".DDD..S.SD..", ".DDM..M.MDD.", ".DDD..S.SD..", "......S.S..."],
        9: ["......S.S...", ".LNL..S.SL..", ".E.M..M.M.N.", ".LNL..S.SL..", "......S.S..."],
        10: ["......S.S...", "......S.S...", "...M..M.MS..", "......S.S...", "......S.S..."],
        11: ["...S..S.S...", "...S..S.S...", "...M..M.MS..", "...S..S.S...", "...S..S.S..."],
        12: ["...S..S.S...", "...S..S.S...", "...M..M.MS..", "...S..S.S...", "...S..S.S..."],
        13: ["...S..S.S...", "...S..S.S...", "...M..M.MS..", "...S..S.S...", "...S..S.S..."],
        14: ["...S..S.S...", "...S..S.S...", "...M..M.M...", "...S..S.S...", "...S..S.S..."],
        15: ["............", "............", "...M..M.M...", "............", "............"],
      } },
    };
    const tex = (n, rx = 1, ry = rx) => png("drydock/" + n + ".png", 1 / rx, 1 / ry);
    const CORNER = Array.from({ length: 6 }, (_, i) => { const a = Math.PI / 180 * (60 * i - 30); return [HR * Math.cos(a), HR * Math.sin(a)]; });
    const nbrDir = (c, r, i) => {
      const s = shifted(r);
      return [[c + 1, r], s ? [c + 1, r + 1] : [c, r + 1], s ? [c, r + 1] : [c - 1, r + 1], [c - 1, r], s ? [c, r - 1] : [c - 1, r - 1], s ? [c + 1, r - 1] : [c, r - 1]][i];
    };
    function Geo() { return { p: [], n: [], u: [] }; }
    function quad(G, a, b, c, d, n, uv) { for (const i of [0, 1, 2, 0, 2, 3]) { const v = [a, b, c, d][i]; G.p.push(...v); G.n.push(...n); G.u.push(...uv[i]); } }
    function hexTop(G, x, y, z, up = 1) {
      for (let i = 0; i < 6; i++) { const [ax, az] = CORNER[i], [bx, bz] = CORNER[(i + 1) % 6]; const tri = up > 0 ? [[x, z], [x + bx, z + bz], [x + ax, z + az]] : [[x, z], [x + ax, z + az], [x + bx, z + bz]]; for (const [px, pz] of tri) { G.p.push(px, y, pz); G.n.push(0, up, 0); G.u.push(px, -pz); } }
    }
    function hexSide(G, x, z, i, y0, y1, local = false) {
      const [ax, az] = CORNER[i], [bx, bz] = CORNER[(i + 1) % 6], a = Math.PI / 3 * i, n = [Math.cos(a), 0, Math.sin(a)];
      const u0 = local ? 0 : (x + ax) * -Math.sin(a) + (z + az) * Math.cos(a), u1 = u0 + HR;
      quad(G, [x + ax, y1, z + az], [x + bx, y1, z + bz], [x + bx, y0, z + bz], [x + ax, y0, z + az], n, [[u0, y1], [u1, y1], [u1, y0], [u0, y0]]);
    }
    function meshOf(G, mat, cast = true) { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(G.p, 3)); g.setAttribute("normal", new THREE.Float32BufferAttribute(G.n, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(G.u, 2)); const m = new THREE.Mesh(g, mat); m.castShadow = cast; m.receiveShadow = true; return m; }
    function windowGlow() {
      const c = document.createElement("canvas"); c.width = c.height = 32; const g = c.getContext("2d");
      g.fillStyle = "#000"; g.fillRect(0, 0, 32, 32); g.fillStyle = "#ffd28a"; g.fillRect(12, 11, 8, 8); g.fillStyle = "#000"; g.fillRect(15, 11, 2, 8); g.fillRect(12, 14, 8, 2);
      const t = new THREE.CanvasTexture(c); t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.wrapS = t.wrapT = THREE.RepeatWrapping; return t;
    }
    let SM = null;
    const W = { std: o => std(Object.assign({ roughness: 0.95 }, o)) };
    function shipMats() {
      if (SM) return SM;
      const win = W.std({ map: tex("tex-window", HR, 1), emissive: 0xffc070, emissiveMap: windowGlow(), emissiveIntensity: 0.6 });
      SM = { strakes: W.std({ map: tex("tex-strakes", 2) }), plank: W.std({ map: tex("plank", 2) }), timber: W.std({ map: tex("timber", 1) }), stone: W.std({ map: tex("fieldstone", 2) }),
        sail: W.std({ map: tex("tex-sail", HW), side: THREE.DoubleSide, roughness: 1 }), iron: W.std({ map: tex("iron", 1) }), win, slate: W.std({ map: tex("slate", 2) }) };
      return SM;
    }
    // buildShip for a sailing ship: hull, decks, cabins, masts, rails, helm, capstan, lanterns, the
    // gangway stood up against her rail, and the sails (no oars, machinery or lamps)
    function buildShip(g, s) {
      const grp = new THREE.Group(), M = shipMats(), cells = cellsOf(g);
      const xs = cells.map(q => cellX(q.c, q.r)), xmid = (Math.min(...xs) + Math.max(...xs)) / 2;
      const X = (c, r) => cellX(c, r) - xmid, Z = r => cellZ(r);
      const G = { strakes: Geo(), plank: Geo(), timber: Geo(), stone: Geo(), win: Geo(), sail: Geo(), iron: Geo() };
      const box = (mat, w, h, d, x, y, z, ry = 0) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), M[mat]); m.position.set(x, y, z); m.rotation.y = ry; m.castShadow = m.receiveShadow = true; grp.add(m); return m; };
      const outside = v => !isSolid(v) && !inSet(v);
      for (const q of cells) {
        const { b, c, r, k } = q, x = X(c, r), z = Z(r), kind = KIND[b];
        if (kind === "solid") {
          const side = b === "K" || b === "W" ? "timber" : b === "B" || b === "I" ? "stone" : "strakes", top = b === "K" ? "timber" : b === "B" || b === "I" ? "stone" : "plank";
          if (!isSolid(at(g, c, r, k + 1))) hexTop(G[top], x, k + 1, z);
          if (!isSolid(at(g, c, r, k - 1))) hexTop(G[side], x, k, z, -1);
          for (let i = 0; i < 6; i++) { const [a2, b2] = nbrDir(c, r, i), v = at(g, a2, b2, k); if (isSolid(v)) continue; hexSide(G[outside(v) ? side : side === "strakes" ? "plank" : side], x, z, i, k, k + 1); }
        } else if (b === "C") {
          for (let i = 0; i < 6; i++) { const [a2, b2] = nbrDir(c, r, i), v = at(g, a2, b2, k); if (outside(v)) hexSide(G.win, x, z, i, k, k + 1, true); }
          const up = at(g, c, r, k + 1); if (!isSolid(up) && up !== "C") hexTop(G.plank, x, k + 1, z);
        } else if (b === "U") {
          for (const dz of [-0.45, 0.45]) box("timber", 0.12, 1, 0.12, x - 0.6, k + 0.5, z + dz);
          for (let y = 0.15; y < 1; y += 0.3) box("timber", 0.1, 0.06, 0.9, x - 0.6, k + y, z);
        } else if (b === "M") {
          box("timber", 0.5, 1, 0.5, x, k + 0.5, z);
          if (at(g, c, r, k + 1) !== "M") box("timber", 0.7, 0.3, 0.7, x, k + 1.1, z);
        } else if (b === "R") {
          box("strakes", 1.4, 1, 0.3, x + 0.35, k + 0.5, z);
        } else if (b === "E") {
          box("timber", 0.3, 0.8, 0.3, x + 0.25, k + 0.4, z);
          const wheel = new THREE.Group(); wheel.position.set(x + 0.05, k + 0.95, z); grp.add(wheel);
          for (let j = 0; j < 8; j++) { const a = j * Math.PI / 4, sp = new THREE.Mesh(new THREE.BoxGeometry(0.05, 0.9, 0.05), M.timber); sp.rotation.x = a; wheel.add(sp); const rim = new THREE.Mesh(new THREE.BoxGeometry(0.07, 0.07, 0.26), M.timber); rim.position.set(0, Math.cos(a + Math.PI / 8) * 0.34, Math.sin(a + Math.PI / 8) * 0.34); rim.rotation.x = a + Math.PI / 8; wheel.add(rim); }
        } else if (b === "A") {
          const cap = new THREE.Mesh(new THREE.CylinderGeometry(0.5, 0.6, 1.1, 8), M.timber); cap.position.set(x, k + 0.55, z); cap.castShadow = true; grp.add(cap);
          for (let j = 0; j < 2; j++) box("timber", 1.7, 0.08, 0.08, x, k + 0.95, z, j * Math.PI / 2 + 0.4);
        } else if (b === "N") {
          const px = z ? x : x - 0.9, pz = z ? z + Math.sign(z) * 0.95 : z;
          box("timber", 0.14, 1.7, 0.14, px, k + 0.85, pz);
          box("iron", 0.4, 0.1, 0.4, px, k + 2.18, pz); box("iron", 0.34, 0.08, 0.34, px, k + 1.72, pz);
          const lit = new THREE.Mesh(new THREE.BoxGeometry(0.26, 0.36, 0.26), new THREE.MeshBasicMaterial({ color: 0xffc070 })); lit.position.set(px, k + 1.95, pz); grp.add(lit);
        }
        if (b === "L" || b === "G") {
          for (let i = 0; i < 6; i++) {
            const [a2, b2] = nbrDir(c, r, i), there = at(g, a2, b2, k), under = at(g, a2, b2, k - 1);
            if (isSolid(there) || inSet(there) || isSolid(under) || !isSolid(at(g, c, r, k - 1))) continue;
            const [ax, az] = CORNER[i], [bx, bz] = CORNER[(i + 1) % 6], mx = x + (ax + bx) / 2, mz = z + (az + bz) / 2, ry = -Math.PI / 3 * i + Math.PI / 2;
            if (b === "G") {
              const out = Math.sin(Math.PI / 3 * i) * Math.sign(z || 1), best = Math.max(...[0, 1, 2, 3, 4, 5].filter(j => { const [a3, b3] = nbrDir(c, r, j); return !(isSolid(at(g, a3, b3, k)) || inSet(at(g, a3, b3, k)) || isSolid(at(g, a3, b3, k - 1))); }).map(j => Math.sin(Math.PI / 3 * j) * Math.sign(z || 1)));
              if (out < best - 1e-6 || q.plank) continue;
              q.plank = true;
              const piv = new THREE.Group(); piv.position.set(mx, k + 0.06, mz); piv.rotation.y = -Math.PI / 3 * i; grp.add(piv);
              const pl = new THREE.Mesh(new THREE.BoxGeometry(3.2, 0.08, 1.1), M.plank); pl.position.x = 1.6; pl.castShadow = pl.receiveShadow = true; piv.add(pl);
              for (const sz of [-0.5, 0.5]) { const h = new THREE.Mesh(new THREE.BoxGeometry(3.0, 0.05, 0.05), M.timber); h.position.set(1.6, 0.55, sz); piv.add(h); for (const px of [0.2, 3.0]) { const st = new THREE.Mesh(new THREE.BoxGeometry(0.05, 0.55, 0.05), M.timber); st.position.set(px, 0.28, sz); piv.add(st); } }
              piv.rotation.z = 1.45;   // setGangway(grp, false): stood up on end against her rail
              continue;
            }
            box("timber", HR, 0.1, 0.1, mx, k + 1.0, mz, ry); box("timber", HR, 0.07, 0.07, mx, k + 0.55, mz, ry);
            box("timber", 0.12, 1.05, 0.12, x + ax, k + 0.52, z + az);
          }
        }
      }
      // sails: one square sail across the ship at each mast and layer, and staysails along the mast's row
      const groups = new Map();
      for (const q of cells) if (q.b === "S" && s.sailOK.has(id(q.c, q.r, q.k))) {
        let best = null, bd = 1e9; for (let c = 0; c < COLS; c++) if (g[q.k][MID][c] === "M") { const d = Math.abs(cellX(c, MID) - cellX(q.c, q.r)); if (d < bd) { bd = d; best = c; } }
        if (best == null) continue;
        if (q.r === MID) { const x = X(q.c, q.r), y = q.k; quad(G.sail, [x - HW / 2, y + 1, 0.05], [x + HW / 2, y + 1, 0.05], [x + HW / 2, y, 0.05], [x - HW / 2, y, 0.05], [0, 0, 1], [[x - HW / 2, y + 1], [x + HW / 2, y + 1], [x + HW / 2, y], [x - HW / 2, y]]); continue; }
        const key = best + "," + q.k; if (!groups.has(key)) groups.set(key, { c: best, k: q.k, r0: q.r, r1: q.r }); const gg = groups.get(key); gg.r0 = Math.min(gg.r0, q.r); gg.r1 = Math.max(gg.r1, q.r);
      }
      const yardTop = new Map();
      for (const { c, k, r0, r1 } of groups.values()) {
        const x = X(c, MID) + 0.45, z0 = Z(Math.min(r0, MID)) - HR * 0.75, z1 = Z(Math.max(r1, MID)) + HR * 0.75, bel = 0;
        const n = 6; for (let j = 0; j < n; j++) { const za = z0 + (z1 - z0) * j / n, zb = z0 + (z1 - z0) * (j + 1) / n, ba = 0.5 * Math.sin(Math.PI * j / n) + bel, bb = 0.5 * Math.sin(Math.PI * (j + 1) / n) + bel;
          quad(G.sail, [x + ba, k + 1, za], [x + bb, k + 1, zb], [x + bb, k, zb], [x + ba, k, za], [1, 0, 0], [[za, k + 1], [zb, k + 1], [zb, k], [za, k]]); }
        const kk = c; if (!yardTop.has(kk) || yardTop.get(kk).k < k) yardTop.set(kk, { k, z0, z1, x });
        if (k % 3 === 0) box("timber", 0.22, 0.22, z1 - z0 + 0.6, x - 0.1, k + 1, (z0 + z1) / 2);
      }
      for (const { k, z0, z1, x } of yardTop.values()) box("timber", 0.26, 0.26, z1 - z0 + 0.8, x - 0.1, k + 1, (z0 + z1) / 2);
      const mat = { strakes: M.strakes, plank: M.plank, timber: M.timber, stone: M.stone, win: M.win, sail: M.sail, iron: M.iron };
      for (const [k, G1] of Object.entries(G)) if (G1.p.length) grp.add(meshOf(G1, mat[k], k !== "sail"));
      return grp;
    }
    const ship = id => { const g = parse(SHIPS[id]); return buildShip(g, sails(g)); };
    return { ship };
  })();

  // =============================================================================================
  // industry.html: power plants and the refinery, on building/scene-kit.js's GeoSet
  // =============================================================================================
  const IN = (function () {
    const W = 2.833, R = W / Math.sqrt(3), ROW = 1.5 * R;
    const hx = (q, r) => W * (q + r / 2), hz = (q, r) => ROW * r;
    const hexDist = (q, r) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
    const corner = (q, r, k) => { const a = (60 * k - 30) * Math.PI / 180; return [hx(q, r) + R * Math.cos(a), hz(q, r) + R * Math.sin(a)]; };
    const hexPts = (q, r) => [0, 1, 2, 3, 4, 5].map(k => corner(q, r, k));
    const poly = (cx, cz, r, n = 6, rot = 0) => { const p = []; for (let k = 0; k < n; k++) { const a = rot + k * 2 * Math.PI / n; p.push([cx + r * Math.cos(a), cz + r * Math.sin(a)]); } return p; };
    // ---- building/scene-kit.js: Geo and GeoSet
    const V = {
      add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]], mul: (a, s) => [a[0] * s, a[1] * s, a[2] * s], dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
    };
    function newell(pts) { let x = 0, y = 0, z = 0; for (let i = 0; i < pts.length; i++) { const p = pts[i], q = pts[(i + 1) % pts.length]; x += (p[1] - q[1]) * (p[2] + q[2]); y += (p[2] - q[2]) * (p[0] + q[0]); z += (p[0] - q[0]) * (p[1] + q[1]); } return [x, y, z]; }
    class Geo {
      constructor() { this.p = []; this.n = []; this.u = []; }
      face(pts, want, uvf) {
        const nw = newell(pts), a = Math.hypot(nw[0], nw[1], nw[2]); if (a < 1e-7) return;
        let n = V.mul(nw, 1 / a); if (want && V.dot(n, want) < 0) { pts = pts.slice().reverse(); n = V.mul(n, -1); }
        for (let i = 1; i + 1 < pts.length; i++) for (const k of [0, i, i + 1]) { const p = pts[k]; this.p.push(p[0], p[1], p[2]); this.n.push(n[0], n[1], n[2]); const uv = uvf ? uvf(p, n) : null; this.u.push(uv ? uv[0] : NaN, uv ? uv[1] : NaN); }
      }
      build(rep = 2) {
        const g = new THREE.BufferGeometry(), P = new Float32Array(this.p), N = new Float32Array(this.n), nv = P.length / 3, uv = new Float32Array(nv * 2);
        for (let i = 0; i < nv; i++) {
          if (!Number.isNaN(this.u[2 * i])) { uv[2 * i] = this.u[2 * i]; uv[2 * i + 1] = this.u[2 * i + 1]; continue; }
          const x = P[3 * i], y = P[3 * i + 1], z = P[3 * i + 2], nx = N[3 * i], ny = N[3 * i + 1], nz = N[3 * i + 2];
          if (Math.abs(ny) > 0.7) { uv[2 * i] = x / rep; uv[2 * i + 1] = z / rep; }
          else { const l = Math.hypot(nx, nz) || 1; uv[2 * i] = (x * -nz + z * nx) / l / rep; uv[2 * i + 1] = y / rep; }
        }
        g.setAttribute("position", new THREE.BufferAttribute(P, 3)); g.setAttribute("normal", new THREE.BufferAttribute(N, 3)); g.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
        return g;
      }
    }
    class GeoSet {
      constructor() { this.G = {}; }
      g(m) { return this.G[m] || (this.G[m] = new Geo()); }
      box(m, x, y0, z, sx, sy, sz, ang = 0, uvf) {
        const ca = Math.cos(ang), sa = Math.sin(ang), ex = [ca, 0, sa], ez = [-sa, 0, ca], c = [x, y0, z], hx2 = sx / 2, hz2 = sz / 2;
        const P = (a, b, h) => V.add(V.add(V.add(c, V.mul(ex, a)), V.mul(ez, b)), [0, h, 0]);
        const q = (n, pts) => { const mm = typeof m === "function" ? m(n) : m; if (!mm) return; this.g(mm).face(pts, n, uvf && uvf(n, mm)); };
        q(ex, [P(hx2, hz2, 0), P(hx2, -hz2, 0), P(hx2, -hz2, sy), P(hx2, hz2, sy)]); q(V.mul(ex, -1), [P(-hx2, -hz2, 0), P(-hx2, hz2, 0), P(-hx2, hz2, sy), P(-hx2, -hz2, sy)]);
        q(ez, [P(-hx2, hz2, 0), P(hx2, hz2, 0), P(hx2, hz2, sy), P(-hx2, hz2, sy)]); q(V.mul(ez, -1), [P(hx2, -hz2, 0), P(-hx2, -hz2, 0), P(-hx2, -hz2, sy), P(hx2, -hz2, sy)]);
        q([0, 1, 0], [P(-hx2, -hz2, sy), P(hx2, -hz2, sy), P(hx2, hz2, sy), P(-hx2, hz2, sy)]); q([0, -1, 0], [P(-hx2, -hz2, 0), P(hx2, -hz2, 0), P(hx2, hz2, 0), P(-hx2, hz2, 0)]);
      }
      prism(mTop, mSide, pts, y0, y1, o = {}) {
        let cx = 0, cz = 0; for (const p of pts) { cx += p[0]; cz += p[1]; } cx /= pts.length; cz /= pts.length;
        if (mTop) this.g(mTop).face(pts.map(p => [p[0], y1, p[1]]), [0, 1, 0], o.uvTop);
        if (o.bottom) this.g(o.bottom).face(pts.map(p => [p[0], y0, p[1]]), [0, -1, 0], o.uvTop);
        if (!mSide) return;
        for (let i = 0; i < pts.length; i++) { const a = pts[i], b = pts[(i + 1) % pts.length]; this.g(mSide).face([[a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y1, a[1]]], [(a[0] + b[0]) / 2 - cx, 0, (a[1] + b[1]) / 2 - cz], o.uvSide); }
      }
    }
    function stackPrism(GS, top, side, x, z, rings) { for (const [r0, y0, y1, n = 6] of rings) GS.prism(top, side, poly(x, z, r0, n, Math.PI / 6), y0, y1, { bottom: top }); }
    // ---- materials: "m:<name>" the page's pixel textures, "b:<name>" the building mockup's, "a:<sheet>:<tile>"
    // a terrain atlas tile, anything else a settlement texture; "<key>#rrggbb" tints; "glow:<key>" self-lit
    const ATLAS = new Image(), atlasWait = []; let atlasOK = false, atlasAsked = false;
    ATLAS.onload = () => { atlasOK = true; atlasWait.splice(0).forEach(f => f()); };
    const whenAtlas = f => { if (!atlasAsked) { atlasAsked = true; ATLAS.src = TECH.base + "industry/atlas.png"; } if (atlasOK) f(); else atlasWait.push(f); };
    const prep = t => { t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; return t; };
    const TEXC = {};
    function atlasTex(s, i) {
      const k = s + ":" + i; if (TEXC[k]) return TEXC[k];
      const cv = document.createElement("canvas"); cv.width = cv.height = 32; const t = prep(new THREE.CanvasTexture(cv));
      whenAtlas(() => { cv.getContext("2d").drawImage(ATLAS, (s % 4) * 128 + (i % 4) * 32, Math.floor(s / 4) * 128 + Math.floor(i / 4) * 32, 32, 32, 0, 0, 32, 32); t.needsUpdate = true; });
      return (TEXC[k] = t);
    }
    const fileOf = k => k.startsWith("m:") || k.startsWith("b:") ? "industry/" + k.slice(2) + ".png" : "industry/" + k + ".png";
    function texOf(k) { if (k.startsWith("a:")) { const [, s, i] = k.split(":"); return atlasTex(+s, +i); } return png(fileOf(k)); }
    const REP = { brick: 2, cobble: 2, flag: 2.5, iron: 1, plank: 2, timber: 1, rubble: 2, basalt: 2, granite: 2, sand: 2, boards: 2, stone: 2, slate: 2, fieldstone: 2 };
    const repOf = k => { k = k.replace(/^glow:/, "").split("#")[0]; return k.startsWith("a:") ? 2 : k.startsWith("m:") ? 2 : k.startsWith("b:") ? 1.5 : (REP[k] || 2); };
    const MATS = {};
    function mat(k) {
      if (MATS[k]) return MATS[k];
      if (k.startsWith("glow:")) { const [b, c] = k.slice(5).split("#"); return (MATS[k] = new THREE.MeshBasicMaterial({ map: texOf(b), color: c ? new THREE.Color("#" + c) : 0xffffff })); }
      const [b, c] = k.split("#");
      return (MATS[k] = new THREE.MeshStandardMaterial({ map: texOf(b), color: c ? new THREE.Color("#" + c) : 0xffffff, roughness: 0.95, metalness: 0 }));
    }
    function addMeshes(GS, parent) {
      for (const [k, g] of Object.entries(GS.G)) { const m = new THREE.Mesh(g.build(repOf(k)), mat(k)); m.castShadow = !k.startsWith("glow:"); m.receiveShadow = true; parent.add(m); }
      return parent;
    }
    const CUBE = new THREE.BoxGeometry(1, 1, 1);
    // buildPower("coal"): the boiler hall, its stack, the coal hopper on its legs, coal in it and
    // a heap beside it (its ground, trees, lamp posts, belt and smoke left out)
    function coal() {
      const g = new THREE.Group(), GS = new GeoSet();
      GS.box("m:tex_concrete", 0, 0.2, 0, 7, 5, 4.4); GS.box("brick", 0, 0.2, 0, 7.2, 1.2, 4.6); GS.box("iron", 0, 5.2, 0, 7.4, 0.3, 4.8);
      for (const x of [-2, 0, 2]) GS.box("glow:m:tex_grate", x, 1.6, 2.21, 1.1, 1.0, 0.04);
      stackPrism(GS, "brick", "brick", 2.4, -1.0, [[0.8, 5.2, 13.5], [0.95, 13.5, 14]]);
      const hx0 = -6.5; for (const [dx, dz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) GS.box("iron", hx0 + dx, 0.2, dz, 0.2, 3.2, 0.2);
      GS.box("m:tex_paint", hx0, 3.4, 0, 2.6, 1.6, 2.6); GS.box("m:tex_hazard", hx0, 3.4, 1.31, 2.6, 0.3, 0.02);
      for (let i = 0; i < 6; i++) { const c = new THREE.Mesh(CUBE, mat("a:10:15")); c.scale.setScalar(0.55); c.position.set(hx0 - 0.6 + (i % 3) * 0.6, 5.1, -0.35 + (i > 2 ? 0.6 : 0)); g.add(c); }
      for (let i = 0; i < 10; i++) { const c = new THREE.Mesh(CUBE, mat("a:10:15")); c.scale.setScalar(0.6); c.position.set(-11 + (i % 4) * 0.55, 0.5 + Math.floor(i / 4) * 0.4, 3.6 + (i % 3) * 0.4); c.rotation.y = i; g.add(c); }
      return addMeshes(GS, g);
    }
    // buildPower("fission"): the containment dome of whole hex cells, its hatch, the turbine hall
    // and the cooling tower of hex cells (its ground, lake, lamp posts and steam left out)
    function fission() {
      const g = new THREE.Group(), GS = new GeoSet();
      const DC = [-3, 1], dx = hx(...DC), dz = hz(...DC), DOME_H = [8, 7, 5];
      for (let q = -2; q <= 2; q++) for (let r = -2; r <= 2; r++) { const d = hexDist(q, r); if (d > 2) continue; GS.prism("m:tex_white", "m:tex_white", hexPts(DC[0] + q, DC[1] + r), 0.2, 0.2 + DOME_H[d], { bottom: "m:tex_white" }); }
      GS.box("b:tex_metal", dx + 2 * W + R + 0.2, 0.2, dz, 0.4, 2.4, 1.6); GS.box("m:tex_hazard", dx + 2 * W + R + 0.42, 2.6, dz, 0.04, 0.3, 1.6);
      GS.box("m:tex_concrete", 4.5, 0.2, 3.5, 6, 4, 3.2); GS.box("iron", 4.5, 4.2, 3.5, 6.2, 0.2, 3.4); GS.box("glow:m:tex_ether#74effe", 4.5, 1.8, 5.11, 3.6, 0.6, 0.04);
      const TC = [5, -4], TOP = 16;
      for (let q = -3; q <= 3; q++) for (let r = -3; r <= 3; r++) { const d = hexDist(q, r), P = hexPts(TC[0] + q, TC[1] + r);
        if (d === 2) GS.prism("m:tex_concrete", "m:tex_concrete", P, 0, TOP, { bottom: "m:tex_concrete" });
        if (d === 3) { GS.prism("m:tex_concrete", "m:tex_concrete", P, 0, 4, { bottom: "m:tex_concrete" }); GS.prism("m:tex_concrete", "m:tex_concrete", P, TOP - 1, TOP, { bottom: "m:tex_concrete" }); } }
      { const ax = hx(TC[0] - 3, TC[1] + 1), az = hz(TC[0] - 3, TC[1] + 1); const bc = new THREE.Mesh(new THREE.BoxGeometry(0.3, 0.3, 0.3), new THREE.MeshBasicMaterial({ color: 0xff3a30 })); bc.position.set(ax, TOP + 0.2, az); g.add(bc); }
      return addMeshes(GS, g);
    }
    // buildOil's refinery: the distillation column (two cells, four layers), the crude heater and
    // its stack, the four product tanks and their draw-off pipes, the flare stack and its flame, the
    // control room (the well, its pumpjack, the oil-field overlay and the drilling rig left out)
    function refinery() {
      const g = new THREE.Group(), GS = new GeoSet();
      const C1 = [hx(3, -1), hz(3, -1)], C2 = [hx(2, -1), hz(2, -1)];
      stackPrism(GS, "m:tex_white", "m:tex_white", C1[0], C1[1], [[1.0, 0.2, 4.2], [1.2, 1.15, 1.25], [1.2, 2.15, 2.25], [1.2, 3.15, 3.25], [0.6, 4.2, 4.6]]);
      stackPrism(GS, "iron", "iron", C1[0], C1[1], [[1.25, 0.2, 0.45]]);
      GS.box("iron", C1[0] - 0.6, 4.6, C1[1], 0.14, 0.9, 0.14); GS.box("iron", C1[0] - 0.95, 5.35, C1[1], 0.85, 0.14, 0.14);
      GS.box("brick", C2[0], 0.2, C2[1], 2.0, 1.5, 1.7); GS.box("iron", C2[0], 1.7, C2[1], 2.1, 0.15, 1.8); GS.box("glow:m:tex_grate", C2[0] - 0.4, 0.35, C2[1] + 0.86, 0.9, 0.6, 0.04);
      stackPrism(GS, "iron", "b:tex_metal", C2[0] + 0.5, C2[1] - 0.4, [[0.22, 1.85, 4.3]]); GS.box("b:tex_metal", (C1[0] + C2[0]) / 2 + 0.3, 0.9, C1[1], C1[0] - C2[0] - 1.4, 0.24, 0.24);
      for (const s of [-1, 1]) GS.box("m:tex_hazard", (C1[0] + C2[0]) / 2, 0.2, C1[1] + s * 1.42, C1[0] - C2[0] + 2.6, 0.06, 0.08);
      const PROD = [["m:tex_asphalt", 0.7, [5, 1]], ["m:tex_flare", 1.7, [6, -1]], ["m:tex_paint", 2.7, [6, -3]], ["b:tex_metal", 3.7, [4, -3]]];
      for (const [band, py, cell] of PROD) {
        const x = hx(...cell), z = hz(...cell), a = Math.atan2(z - C1[1], x - C1[0]), sx = C1[0] + Math.cos(a) * 1.0, sz = C1[1] + Math.sin(a) * 1.0, ex = x - Math.cos(a) * 0.95, ez = z - Math.sin(a) * 0.95;
        stackPrism(GS, "m:tex_white", "m:tex_white", x, z, [[0.95, 0.2, 2.6], [0.45, 2.6, 2.75]]); stackPrism(GS, null, band, x, z, [[1.0, 1.5, 1.9]]);
        GS.box("iron", (sx + ex) / 2, py - 0.07, (sz + ez) / 2, Math.hypot(ex - sx, ez - sz), 0.14, 0.14, a);
        if (py > 2.6) GS.box("iron", ex + Math.cos(a) * 0.5, 2.7, ez + Math.sin(a) * 0.5, 0.14, py - 2.7, 0.14);
      }
      const FX = hx(8, -4), FZ = hz(8, -4); stackPrism(GS, "iron", "m:tex_flare", FX, FZ, [[0.28, 0.2, 9.0], [0.5, 0.2, 0.6], [0.36, 9.0, 9.2]]);
      GS.box("iron", (FX + C1[0]) / 2, 0.3, (FZ + C1[1]) / 2, Math.hypot(FX - C1[0], FZ - C1[1]) - 1.0, 0.14, 0.14, Math.atan2(FZ - C1[1], FX - C1[0]));
      for (let i = 0; i < 3; i++) { const f = new THREE.Mesh(new THREE.BoxGeometry(0.7 - i * 0.22, 1, 0.7 - i * 0.22), mat(i === 2 ? "glow:m:tex_white#fff4c8" : i ? "glow:m:tex_grate#ffd080" : "glow:m:tex_grate")); f.scale.y = 1.3 - i * 0.3; f.position.set(FX + i * 0.05, 9.2 + i * 0.12 + f.scale.y / 2, FZ); g.add(f); }
      const CR = [hx(2, 2), hz(2, 2)]; GS.box("m:tex_concrete", CR[0], 0.2, CR[1], 2.6, 2.6, 2.2); GS.box("iron", CR[0], 2.8, CR[1], 2.8, 0.18, 2.4); GS.box("boards", CR[0] - 0.7, 0.2, CR[1] + 1.11, 0.7, 1.7, 0.04);
      GS.box("glow:m:tex_window", CR[0] + 0.45, 1.0, CR[1] + 1.11, 1.3, 1.1, 0.04); GS.box("glow:m:tex_window", CR[0] + 1.31, 1.0, CR[1], 0.04, 1.1, 1.5);
      return addMeshes(GS, g);
    }
    return { coal, fission, refinery };
  })();

  // =============================================================================================
  // ship-tiers.html: hex-cell craft, every part one cell 2.833 m across and 1 m tall
  // =============================================================================================
  const ST = (function () {
    const PARTS = {
      pod: {}, tank: {}, chem: {}, ntr: {}, dec: {}, srb: {}, fin: {}, legs: {},
      deck: { kind: "floor" }, cabin: { kind: "room" }, ladder: { kind: "ladder" }, hatch: { kind: "door" }, airlock: { kind: "door" }, hull: { kind: "wall" },
      fusion: {}, am: {},
    };
    const KIND = p => p ? (PARTS[p].kind || "solid") : "air";
    const CLEAR = { air: 1, room: 1, ladder: 1, door: 1 };
    const HW = 2.833, HR = HW / Math.sqrt(3);
    const NB = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]];
    const hexXZ = (q, r) => [HW * (q + r / 2), HR * 1.5 * r];
    const RING = 4;
    const hexDist = (q, r) => (Math.abs(q) + Math.abs(r) + Math.abs(q + r)) / 2;
    const DISC = []; for (let r = -RING; r <= RING; r++) for (let q = -RING; q <= RING; q++) if (hexDist(q, r) <= RING) DISC.push([q, r]);
    const rot60 = (q, r) => [-r, q + r];
    const key = (q, r, y) => q + "," + r + "," + y;
    const cellList = map => [...map].map(([k, p]) => { const [q, r, y] = k.split(",").map(Number); return { q, r, y, p, core: q === 0 && r === 0 }; });
    function B() {
      const m = new Map(), b = { m,
        set(q, r, y, p) { if (hexDist(q, r) <= RING) m.set(key(q, r, y), p); return b; },
        core(y, ...ps) { ps.forEach((p, i) => b.set(0, 0, y + i, p)); return b; },
        ring1(y, idx) { for (const [i, p] of Object.entries(idx)) b.set(NB[+i][0], NB[+i][1], y, p); return b; },
        dist(y, d, p, f) { for (const [q, r] of DISC) if (hexDist(q, r) === d && (!f || f(q, r))) b.set(q, r, y, p); return b; },
        disc(y, R, p, f) { for (const [q, r] of DISC) if (hexDist(q, r) <= R && (!f || f(q, r))) b.set(q, r, y, p); return b; },
        sym(y, q, r, n, p) { let c = [q, r]; for (let k = 0; k < 6; k++) { if (k % (6 / n) === 0) b.set(c[0], c[1], y, p); c = rot60(...c); } return b; },
        storey(y, R, o = {}) {
          b.disc(y, R - 1, "deck"); for (const h of [0, 1, 2]) b.dist(y + h, R, "hull");
          b.core(y, o.bottom ? "deck" : "ladder", "ladder", "ladder");
          if (o.hatch) { const [q, r] = o.hatch; b.set(q, r, y, "deck").set(q, r, y + 1, o.door || "hatch").set(q, r, y + 2, o.door || "hatch"); }
          (o.cabins || []).forEach(([q, r]) => b.set(q, r, y + 1, "cabin"));
          return b;
        },
      };
      return b;
    }
    const fromRows = rows => { const b = B(); rows.forEach(([c, ring], y) => { b.core(y, c); if (ring) b.ring1(y, ring); }); return b.m; };
    const PRESETS = {
      orbit: () => fromRows([
        ["chem", { 0: "srb", 2: "srb", 4: "srb", 1: "fin", 3: "fin", 5: "fin" }],
        ["tank", { 0: "srb", 2: "srb", 4: "srb" }], ["tank", { 0: "srb", 2: "srb", 4: "srb" }], ["tank"],
        ["dec"], ["ntr"], ["tank"], ["tank"], ["pod"]]),
      amlander: () => {
        const b = B();
        b.core(0, "am").sym(0, 1, 0, 3, "am").sym(0, 2, -1, 3, "legs");
        b.disc(1, 1, "tank");
        b.storey(2, 2, { bottom: true, hatch: [2, 0], door: "airlock", cabins: [[-1, 0], [0, -1], [1, -1]] });
        b.disc(5, 2, "hull").core(5, "pod");
        return b.m;
      },
      // not one of the page's presets: its fusion tier is drawn as a sprite on the course map, so
      // this is a fusion ship stacked from the page's own parts the way its presets are written
      fusion: () => {
        const b = B();
        b.disc(0, 1, "fusion");
        for (let y = 1; y <= 9; y++) b.disc(y, 1, "tank");
        b.disc(10, 1, "dec");
        b.storey(11, 2, { bottom: true, hatch: [2, 0], door: "airlock", cabins: [[-1, 0], [0, -1], [1, -1]] });
        b.disc(14, 2, "hull").core(14, "pod");
        return b.m;
      },
    };
    function walkOf(map) {
      const kd = (q, r, y) => KIND(map.get(key(q, r, y)));
      const clear = (q, r, y) => !!CLEAR[kd(q, r, y)];
      const isPlace = (q, r, y) => y >= 0 && hexDist(q, r) <= RING && clear(q, r, y) && clear(q, r, y + 1)
        && (kd(q, r, y) === "ladder" || (y > 0 && (kd(q, r, y - 1) === "floor" || kd(q, r, y - 1) === "ladder")));
      const places = new Set(), P = [];
      for (const c of cellList(map)) {
        const k = KIND(c.p);
        for (const y of k === "floor" ? [c.y + 1] : k === "ladder" ? [c.y, c.y + 1] : []) {
          const id = key(c.q, c.r, y); if (!places.has(id) && isPlace(c.q, c.r, y)) { places.add(id); P.push([c.q, c.r, y]); }
        }
      }
      return { places, P };
    }
    const tex = (n, rx = 1, ry = rx) => png("ship-tiers/" + n + ".png", rx, ry);
    let PM = null;
    function partMats() {
      if (PM) return PM;
      const T = (n, rx = 6, ry = 1) => tex(n, rx, ry);
      PM = {
        pod: std({ map: T("tex-pod", 6, 1) }), tank: std({ map: T("tex-tank", 6, 1) }), engine: std({ map: T("tex-engine", 6, 1), metalness: 0.3, roughness: 0.6 }),
        hazard: std({ map: T("tex-hazard", 6, 0.5) }), fin: std({ map: T("tex-fin", 2, 2) }), booster: std({ map: T("tex-booster", 6, 1) }),
        ntr: std({ map: T("tex-ntr", 6, 1) }), fusion: std({ map: T("tex-fusion", 6, 1), emissive: 0x0a3540, emissiveMap: T("tex-fusion", 6, 1) }),
        am: std({ map: T("tex-am", 6, 1), emissive: 0x401030, emissiveMap: T("tex-am", 6, 1) }),
        dark: std({ map: T("tex-engine", 6, 1), color: 0x7a8890 }), red: std({ map: T("tex-fin", 6, 1) }),
        glass: std({ color: 0x74effe, emissive: 0x1096c3, emissiveIntensity: 0.6, roughness: 0.3 }),
        hull: std({ map: T("tex-hull", 3, 1) }),
        deck: std({ map: T("tex-deck", 2, 2), metalness: 0.2, roughness: 0.7 }), cabin: std({ map: T("tex-cabin", 2, 1) }),
        plank: std({ map: tex("plank", 1, 0.5) }), rail: std({ map: T("tex-engine", 1, 4), color: 0xbfcad7 }),
        door: std({ map: T("tex-hull", 1, 1), color: 0x8a96a0 }),
        window: new THREE.MeshStandardMaterial({ color: 0x2c4a5a, emissive: 0xffc070, emissiveIntensity: 0.5, roughness: 0.25 }),
      };
      return PM;
    }
    const GEO = {};
    const prismGeo = (r, h, top = r) => GEO["p" + r + "," + h + "," + top] || (GEO["p" + r + "," + h + "," + top] = new THREE.CylinderGeometry(top, r, h, 6));
    const boxGeo = (x, y, z) => GEO["b" + x + "," + y + "," + z] || (GEO["b" + x + "," + y + "," + z] = new THREE.BoxGeometry(x, y, z));
    // partMesh, less the plumes (an engine's bell still hangs from its gimbal)
    function partMesh(p, ctx = {}) {
      const M = partMats(), g = new THREE.Group();
      const add = (geo, mat, y, extra) => { const m = new THREE.Mesh(geo, mat); m.position.y = y; m.castShadow = m.receiveShadow = true; if (extra) extra(m); g.add(m); return m; };
      const prism = (r, h, mat, y, top = r) => add(prismGeo(r, h, top), mat, y + h / 2);
      const a = ctx.angle || 0;
      const gimbal = (pivot, rBell, rThroat, mat) => {
        const gb = new THREE.Group(); gb.position.y = pivot; g.add(gb);
        if (mat) { const b = new THREE.Mesh(prismGeo(rBell, pivot, rThroat), mat); b.position.y = -pivot / 2; b.castShadow = b.receiveShadow = true; gb.add(b); }
      };
      const radial = (geo, mat, y, d) => add(geo, mat, y, m => { m.position.x = Math.cos(a) * d; m.position.z = Math.sin(a) * d; m.rotation.y = Math.PI / 2 - a; });
      switch (p) {
        case "pod": prism(HR * 0.98, 0.25, M.dark, 0); prism(HR * 0.95, 0.75, M.pod, 0.25, HR * 0.42); add(boxGeo(0.5, 0.22, 0.08), M.glass, 0.62, m => m.position.z = HR * 0.66); break;
        case "tank": prism(HR, 1, M.tank, 0); break;
        case "chem": prism(HR * 0.9, 0.35, M.pod, 0.65); gimbal(0.65, HR * 0.82, HR * 0.42, M.engine); break;
        case "ntr": prism(HR * 0.75, 0.55, M.ntr, 0.45); gimbal(0.45, HR * 0.6, HR * 0.4, M.engine); break;
        case "dec": prism(HR, 0.3, M.hazard, 0); prism(HR * 0.7, 0.7, M.dark, 0.3); break;
        case "srb":
          prism(HR * 0.78, 1, M.booster, 0);
          if (!ctx.above) add(new THREE.CylinderGeometry(0.05, HR * 0.78, 1.0, 6), M.red, 1.5);
          if (!ctx.below) prism(HR * 0.5, 0.3, M.engine, -0.3, HR * 0.35);
          break;
        case "fin": { const m = add(boxGeo(0.16, 0.95, HR * 1.4), M.fin, 0.48); m.rotation.y = Math.PI / 2 - a; break; }
        case "legs": { const s = new THREE.Group(); s.rotation.y = Math.PI / 2 - a; g.add(s);
          const st = new THREE.Mesh(boxGeo(0.18, 1.6, 0.18), M.dark); st.position.set(0, 0.1, -HR * 0.1); st.rotation.x = -0.55; s.add(st);
          const ft = new THREE.Mesh(prismGeo(0.45, 0.12, 0.4), M.dark); ft.position.set(0, -0.6, HR * 0.38); s.add(ft); st.castShadow = ft.castShadow = true; break; }
        case "fusion": prism(HR, 0.6, M.fusion, 0.4); gimbal(0.4, HR * 0.7, HR * 0.95, M.engine); break;
        case "am": prism(HR, 1, M.am, 0); break;
        case "deck": prism(HR, 0.16, M.deck, 0.84); prism(HR * 0.97, 0.12, M.dark, 0.72); break;
        case "hull":
          prism(HR, 1, M.hull, 0);
          (ctx.portholes || []).forEach(b => add(boxGeo(0.62, 0.5, HW * 1.02), M.window, 0.45, m => m.rotation.y = Math.atan2(Math.cos(b), Math.sin(b))));
          break;
        case "cabin": {
          const s = new THREE.Group(); s.position.set(Math.cos(a) * 0.55, 0, Math.sin(a) * 0.55); s.rotation.y = -a; g.add(s);
          const bunk = new THREE.Mesh(boxGeo(0.95, 0.42, 2.0), M.plank); bunk.position.set(0.15, 0.21, 0); s.add(bunk);
          const bl = new THREE.Mesh(boxGeo(0.9, 0.14, 1.5), M.cabin); bl.position.set(0.15, 0.49, 0.22); s.add(bl);
          const pil = new THREE.Mesh(boxGeo(0.7, 0.14, 0.38), M.pod); pil.position.set(0.15, 0.49, -0.72); s.add(pil);
          const lk = new THREE.Mesh(boxGeo(0.55, 1.0, 0.6), M.door); lk.position.set(0.25, 0.5, 1.05); s.add(lk);
          break;
        }
        case "ladder": {
          const s = new THREE.Group(); s.rotation.y = -a + Math.PI / 4; g.add(s);
          for (const x of [-0.32, 0.32]) { const r = new THREE.Mesh(boxGeo(0.08, 1, 0.08), M.rail); r.position.set(x, 0.5, 0); s.add(r); }
          for (const y of [0.17, 0.5, 0.83]) { const r = new THREE.Mesh(boxGeo(0.64, 0.05, 0.06), M.hazard); r.position.set(0, y, 0); s.add(r); }
          break;
        }
        case "hatch": case "airlock": {
          prism(HR, 1, M.hull, 0);
          const upper = ctx.belowSame, d = HW / 2 + 0.03;
          radial(boxGeo(1.25, 1.0, 0.08), M.door, 0.5, d);
          radial(boxGeo(1.25, 1.0, 0.08), M.door, 0.5, -d);
          if (!upper) radial(boxGeo(1.45, 0.12, 0.2), M.hazard, 0.06, d);
          else radial(boxGeo(1.45, 0.14, 0.2), M.hazard, 0.93, d);
          break;
        }
      }
      return g;
    }
    function buildCraft(map) {
      const g = new THREE.Group();
      const list = cellList(map), at = (q, r, y) => map.get(key(q, r, y));
      const Wk = list.some(c => PARTS[c.p] && PARTS[c.p].kind) ? walkOf(map) : null;
      for (const c of list) {
        if (!PARTS[c.p]) continue;
        const [x, z] = hexXZ(c.q, c.r);
        const angle = c.core ? 0 : Math.atan2(z, x);
        const ctx = { angle, above: at(c.q, c.r, c.y + 1) === c.p, below: at(c.q, c.r, c.y - 1) === c.p, belowSame: at(c.q, c.r, c.y - 1) === c.p };
        if (c.p === "hull" && Wk) ctx.portholes = NB.filter(([a, b]) => Wk.places.has(key(c.q + a, c.r + b, c.y - 1)) && !map.has(key(c.q - a, c.r - b, c.y))).map(([a, b]) => { const [nx, nz] = hexXZ(a, b); return Math.atan2(nz, nx); });
        const m = partMesh(c.p, ctx);
        m.position.set(x, c.y, z); g.add(m);
      }
      return g;
    }
    const craft = id => buildCraft(PRESETS[id]());
    return { craft };
  })();

  // =============================================================================================
  // stations.html: Meridian Exchange, a still hex hub and a ring of 40 segments
  // =============================================================================================
  const SN = (function () {
    const pix = path => { const t = png("stations/" + path); t.minFilter = THREE.NearestFilter; return t; };
    const TEX = {
      hull: ["tex_hull.png", 4], armour: ["tex_armour.png", 4], red: ["tex_redband.png", 4],
      solar: ["tex_solar.png", 4], hazard: ["tex_hazard.png", 2], glass: ["tex_glass.png", 4], iron: ["iron.png", 1],
    };
    const UP = new THREE.Vector3(0, 1, 0);
    // UVs in metres off each flat face, so a texture keeps its size on a box, a hex prism or a ring segment
    function pixUV(geo, m) {
      if (geo.index) geo = geo.toNonIndexed();
      const P = geo.attributes.position, uv = new Float32Array(P.count * 2), N = new Float32Array(P.count * 3);
      const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), n = new THREE.Vector3(), t = new THREE.Vector3(), e = new THREE.Vector3();
      for (let i = 0; i < P.count; i += 3) {
        a.fromBufferAttribute(P, i); b.fromBufferAttribute(P, i + 1); c.fromBufferAttribute(P, i + 2);
        n.subVectors(b, a).cross(e.subVectors(c, a)).normalize();
        const top = Math.abs(n.y) > 0.7; if (!top) t.crossVectors(UP, n).normalize();
        [a, b, c].forEach((p, k) => {
          uv[(i + k) * 2] = (top ? p.x : p.dot(t)) / m; uv[(i + k) * 2 + 1] = (top ? p.z : p.y) / m;
          N.set([n.x, n.y, n.z], (i + k) * 3);
        });
      }
      geo.setAttribute("uv", new THREE.BufferAttribute(uv, 2)); geo.setAttribute("normal", new THREE.BufferAttribute(N, 3));
      return geo;
    }
    const hexGeo = (r, h, rTop = r) => new THREE.CylinderGeometry(rTop, r, h, 6, 1);
    const GREEN = 0x5dff9a, RED = 0xff4a3a;
    function meridian() {
      const root = new THREE.Group(), mats = {};
      const mat = tex => mats[tex] || (mats[tex] = new THREE.MeshStandardMaterial({ map: pix(TEX[tex][0]), roughness: 0.9, metalness: 0 }));
      const S = {
        part(geo, tex, parent) { const m = new THREE.Mesh(pixUV(geo, TEX[tex][1]), mat(tex)); m.castShadow = m.receiveShadow = true; (parent || root).add(m); return m; },
        box(w, h, d, tex, x, y, z, parent) { const m = S.part(new THREE.BoxGeometry(w, h, d), tex, parent); m.position.set(x, y, z); return m; },
        glow(geo, color, parent) { const m = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ color })); (parent || root).add(m); return m; },
      };
      let seed = 5; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
      const RING_R = 60;
      S.part(hexGeo(10, 74), "hull");
      for (const y of [-41, 41]) S.part(hexGeo(8, 8, 6), "red").position.y = y;
      for (let k = 0; k < 6; k++) { const a = k * Math.PI / 3; const b = S.glow(new THREE.BoxGeometry(1.6, 0.8, 1.6), GREEN); b.position.set(Math.cos(a) * 4.6, 45.6, Math.sin(a) * 4.6); }
      for (let k = 0; k < 6; k++) { const a = k * Math.PI / 3 + Math.PI / 6, m = S.box(7, 12, 7, "hull", Math.cos(a) * 12, 14, Math.sin(a) * 12); m.rotation.y = -a; }
      for (const s of [-1, 1]) { S.box(44, 1.6, 1.6, "iron", s * 31, 30, 0); S.box(34, 0.8, 16, "solar", s * 36, 30, 0); }
      const ring = new THREE.Group(); root.add(ring);
      const SEG = 40, segLen = 2 * Math.PI * RING_R / SEG + 0.3;
      for (let i = 0; i < SEG; i++) {
        const a = (i + 0.5) / SEG * Math.PI * 2, g = new THREE.Group(); g.position.set(Math.cos(a) * RING_R, 0, Math.sin(a) * RING_R); g.rotation.y = -a + Math.PI / 2; ring.add(g);
        S.box(segLen, 9, 13, "hull", 0, 0, 0, g);
        S.box(segLen, 2.2, 1, "red", 0, 3.6, 7, g);
        if (i % 5 === 0) S.box(2.4, 11, 15, "armour", segLen / 2, 0, 0, g);
      }
      for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2 + Math.PI / 4, sp = S.box(RING_R - 16, 3, 3, "iron", Math.cos(a) * (RING_R / 2 + 3), 0, Math.sin(a) * (RING_R / 2 + 3), ring); sp.rotation.y = -a; }
      const win = new THREE.BoxGeometry(2.2, 1.4, 0.4);
      for (let i = 0; i < 72; i++) {
        const a = i / 72 * Math.PI * 2, lit = rnd() < 0.55;
        const w = S.glow(win, lit ? 0xffd28a : 0x1a1f2a, ring); w.position.set(Math.cos(a) * (RING_R + 6.7), (i % 2 ? 0.6 : -1.8), Math.sin(a) * (RING_R + 6.7)); w.rotation.y = -a + Math.PI / 2;
      }
      S.box(1, 14, 1, "iron", 0, -52, 0);
      S.glow(new THREE.BoxGeometry(2, 2, 2), RED).position.set(0, -59.5, 0);
      return root;
    }
    return { meridian };
  })();

  // =============================================================================================
  // the catalogue and the normaliser
  // =============================================================================================
  const BUILD = {
    car: LT.car, steam_train: LT.train, sailing_ship: () => DD.ship("threemaster"), airship: HG.airship,
    aeroplane: () => HG.plane("sharky"), jet: () => HG.plane("dart"), coal_plant: IN.coal, refinery: IN.refinery,
    reactor: IN.fission, rocket: () => ST.craft("orbit"),
    station: SN.meridian, fusion_ship: () => ST.craft("fusion"), antimatter_ship: () => ST.craft("amlander"),
  };
  TECH.ERAS = [
    { name: "Mass transport", items: ["car", "steam_train", "sailing_ship", "airship"] },
    { name: "Flight and industry", items: ["aeroplane", "jet", "coal_plant", "refinery"] },
    { name: "Nuclear and rocketry", items: ["reactor", "rocket"] },
    { name: "Space", items: ["station", "fusion_ship", "antimatter_ship"] },
  ];
  TECH.ids = Object.keys(BUILD);
  // the model in a wrapper group: centred on x and z, its base on y = 0, its largest dimension 1
  TECH.make = id => {
    const f = BUILD[id]; if (!f) throw new Error("tech-kit: no model " + id);
    const inner = f(), out = new THREE.Group(); out.name = "tech:" + id;
    inner.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(inner), size = box.getSize(new THREE.Vector3());
    const s = 1 / Math.max(size.x, size.y, size.z, 1e-6);
    inner.scale.multiplyScalar(s);
    inner.position.set(-(box.min.x + box.max.x) / 2 * s, -box.min.y * s, -(box.min.z + box.max.z) / 2 * s);
    out.add(inner);
    return out;
  };
  window.TECH = TECH;
})();
