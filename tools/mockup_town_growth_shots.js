// The towns mockup's Grow and Plan scenes (`town-growth`, M15 version 12):
// each stage by day (15:30) and at 22:30, the town board and the plot its
// house job marks at each stage, the town with its food failing at night,
// the powered houses' stove glow at night, a walk-in view at each stage, and
// the plan table, at desktop width and at phone width.
// Usage: THREE_JS=<path to three.min.js r128> NODE_PATH=$(npm root -g)
// node tools/mockup_town_growth_shots.js <towns.html> <out dir>
// SwiftShader (software GL): for a container with no GPU only (CLAUDE.md).
const fs = require("fs"); const { chromium } = require("playwright");
(async () => {
  const [html, out] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-gl=swiftshader", "--enable-unsafe-swiftshader"] });
  const body = fs.readFileSync(process.env.THREE_JS);
  const errors = [];
  const only = process.env.ONLY ? process.env.ONLY.split(",") : null;
  const want = (n) => !only || only.some((o) => n.includes(o));
  for (const [tag, vp] of [["", { width: 1440, height: 900 }], ["-phone", { width: 390, height: 844 }]]) {
    const page = await browser.newPage({ viewport: vp });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
    await page.route("**/three.min.js", (r) => r.fulfill({ body, contentType: "text/javascript" }));
    await page.goto(`file://${html}#grow`);
    await page.waitForFunction(() => typeof SCENE !== "undefined" && SCENE === "grow" && document.getElementById("loading").hidden, null, { timeout: 180000 });
    await page.waitForTimeout(1200);
    const ready = () => page.waitForFunction(() => document.getElementById("loading").hidden, null, { timeout: 180000 });
    const night = (on) => page.evaluate((on) => { window.__tg.setNight(on); }, on);
    const snap = async (name) => { if (!want(name)) return; await page.evaluate(() => assignLights()); await page.waitForTimeout(900); await page.screenshot({ path: `${out}/${name}${tag}.png` }); };
    const stages = tag ? [1] : [0, 1, 2];
    for (const s of stages) {
      const nm = ["hamlet", "village", "town"][s];
      if (!stages.some((k) => want(`grow-${["hamlet", "village", "town"][k]}`)) && only) break;
      await page.evaluate((s) => window.__tg.tgReload({ stage: s, fail: false }), s); await page.waitForTimeout(100); await ready();
      await page.evaluate(() => { const o = window.__tg.ORB; Object.assign(o, { ty: 2 }, SCENES.grow.orbit); window.__tg.setView("overview"); });
      await night(false); await snap(`grow-${nm}-day`);
      await night(true); await snap(`grow-${nm}-night`);
      if (!tag) {
        await night(false);
        await page.evaluate(() => { teleport(GOTO.road); window.__tg.setView("walk"); });
        await snap(`grow-${nm}-walk-day`);
        await night(true); await snap(`grow-${nm}-walk-night`);
        await night(false);
        await page.evaluate(() => { teleport(GOTO.board); window.__tg.setView("walk"); }); await snap(`grow-${nm}-board-day`);
        await page.evaluate(() => { teleport(GOTO.plot); window.__tg.setView("walk"); }); await snap(`grow-${nm}-job-plot-day`);
      }
    }
    if (!tag) {
      await page.evaluate(() => window.__tg.tgReload({ stage: 1, fail: true })); await page.waitForTimeout(100); await ready();
      await page.evaluate(() => { const o = window.__tg.ORB; Object.assign(o, { ty: 2, tx: GOTO.empty.x, tz: GOTO.empty.z, dist: 40, yaw: -1.6, pitch: 0.55 }); window.__tg.setView("overview"); });
      await night(true); await snap("grow-village-failing-night");
      await night(false); await snap("grow-village-failing-day");
      await page.evaluate(() => window.__tg.tgReload({ stage: 2, fail: false })); await page.waitForTimeout(100); await ready();
      await page.evaluate(() => { teleport(GOTO.mill); window.__tg.setView("walk"); });
      await night(false); await snap("grow-town-mill-day");
      await page.evaluate(() => { teleport(GOTO.green); window.__tg.setView("walk"); });
      await night(true); await snap("grow-town-green-night");
      await page.evaluate(() => { const o = window.__tg.ORB; Object.assign(o, { ty: 2, tx: cx(14, 17), tz: cz(14, 17), dist: 24, yaw: -1.75, pitch: 0.4 }); window.__tg.setView("overview"); });
      await snap("grow-town-stove-night");
    }
    // the plan
    await page.evaluate(() => window.__tg.loadScene("plan")); await page.waitForTimeout(300);
    await page.evaluate(() => { const o = window.__tg.ORB; Object.assign(o, { ty: 2 }, SCENES.plan.orbit); window.__tg.setView("overview"); });
    await night(false); await snap("plan-day");
    // paint a pasture and a street on the 2D plan, as a player would
    if (!tag) {
      const box = await page.locator("#plCanvas").boundingBox();
      await page.click('#plBrushes button[data-b="pasture"]');
      const cell = (c, r) => page.evaluate(([c, r]) => plToPx(c, r), [c, r]);
      for (const [c, r] of [[18, 13], [19, 13], [18, 14], [19, 14]]) { const [x, y] = await cell(c, r); await page.mouse.click(box.x + x, box.y + y); }
      await page.click('#plBrushes button[data-b="street"]');
      for (const [c, r] of [[20, 14], [21, 14], [22, 14]]) { const [x, y] = await cell(c, r); await page.mouse.click(box.x + x, box.y + y); }
      await page.waitForTimeout(600);
      await snap("plan-painted-day");
      await night(true); await snap("plan-night");
      await page.evaluate(() => { teleport(GOTO.plots); window.__tg.setView("walk"); });
      await night(false); await snap("plan-walk-day");
    } else { await night(true); await snap("plan-night"); }
    await page.close();
  }
  console.log("errors:", errors.length ? errors.join("; ") : "none");
  await browser.close();
})();
