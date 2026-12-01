// M41 intro cutscene: checks that need the whole timeline played in order, not a jump to a shot.
// A jump hides state one shot leaves for the next (2026-12-01: Sequoia's fade took the cabin aliens'
// shared materials with it, so they vanished from "The question" in a straight play-through only).
//
//   python3 -m http.server 8766 --directory docs/mockups &   (any server works; UTF-8 for the text)
//   PW=$(npm root -g)/playwright node tools/mockup_intro_cutscene_checks.js output/checks
//
// Writes question.png: the cabin after the whole voyage has played; both aliens must be in it.
const { chromium } = require(process.env.PW || "playwright");
const out = process.argv[2] || ".";
(async () => {
  const b = await chromium.launch({ channel: "chrome", headless: true });
  const p = await b.newPage({ viewport: { width: 1200, height: 900 } });
  const errs = []; p.on("pageerror", e => errs.push(String(e)));
  await p.goto("http://127.0.0.1:" + (process.env.PORT || 8766) + "/intro-cutscene.html#cutscene");
  await p.waitForTimeout(4000);
  const q = await p.evaluate(() => { const V0 = cut._route.V0, VT = cut._route.VT; for (let s = 0; s < V0 + VT; s += 0.05) cut._step(s); return V0 + VT; });
  await p.evaluate(q => cut._at(q + 2), q);
  await p.waitForTimeout(800);
  await p.locator("#stage").screenshot({ path: out + "/question.png" });
  console.log("question at", q.toFixed(1), "s; page errors:", errs.length ? errs : "none");
  await b.close();
})();
