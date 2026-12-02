// M15 version 13 (the redraw): the Grow scene at town stage by day and at
// night, your plot beside town land in first person, the Plan scene, and the
// Grow panel at phone width. Serve docs/mockups (the page loads towns/tex/):
//   (cd docs/mockups && python3 -m http.server 8765) &
//   NODE_PATH=$(npm root -g) node tools/mockup_m15_redraw_shots.js http://localhost:8765/towns.html <out dir>
// SwiftShader (software GL): for a container with no GPU only (CLAUDE.md).
const fs = require("fs"); const { chromium } = require("playwright");
(async () => {
  const [url, out] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-gl=swiftshader", "--enable-unsafe-swiftshader"] });
  const errors = [];
  const open = async (vp, hash) => {
    const page = await browser.newPage({ viewport: vp, deviceScaleFactor: 1 });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => { if (m.type() === "error") errors.push("console: " + m.text()); });
    await page.goto(`${url}#${hash}`);
    await page.waitForFunction((h) => typeof SCENE !== "undefined" && SCENE === h, hash, { timeout: 180000 });
    await page.waitForTimeout(2500);
    return page;
  };
  const at = (page, h) => page.evaluate((h) => { document.getElementById("tod").value = h; setTime(h); assignLights(); }, h);
  const snap = async (page, name) => { await page.evaluate(() => assignLights()); await page.waitForTimeout(1200); await page.screenshot({ path: `${out}/${name}.jpg`, type: "jpeg", quality: 85 }); };
  const only = process.env.ONLY ? process.env.ONLY.split(",") : null, want = (n) => !only || only.includes(n);
  {
    const page = await open({ width: 1440, height: 900 }, "grow");
    await page.evaluate(() => __tg.tgReload({ stage: 2 })); await page.waitForTimeout(4000);
    if (want("day")) { await at(page, 15.5); await page.evaluate(() => { const T = __tg; T.setView("overview"); Object.assign(T.ORB, SCENES.grow.orbit, { ty: 2 }); }); await snap(page, "m15-redraw-town-day"); }
    if (want("night")) { await at(page, 22.5); await snap(page, "m15-redraw-town-night"); }
    if (want("plot")) {
      await at(page, 16.5);
      await page.evaluate(() => { teleport(GOTO.you); setView("walk"); });
      await page.waitForTimeout(600); await page.evaluate(() => { tgAim(); document.getElementById("hint").hidden = true; });
      await snap(page, "m15-redraw-plot-day"); console.log("aim", await page.evaluate(() => [document.getElementById("rpAim").hidden, document.getElementById("rpAim").textContent, tgAimCell()]));
      await page.evaluate(() => { const L = __tg.tgLand; window.__land = [L(19, 14), L(22, 14), L(24, 20)]; });
      console.log("land", await page.evaluate(() => window.__land));
    }
    if (want("gate")) { await at(page, 22.5); await page.evaluate(() => { teleport(GOTO.gate); setView("walk"); }); await snap(page, "m15-redraw-gate-night"); }
    await page.close();
  }
  if (want("plan")) {
    const page = await open({ width: 1440, height: 900 }, "plan");
    await at(page, 15.5); await snap(page, "m15-redraw-plan-day");
    await page.close();
  }
  if (want("phone")) {
    const page = await open({ width: 390, height: 844 }, "grow");
    await at(page, 22.5); await snap(page, "m15-redraw-phone-night");
    await page.close();
  }
  await browser.close();
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no page errors");
})();
