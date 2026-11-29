// Stills of M20's EARLY GRID and AUTOMATION tabs (docs/mockups/industry.html#early-grid, #automation;
// early-power design 13, early-automation), headless Chromium at device scale 2. The page is served
// over a local http server so its textures load as they do when published. In a cloud session with no
// GPU this renders on SwiftShader (software); on the desktop use --gpu (CLAUDE.md, "Render on the GPU
// when there is one").
//   node tools/art/early_automation_shots.js [--gpu] [--only=grid,gridclose,auto,phone]
const { chromium } = require("playwright");
const http = require("http");
const fs = require("fs");
const path = require("path");
const ROOT = path.resolve(__dirname, "../..");
const OUT = path.join(ROOT, "docs/screenshots/early-automation");
const gpu = process.argv.includes("--gpu");
const onlyArg = process.argv.find((a) => a.startsWith("--only="));
const only = onlyArg ? onlyArg.slice(7).split(",") : null;
const hx = (q, r) => 2.833 * (q + r / 2), hz = (q, r) => 1.5 * (2.833 / Math.sqrt(3)) * r;
const want = (k) => !only || only.includes(k);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".png": "image/png", ".json": "application/json", ".css": "text/css" };

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const srv = http.createServer((q, r) => {
    const f = path.join(ROOT, "docs/mockups", decodeURIComponent(q.url.split("?")[0].split("#")[0]));
    if (!f.startsWith(path.join(ROOT, "docs/mockups")) || !fs.existsSync(f)) { r.writeHead(404); r.end(); return; }
    r.writeHead(200, { "content-type": TYPES[path.extname(f)] || "application/octet-stream" });
    fs.createReadStream(f).pipe(r);
  }).listen(0);
  const base = `http://127.0.0.1:${srv.address().port}/industry.html`;
  const b = await chromium.launch({ args: gpu ? ["--use-angle=d3d11", "--enable-gpu", "--ignore-gpu-blocklist"] : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  const errs = [];
  const page = async (w, h) => {
    const ctx = await b.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
    const p = await ctx.newPage();
    p.setDefaultTimeout(300000);
    p.on("pageerror", (e) => errs.push(e.message));
    p.on("console", (m) => { if (m.type() === "error") errs.push(m.text()); });
    return p;
  };
  const p = await page(1600, 1000);
  const shot = async (n, full) => { await p.waitForTimeout(900); await p.screenshot({ path: path.join(OUT, n + ".png"), fullPage: !!full }); console.log(n); };
  const go = async (h) => { await p.goto("about:blank"); await p.goto(base + "#" + h); await p.waitForTimeout(3500); };
  const cam = (o) => p.evaluate((o) => { Object.assign(ORB, o); placeCam(); }, o);
  const stage = async (n) => { const el = await p.$(".view"); await p.waitForTimeout(900); await el.screenshot({ path: path.join(OUT, n + ".png") }); console.log(n); };

  if (want("grid")) {
    await go("early-grid"); await shot("early-grid-day");
    await go("early-grid-night"); await shot("early-grid-night");
    await p.evaluate(() => { EARLY.EG.flow = 0.9; side(); }); await stage("early-grid-night-low-flow");
    await p.evaluate(() => { EARLY.EG.flow = 1.2; EARLY.EG.sluice = false; side(); }); await p.waitForTimeout(1500); await stage("early-grid-night-sluice-shut");
    await p.evaluate(() => { EARLY.EG.sluice = true; EARLY.EG.calm = true; side(); }); await stage("early-grid-night-calm");
    await p.evaluate(() => { EARLY.EG.calm = false; side(); });
    await cam({ tx: 0, ty: 2, tz: 12, dist: 17, yaw: 0.25, pitch: 0.35 }); await stage("early-grid-night-farmstead");
    await go("early-grid"); await cam({ tx: 0, ty: 2, tz: 12, dist: 17, yaw: 0.25, pitch: 0.35 }); await stage("early-grid-day-farmstead");
    await cam({ tx: 9, ty: 2, tz: -1, dist: 16, yaw: 0.9, pitch: 0.3 }); await stage("early-grid-day-water-mill");
  }
  if (want("gridclose")) {
    await go("early-grid");
    await cam({ tx: hx(-8, 0), ty: 8, tz: hz(-8, 0), dist: 20, yaw: 0.7, pitch: 0.25 }); await stage("early-grid-day-windmill");
    await cam({ tx: 6.5, ty: 1.2, tz: 12.8, dist: 7, yaw: 0.2, pitch: 0.35 }); await stage("early-grid-day-forge-close");
    await cam({ tx: -8, ty: 1.2, tz: 12.6, dist: 6, yaw: 0.5, pitch: 0.4 }); await stage("early-grid-day-grinder-close");
    await p.click("#tInfo"); await shot("early-grid-info"); await p.keyboard.press("Escape");
  }
  if (want("auto")) {
    await go("automation"); await shot("automation-day");
    await go("automation-night"); await shot("automation-night");
    await p.evaluate(() => { EARLY.AU.saw = true; side(); }); await stage("automation-night-saw-on");
    await p.evaluate(() => { EARLY.AU.saw = false; side(); setRun(true); }); await p.waitForTimeout(2500); await stage("automation-night-running");
    await p.evaluate(() => setRun(false));
    await cam({ tx: -12, ty: 2.5, tz: 4.5, dist: 12, yaw: 0.5, pitch: 0.4 }); await stage("automation-night-grinder-lamp");
    await cam({ tx: -12, ty: 1.8, tz: -7.4, dist: 9, yaw: 1.65, pitch: 0.4 }); await stage("automation-night-belt");
    await go("automation"); await cam({ tx: -11, ty: 2.5, tz: 5, dist: 13, yaw: 0.35, pitch: 0.35 }); await stage("automation-day-grinder-chute-mixer");
    await cam({ tx: 10, ty: 2, tz: -3.2, dist: 13, yaw: 0.35, pitch: 0.25 }); await stage("automation-day-aqueduct-stone");
    await cam({ tx: 2, ty: 1.8, tz: -3.4, dist: 7, yaw: 0.55, pitch: 0.6 }); await stage("automation-day-aqueduct-boats");
    await cam({ tx: 8, ty: 0.8, tz: -8, dist: 13, yaw: 0.25, pitch: 0.55 }); await stage("automation-day-crops-water");
    await cam({ tx: -12.3, ty: 1.8, tz: -7.6, dist: 7.5, yaw: 1.65, pitch: 0.35 }); await stage("automation-day-belt");
    await cam({ tx: 3, ty: 1, tz: 1, dist: 12, yaw: 0.7, pitch: 0.45 }); await stage("automation-day-pen-feeder");
    await cam({ tx: hx(-5, -5) + 4, ty: 5, tz: hz(-5, -5) + 4, dist: 14, yaw: 0.6, pitch: 0.3 }); await stage("automation-day-windmill-floor");
    await cam({ tx: -3, ty: 1, tz: 10.6, dist: 9, yaw: 0.2, pitch: 0.4 }); await stage("automation-day-saw-bench");
    await cam({ tx: 18, ty: 0, tz: 7.4, dist: 7, yaw: 0.6, pitch: 0.5 }); await stage("automation-day-fish-trap");
    await p.click("#tInfo"); await shot("automation-info"); await p.keyboard.press("Escape");
    await go("automation-wood"); await shot("automation-day-wood");
    await cam({ tx: 10, ty: 2, tz: -3.2, dist: 13, yaw: 0.35, pitch: 0.25 }); await stage("automation-day-aqueduct-wood");
    await cam({ tx: 2, ty: 1.8, tz: -3.4, dist: 7, yaw: 0.55, pitch: 0.6 }); await stage("automation-day-aqueduct-wood-boats");
    await go("automation-wood-night"); await cam({ tx: 2, ty: 1.5, tz: -3.5, dist: 20, yaw: 0.4, pitch: 0.4 }); await stage("automation-night-aqueduct-wood");
  }
  if (want("phone")) {
    const q = await page(390, 844);
    for (const h of ["early-grid-night", "automation", "automation-night"]) { await q.goto(base + "#" + h); await q.waitForTimeout(3500); await q.screenshot({ path: path.join(OUT, "phone-" + h + ".png"), fullPage: true }); console.log("phone-" + h); }
  }
  console.log(errs.length ? "ERRORS " + errs.join(" | ") : "no page errors");
  await b.close();
  srv.close();
})();
