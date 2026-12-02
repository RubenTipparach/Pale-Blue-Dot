// M20's SMELTING tab (industry.html#smelting): openspec/changes/advanced-smelting.
//
// The owner, 2026-12-02: "We need alloy and advanced smelting stuff, create a mock up for the whole
// pipeline. Steel is an alloy between iron and coal", "Glass comes from sand", "helium is a gas that can
// be extracted from underground pockets", "hydrogen should work fgor now, start with hot air baloon
// first", and "create mockups of these recipes through various workbenches and machines".
//
// One works yard on hex ground, each station working its recipe: the game's forge, a steel furnace, a
// glass kiln by a sand heap, a rolling mill and a wire drawer on the early grid's line, a loom, a tar
// kiln, the workbench making control boards, a hot air balloon's burner, an electrolyser filling hydrogen
// tanks and a gas well over a helium pocket shown in a cut-away. Built into the page's one renderer as a
// scene made the first time the tab opens (CLAUDE.md, "One 3D view at a time"), with early.js's kit:
// fitted, bevelled, smooth-shaded shapes, the game's own textures (industry/smelting/game, copied by
// tools/art/smelting_art.py) and new pixel textures drawn by the same script, sampled nearest, no
// outlines. At night the furnaces, kilns and lamps light what is near them and the moon stays dim.
// Fires flicker on their own; machines move only while Run machines is pressed.
(function () {
  "use strict";
  const T = THREE, K = EARLY.KIT;
  const S_ = n => "s:" + n, G = n => "s:game/" + n, E = n => "e:" + n;
  // repeat_m of each texture in industry/smelting
  const REP = { "game/brickdark": 2, "game/iron": 1, "game/anvil": 0.6, "game/forgefire": 1, "game/embers": 1, "game/cloth": 1, "game/cloth2": 1, "game/sailcloth": 2, "game/wool": 1, "game/linen": 1, "game/sand": 2, "game/clay": 2, "game/plaster": 2, "game/plank": 2, "game/timber": 1, "game/rope": 1, "game/hide": 0.6, "game/still_water": 2, "game/basalt": 2, "game/fieldstone": 2, "game/cobble": 2, "game/boards": 2, tex_steel: 1, tex_tar: 1, tex_glassmelt: 1, tex_coal: 1, tex_rubber: 1 };
  const { rbox, lathe, put, boardBetween, heapGeo, motor, pole, lineAng, string, label } = K;

  // ---------------------------------------------------------------- the recipes (design 1 to 4)
  // [inputs, outputs, seconds, kW]; counts per batch. Numbers are recommendations, tuned on this table.
  const I = {
    ore: [S_("mixed-ore"), "Mixed ore"], coal: [G("icon-coal"), "Coal"], copper: [G("icon-copper-ingot"), "Copper ingot"],
    iron: [G("icon-iron-ingot"), "Iron ingot"], tin: [G("icon-tin-ore"), "Tin ore"], bronze: [G("icon-bronze-ingot"), "Bronze ingot"],
    steel: [S_("steel-ingot"), "Steel ingot"], sand: [S_("sand"), "Sand"], glass: [S_("glass"), "Glass"],
    plate: [S_("steel-plate"), "Steel plate"], wire: [G("icon-copper-wire"), "Copper wire"], wool: [G("icon-wool"), "Wool"],
    fibre: [G("icon-fibre"), "Fibre"], cloth: [S_("cloth"), "Cloth"], log: [G("icon-log"), "Log"], tar: [S_("tar"), "Tar"],
    leather: [G("icon-leather"), "Leather"], rubber: [S_("rubber"), "Rubber"], board: [S_("control-board"), "Control board"],
    water: [G("icon-water-bucket"), "Water"], hydrogen: [S_("hydrogen"), "Hydrogen tank"], helium: [S_("helium"), "Helium tank"],
    hot: [S_("hot-air"), "Hot air"], pocket: [S_("gas-well"), "Helium pocket"],
  };
  const STATIONS = [
    { id: "forge", name: "Forge", icon: G("icon-forge"), at: [-16, -8], cam: [0.9, 0.42, 11], tag: "Today's, the start of the line",
      recipes: [[[["ore", 4], ["coal", 2]], [["copper", 2], ["iron", 1], ["tin", 1]], 8, 0], [[["copper", 1], ["tin", 1], ["coal", 1]], [["bronze", 2]], 5, 0]] },
    { id: "steel", name: "Steel furnace", icon: S_("steel-furnace"), at: [-8, -10], cam: [0.5, 0.36, 11], tag: "Steel is iron and coal",
      recipes: [[[["iron", 2], ["coal", 1]], [["steel", 2]], 10, 0]] },
    { id: "mill", name: "Rolling mill", icon: S_("rolling-mill"), at: [0, -10.5], cam: [0.2, 0.36, 10], tag: "Powered: 2.0 kW",
      recipes: [[[["steel", 2]], [["plate", 1]], 6, 2.0]] },
    { id: "wire", name: "Wire drawer", icon: S_("wire-drawer"), at: [7, -10], cam: [-0.2, 0.36, 9], tag: "Powered: 1.0 kW",
      recipes: [[[["copper", 1]], [["wire", 2]], 4, 1.0]] },
    { id: "bench", name: "Workbench", icon: G("icon-workbench"), at: [14, -7.5], cam: [-0.6, 0.42, 8], tag: "The game's bench",
      recipes: [[[["wire", 2], ["plate", 1]], [["board", 1]], 6, 0]] },
    { id: "glass", name: "Glass kiln", icon: S_("glass-kiln"), at: [-15, 3], cam: [1.4, 0.36, 11], tag: "Glass is sand",
      recipes: [[[["sand", 2], ["coal", 1]], [["glass", 1]], 8, 0]] },
    { id: "loom", name: "Loom", icon: S_("loom"), at: [-7, 4.5], cam: [0.6, 0.32, 8], tag: "Wool or fibre",
      recipes: [[[["wool", 3]], [["cloth", 1]], 6, 0], [[["fibre", 4]], [["cloth", 1]], 8, 0]] },
    { id: "tar", name: "Tar kiln", icon: S_("tar-kiln"), at: [0.5, 5], cam: [0.2, 0.36, 9], tag: "Tar, then rubber",
      recipes: [[[["log", 2]], [["tar", 1]], 10, 0], [[["coal", 1]], [["tar", 1]], 6, 0], [[["tar", 1], ["leather", 1]], [["rubber", 1]], 5, 0]] },
    { id: "lys", name: "Electrolyser", icon: S_("electrolyser"), at: [8, 5], cam: [-0.3, 0.36, 9], tag: "Powered: 3.0 kW",
      recipes: [[[["water", 1]], [["hydrogen", 1]], 30, 3.0]] },
    { id: "well", name: "Gas well", icon: S_("gas-well"), at: [15.2, 3.4], look: [19.5, -2.5, 5], cam: [1.05, 0.62, 20], tag: "Over a helium pocket",
      recipes: [[[["pocket", 1]], [["helium", 1]], 60, 0]] },
    { id: "balloon", name: "Hot air balloon", icon: S_("hot-air"), at: [-3, -20], cam: [0.3, 0.3, 24], tag: "Hot air first",
      recipes: [[[["coal", 1]], [["hot", 1]], 60, 0]] },
  ];
  const BY = Object.fromEntries(STATIONS.map(s => [s.id, s]));
  const SM = { view: "yard", station: null };

  // ---------------------------------------------------------------- small shapes
  const L = (S, x, y, z, c, p, R) => { const o = { x, y, z, c: lin(c), p, R, base: p }; S.lights.push(o); return o; };
  const flicker = (S, o, k = 0.12) => S.anim.push(t => { o.p = o.base * (1 + k * Math.sin(t * 7.3 + o.x) * Math.sin(t * 3.1 + o.z)); });
  // goods on a pallet: n ingots in rows
  function ingots(S, x, y, z, k, n = 6, ry = 0) {
    const g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, rbox(1.1, 0.12, 0.8, 0.02, 2), G("boards"));
    const ig = rbox(0.42, 0.14, 0.18, 0.04, 0.5);
    for (let i = 0; i < n; i++) { const row = Math.floor(i / 3), c = i % 3; put(g, ig, k, -0.3 + c * 0.3, 0.12 + row * 0.14, (row % 2 ? 0.12 : -0.12), { ry: row % 2 ? 0.08 : -0.05 }); }
    return g;
  }
  const barrel = (S, parent, x, y, z, k = E("barrel"), s = 1) => put(parent, lathe([[0, 0], [0.26 * s, 0], [0.31 * s, 0.25 * s], [0.32 * s, 0.45 * s], [0.31 * s, 0.65 * s], [0.26 * s, 0.9 * s], [0, 0.9 * s]], 1, 16), k, x, y, z);
  const tankGeo = (r, h) => lathe([[0, 0], [r * 0.8, 0], [r, r * 0.25], [r, h - r * 0.45], [r * 0.7, h - r * 0.08], [r * 0.25, h], [r * 0.18, h + 0.1], [0, h + 0.1]], 1, 18);
  function gasTank(S, parent, x, y, z, tint) {
    put(parent, tankGeo(0.22, 1.25), G("iron"), x, y, z);
    put(parent, lathe([[0.225, 0], [0.225, 0.16], [0, 0.16]], 0.5, 18), "s:game/plaster#" + tint, x, y + 0.6, z, { cast: false });
  }

  // ---------------------------------------------------------------- the stations
  function steelFurnace(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, lathe([[0, 0], [1.35, 0], [1.38, 0.3], [1.2, 1.6], [0.95, 2.6], [0.75, 3.1], [0, 3.15]], 2, 20), G("brickdark"));
    put(g, lathe([[0.55, 0], [0.5, 2.4], [0.58, 2.5], [0.58, 2.65], [0, 2.65]], 2, 16), G("brickdark"), 0, 3.0, 0);
    put(g, rbox(0.86, 0.9, 0.2, 0.04, 0.6), G("iron"), 0, 0.42, 1.18);
    put(g, rbox(0.52, 0.38, 0.06, 0.02, 0.5), "glow:s:tex_glassmelt#ffb070", 0, 0.62, 1.29, { cast: false });
    for (const s of [-1, 1]) put(g, rbox(0.08, 0.08, 0.28, 0.02, 0.3), G("iron"), s * 0.32, 0.9, 1.3);
    // a crucible on its stand, by the door
    put(g, lathe([[0, 0], [0.22, 0], [0.28, 0.32], [0.3, 0.42], [0, 0.42]], 0.5, 16), G("clay"), 1.25, 0, 1.0);
    put(g, lathe([[0, 0.36], [0.25, 0.36], [0, 0.4]], 0.5, 16), "glow:s:tex_glassmelt#ffc070", 1.25, 0, 1.0, { cast: false });
    // the bellows' motor, belted from the line
    const pul = motor(S, g, -1.7, 0, 0.6, Math.PI / 2, null);
    g.updateMatrixWorld(true); const m = g.localToWorld(new T.Vector3(0, 0.7, 1.4));
    const lt = L(S, m.x, m.y, m.z, 0xff8a3d, 1.5, 6); flicker(S, lt);
    const top = g.localToWorld(new T.Vector3(0, 5.7, 0)); puffs(S, top.x, top.y, top.z, PUFF.smoke, { n: 10, rise: 6, size: 0.7, life: 6 });
    S.mach.push((t, dt) => { pul.rotation.x += dt * 8; });
    return g;
  }
  function glassKiln(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, lathe([[0, 0], [1.6, 0], [1.62, 0.4], [1.5, 1.2], [1.15, 1.9], [0.55, 2.35], [0.3, 2.42], [0, 2.44]], 2, 22), G("brickdark"));
    put(g, lathe([[0.32, 0], [0.3, 1.1], [0.36, 1.18], [0, 1.18]], 1, 14), G("brickdark"), 0, 2.3, 0);
    // the glory hole: the melt seen through the mouth
    put(g, lathe([[0, 0], [0.34, 0], [0.34, 0.05], [0, 0.05]], 0.5, 18), "glow:s:tex_glassmelt#ffd080", 0, 0.95, 1.52, { rx: Math.PI / 2, cast: false });
    put(g, lathe([[0.36, 0], [0.42, 0], [0.42, 0.14], [0.36, 0.14]], 0.5, 18), G("iron"), 0, 0.95, 1.5, { rx: Math.PI / 2 });
    // the marver (a cooling table) and a rack of panes
    put(g, rbox(1.1, 0.85, 0.6, 0.04, 1), G("timber"), 1.9, 0, 0.8);
    put(g, rbox(1.1, 0.06, 0.6, 0.02, 1), G("iron"), 1.9, 0.85, 0.8);
    for (let i = 0; i < 5; i++) put(g, rbox(0.04, 0.7, 0.55, 0.01, 0.7), "s:game/still_water#d8f0f8", 1.55 + i * 0.16, 0.95, 0.8, { rz: 0.12 });
    g.updateMatrixWorld(true); const m = g.localToWorld(new T.Vector3(0, 1.0, 1.9));
    const lt = L(S, m.x, m.y, m.z, 0xffa040, 1.6, 6); flicker(S, lt, 0.15);
    const top = g.localToWorld(new T.Vector3(0, 3.55, 0)); puffs(S, top.x, top.y, top.z, PUFF.smoke, { n: 8, rise: 5, size: 0.55, life: 6 });
    return g;
  }
  function rollingMill(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, rbox(2.6, 0.35, 1.2, 0.06, 1), G("fieldstone"));
    for (const s of [-1, 1]) {
      put(g, rbox(0.3, 1.7, 1.0, 0.05, 1), G("iron"), s * 0.75, 0.35, 0);
      put(g, rbox(0.36, 0.18, 1.1, 0.05, 1), G("iron"), s * 0.75, 2.0, 0);
    }
    const roll = () => lathe([[0, -0.68], [0.2, -0.68], [0.24, -0.62], [0.25, 0], [0.24, 0.62], [0.2, 0.68], [0, 0.68]], 1, 22);
    const r1 = put(g, roll(), G("anvil"), 0, 1.05, 0, { rz: Math.PI / 2 }), r2 = put(g, roll(), G("anvil"), 0, 1.55, 0, { rz: Math.PI / 2 });
    // the plate going through, out onto a stack
    put(g, rbox(1.5, 0.04, 0.6, 0.01, 1), S_("tex_steel"), 0, 1.28, 0.9, { ry: Math.PI / 2 });
    ingots(S, x + 1.8, y, z + 0.4, S_("tex_steel"), 6, 0.3);
    const st = new T.Group(); st.position.set(x - 1.9, y, z + 0.2); S.group.add(st);
    for (let i = 0; i < 4; i++) put(st, rbox(1.2, 0.05, 0.8, 0.01, 1), S_("tex_steel"), 0, 0.12 + i * 0.05, 0, { ry: i * 0.04 });
    put(st, rbox(1.3, 0.12, 0.9, 0.02, 2), G("boards"));
    const pul = motor(S, g, 0, 0, -1.2, 0, null);
    S.mach.push((t, dt) => { r1.rotation.x += dt * 2.2; r2.rotation.x -= dt * 2.2; pul.rotation.x += dt * 9; });
    return g;
  }
  function wireDrawer(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    put(g, rbox(2.4, 0.85, 0.8, 0.05, 1), G("timber"));
    put(g, rbox(2.5, 0.08, 0.9, 0.02, 2), G("plank"), 0, 0.85, 0);
    put(g, rbox(0.3, 0.42, 0.34, 0.04, 0.5), G("iron"), -0.8, 0.93, 0);   // the die block
    const drum = put(g, lathe([[0, -0.3], [0.34, -0.3], [0.38, -0.26], [0.32, 0], [0.38, 0.26], [0.34, 0.3], [0, 0.3]], 1, 22), "s:game/iron#e8a070", 0.6, 1.35, 0, { rx: Math.PI / 2 });
    put(g, new T.TubeGeometry(new T.CatmullRomCurve3([new T.Vector3(-1.3, 1.1, 0), new T.Vector3(-0.8, 1.13, 0), new T.Vector3(0.2, 1.25, 0), new T.Vector3(0.45, 1.6, 0)]), 16, 0.02, 5, false), "s:game/iron#e8a070", 0, 0, 0, { cast: false });
    ingots(S, x - 2.0, y, z + 0.2, "s:game/iron#e8a070", 3, -0.2);
    const pul = motor(S, g, 1.4, 0, -0.9, 0, null);
    S.mach.push((t, dt) => { drum.rotation.y += dt * 2; pul.rotation.x += dt * 8; });
    return g;
  }
  function loom(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    for (const [sx, sz] of [[-1, -0.6], [1, -0.6], [-1, 0.6], [1, 0.6]]) put(g, rbox(0.12, 1.7, 0.12, 0.03, 1), G("timber"), sx, 0, sz);
    for (const sz of [-0.6, 0.6]) put(g, rbox(2.12, 0.12, 0.12, 0.03, 1), G("timber"), 0, 1.6, sz);
    // the warp: threads from the back beam to the cloth roll, the woven cloth over the front
    const warp = new T.Mesh(new T.PlaneGeometry(1.8, 1.25), PBD.litMaterial(texOf(G("linen")), 0xffffff, { side: T.DoubleSide, transparent: true, opacity: 0.85 }));
    warp.position.set(0, 1.0, -0.05); warp.rotation.x = -Math.PI / 2 + 0.3; warp.receiveShadow = true; g.add(warp);
    const roll = put(g, lathe([[0, -0.95], [0.16, -0.95], [0.18, -0.9], [0.18, 0.9], [0.16, 0.95], [0, 0.95]], 1, 18), G("cloth2"), 0, 0.82, 0.55, { rz: Math.PI / 2 });
    put(g, lathe([[0, -0.95], [0.08, -0.95], [0.08, 0.95], [0, 0.95]], 1, 12), G("timber"), 0, 1.22, -0.55, { rz: Math.PI / 2 });
    const beater = put(g, rbox(1.9, 0.12, 0.08, 0.02, 1), G("timber"), 0, 1.1, 0.25);
    put(g, rbox(0.7, 0.35, 0.4, 0.04, 1), G("plank"), 1.4, 0, 1.0);    // a bench
    put(g, heapGeo(0.32, 0.25), G("wool"), -1.5, 0, 0.8);
    S.mach.push((t) => { beater.position.z = 0.25 + 0.08 * Math.sin(t * 5); roll.rotation.x = t * 0.2; });
    return g;
  }
  function tarKiln(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    // a clay-sealed mound over a fire pit, its tar running out through a gutter into a pot
    put(g, lathe([[0, 0], [1.5, 0], [1.42, 0.45], [1.1, 1.15], [0.55, 1.62], [0.2, 1.75], [0, 1.76]], 2, 22), G("clay"));
    put(g, lathe([[0.22, 0], [0.18, 0.5], [0, 0.5]], 0.5, 12), G("fieldstone"), 0, 1.6, 0);
    put(g, rbox(0.5, 0.36, 0.08, 0.03, 0.5), "glow:s:game/embers#ff9050", 0, 0.12, 1.46, { cast: false });
    boardBetween(g, G("timber"), [0.6, 0.35, 1.0], [1.4, 0.12, 1.6], 0.2, 0.05, 1);
    put(g, lathe([[0, 0], [0.28, 0], [0.32, 0.36], [0.3, 0.4], [0, 0.4]], 0.5, 16), G("iron"), 1.6, 0, 1.75);
    put(g, lathe([[0, 0.34], [0.29, 0.34], [0, 0.36]], 0.5, 16), S_("tex_tar"), 1.6, 0, 1.75, { cast: false });
    barrel(S, g, -1.5, 0, 1.1, S_("tex_tar"));
    barrel(S, g, -1.9, 0, 0.5, E("barrel"));
    ingots(S, x - 0.4, y, z + 2.3, S_("tex_rubber"), 4, 0.5);
    g.updateMatrixWorld(true); const m = g.localToWorld(new T.Vector3(0, 0.4, 1.8)); const lt = L(S, m.x, m.y, m.z, 0xff7a30, 0.9, 4); flicker(S, lt, 0.2);
    const top = g.localToWorld(new T.Vector3(0, 2.2, 0)); puffs(S, top.x, top.y, top.z, PUFF.smoke, { n: 8, rise: 5, size: 0.6, life: 6 });
    return g;
  }
  function workbench(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    for (const [sx, sz] of [[-0.95, -0.4], [0.95, -0.4], [-0.95, 0.4], [0.95, 0.4]]) put(g, rbox(0.12, 0.85, 0.12, 0.03, 1), G("timber"), sx, 0, sz);
    put(g, rbox(2.2, 0.12, 1.0, 0.03, 2), G("plank"), 0, 0.85, 0);
    put(g, rbox(2.0, 0.08, 0.8, 0.02, 2), G("boards"), 0, 0.25, 0);
    put(g, rbox(0.5, 0.03, 0.34, 0.01, 0.5), S_("control-board"), -0.3, 0.97, 0.05, { ry: 0.2 });
    put(g, rbox(0.5, 0.03, 0.34, 0.01, 0.5), S_("control-board"), 0.35, 0.97, -0.1, { ry: -0.1 });
    put(g, lathe([[0, 0], [0.12, 0], [0.14, 0.04], [0.06, 0.08], [0, 0.08]], 0.3, 14), "s:game/iron#e8a070", 0.8, 0.97, 0.2);
    for (let i = 0; i < 3; i++) put(g, rbox(0.6, 0.04, 0.4, 0.01, 1), S_("tex_steel"), 0.75, 0.25 + 0.08 + i * 0.05, 0);
    return g;
  }
  function electrolyser(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    // a lead-lined trough of water with two plates in it, a hood over each plate drawing its gas off
    put(g, rbox(1.8, 0.8, 1.0, 0.05, 1), G("plank"));
    put(g, rbox(1.6, 0.04, 0.8, 0.01, 1), "s:game/still_water#9fd4f0", 0, 0.72, 0, { cast: false });
    for (const s of [-1, 1]) {
      put(g, rbox(0.06, 0.9, 0.6, 0.02, 0.5), G("iron"), s * 0.4, 0.3, 0);
      put(g, lathe([[0.25, 0], [0.22, 0.25], [0.08, 0.4], [0.06, 0.75], [0, 0.75]], 0.5, 14), G("iron"), s * 0.4, 1.0, 0);
    }
    put(g, new T.TubeGeometry(new T.CatmullRomCurve3([new T.Vector3(-0.4, 1.72, 0), new T.Vector3(-0.4, 2.0, 0), new T.Vector3(-1.4, 1.9, 0.4), new T.Vector3(-1.9, 1.5, 0.6)]), 16, 0.035, 6, false), G("iron"), 0, 0, 0, { cast: false });
    for (let i = 0; i < 4; i++) gasTank(S, g, -1.9 - (i % 2) * 0.5, 0, 0.6 + Math.floor(i / 2) * 0.5, "d05040");
    barrel(S, g, 1.4, 0, 0.6, E("barrel"));
    const bub = [];
    for (let i = 0; i < 8; i++) { const b = new T.Mesh(new T.SphereGeometry(0.025, 6, 4), PBD.litMaterial(null, 0xe8f6ff)); b.position.set((i % 2 ? 0.4 : -0.4) + (i * 0.37 % 0.2) - 0.1, 0.72, (i * 0.23 % 0.4) - 0.2); g.add(b); bub.push(b); }
    S.mach.push((t) => bub.forEach((b, i) => { b.position.y = 0.4 + ((t * 0.6 + i / 8) % 1) * 0.32; }));
    return g;
  }
  function gasWell(S, x, z, ry) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); g.rotation.y = ry; S.group.add(g);
    // a timber derrick, the wellhead and its valve, the pipe down to the pocket, tanks filling beside it
    const H = 6.5;
    for (const [sx, sz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) boardBetween(g, G("timber"), [sx * 1.1, 0, sz * 1.1], [sx * 0.25, H, sz * 0.25], 0.16, 0.16, 1);
    for (const hh of [1.8, 3.6]) { const w = 1.1 - (1.1 - 0.25) * hh / H; for (const [a, b] of [[[-w, hh, -w], [w, hh, -w]], [[w, hh, -w], [w, hh, w]], [[w, hh, w], [-w, hh, w]], [[-w, hh, w], [-w, hh, -w]]]) boardBetween(g, G("timber"), a, b, 0.1, 0.1, 1); }
    put(g, rbox(0.7, 0.14, 0.7, 0.03, 1), G("timber"), 0, H, 0);
    put(g, lathe([[0, 0], [0.22, 0], [0.22, 0.6], [0.3, 0.65], [0.3, 0.8], [0.12, 0.85], [0, 0.85]], 0.5, 16), G("iron"), 0, 0, 0);
    put(g, new T.TorusGeometry(0.18, 0.04, 8, 16), "s:game/plaster#e0b040", 0, 0.95, 0.15);
    put(g, new T.TubeGeometry(new T.CatmullRomCurve3([new T.Vector3(0, 0.2, 0), new T.Vector3(0, -3.8, 0), new T.Vector3(0.5, -4.9, 0.3), new T.Vector3(2.6, -5.0, 1.2)]), 24, 0.08, 8, false), G("iron"), 0, 0, 0, { cast: false });
    for (let i = 0; i < 4; i++) gasTank(S, g, 1.8 + (i % 2) * 0.5, 0, -0.5 + Math.floor(i / 2) * 0.5, "e8c040");
    return g;
  }
  function balloon(S, x, z) {
    const y = S.gAt(x, z), g = new T.Group(); g.position.set(x, y, z); S.group.add(g);
    const lift = 5.2;
    // the envelope: one turned form, cloth, banded in the cloth's two weaves
    const env = lathe([[0, 0], [0.55, 0.05], [1.3, 0.7], [2.3, 2.0], [2.75, 3.4], [2.7, 4.6], [2.2, 5.6], [1.2, 6.3], [0, 6.5]], 2, 24);
    put(g, env, G("sailcloth"), 0, lift + 1.6, 0);
    put(g, lathe([[0.56, 0.06], [1.32, 0.72], [2.31, 2.02], [2.32, 2.1], [1.34, 0.8], [0.58, 0.14]], 1, 24), "s:game/cloth#c84a3a", 0, lift + 1.6, 0, { cast: false });
    // the basket (wicker, one turned shell) and its four ropes to the throat
    put(g, lathe([[0, 0], [0.6, 0], [0.66, 0.1], [0.7, 0.95], [0.64, 0.98], [0.6, 0.12], [0, 0.12]], 0.5, 16), E("reed"), 0, lift, 0);
    for (let i = 0; i < 4; i++) { const a = i * Math.PI / 2 + Math.PI / 4; put(g, new T.TubeGeometry(new T.LineCurve3(new T.Vector3(Math.cos(a) * 0.62, lift + 0.95, Math.sin(a) * 0.62), new T.Vector3(Math.cos(a) * 0.55, lift + 1.66, Math.sin(a) * 0.55)), 2, 0.02, 4, false), G("rope"), 0, 0, 0, { cast: false }); }
    // the burner and its flame
    put(g, lathe([[0, 0], [0.16, 0], [0.18, 0.18], [0.1, 0.25], [0, 0.25]], 0.3, 12), G("iron"), 0, lift + 1.2, 0);
    const flame = put(g, lathe([[0, 0], [0.14, 0.08], [0.1, 0.4], [0, 0.6]], 0.5, 10), "glow:s:tex_glassmelt#ffc060", 0, lift + 1.45, 0, { cast: false });
    const lt = L(S, x, y + lift + 1.6, z, 0xffa040, 1.8, 7.5); flicker(S, lt, 0.2);
    // the burner shows through the cloth: the envelope is lit warm from round it as well as from the throat
    for (let i = 0; i < 3; i++) { const a = i * 2.094 + 0.4; flicker(S, L(S, x + Math.cos(a) * 3.6, y + lift + 3.6, z + Math.sin(a) * 3.6, 0xff9a40, 0.45, 3.4), 0.2); }
    S.anim.push(t => { flame.scale.y = 0.85 + 0.25 * Math.sin(t * 9) * Math.sin(t * 2.3); });
    // tethered to two stakes
    for (const [sx, sz] of [[-3, 1.5], [3, -1.2]]) {
      put(S.group, lathe([[0.06, 0], [0.05, 0.6], [0, 0.65]], 0.5, 8), G("timber"), x + sx, y - 0.1, z + sz);
      put(S.group, new T.TubeGeometry(new T.QuadraticBezierCurve3(new T.Vector3(x + sx, y + 0.5, z + sz), new T.Vector3(x + sx * 0.5, y + lift * 0.4, z + sz * 0.5), new T.Vector3(x + sx * 0.12, y + lift + 0.6, z + sz * 0.12)), 14, 0.02, 4, false), G("rope"), 0, 0, 0, { cast: false });
    }
    return g;
  }

  // ---------------------------------------------------------------- the yard
  function build() {
    const S = newScene("smelting"); S.bulbs = []; S.parked = [];
    const N = 14;
    // the ground: flat grass, a sand patch by the glass kiln, a cut-away trench beside the gas well down to its pocket
    const WQ = [7, 4], trench = (q, r) => { const x = hx(q, r), z = hz(q, r); return x > 17.6 && x < 25 && z > 1 && z < 9; };
    const H = (q, r) => trench(q, r) ? -7 : 0;
    K.ground(S, N, H, (q, r, h) => { const x = hx(q, r), z = hz(q, r); if (Math.hypot(x + 20, z - 5.5) < 4.5) return G("sand"); if (h === 0 && Math.abs(z + 9.5) < 3.2 && x > -19 && x < 17) return G("cobble"); return null; });
    void WQ;
    const GS = new PBD.GeoSet();
    for (const [q, r] of [[-12, -1], [-13, 6], [-6, 12], [11, -12], [-2, -13], [12, 9], [-10, 13], [5, 11]]) K.treeOn(S, GS, q, r);
    for (const [x, z] of [[-12, -5], [3, -6], [11, -4], [-11, 8], [4, 9], [-5, 12]]) lampPost(S, GS, x, 0, z);
    addMeshes(GS, S.group);
    // the helium pocket: a pale lens in the rock, seen through the trench's face
    const pk = BY.well.at;
    const pocket = new T.Mesh(lathe([[0, -0.6], [1.6, -0.45], [2.6, 0], [1.6, 0.45], [0, 0.6]], 1, 22), new T.MeshBasicMaterial({ color: 0xf2e6a8, transparent: true, opacity: 0.55, depthWrite: false }));
    pocket.position.set(pk[0] + 3.0, -5.0, pk[1] + 1.4); pocket.scale.set(1.2, 1.3, 1.1); S.group.add(pocket);
    L(S, pk[0] + 5.5, -4.6, pk[1] + 3.4, 0xf6e6a0, 0.5, 6);
    label(S, "Helium pocket", pk[0] + 3.6, -3.2, pk[1] + 2.4);
    // the line: poles from the east to the powered stations (the early grid's water mill is off to the east)
    const at = (x, z, nb) => pole(S, x, z, { ang: lineAng([x, z], nb) });
    const P0 = at(22, -3, [10, -6.5]), P1 = at(10, -6.5, [2, -7]), P2 = at(2, -7, [10, -6.5]), P3 = at(12, 1.5, [10, -6.5]);
    string(S, P0, P1, 0.5); string(S, P1, P2, 0.5); string(S, P1, P3, 0.4);
    K.wire(S.group, P2.tips[0], [0, 0.8, -11.6], 0.4); K.wire(S.group, P1.tips[1], [7.8, 1.0, -11.0], 0.4); K.wire(S.group, P3.tips[0], [8.6, 1.9, 5.0], 0.3);
    // the stations
    const tagY = { forge: 5, steel: 7, mill: 3.6, wire: 3, bench: 2.6, glass: 4.6, loom: 3, tar: 3.4, lys: 3.4, well: 8, balloon: 15.5 };
    K.forge(S, BY.forge.at[0], BY.forge.at[1], 0.3);
    ingots(S, BY.forge.at[0] + 1.8, 0, BY.forge.at[1] + 1.6, G("iron"), 6, 0.4);
    put(S.group, heapGeo(0.9, 0.55), S_("tex_coal"), BY.forge.at[0] - 2.2, 0, BY.forge.at[1] + 1.2);
    steelFurnace(S, BY.steel.at[0], BY.steel.at[1], 0);
    ingots(S, BY.steel.at[0] + 2.2, 0, BY.steel.at[1] + 0.6, S_("tex_steel"), 6, -0.3);
    put(S.group, heapGeo(0.7, 0.45), S_("tex_coal"), BY.steel.at[0] - 2.0, 0, BY.steel.at[1] + 1.4);
    rollingMill(S, BY.mill.at[0], BY.mill.at[1], 0);
    wireDrawer(S, BY.wire.at[0], BY.wire.at[1], 0);
    workbench(S, BY.bench.at[0], BY.bench.at[1], -0.3);
    glassKiln(S, BY.glass.at[0], BY.glass.at[1], 0.4);
    put(S.group, heapGeo(1.5, 1.0), G("sand"), -20, 0, 5.5);
    loom(S, BY.loom.at[0], BY.loom.at[1], 0.2);
    tarKiln(S, BY.tar.at[0], BY.tar.at[1], 0);
    put(S.group, rbox(1.6, 0.5, 0.6, 0.06, 1), G("timber"), BY.tar.at[0] - 2.6, 0, BY.tar.at[1] - 0.8, { ry: 0.3 });
    electrolyser(S, BY.lys.at[0], BY.lys.at[1], 0);
    gasWell(S, BY.well.at[0], BY.well.at[1], 0);
    balloon(S, BY.balloon.at[0], BY.balloon.at[1]);
    for (const s of STATIONS) label(S, s.name, s.at[0], tagY[s.id], s.at[1]);
    finish(S);
    S.etherLight = true;
    S.cam = { tx: 0, ty: 1, tz: 1, dist: 54, yaw: 0.25, pitch: 0.62 };
    S.status = () => `smelting works | ${STATIONS.length} stations | ${SM.station ? BY[SM.station].name.toLowerCase() : SM.view === "pipeline" ? "the pipeline" : "the yard"}`;
    S.hot = [[S_("steel-ingot"), "Steel ingot", 12], [S_("steel-plate"), "Steel plate", 6], [S_("glass"), "Glass", 8], [S_("cloth"), "Cloth", 10], [S_("tar"), "Tar", 4], [S_("rubber"), "Rubber", 4], [S_("control-board"), "Control board", 3], [S_("hydrogen"), "Hydrogen tank", 2], [S_("helium"), "Helium tank", 1], [S_("hot-air"), "Hot air balloon", 1]];
    S.sel = 0;
    return S;
  }

  // ---------------------------------------------------------------- the pipeline: a layered flow
  const PART_EDGES = [["steel", "aircraft"], ["glass", "aircraft"], ["board", "aircraft"], ["rubber", "aircraft"], ["plate", "airship"], ["cloth", "airship"], ["rubber", "airship"], ["hot", "airship"], ["hydrogen", "airship"], ["helium", "airship"], ["plate", "ship"], ["tar", "ship"], ["cloth", "ship"], ["steel", "ship"], ["glass", "ship"], ["bronze", "ship"]];
  const PARTS = { aircraft: [S_("aircraft-parts"), "Aircraft parts"], airship: [S_("airship-parts"), "Airship parts"], ship: [S_("ship-blocks"), "Ship blocks"] };
  function graph() {
    const nodes = {}, edges = [];
    const node = (id, icon, name, kind) => (nodes[id] = nodes[id] || { id, icon, name, kind, ins: [] });
    for (const s of STATIONS) {
      // a recipe that takes what the same station makes (bronze from the forge's copper, rubber from the
      // kiln's tar) is a second pass through it, drawn as its own node so the flow stays acyclic
      const made = new Set(s.recipes.flatMap(([, outs]) => outs.map(o => o[0])));
      s.recipes.forEach(([ins, outs], i) => {
        const again = ins.some(([k]) => made.has(k)), sid = "st:" + s.id + (again ? ":" + i : "");
        node(sid, s.icon, s.name, "station");
        for (const [k] of ins) { node("i:" + k, I[k][0], I[k][1], "good"); edges.push(["i:" + k, sid]); }
        for (const [k] of outs) { node("i:" + k, I[k][0], I[k][1], "good"); edges.push([sid, "i:" + k]); }
      });
    }
    for (const [k, p] of PART_EDGES) { node("p:" + p, PARTS[p][0], PARTS[p][1], "part"); edges.push(["i:" + k, "p:" + p]); }
    const uniq = [...new Set(edges.map(e => e.join(">")))].map(s => s.split(">"));
    for (const [a, b] of uniq) nodes[b].ins.push(a);
    const depth = {}, d = id => depth[id] != null ? depth[id] : (depth[id] = nodes[id].ins.length ? 1 + Math.max(...nodes[id].ins.map(d)) : 0);
    for (const id in nodes) d(id);
    // the parts sit in the last column
    const last = Math.max(...Object.keys(nodes).filter(id => !id.startsWith("p:")).map(id => depth[id])) + 1;
    for (const id in nodes) if (id.startsWith("p:")) depth[id] = last;
    return { nodes, edges: uniq, depth, cols: last + 1 };
  }
  function drawPipeline(el) {
    const { nodes, edges, depth, cols } = graph(), byCol = Array.from({ length: cols }, () => []);
    for (const id in nodes) byCol[depth[id]].push(id);
    const ICON_ = k => `industry/smelting/${k.slice(2)}.png?v=1`;
    // order each column by the mean row of what feeds it, so lines cross less
    const pos = {};
    byCol.forEach((ids, c) => {
      if (c) ids.sort((a, b) => { const m = id => { const r = nodes[id].ins.filter(x => pos[x] != null).map(x => pos[x]); return r.length ? r.reduce((s, v) => s + v, 0) / r.length : 0; }; return m(a) - m(b); });
      ids.forEach((id, i) => { pos[id] = (i + 0.5) / ids.length; });
    });
    // goods and parts are wide nodes, stations compact icon nodes (goods sit on even columns, stations on odd)
    const wOf = c => c === cols - 1 || c % 2 === 0 ? 122 : 56, GAP = 20, colX = [];
    for (let c = 0, x = 8; c < cols; c++) { colX.push(x); x += wOf(c) + GAP; }
    const W = colX[cols - 1] + wOf(cols - 1) + 8, rowH = 44, Hh = Math.max(...byCol.map(c => c.length)) * rowH + 24 + 22;
    const box = id => { const c = depth[id], st = nodes[id].kind === "station"; return { x: colX[c], y: 34 + pos[id] * (Hh - 46), w: wOf(c), h: st ? 40 : 30 }; };
    const col = { station: "var(--amber)", good: "var(--line)", part: "var(--sky)" };
    const head = c => c === 0 ? "GROUND" : c === cols - 1 ? "PARTS" : c % 2 ? "STATION" : "GOODS";
    let svg = `<svg viewBox="0 0 ${W} ${Hh}" style="width:100%;min-width:900px;height:auto" role="img" aria-label="The smelting pipeline, from the ground to the parts">`;
    for (const [a, b] of edges) { const A = box(a), B = box(b), sx = A.x + A.w, ex = B.x, mx = (sx + ex) / 2; svg += `<path d="M${sx},${A.y} C${mx},${A.y} ${mx},${B.y} ${ex},${B.y}" fill="none" stroke="${b.startsWith("p:") ? "rgba(143,195,216,.6)" : b.startsWith("st:") ? "rgba(240,180,60,.5)" : "rgba(226,206,160,.4)"}" stroke-width="1.5"/>`; }
    for (const id in nodes) {
      const n = nodes[id], B = box(id);
      svg += n.kind === "station"
        ? `<g transform="translate(${B.x},${B.y - 20})"><title>${n.name}</title><rect width="${B.w}" height="40" rx="4" fill="#17150f" stroke="${col.station}"/><image href="${ICON_(n.icon)}" x="${B.w / 2 - 12}" y="1" width="24" height="24" style="image-rendering:pixelated"/><text x="${B.w / 2}" y="36" text-anchor="middle" fill="#ece4d2" font-family="JetBrains Mono, monospace" font-size="9">${n.name.split(" ")[0]}</text></g>`
        : `<g transform="translate(${B.x},${B.y - 15})"><rect width="${B.w}" height="30" rx="4" fill="#17150f" stroke="${col[n.kind]}"/><image href="${ICON_(n.icon)}" x="3" y="3" width="24" height="24" style="image-rendering:pixelated"/><text x="31" y="19" fill="#ece4d2" font-family="JetBrains Mono, monospace" font-size="11">${n.name}</text></g>`;
    }
    byCol.forEach((_, c) => { svg += `<text x="${colX[c]}" y="12" fill="#a89f8a" font-family="Barlow Condensed, sans-serif" font-size="12" letter-spacing="1.5">${head(c)}</text>`; });
    svg += `</svg>`;
    el.innerHTML = svg;
  }
  function flowEl() {
    let el = document.getElementById("smeltFlow");
    if (!el) { el = document.createElement("div"); el.id = "smeltFlow"; el.className = "sflow"; document.getElementById("stage").appendChild(el); }
    return el;
  }

  // ---------------------------------------------------------------- the side panel
  const chip = ([k, n]) => `<span class="chip">${img(I[k][0])}${n} ${I[k][1]}</span>`;
  const recipeRows = s => s.recipes.map(([ins, outs, t, kw]) => `<div class="srec">${ins.map(chip).join("")}<span class="sarr">&rarr;</span>${outs.map(chip).join("")}<div class="smeta">${t} s${kw ? ` &middot; ${kw.toFixed(1)} kW` : ""}</div></div>`).join("");
  function aimAt(id) { const s = BY[id], [yaw, pitch, dist] = s.cam, [tx, ty, tz] = s.look || [s.at[0], id === "balloon" ? 6 : 1.2, s.at[1]]; Object.assign(ORB, { tx, ty, tz, yaw, pitch, dist }); }
  function fly(id) {
    SM.station = id; SM.view = "yard";
    if (id) aimAt(id); else Object.assign(ORB, CUR.cam);
    placeCam(); history.replaceState(null, "", "#" + hashFor()); side($("side"));
  }
  function side(el) {
    const s = SM.station && BY[SM.station], pipe = SM.view === "pipeline";
    el.innerHTML = `<div class="field"><span>View</span><div class="seg"><button class="btn" id="smYard" aria-pressed="${!pipe}">Works yard</button><button class="btn" id="smPipe" aria-pressed="${pipe}">Pipeline</button></div></div>
      <div class="field"><span>Stations</span><div class="gens" style="grid-template-columns:repeat(4,1fr)">${STATIONS.map(x => `<button data-sm="${x.id}" aria-pressed="${x.id === SM.station}" title="${x.name}">${img(x.icon)}${x.name.split(" ")[0]}</button>`).join("")}</div>
      <button class="btn" id="smAll">Whole yard</button></div>
      ${s ? `<div class="field"><span>${s.name} &middot; ${s.tag}</span><div class="srecs">${recipeRows(s)}</div></div>` : `<div class="field"><span>Every recipe</span><div class="srecs">${STATIONS.map(x => `<div class="sst">${img(x.icon)}<b>${x.name}</b></div>${recipeRows(x)}`).join("")}</div></div>`}`;
    const fe = flowEl(); fe.hidden = !pipe; if (pipe) drawPipeline(fe);
    $("smYard").addEventListener("click", () => { SM.view = "yard"; history.replaceState(null, "", "#" + hashFor()); side(el); status(); });
    $("smPipe").addEventListener("click", () => { SM.view = "pipeline"; history.replaceState(null, "", "#" + hashFor()); side(el); status(); });
    $("smAll").addEventListener("click", () => fly(null));
    for (const b of el.querySelectorAll("[data-sm]")) b.addEventListener("click", () => fly(b.dataset.sm));
    status();
  }
  // the flow overlay belongs to this tab only
  window.addEventListener("hashchange", () => { const fe = document.getElementById("smeltFlow"); if (fe && !location.hash.startsWith("#smelting")) fe.hidden = true; });

  // ---------------------------------------------------------------- the notes, for the info modal
  const rTable = () => STATIONS.map(s => s.recipes.map(([ins, outs, t, kw], i) => `<tr><td>${i ? "" : `<span class="chip">${img(s.icon)}${s.name}</span>`}</td><td>${ins.map(chip).join("")}</td><td>${outs.map(chip).join("")}</td><td class="num">${t} s</td><td class="num">${kw ? kw.toFixed(1) + " kW" : "fire"}</td></tr>`).join("")).join("");
  const NOTES = {
    get smelting() { return notes(); },
  };
  const notes = () => `<section><div class="sec-head"><div class="eyebrow">Smelting &middot; openspec/changes/advanced-smelting</div><h2>Alloys and the materials of mass transit</h2>
      <p class="lede">The owner, 2026-12-02: <q>We need alloy and advanced smelting stuff, create a mock up for the whole pipeline. Steel is an alloy between iron and coal</q>, <q>Glass comes from sand</q>, <q>helium is a gas that can be extracted from underground pockets</q>, <q>hydrogen should work fgor now, start with hot air baloon first, since it requires just basic hot air</q>, and <q>create mockups of these recipes through various workbenches and machines</q>. Ships' and airships' parts cost steel, glass, cloth, rubber, control boards and plate, never stand-ins for them; this tab is where each comes from. Everything here is proposed, not built.</p>
      <div class="cards">
        <div class="card"><h3>Works yard</h3><p>Each station works its recipe, raw goods by it, finished goods out. <b>Stations</b> flies the view to one and lists its recipes. <b>Run machines</b> turns the mill's rolls, the drawer's drum, the loom and the electrolyser's bubbles; fires and furnaces flicker on their own. Day and night: at night the furnaces, the glass kiln's mouth, the tar kiln, the balloon's burner and the lamp posts light what is near them, and the moon stays dim.</p></div>
        <div class="card"><h3>Pipeline</h3><p>The flow from the ground (ore, coal, sand, wool, fibre, logs, leather, water, a helium pocket) through each station to the materials and on to the parts they feed: aircraft parts, airship parts and ship blocks (vehicle-yards design 9, the hangar and drydock mockups' parts). Columns are steps: a thing sits one column after the last thing it is made from.</p></div>
        <div class="card"><h3>Lifting gas, in the owner's order</h3><p><b>Hot air first:</b> a balloon of cloth with a wicker basket and a coal burner, no gas made anywhere. <b>Hydrogen next:</b> an electrolyser on the early grid's line splits water, 3 kW, a tank in 30 s. <b>Helium later:</b> a pocket under the ground, found as oil is (the Oil tab), and a gas well over it filling tanks; shown here in a cut-away beside the well.</p></div>
        <div class="card"><h3>Power</h3><p>The rolling mill (2.0 kW), the wire drawer (1.0 kW) and the electrolyser (3.0 kW) hang on the early grid's line, sharing its supply as the grinder and the mixer do. The steel furnace's bellows has a motor too. Furnaces and kilns burn coal.</p></div>
      </div>
      <h3 style="margin-top:18px">Every recipe</h3><p class="note">Counts per batch and times are recommendations, to be tuned on this table.</p>
      <div class="tbl"><table><thead><tr><th>Station</th><th>In</th><th>Out</th><th>Time</th><th>Runs on</th></tr></thead><tbody>${rTable()}</tbody></table></div>
      <h3 style="margin-top:18px">The art</h3><p class="note">The game's own, copied byte for byte (<span class="src">docs/mockups/industry/smelting/game/README.md</span>): fire brick, iron, the anvil, embers, cloth, sailcloth, wool, linen, sand, clay, plank, timber, rope, still water, and the pack's icons for coal, ore, ingots, wool, fibre, logs, leather, copper wire, the forge and the workbench. New for this tab, pixel art drawn by <span class="src">tools/art/smelting_art.py</span> in the game's palette: the icons for steel, plate, glass, cloth, tar, rubber, control boards, the gases and the new stations (16 px, the UI's 1 px outline), and the steel, tar, rubber, coal and glass-melt textures (32 px, no outline). Screenshots in <span class="src">docs/screenshots/mockup-smelting/</span> were rendered in software (SwiftShader) in a cloud session: they show the look, not the frame rate.</p>
      <div class="qs">
        <div class="q"><h3>Open: the chain's length</h3><p>A wing is steel and cloth: ore to the forge, iron to the steel furnace, wool to the loom, two stations each. A control board is three: ore, copper to the wire drawer, steel to the rolling mill, then the bench. <span class="rec"><b>Recommended:</b> keep it, and let the automation tab's hoppers and chutes chain the stations.</span></p></div>
        <div class="q"><h3>Open: coal for every fire</h3><p>Every furnace and kiln burns coal; charcoal could stand in for it. <span class="rec"><b>Recommended:</b> charcoal burns in every fire too, so a player with no coal seam is not stuck.</span></p></div>
      </div></section>`;

  const flags = tab => tab !== "smelting" ? "" : (SM.view === "pipeline" ? "-pipeline" : "") + (SM.station ? "-" + SM.station : "");
  function read(tab, parts) { SM.view = parts.includes("pipeline") ? "pipeline" : "yard"; SM.station = STATIONS.map(s => s.id).find(id => parts.includes(id)) || null; }
  // after the scene is shown, put the camera on the station the link names
  function aim() { if (SM.station) { aimAt(SM.station); placeCam(); } }
  window.SMELT = { REP, build, side, NOTES, flags, read, aim, SM, STATIONS, TABS: ["smelting"] };
})();
