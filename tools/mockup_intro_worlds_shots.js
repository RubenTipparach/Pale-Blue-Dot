// M41 versions 25 and 26: screenshots of the METROPOLINE and GARDEN RINGS tabs, each view by day and night,
// on the Mac's GPU (Chrome with Metal through ANGLE; never SwiftShader).
//
//   python3 -m http.server 8766 --directory docs/mockups &
//   PW=$(npm root -g)/playwright node tools/mockup_intro_worlds_shots.js docs/screenshots/m41-v25 [metropoline|rings] [w h]
const { chromium } = require(process.env.PW || "playwright");
const out = process.argv[2] || ".", only = process.argv[3], vw = +process.argv[4] || 1200, vh = +process.argv[5] || 900;
(async () => {
  const b = await chromium.launch({ channel: "chrome", headless: true, args: ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"] });
  const p = await b.newPage({ viewport: { width: vw, height: vh } });
  const errs = []; p.on("pageerror", e => errs.push(String(e))); p.on("console", m => { if (m.type() === "error" || m.type() === "warning") errs.push(m.text()); });
  const base = "http://127.0.0.1:" + (process.env.PORT || 8766) + "/intro-cutscene.html";
  const gpu = async () => p.evaluate(() => { const c = document.createElement("canvas").getContext("webgl"); const e = c.getExtension("WEBGL_debug_renderer_info"); return e ? c.getParameter(e.UNMASKED_RENDERER_WEBGL) : "?"; });
  const tag = vw < 600 ? "-phone" : "";
  for (const [tab, api, views] of [["metropoline", "metroView", ["km", "street", "orbit"]], ["rings", "ringsView", ["orbit", "close", "inside"]]]) {
    if (only && only !== tab) continue;
    await p.goto(base + "#" + tab); await p.waitForTimeout(5000);
    console.log("renderer:", await gpu());
    for (const night of [true, false]) for (const v of views) {
      await p.evaluate(([a, v, n]) => { window[a].setView(v); window[a].setNight(n); }, [api, v, night]);
      await p.waitForTimeout(1500);
      const f = `${out}/${tab}-${v}-${night ? "night" : "day"}${tag}.png`;
      await p.locator("#" + (tab === "metropoline" ? "metro" : "rings") + " .stage").screenshot({ path: f }); console.log(f);
    }
  }
  console.log("page errors:", errs.length ? errs : "none");
  await b.close();
})();
