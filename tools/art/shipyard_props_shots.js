// Contact sheets of the shipyard's baked props (`vehicle-yards` design 11.1,
// tools/art/shipyard_props.py), by day and at night, for review before they
// ship: headless Chromium draws assets/models/props/shipyard_props.glb with
// three.js r128 from a local page (file://, no server), every prop from two
// sides by day and one at night with its windows and lantern lit, then close
// shots of the details. Software rendering in a cloud session (SwiftShader);
// it shows how they look, never how fast they draw.
//
//   node tools/art/shipyard_props_shots.js [--out=docs/screenshots/shipyard-props] [--scale=2]
//
// three.js and its GLTFLoader are fetched once with curl into a cache folder
// beside the system's temp files, and served to the page from there.
const { chromium } = require("playwright");
const { execSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const ROOT = path.resolve(__dirname, "../..");
const arg = (k, d) => (process.argv.find((a) => a.startsWith(`--${k}=`)) || `=${d}`).split("=")[1];
const OUT = path.resolve(ROOT, arg("out", "docs/screenshots/shipyard-props"));
const SCALE = Number(arg("scale", "2"));
const LIBS = path.join(os.tmpdir(), "pbd-three-r128");
const THREE_URL = "https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js";
const GLTF_URL = "https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/loaders/GLTFLoader.js";

function lib(url, name) {
  fs.mkdirSync(LIBS, { recursive: true });
  const f = path.join(LIBS, name);
  if (!fs.existsSync(f) || fs.statSync(f).size < 1000) execSync(`curl -sfL -o "${f}" "${url}"`);
  return f;
}

const PAGE = (glb, threeJs, gltfJs) => `<!doctype html><html><head><meta charset="utf-8">
<style>body{margin:0;background:#1b1d22;color:#ddd;font:14px VT323,monospace}
#sheet{display:grid;gap:6px;padding:6px}#sheet figure{margin:0}#sheet img{display:block;width:100%}
#sheet figcaption{padding:2px 4px;font-size:13px;color:#bbb}</style>
<script src="file://${threeJs}"></script><script src="file://${gltfJs}"></script></head><body>
<div id="sheet"></div><script>
const W = 640, H = 480;
const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
renderer.setSize(W, H); renderer.setPixelRatio(1);
renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.outputEncoding = THREE.sRGBEncoding;
const tl = new THREE.TextureLoader();
const cache = {};
window.preload = () => Promise.all(["dirt", "iron"].map((n) => tl.loadAsync("file://${ROOT}/assets/textures/settlement/" + n + ".png").then((t) => { cache[n] = t; })));
function tex(name, rep) {
  const t = cache[name].clone(); t.needsUpdate = true;
  t.magFilter = THREE.NearestFilter; t.minFilter = THREE.NearestFilter; t.encoding = THREE.sRGBEncoding;
  t.wrapS = t.wrapT = THREE.RepeatWrapping; t.repeat.set(rep, rep); return t;
}
// The glb comes in as base64 (a file:// fetch is refused); its images load
// from beside it as <img>s, which file:// allows.
window.createImageBitmap = undefined; // so its textures load as <img>s, not by fetch
window.parse = (b64) => new Promise((ok, bad) => {
  const bin = atob(b64), buf = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) buf[i] = bin.charCodeAt(i);
  new THREE.GLTFLoader().parse(buf.buffer, "file://${path.dirname(glb)}/", ok, bad);
});
function scene(night) {
  const s = new THREE.Scene();
  s.background = new THREE.Color(night ? 0x0b1020 : 0x9fb8cc);
  s.fog = new THREE.Fog(s.background, 40, 90);
  const hemi = new THREE.HemisphereLight(night ? 0x2a3550 : 0xcfe0f0, night ? 0x0a0a10 : 0x5a5040, night ? 0.18 : 0.75);
  s.add(hemi);
  const sun = new THREE.DirectionalLight(night ? 0x8090c0 : 0xfff0d8, night ? 0.12 : 1.5);
  sun.position.set(-14, 22, 18); sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048); const c = sun.shadow.camera; c.left = c.bottom = -14; c.right = c.top = 14; c.far = 80;
  sun.shadow.bias = -0.0008; s.add(sun); s.add(sun.target);
  const g = new THREE.Mesh(new THREE.PlaneGeometry(80, 80), new THREE.MeshStandardMaterial({ map: tex("dirt", 40), roughness: 0.95 }));
  g.rotation.x = -Math.PI / 2; g.receiveShadow = true; s.add(g);
  return s;
}
function place(gltf, id, night) {
  const src = gltf.scene.getObjectByName(id);
  const o = src.clone(true);
  o.position.set(0, 0, 0);
  const lamps = [];
  o.traverse((m) => {
    if (!m.isMesh) return;
    m.castShadow = true; m.receiveShadow = true;
    const mat = m.material.clone(); m.material = mat;
    if (mat.map) { mat.map.magFilter = THREE.NearestFilter; mat.map.minFilter = THREE.NearestFilter; }
    if (mat.emissiveMap) {
      mat.emissiveMap.magFilter = THREE.NearestFilter;
      mat.emissive.setRGB(night ? 1.6 : 0, night ? 1.6 : 0, night ? 1.6 : 0);
      if (night) { m.castShadow = false; lamps.push(m); }
    }
  });
  return { o, lamps };
}
function lightLamps(s, o, lamps) {
  o.updateMatrixWorld(true);
  for (const m of lamps) {
    const b = new THREE.Box3().setFromObject(m);
    const c = b.getCenter(new THREE.Vector3());
    // One warm light per glowing mesh, a little out from its middle, as
    // the field's lamps light what is near them.
    const p = new THREE.PointLight(0xffb060, 1.6, 9, 2);
    p.position.copy(c); p.position.y = Math.max(c.y, 0.6);
    s.add(p);
  }
}
function shoot(gltf, id, view, night, opts = {}) {
  const s = scene(night);
  const { o, lamps } = place(gltf, id, night);
  if (opts.hook != null) { const h = o.getObjectByName("gantry_hook"); h.position.y = opts.hook; const r = o.getObjectByName("gantry_rope"); r.scale.y = (o.getObjectByName("gantry_trolley").position.y + 0.3) - opts.hook; }
  if (opts.trolley != null) { const t = o.getObjectByName("gantry_trolley"); const h = o.getObjectByName("gantry_hook"); t.position.x = opts.trolley; h.position.x = opts.trolley + 0.16; }
  s.add(o);
  if (id === "gantry_crane") {
    // Its rails, as the yard's cut lays them (review only: a rail spans two
    // points, so the game generates it).
    for (const x of [-7.36, 7.36]) {
      const r = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.14, 12), new THREE.MeshStandardMaterial({ map: tex("iron", 1), roughness: 0.6 }));
      r.position.set(x, -0.07, 0); r.castShadow = r.receiveShadow = true; s.add(r);
    }
    o.position.y = 0.14; // the rail's top
  }
  if (night) lightLamps(s, o, lamps);
  const box = new THREE.Box3().setFromObject(o);
  const centre = opts.focus ? new THREE.Vector3(...opts.focus) : box.getCenter(new THREE.Vector3());
  const size = opts.radius || box.getSize(new THREE.Vector3()).length() * 0.5;
  const cam = new THREE.PerspectiveCamera(opts.fov || 35, W / H, 0.05, 300);
  const yaw = view.yaw * Math.PI / 180, pitch = view.pitch * Math.PI / 180;
  const dist = size / Math.sin((cam.fov * Math.PI / 180) / 2) * (opts.zoom || 1.0);
  cam.position.set(centre.x + dist * Math.cos(pitch) * Math.sin(yaw), centre.y + dist * Math.sin(pitch), centre.z + dist * Math.cos(pitch) * Math.cos(yaw));
  cam.lookAt(centre);
  renderer.render(s, cam);
  return renderer.domElement.toDataURL("image/png");
}
function sheet(cells, cols) {
  const el = document.getElementById("sheet");
  el.innerHTML = ""; el.style.gridTemplateColumns = "repeat(" + cols + ", " + W + "px)";
  for (const [src, cap] of cells) {
    const f = document.createElement("figure");
    f.innerHTML = '<img src="' + src + '"><figcaption>' + cap + "</figcaption>";
    el.appendChild(f);
  }
}
</script></body></html>`;

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const threeJs = lib(THREE_URL, "three.min.js");
  const gltfJs = lib(GLTF_URL, "GLTFLoader.js");
  const glb = path.join(ROOT, "assets/models/props/shipyard_props.glb");
  const html = path.join(LIBS, "shipyard_props_sheet.html");
  fs.writeFileSync(html, PAGE(glb, threeJs, gltfJs));
  const b = await chromium.launch({ args: ["--allow-file-access-from-files", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  const ctx = await b.newContext({ viewport: { width: 1960, height: 1200 }, deviceScaleFactor: SCALE });
  const p = await ctx.newPage();
  p.setDefaultTimeout(600000);
  const errs = [];
  p.on("pageerror", (e) => errs.push(e.message));
  p.on("console", (m) => { if (m.type() === "error") errs.push(m.text()); });
  await p.goto("file://" + html);
  const b64 = fs.readFileSync(glb).toString("base64");
  await p.evaluate((b64) => Promise.all([window.parse(b64), window.preload()]).then(([g]) => { window.gltf = g; }), b64);
  await p.waitForTimeout(800); // textures
  const ids = ["caisson_gate", "keel_block", "pump_house", "yard_office", "gantry_crane", "coping_lamp"];
  const make = async (name, cells, cols) => {
    await p.evaluate(([cells, cols]) => {
      const out = cells.map(([id, view, night, opts, cap]) => [shoot(window.gltf, id, view, night, opts || {}), cap]);
      sheet(out, cols);
    }, [cells, cols]);
    await p.waitForTimeout(300);
    const el = await p.$("#sheet");
    await el.screenshot({ path: path.join(OUT, name + ".png") });
    console.log(name);
  };
  const front = { yaw: 35, pitch: 18 }, back = { yaw: 215, pitch: 22 }, nightv = { yaw: 25, pitch: 12 };
  for (const [name, list] of [["props-a", ids.slice(0, 3)], ["props-b", ids.slice(3)]]) {
    const cells = [];
    for (const id of list) {
      cells.push([id, front, false, {}, id + " - day, front"]);
      cells.push([id, back, false, {}, id + " - day, back"]);
      cells.push([id, nightv, true, {}, id + " - night"]);
    }
    await make(name, cells, 3);
  }
  await make("details", [
    ["caisson_gate", { yaw: 20, pitch: 25 }, false, { focus: [3.75, 8.3, 0.2], radius: 1.8 }, "caisson_gate - walkway, sluice wheel"],
    ["caisson_gate", { yaw: -30, pitch: 5 }, false, { focus: [3.0, 6.6, -0.5], radius: 3.0 }, "caisson_gate - tide line, straps, heel post"],
    ["keel_block", { yaw: 50, pitch: 25 }, false, { radius: 1.0 }, "keel_block - courses, wedges, end grain"],
    ["pump_house", { yaw: 20, pitch: 10 }, false, { focus: [0, 2.3, 1.6], radius: 1.6 }, "pump_house - walking beam, bob wall"],
    ["yard_office", { yaw: 25, pitch: 8 }, false, { focus: [-1.0, 1.6, 1.4], radius: 1.4 }, "yard_office - porch, door, sign"],
    ["gantry_crane", { yaw: 30, pitch: 10 }, false, { focus: [0, 9.2, 0], radius: 1.6, trolley: 0.0 }, "gantry_crane - trolley, drum"],
    ["gantry_crane", { yaw: 40, pitch: 10 }, false, { focus: [0.16, 4.0, 0], radius: 0.9 }, "gantry_crane - hook block"],
    ["gantry_crane", { yaw: 60, pitch: 15 }, false, { focus: [7.36, 1.0, 0], radius: 2.2 }, "gantry_crane - bogie, wheels on the rail"],
    ["gantry_crane", { yaw: 30, pitch: 12 }, false, { trolley: -4.5, hook: 2.2 }, "gantry_crane - trolley and hook moved by their nodes"],
    ["coping_lamp", { yaw: 30, pitch: 10 }, false, { focus: [0, 2.7, 0], radius: 0.5 }, "coping_lamp - lantern by day"],
    ["coping_lamp", { yaw: 30, pitch: 10 }, true, { focus: [0, 2.0, 0], radius: 1.6 }, "coping_lamp - lit at night"],
    ["pump_house", { yaw: 145, pitch: 8 }, true, {}, "pump_house - night, back and chimney"],
  ], 3);
  if (errs.length) console.log("page errors:\n" + errs.join("\n"));
  await b.close();
})();
