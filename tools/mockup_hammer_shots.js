// M36's Hammer tab (`hammers`, version 19): the hammer and the mallet in
// the hand at rest, at the top of the windup and at the hit, at the house
// (the aimed, forward stroke into a wall, the eave struck from below) and at
// the stone wall (the down stroke onto a course); side views from outside
// the first-person view; pieces half faded in by day and at night; each
// tool in hand; and the page at phone width. The clock is stopped and
// stepped, so each shot is a set moment.
// Usage: NODE_PATH=$(npm root -g) node tools/mockup_hammer_shots.js <tool-motion.html> <out dir>
// The controls it sets through the tab's logic: tier ("mallet", "stone",
// "bronze", "iron"), at ("house", "stone"), mode ("today", "proposed"),
// hold, poses, reset; and the page's Day / Night.
const fs = require("fs"); const { chromium } = require("playwright");
(async () => {
  const [html, out] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  const errors = [];
  async function open(vp) {
    const page = await browser.newPage({ viewport: vp, deviceScaleFactor: 1 });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text().slice(0, 300)); });
    await page.goto(`file://${html}#hammer`);
    await page.waitForFunction(() => window.__toolMotion && window.__toolMotion.views.hammer.logic, null, { timeout: 60000 });
    await page.waitForTimeout(1000);
    return page;
  }
  // From a fresh site: settle, apply `o`, then hold for `secs` (or just
  // step, without hold). `side` renders the same moment from outside the
  // first-person view: beside the eye and a little behind, looking past
  // the tool to the piece.
  async function shot(page, name, o, secs, mode) {
    await page.evaluate(([o, secs, mode]) => {
      const T = window.__toolMotion, v = T.views.hammer, L = v.logic, THREE = T.THREE;
      v.frozen = true; if (!v.running) v.show();
      T.NIGHT.on = !!o.night; for (const id of Object.keys(T.views)) T.views[id].setNight(!!o.night);
      L.set({ hold: false, poses: false }); v.advance(0.8);
      L.set({ mode: o.mode || "proposed", tier: o.tier, at: o.at, reset: true }); v.advance(1.5);
      if (o.piece != null) { L.S.piece = o.piece; v.advance(1.5); }
      if (o.hold) L.set({ hold: true });
      v.advance(secs);
      if (mode === "side") {
        v.hide(); v.cam.updateMatrixWorld(true);
        const st = L.strikeAt(), eye = v.cam.position.clone();
        const fwd = new THREE.Vector3(0, 0, -1).applyQuaternion(v.cam.quaternion); fwd.y = 0; fwd.normalize();
        const right = new THREE.Vector3(-fwd.z, 0, fwd.x);
        const c2 = new THREE.PerspectiveCamera(42, v.canvas.clientWidth / v.canvas.clientHeight, 0.02, 400);
        if (L.S.at === "house") {
          // The piece is across the room from the eye: frame the tool
          // nearest, the wall beyond it.
          const near = eye.clone().addScaledVector(fwd, 0.75);
          c2.position.copy(near).addScaledVector(right, 1.0).addScaledVector(fwd, -0.35); c2.position.y += 0.05;
          c2.lookAt(near.lerp(st.P, 0.12));
        } else {
          const tgt = st.P.clone().lerp(eye, 0.3);
          c2.position.copy(tgt).addScaledVector(right, 1.6).addScaledVector(st.N.clone().setY(0).normalize(), 0.5); c2.position.y += 0.1;
          c2.lookAt(tgt);
        }
        v.renderer.render(v.scene, c2);
      }
    }, [o, secs, mode]);
    await page.waitForTimeout(300);
    const el = await page.$('[data-view="hammer"]');
    if (mode === "hand") {
      const r = await el.boundingBox();
      await page.screenshot({ path: `${out}/${name}.png`, clip: { x: r.x + r.width * 0.4, y: r.y, width: r.width * 0.6, height: r.height } });
    } else if (mode === "page") await page.screenshot({ path: `${out}/${name}.png` });
    else await el.screenshot({ path: `${out}/${name}.png` });
  }
  const page = await open({ width: 1280, height: 720 });
  // The first impact is first_stroke_s (0.23 s) after the press; the hit
  // pose holds just after it. The top of the windup is about 0.16 s in.
  const HIT = 0.25, TOP = 0.16;
  // The hammer at the house: the front wall, then the eave.
  await shot(page, "house-rest", { tier: "stone", at: "house" }, 0.5);
  await shot(page, "house-top", { tier: "stone", at: "house", hold: true }, TOP);
  await shot(page, "house-hit", { tier: "stone", at: "house", hold: true }, HIT);
  await shot(page, "house-hit-side", { tier: "stone", at: "house", hold: true }, HIT, "side");
  await shot(page, "roof-top", { tier: "stone", at: "house", piece: 3, hold: true }, TOP);
  await shot(page, "roof-hit", { tier: "stone", at: "house", piece: 3, hold: true }, HIT);
  // The mallet at the stone wall.
  await shot(page, "stone-rest", { tier: "mallet", at: "stone" }, 0.5);
  await shot(page, "stone-top", { tier: "mallet", at: "stone", hold: true }, TOP + 0.01);
  await shot(page, "stone-hit", { tier: "mallet", at: "stone", hold: true }, HIT);
  await shot(page, "stone-hit-side", { tier: "mallet", at: "stone", hold: true }, HIT, "side");
  // Each tool in hand, early in the windup.
  for (const t of ["mallet", "stone", "bronze", "iron"]) await shot(page, `hand-${t}`, { tier: t, hold: true }, 0.12, "hand");
  // Half faded in: bronze takes 2 strokes on a wall, so half after the
  // first; the mallet takes 3 on a course, so about half just after the
  // second. By day and at night.
  for (const night of [false, true]) {
    const tag = night ? "-night" : "";
    await shot(page, `house-half${tag}`, { tier: "bronze", at: "house", hold: true, night }, 0.5);
    await shot(page, `stone-half${tag}`, { tier: "mallet", at: "stone", hold: true, night }, 0.8);
  }
  // Today: the axe standing still while the count rises.
  await shot(page, "house-today", { mode: "today", tier: "stone", at: "house", hold: true }, 0.8);
  await page.close();
  // Phone width.
  const phone = await open({ width: 390, height: 844 });
  await shot(phone, "phone", { tier: "mallet", at: "stone", hold: true }, 0.8, "page");
  await phone.close();
  console.log("errors:", errors.length ? errors.join("; ") : "none");
  await browser.close();
})();
