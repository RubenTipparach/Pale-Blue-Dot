// M6's Civil works tab (openspec/changes/civil-works): the bridge at every build stage, the culvert,
// the race open and shut, the mill, the retaining wall, the well and the whole valley, by night and
// by day, at desktop width, and the tab at phone width. Serve docs/mockups over http (the textures
// will not load from file://), e.g. `python3 -m http.server 8765` in docs/mockups, then:
// THREE_JS=<three.min.js r128> NODE_PATH=$(npm root -g) node tools/mockup_civil_works_shots.js
//   http://127.0.0.1:8765/building.html docs/screenshots/civil-works [desktop|phone]
// SwiftShader (software GL): for a container with no GPU only (CLAUDE.md); on a desktop with a GPU
// launch with --use-angle=d3d11 --enable-gpu --ignore-gpu-blocklist instead.
const { chromium } = require("playwright"); const fs = require("fs");
(async () => {
  const [url, out, only] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-gl=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage"] });
  const body = fs.readFileSync(process.env.THREE_JS);
  const errors = [];
  for (const [tag, vp] of [["desktop", { width: 1440, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
    if (only && only !== tag) continue;
    const page = await browser.newPage({ viewport: vp, deviceScaleFactor: 1 });
    page.on("pageerror", e => errors.push(tag + " " + String(e)));
    page.on("console", m => { if (m.type() === "error") errors.push(tag + " console " + m.text()); });
    await page.route("**/three.min.js", r => r.fulfill({ body, contentType: "text/javascript" }));
    await page.route("https://fonts.googleapis.com/**", r => r.fulfill({ body: "", contentType: "text/css" }));
    await page.goto(`${url}#civil`); await page.waitForTimeout(2500);
    const shot = async (name, set, wait = 1600) => {
      await page.evaluate(o => __civil.set(o), set); await page.waitForTimeout(wait);
      await page.screenshot({ path: `${out}/${name}-${tag}.jpg`, type: "jpeg", quality: 85, fullPage: tag === "phone" });
    };
    if (tag === "phone") { await shot("civil-stage4-night", { stage: 4, night: true, gate: true, view: "bridge" }); await shot("civil-race-day", { stage: 7, night: false, view: "race" }); continue; }
    for (let s = 0; s <= 7; s++) await shot(`civil-stage${s}-night`, { stage: s, night: true, gate: true, view: "bridge" });
    for (const s of [0, 2, 3, 5, 7]) await shot(`civil-stage${s}-day`, { stage: s, night: false, view: "bridge" });
    for (const s of [2, 3, 4, 7]) await shot(`civil-arch-stage${s}-day`, { stage: s, night: false, view: "arch" });
    await shot("civil-arch-stage7-night", { stage: 7, night: true, view: "arch" });
    for (const t of ["night", "day"]) {
      const night = t === "night";
      await shot(`civil-culvert-${t}`, { stage: 7, night, gate: true, view: "culvert" });
      await shot(`civil-race-open-${t}`, { stage: 7, night, gate: true, view: "race" });
      await shot(`civil-race-shut-${t}`, { stage: 7, night, gate: false, view: "race" });
      await shot(`civil-gate-open-${t}`, { stage: 7, night, gate: true, view: "gate" });
      await shot(`civil-gate-shut-${t}`, { stage: 7, night, gate: false, view: "gate" });
      await shot(`civil-mill-${t}`, { stage: 7, night, gate: true, view: "mill" });
      await shot(`civil-wall-${t}`, { stage: 7, night, view: "wall" });
      await shot(`civil-well-${t}`, { stage: 7, night, view: "well" });
      await shot(`civil-all-${t}`, { stage: 4, night, gate: true, view: "all" });
    }
    await page.close();
  }
  await browser.close();
  if (errors.length) { console.log(errors.join("\n")); process.exitCode = 1; } else console.log("no page errors");
})();
