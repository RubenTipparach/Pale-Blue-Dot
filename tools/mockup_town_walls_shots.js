// M6's Town walls tab (openspec/changes/building-planner, design 13 to 22): the stone wall with towers
// at every build stage, each preset finished, the gate, the corner, the walk and the well, by night and
// by day, a change mid-build, the tab at phone width, and the other tabs opened to check they load.
// Serve docs/mockups over http (the textures will not load from file://), e.g.
// `python3 -m http.server 8765` in docs/mockups, then:
// THREE_JS=<three.min.js r128> NODE_PATH=$(npm root -g) node tools/mockup_town_walls_shots.js
//   http://127.0.0.1:8765/building.html docs/screenshots/town-walls [desktop|phone|tabs]
// SwiftShader (software GL): for a container with no GPU only (CLAUDE.md); on a desktop with a GPU
// launch with --use-angle=d3d11 --enable-gpu --ignore-gpu-blocklist instead.
const { chromium } = require("playwright"); const fs = require("fs");
(async () => {
  const [url, out, only] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-gl=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage"] });
  const body = fs.readFileSync(process.env.THREE_JS);
  const errors = [];
  const open = async (vp, tag, hash) => {
    const page = await browser.newPage({ viewport: vp, deviceScaleFactor: 1 });
    page.on("pageerror", e => errors.push(tag + " " + String(e)));
    page.on("console", m => { if (m.type() === "error") errors.push(tag + " console " + m.text()); });
    await page.route("**/three.min.js", r => r.fulfill({ body, contentType: "text/javascript" }));
    await page.route("https://fonts.googleapis.com/**", r => r.fulfill({ body: "", contentType: "text/css" }));
    await page.goto(`${url}#${hash}`); await page.waitForTimeout(2500);
    return page;
  };
  const RING = [[7, 0], [0, 7], [-7, 7], [-7, 0], [0, -7], [7, -7]];
  for (const [tag, vp] of [["desktop", { width: 1440, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
    if (only && only !== tag) continue;
    const page = await open(vp, tag, "walls");
    const shot = async (name, set, wait = 1500) => {
      await page.evaluate(o => __walls.set(o), set); await page.waitForTimeout(wait);
      await page.screenshot({ path: `${out}/${name}-${tag}.jpg`, type: "jpeg", quality: 85, fullPage: tag === "phone" });
    };
    if (tag === "phone") { await shot("walls-stage3-night", { preset: "towers", stage: 3, night: true, view: "gate" }); await shot("walls-finished-day", { preset: "towers", stage: 7, night: false, view: "all" }); await page.close(); continue; }
    for (let s = 0; s <= 7; s++) await shot(`walls-towers-stage${s}-night`, { preset: "towers", stakes: RING, closed: true, gateShift: 0, stage: s, night: true, view: "gate" });
    for (const s of [0, 2, 4, 7]) await shot(`walls-towers-stage${s}-day`, { preset: "towers", stage: s, night: false, view: "gate" });
    for (const p of ["palisade", "stone", "towers"]) for (const t of ["day", "night"]) {
      await shot(`walls-${p}-finished-${t}`, { preset: p, stage: 7, night: t === "night", view: "gate" });
      await shot(`walls-${p}-all-${t}`, { preset: p, stage: 7, night: t === "night", view: "all" });
    }
    for (const t of ["day", "night"]) {
      const night = t === "night";
      await shot(`walls-inside-${t}`, { preset: "towers", stage: 7, night, view: "inside" });
      await shot(`walls-corner-${t}`, { preset: "towers", stage: 7, night, view: "corner" });
      await shot(`walls-walk-${t}`, { preset: "towers", stage: 7, night, view: "walk" });
      await shot(`walls-stone-stairs-${t}`, { preset: "stone", stage: 7, night, view: "inside" });
      await shot(`walls-well-${t}`, { preset: "towers", stage: 7, night, wellHouse: false, view: "well" });
      await shot(`walls-wellhouse-${t}`, { preset: "towers", stage: 7, night, wellHouse: true, view: "well" });
    }
    await shot("walls-doors-shut-night", { preset: "towers", stage: 7, night: true, doors: false, wellHouse: false, view: "gate" });
    // a change mid-build: the east stake pulled in two cells with the wall at its walk
    await shot("walls-midbuild-before-day", { preset: "towers", stakes: RING, stage: 3, night: false, doors: true, view: "all" });
    await page.evaluate(() => __walls.set({ stakes: [[7, 0], [0, 7], [-7, 7], [-7, 0], [0, -7], [5, -5]] })); await page.waitForTimeout(800);
    await page.screenshot({ path: `${out}/walls-midbuild-after-day-${tag}.jpg`, type: "jpeg", quality: 85 });
    await shot("walls-open-line-day", { preset: "stone", stakes: [[-7, 7], [-7, 0], [0, -7], [7, -7]], closed: false, stage: 7, night: false, view: "all" });
    await page.close();
  }
  if (!only || only === "tabs") for (const hash of ["planner", "site", "builder"]) { const p = await open({ width: 1440, height: 900 }, hash, hash); await p.screenshot({ path: `${out}/tab-${hash}-desktop.jpg`, type: "jpeg", quality: 70 }); await p.close(); }
  await browser.close();
  if (errors.length) { console.log(errors.join("\n")); process.exitCode = 1; } else console.log("no page errors");
})();
