// M36's Hammer tab (`hammers` task 1.3): each tier in the hand, the stroke's
// keyed poses, a timber house part built, the bench with a peg and a nail,
// today beside proposed, by day and at night, and at phone width. The clock
// is stopped and stepped, so each shot is a set moment.
// Usage: NODE_PATH=$(npm root -g) node tools/mockup_hammer_shots.js <tool-motion.html> <out dir>
const fs = require("fs"); const { chromium } = require("playwright");
(async () => {
  const [html, out] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  const errors = [];
  async function open(vp) {
    const page = await browser.newPage({ viewport: vp });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
    await page.goto(`file://${html}#hammer`);
    await page.waitForFunction(() => window.__toolMotion && window.__toolMotion.views.hammer.logic, null, { timeout: 30000 });
    await page.waitForTimeout(800);
    await page.evaluate(() => { window.__toolMotion.views.hammer.frozen = true; });
    return page;
  }
  // Set the tab's state, step the clock, and shoot the view.
  async function shot(page, name, o, secs, full) {
    await page.evaluate(([o, secs]) => {
      const T = window.__toolMotion, v = T.views.hammer;
      if (o.night != null) { T.NIGHT.on = o.night; for (const id of Object.keys(T.views)) T.views[id].setNight(o.night); }
      v.logic.set(o);
      v.advance(secs);
    }, [o, secs]);
    await page.waitForTimeout(250);
    const el = full ? page : await page.$('[data-view="hammer"]');
    await el.screenshot({ path: `${out}/${name}.png` });
    if (o.close) {
      // A close crop of the work on the bench (the view's middle).
      const r = await (await page.$('[data-view="hammer"]')).boundingBox();
      await page.screenshot({ path: `${out}/${name}-close.png`, clip: { x: r.x + r.width * 0.36, y: r.y + r.height * 0.35, width: r.width * 0.33, height: r.height * 0.39 } });
    }
  }
  const page = await open({ width: 1280, height: 860 });
  // Each tier at rest in the hand, by day.
  for (const t of ["mallet", "stone", "bronze", "iron"]) await shot(page, `hammer-tier-${t}`, { tier: t, mode: "proposed", at: "build", hold: false, poses: false, night: false }, 0.6);
  // The keyed poses (Show poses: REST, TOP, HIT, RECOIL, 1.2 s each).
  const P = ["rest", "top", "hit", "recoil"];
  for (let i = 0; i < 4; i++) await shot(page, `hammer-pose-${P[i]}`, { tier: "iron", poses: true, poseT: i * 1.2 + 0.3, night: false }, 0.01);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ poses: false }));
  // Building: held through two walls and into the third, with the mallet and
  // with the iron hammer; mid-hit and mid-windup.
  await shot(page, "hammer-build-mallet-hit", { tier: "mallet", at: "build", hold: true, night: false }, 2.73 + 0.015);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  await shot(page, "hammer-build-iron-windup", { tier: "iron", at: "build", hold: true, night: false }, 1.23 + 0.12);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  // Today: the axe stands still while the count rises.
  await shot(page, "hammer-build-today", { mode: "today", tier: "mallet", at: "build", hold: true, night: false }, 1.2);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false, mode: "proposed" }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  // The bench: a peg, then a nail, part driven.
  await shot(page, "hammer-bench-peg", { at: "bench", fix: "peg", tier: "bronze", hold: true, night: false, close: true }, 0.23 + 0.5 + 0.02);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  await shot(page, "hammer-bench-nail", { at: "bench", fix: "nail", tier: "iron", hold: true, night: false, close: true }, 0.23 + 0.5 + 0.02);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  // Night: the house and the bench by their lanterns.
  await shot(page, "hammer-night-build", { at: "build", fix: "peg", tier: "bronze", hold: true, night: true }, 2.0 + 0.1);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  await page.evaluate(() => window.__toolMotion.views.hammer.advance(0.6));
  await shot(page, "hammer-night-bench", { at: "bench", tier: "iron", hold: true, night: true }, 0.23 + 0.02);
  await page.evaluate(() => window.__toolMotion.views.hammer.logic.set({ hold: false }));
  // The whole page with its controls, and the info modal.
  await shot(page, "hammer-page", { at: "build", tier: "stone", night: false }, 0.5, true);
  await page.close();
  // Phone width.
  const phone = await open({ width: 390, height: 844 });
  await shot(phone, "hammer-phone", { at: "build", tier: "bronze", hold: true, night: false }, 0.23 + 0.5 + 0.015, true);
  await phone.evaluate(() => { window.__toolMotion.views.hammer.logic.set({ hold: false }); document.getElementById("info-open").click(); });
  await phone.waitForTimeout(300);
  await phone.evaluate(() => { const h = [...document.querySelectorAll("#info h3")].find(x => x.textContent.startsWith("The hammer")); if (h) h.scrollIntoView(); });
  await phone.screenshot({ path: `${out}/hammer-phone-info.png` });
  await phone.close();
  console.log("errors:", errors.length ? errors.join("; ") : "none");
  await browser.close();
})();
