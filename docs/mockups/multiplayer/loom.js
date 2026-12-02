// loom.js: the LOOM tab of docs/mockups/multiplayer.html (openspec/changes/clothing, task 1.1): the
// loom and its cuts, the wardrobe, and the dye station's painter, in a workshop lit by its own lamps.
//
// - The figure is the player's own (character.js's look when that tab has been opened, else its
//   roll), drawn by M5's townsperson kit (figure-kit.js, FK.friend). Its shirt and trousers are
//   textured with the worn garments' 16 x 16 tiles: the shirt's meshes (torso and sleeves) and the
//   trousers' (hips and legs) are found by sentinel colours and given UVs projected from the front,
//   so the painter's canvas is the garment as seen from the front, and its back takes the same tile.
// - The painter's canvas IS that tile: a pixel painted is written to the tile's canvas texture and
//   shows on the figure in the same frame. Cells no front face of the garment covers are shaded.
// - The palette is Sweaft-64's (the balatro-pixel-art kit's), a row of colours per dye; a dye not in
//   the sample pack locks its row. Painting uses no dye.
// - The loom, the vat and the rack are shaped, smooth-shaded forms lofted along curves (board edges
//   are bevelled creases), textured with the game's settlement set and the clothing art drawn by
//   tools/art/clothing_art.py. One 3D view, made when the tab first opens and stopped when hidden.
//   Nothing turns on its own: drag (or the arrow keys) turns the view, the wheel or a pinch zooms.
"use strict";
(function () {
  const $ = id => document.getElementById(id);
  const v = (x, y, z) => new THREE.Vector3(x, y, z);
  const lin = hex => new THREE.Color(hex).convertSRGBToLinear();
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
  const ART = PBD.base + "clothing/";
  const icon = (name, alt) => h("img", { class: "l-ico", src: ART + name + ".png", alt: alt || "", width: 16, height: 16 });

  // ================================================================ the palette, a row per dye
  // Sweaft-64 colours; index 0 is the undyed cloth the eraser goes back to.
  const DYES = [
    { id: "cloth", name: "Cloth", icon: "cloth", cols: ["#eab798", "#cfaa81", "#ab8465"], always: true },
    { id: "red", name: "Red", icon: "dye_red", src: "chili", cols: ["#841c1d", "#d4462b", "#d12d41"] },
    { id: "yellow", name: "Yellow", icon: "dye_yellow", src: "wheat straw", cols: ["#c56d25", "#fb902f", "#faaf5c"] },
    { id: "green", name: "Green", icon: "dye_green", src: "fern", cols: ["#05582d", "#297537", "#559642"] },
    { id: "blue", name: "Blue", icon: "dye_blue", src: "kelp", cols: ["#191954", "#15578a", "#1096c3"] },
    { id: "black", name: "Black", icon: "dye_black", src: "charcoal", cols: ["#161612", "#2c2c25", "#434137"] },
    { id: "white", name: "White", icon: "dye_white", src: "white stone", cols: ["#fffefe", "#bfcad7", "#92a3b2"] },
  ];
  const PAL = [], PAL_DYE = [];
  for (const d of DYES) for (const c of d.cols) { PAL.push(c); PAL_DYE.push(d.id); }
  const PAL_HEX = PAL.map(c => parseInt(c.slice(1), 16));
  const ix = hex => PAL.indexOf(hex);

  // the sample pack: what the loom takes, and which dyes are carried
  const PACK = { wool: 5, fibre: 6, cloth: 2, red: 3, yellow: 2, green: 0, blue: 1, black: 4, white: 0 };
  const has = dye => dye === "cloth" || PACK[dye] > 0;

  // ================================================================ garments: a record each, 256 palette indices
  let NEXT = 1;
  function garment(kind, name, paint) {
    const px = new Uint8Array(256);
    if (paint) for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) px[y * 16 + x] = paint(x, y);
    return { id: NEXT++, kind, name, px };
  }
  const B0 = ix("#191954"), B1 = ix("#15578a"), B2 = ix("#1096c3"), Y1 = ix("#fb902f"), Y2 = ix("#faaf5c"), R1 = ix("#d4462b"), R0 = ix("#841c1d");
  const K0 = ix("#2c2c25"), K1 = ix("#434137"), K2 = ix("#161612");
  // rows run top (0) to bottom (15) as the canvas shows them
  const WARD = [
    garment("shirt", "Shirt", null),
    garment("pants", "Trousers", null),
    garment("shirt", "Kelp shirt", (x, y) => {
      if (y >= 14) return B0;                                   // a dark hem
      if (y === 5 || y === 6) return (x + y) % 2 ? Y1 : Y2;     // a straw band across the chest
      if (x >= 9 && x <= 11 && y >= 8 && y <= 10) return y === 8 ? R0 : R1;   // a madder pocket
      return (x === 7 || x === 8) && y < 5 ? B2 : B1;           // a light placket
    }),
    garment("pants", "Charcoal trousers", (x, y) => (y <= 1 ? K2 : (x === 3 || x === 12) ? K1 : K0)),
  ];
  const WEAR = { shirt: WARD[2].id, pants: WARD[3].id };
  const byId = id => WARD.find(g => g.id === id);

  // ================================================================ panel state
  const ST = { mode: "loom", night: false, edit: null, work: null, tool: "pencil", colour: B1, mirror: false, undo: [] };

  // ================================================================ the station screens (the UI kit)
  const panelEl = $("loomPanel");
  function count(n, need) { return h("span", { class: "l-count" + (need != null && n < need ? " short" : "") }, need != null ? `${n}/${need}` : String(n)); }
  // the loom's cuts (design 2): what each takes and what the pack holds
  const CUTS = [
    { id: "cloth-wool", name: "Cloth", icon: "cloth", from: "wool", need: 3, out: () => { PACK.cloth++; return "Cloth made"; } },
    { id: "cloth-fibre", name: "Cloth", icon: "cloth", from: "fibre", need: 4, out: () => { PACK.cloth++; return "Cloth made"; } },
    { id: "shirt", name: "Shirt", icon: "shirt", from: "cloth", need: 3, out: () => { WARD.push(garment("shirt", "Shirt", null)); return "Shirt made"; } },
    { id: "pants", name: "Trousers", icon: "trousers", from: "cloth", need: 3, out: () => { WARD.push(garment("pants", "Trousers", null)); return "Trousers made"; } },
  ];
  const GOOD = { wool: "Wool", fibre: "Fibre", cloth: "Cloth" };
  function loomBody() {
    const pack = h("div", { class: "l-pack" }, ...["wool", "fibre", "cloth"].map(k => h("div", { class: "l-good" }, icon(k, GOOD[k]), P(GOOD[k]), count(PACK[k]))));
    const rows = CUTS.map(c => h("div", { class: "k-item l-cut" },
      h("div", { class: "l-what" }, icon(c.icon, c.name), h("div", { class: "who" }, h("span", { class: "name" }, P(c.name)), h("span", { class: "sub" }, `${c.need} ${c.from}`))),
      count(PACK[c.from], c.need),
      btn("Make", () => { PACK[c.from] -= c.need; const msg = c.out(); render(); say(msg); }, { disabled: PACK[c.from] < c.need })));
    return [sec("Pack"), pack, sec("Cuts"), h("div", { class: "k-list" }, ...rows)];
  }
  // a garment's tile as a small picture: a canvas drawn nearest, scaled by CSS
  function thumb(g) {
    const cv = h("canvas", { class: "l-thumb", width: 16, height: 16, role: "img", "aria-label": g.name });
    paintTile(cv.getContext("2d"), g.px); return cv;
  }
  function wardBody() {
    const list = ["shirt", "pants"].map(kind => {
      const items = WARD.filter(g => g.kind === kind).map(g => {
        const worn = WEAR[kind] === g.id;
        const wear = btn(worn ? "Worn" : "Wear", () => { WEAR[kind] = g.id; dressFigure(); render(); say(g.name + " on"); }, { cls: worn ? "focus" : "" });
        wear.setAttribute("aria-pressed", String(worn));
        return h("div", { class: "k-item l-garm" + (worn ? " worn" : "") }, h("div", { class: "l-what" }, thumb(g), h("div", { class: "who" }, h("span", { class: "name" }, P(g.name)))),
          wear, btn("Dye", () => openPainter(g)));
      });
      return [sec(kind === "shirt" ? "Shirts" : "Trousers"), h("div", { class: "k-list" }, ...items)];
    });
    return list.flat();
  }
  const TOOLS = [["pencil", "Pencil", "t_pencil"], ["fill", "Fill", "t_fill"], ["picker", "Picker", "t_picker"], ["eraser", "Eraser", "t_eraser"]];
  function dyeBody() {
    const g = ST.edit;
    const kindList = WARD.filter(x => x.kind === g.kind), at = kindList.indexOf(g);
    const step = d => openPainter(kindList[(at + d + kindList.length) % kindList.length]);
    const head = h("div", { class: "k-row" }, P("Garment"), h("div", { class: "k-value", "aria-live": "polite" }, g.name),
      h("span", { class: "k-step" }, small("<", "Previous garment", () => step(-1)), small(">", "Next garment", () => step(1))));
    const tools = h("div", { class: "l-tools", role: "toolbar", "aria-label": "Tools" },
      ...TOOLS.map(([id, label, ic]) => toolBtn(label, ic, ST.tool === id, () => { ST.tool = id; render(); })),
      toolBtn("Undo", "t_undo", false, () => { if (ST.undo.length) { ST.work.set(ST.undo.pop()); painted(); render(); } }, !ST.undo.length),
      toolBtn("Mirror", "t_mirror", ST.mirror, () => { ST.mirror = !ST.mirror; render(); }));
    const cur = h("div", { class: "l-cur" }, h("span", { class: "l-curs", style: "background:" + PAL[ST.colour], role: "img", "aria-label": "Colour " + PAL[ST.colour] }));
    const paintRow = h("div", { class: "l-paint" }, CANVAS, h("div", { class: "l-side" }, tools, cur));
    const rows = DYES.map(d => {
      const ok = has(d.id), r = h("div", { class: "l-dye" + (ok ? "" : " locked") },
        h("div", { class: "l-dname" }, icon(d.icon, d.name + (d.src ? " dye, from " + d.src : "")), P(d.name), d.always ? null : count(PACK[d.id]), ok ? null : icon("lock", "Locked")),
        h("div", { class: "l-sws", role: "radiogroup", "aria-label": d.name },
          ...d.cols.map(c => { const i = PAL.indexOf(c);
            return h("button", { class: "l-sw", type: "button", role: "radio", "aria-checked": String(i === ST.colour), "aria-label": d.name + " " + c + (ok ? "" : ", locked"), title: ok ? c : "Needs " + d.name.toLowerCase() + " dye",
              style: "background:" + c, "aria-disabled": String(!ok), onclick: () => { if (!ok) { say("Needs " + d.name.toLowerCase() + " dye"); return; } ST.colour = i; if (ST.tool === "eraser" || ST.tool === "picker") ST.tool = "pencil"; render(); } }); })));
      return r;
    });
    return [head, paintRow, sec("Dyes"), h("div", { class: "l-dyes" }, ...rows),
      h("div", { class: "k-foot" }, btn("Cancel", () => { closePainter(false); }), btn("Done", () => { closePainter(true); }, { cls: "focus" }))];
  }
  function small(label, aria, on) { const b = btn(label, on); b.setAttribute("aria-label", aria); return b; }
  function toolBtn(label, ic, on, fn, disabled) {
    const b = h("button", { class: "k-btn l-tool" + (on ? " focus" : ""), type: "button", "aria-label": label, title: label, "aria-pressed": String(!!on), disabled: !!disabled, onclick: e => { e.stopPropagation(); fn(); } }, icon(ic, ""));
    return b;
  }
  const MODES = [["loom", "Loom"], ["wardrobe", "Wardrobe"], ["dye", "Dye"]];
  const TITLE = { loom: "Loom", wardrobe: "Wardrobe", dye: "Dye station" };
  function render() {
    const tab = ([id, label]) => { const on = id === ST.mode, b = btn(label, on ? () => {} : () => setMode(id), { cls: on ? "focus" : "" }); b.setAttribute("role", "tab"); b.setAttribute("aria-selected", String(on)); return b; };
    if (ST.mode === "dye" && !ST.edit) openPainter(byId(WEAR.shirt), true);
    const body = ST.mode === "loom" ? loomBody() : ST.mode === "wardrobe" ? wardBody() : dyeBody();
    const keep = document.activeElement && panelEl.contains(document.activeElement) ? document.activeElement.getAttribute("aria-label") : null;
    panelEl.replaceChildren(frame(360, ...lintel(TITLE[ST.mode], () => {}), h("div", { class: "k-otabs", role: "tablist", "aria-label": "Stations" }, ...MODES.map(tab)), ...body));
    if (keep) { const el = [...panelEl.querySelectorAll("[aria-label]")].find(e => e.getAttribute("aria-label") === keep); if (el && !el.disabled) el.focus({ preventScroll: true }); }
    if (ST.mode === "dye") drawCanvas();
  }
  function setMode(m) {
    ST.mode = m; aim();
    if (F) dressFigure();   // the painter keeps its work while another station is open; the figure shows what is worn
    render();
  }
  function say(t) { toast(view, t); }

  // ================================================================ the painter: the canvas is the tile
  const CANVAS = h("canvas", { class: "l-canvas", width: 256, height: 256, role: "img", "aria-label": "Garment tile, 16 by 16. Tap a cell to paint it." });
  const cx2 = CANVAS.getContext("2d");
  function openPainter(g, quiet) {
    if (ST.edit && ST.edit !== g) closePainter(false, true);
    ST.edit = g; ST.work = g.px.slice(); ST.undo = [];
    ST.mode = "dye"; aim(); showOnFigure(); if (!quiet) render();
  }
  function closePainter(save, quiet) {
    const g = ST.edit; if (!g) return;
    if (save) { g.px.set(ST.work); if (/^(Shirt|Trousers)$/.test(g.name)) g.name = "Dyed " + (g.kind === "shirt" ? "shirt" : "trousers"); }
    ST.edit = null; ST.work = null; ST.undo = [];
    dressFigure();
    if (!quiet) { ST.mode = "wardrobe"; aim(); render(); say(save ? "Saved" : "Not saved"); }
  }
  // the figure wears the garment being painted, worn or not, while the painter is open
  function showOnFigure() { if (ST.edit) setTile(ST.edit.kind, ST.work); }
  function painted() { showOnFigure(); drawCanvas(); dirty = true; }
  function drawCanvas() {
    if (!ST.work) return;
    const s = 16, M = MASK[ST.edit.kind];
    for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) {
      cx2.fillStyle = PAL[ST.work[y * 16 + x]]; cx2.fillRect(x * s, y * s, s, s);
      if (M && !M[y * 16 + x]) { cx2.fillStyle = "rgba(1,14,26,.62)"; cx2.fillRect(x * s, y * s, s, s); }
    }
    cx2.fillStyle = "rgba(1,0,0,.35)";
    for (let i = 1; i < 16; i++) { cx2.fillRect(i * s, 0, 1, 256); cx2.fillRect(0, i * s, 256, 1); }
    cx2.fillStyle = "rgba(132,227,181,.55)"; cx2.fillRect(127, 0, 2, 256);   // the front's centre line, where mirror folds
  }
  function cellAt(e) { const r = CANVAS.getBoundingClientRect(); return [clamp(Math.floor((e.clientX - r.left) / r.width * 16), 0, 15), clamp(Math.floor((e.clientY - r.top) / r.height * 16), 0, 15)]; }
  function put(x, y, c) { ST.work[y * 16 + x] = c; if (ST.mirror) ST.work[y * 16 + 15 - x] = c; }
  function fill(x, y, c) {
    const W0 = ST.work, from = W0[y * 16 + x]; if (from === c) return;
    const q = [[x, y]];
    while (q.length) { const [a, b] = q.pop(); if (a < 0 || a > 15 || b < 0 || b > 15 || W0[b * 16 + a] !== from) continue; W0[b * 16 + a] = c; q.push([a + 1, b], [a - 1, b], [a, b + 1], [a, b - 1]); }
    if (ST.mirror) { const cp = W0.slice(); for (let b = 0; b < 16; b++) for (let a = 0; a < 8; a++) W0[b * 16 + 15 - a] = cp[b * 16 + a] === c || cp[b * 16 + 15 - a] !== c ? cp[b * 16 + a] : c; }
  }
  let stroke = null;
  CANVAS.addEventListener("pointerdown", e => {
    if (!ST.work) return; e.preventDefault(); CANVAS.setPointerCapture(e.pointerId);
    const [x, y] = cellAt(e);
    if (ST.tool === "picker") { const c = ST.work[y * 16 + x]; if (!has(PAL_DYE[c])) { say("Needs " + PAL_DYE[c] + " dye"); return; } ST.colour = c; ST.tool = "pencil"; render(); return; }
    ST.undo.push(ST.work.slice()); if (ST.undo.length > 64) ST.undo.shift();
    if (ST.tool === "fill") { fill(x, y, ST.colour); painted(); render(); return; }
    stroke = [x, y]; put(x, y, ST.tool === "eraser" ? 0 : ST.colour); painted();
  });
  CANVAS.addEventListener("pointermove", e => {
    if (!stroke) return; const [x1, y1] = cellAt(e); let [x0, y0] = stroke; if (x0 === x1 && y0 === y1) return;
    const c = ST.tool === "eraser" ? 0 : ST.colour, n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
    for (let i = 1; i <= n; i++) put(Math.round(x0 + (x1 - x0) * i / n), Math.round(y0 + (y1 - y0) * i / n), c);
    stroke = [x1, y1]; painted();
  });
  const endStroke = () => { if (stroke) { stroke = null; render(); } };
  CANVAS.addEventListener("pointerup", endStroke); CANVAS.addEventListener("pointercancel", endStroke);

  // ================================================================ the worn tiles, as textures
  function paintTile(g2, px) { const img = g2.createImageData(16, 16); for (let i = 0; i < 256; i++) { const c = PAL_HEX[px[i]]; img.data[4 * i] = c >> 16 & 255; img.data[4 * i + 1] = c >> 8 & 255; img.data[4 * i + 2] = c & 255; img.data[4 * i + 3] = 255; } g2.putImageData(img, 0, 0); }
  function prep(t) { t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; return t; }
  const TILE = {};
  for (const k of ["shirt", "pants"]) { const cv = document.createElement("canvas"); cv.width = cv.height = 16; TILE[k] = { cv, tex: prep(new THREE.CanvasTexture(cv)), trim: null }; }
  // the collar and cuffs, and the belt, keep their own shade of the garment's main colour
  const SHADE = { shirt: 0.74, pants: 0.72 };
  function setTile(kind, px) {
    const T = TILE[kind]; paintTile(T.cv.getContext("2d"), px); T.tex.needsUpdate = true;
    const n = new Map(), M = MASK[kind]; for (let i = 0; i < 256; i++) if (!M || M[i]) n.set(px[i], (n.get(px[i]) || 0) + 1);
    const main = [...n.entries()].sort((a, b) => b[1] - a[1])[0][0], c = new THREE.Color(PAL_HEX[main]);
    if (T.trim) T.trim.color.copy(lin(new THREE.Color(c.r * SHADE[kind], c.g * SHADE[kind], c.b * SHADE[kind]).getHex()));
    dirty = true;
  }
  function dressFigure() { setTile("shirt", byId(WEAR.shirt).px); setTile("pants", byId(WEAR.pants).px); if (ST.mode === "dye") showOnFigure(); }

  // ================================================================ smooth lofted forms (as character.js)
  function gridGeo(rings, o = {}) {
    const n = rings[0].length, m = rings.length, cl = o.closed !== false, cols = cl ? n + 1 : n, rep = o.rep || 1, pos = [], uv = [], idx = [];
    const along = [0];
    for (let j = 1; j < m; j++) { let d = 0; for (let i = 0; i < n; i++) d += rings[j][i].distanceTo(rings[j - 1][i]); along.push(along[j - 1] + d / n); }
    for (let j = 0; j < m; j++) { let u = 0; for (let i = 0; i < cols; i++) { const p = rings[j][i % n]; if (i) u += p.distanceTo(rings[j][(i - 1) % n]); pos.push(p.x, p.y, p.z); if (o.uAlong) uv.push(along[j] / rep, u / rep); else uv.push(u / rep, along[j] / rep); } }
    for (let j = 0; j < m - 1; j++) for (let i = 0; i < cols - 1; i++) { const a = j * cols + i, b = a + 1, c = a + cols, d = c + 1; idx.push(a, c, b, b, c, d); }
    const cap = j => { const Rg = rings[j], c = Rg.reduce((s, p) => s.add(p), v(0, 0, 0)).multiplyScalar(1 / n), base = pos.length / 3; pos.push(c.x, c.y, c.z); uv.push(0, 0); for (const p of Rg) { pos.push(p.x, p.y, p.z); uv.push((p.x - c.x + p.z - c.z) / rep, (p.y - c.y) / rep); } for (let i = 0; i < n; i++) idx.push(base, base + 1 + i, base + 1 + (i + 1) % n); };
    if (o.cap0) cap(0); if (o.cap1) cap(m - 1);
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(idx); g.computeVertexNormals();
    const N = g.attributes.normal, avg = (a, b) => { const x = N.getX(a) + N.getX(b), y = N.getY(a) + N.getY(b), z = N.getZ(a) + N.getZ(b), l = Math.hypot(x, y, z) || 1; N.setXYZ(a, x / l, y / l, z / l); N.setXYZ(b, x / l, y / l, z / l); };
    if (cl) for (let j = 0; j < m; j++) avg(j * cols, j * cols + n);
    return g;
  }
  function tubeGeo(P, Rr, o = {}) {
    const n = P.length, seg = o.seg || 12, side = o.side;
    const T = P.map((p, k) => P[Math.min(n - 1, k + 1)].clone().sub(P[Math.max(0, k - 1)]).normalize());
    const rings = []; let N = null;
    for (let k = 0; k < n; k++) {
      const t = T[k]; let nn;
      if (side) nn = side.clone().sub(t.clone().multiplyScalar(side.dot(t)));
      else if (!N) { nn = Math.abs(t.y) < 0.9 ? v(0, 1, 0) : v(1, 0, 0); nn.sub(t.clone().multiplyScalar(nn.dot(t))); }
      else nn = N.clone().sub(t.clone().multiplyScalar(N.dot(t)));
      nn.normalize(); N = nn; const Bv = t.clone().cross(nn), ring = [];
      for (let i = 0; i < seg; i++) { const a = i / seg * Math.PI * 2 + (o.phase || 0); ring.push(P[k].clone().addScaledVector(nn, Rr[k].x * Math.cos(a)).addScaledVector(Bv, Rr[k].y * Math.sin(a))); }
      rings.push(ring);
    }
    return gridGeo(rings, { cap0: o.cap !== false && o.cap0 !== false, cap1: o.cap !== false && o.cap1 !== false, rep: o.rep || 1, uAlong: o.uAlong });
  }
  function sweep(ctrl, o = {}) {
    const pts = ctrl.map(c => v(c[0], c[1], c[2])), rad = ctrl.map(c => v(c[3], c[4] ?? c[3], 0));
    if (ctrl.length < 3) return tubeGeo(pts, rad, o);
    const cp = new THREE.CatmullRomCurve3(pts, false, "catmullrom", 0.5), cr = new THREE.CatmullRomCurve3(rad, false, "catmullrom", 0.5);
    const n = o.samples || (ctrl.length - 1) * 5, P0 = [], Rr = [];
    for (let i = 0; i <= n; i++) { P0.push(cp.getPoint(i / n)); Rr.push(cr.getPoint(i / n)); }
    return tubeGeo(P0, Rr, o);
  }
  const rodGeo = (a, b, r0, r1 = r0, seg = 10, o = {}) => tubeGeo([a, b], [v(r0, r0, 0), v(r1, r1, 0)], { seg, ...o });
  function ringGeo(c, axis, r, rx, ry, n = 32, seg = 8) {
    const a = axis.clone().normalize(), u = Math.abs(a.y) < 0.9 ? v(0, 1, 0).cross(a).normalize() : v(1, 0, 0).cross(a).normalize(), w = a.clone().cross(u), rings = [];
    for (let i = 0; i <= n; i++) {
      const t = i / n * Math.PI * 2, ctr = c.clone().addScaledVector(u, r * Math.cos(t)).addScaledVector(w, r * Math.sin(t)), out = ctr.clone().sub(c).normalize(), ring = [];
      for (let k = 0; k < seg; k++) { const b = k / seg * Math.PI * 2; ring.push(ctr.clone().addScaledVector(out, rx * Math.cos(b)).addScaledVector(a, ry * Math.sin(b))); }
      rings.push(ring);
    }
    return gridGeo(rings, { rep: 0.5 });
  }
  function slabGeo(w, hh, d, bev = 0.012, rep = 1) {
    const g = new PBD.Geo(), ring = (y, i) => { const a = w / 2 - i, b = d / 2 - i, k = Math.min(bev, a * 0.9, b * 0.9); return [[a, b - k], [a - k, b], [-a + k, b], [-a, b - k], [-a, -b + k], [-a + k, -b], [a - k, -b], [a, -b + k]].map(([x, z]) => [x, y, z]); };
    const Rg = [ring(-hh / 2, bev), ring(-hh / 2 + bev, 0), ring(hh / 2 - bev, 0), ring(hh / 2, bev)];
    for (let i = 0; i < 3; i++) for (let k = 0; k < 8; k++) { const a0 = Rg[i][k], a1 = Rg[i][(k + 1) % 8], b0 = Rg[i + 1][k], b1 = Rg[i + 1][(k + 1) % 8]; g.face([a0, a1, b1, b0], [(a0[0] + a1[0]) / 2, 0, (a0[2] + a1[2]) / 2]); }
    g.face(Rg[0], [0, -1, 0]); g.face(Rg[3], [0, 1, 0]);
    return g.build(rep);
  }
  function mk(geo, m, parent, x = 0, y = 0, z = 0, cast = true) { const o = new THREE.Mesh(geo, m); o.position.set(x, y, z); o.castShadow = cast; o.receiveShadow = true; parent.add(o); return o; }
  const slab = (parent, m, w, hh, d, x, y, z, ry = 0, rep = 1, rx = 0) => { const o = mk(slabGeo(w, hh, d, 0.012, rep), m, parent, x, y, z); o.rotation.set(rx, ry, 0); return o; };

  // ================================================================ materials
  const game = n => PBD.game(n);
  const tex = name => { const t = new THREE.TextureLoader().load(ART + name + ".png", () => { dirty = true; }); t.encoding = THREE.sRGBEncoding; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; return t; };
  const MT = {};
  function mat(key, map, tint = 0xffffff, extra = {}) { return MT[key] || (MT[key] = PBD.litMaterial(map, lin(tint), { side: THREE.DoubleSide, ...extra })); }
  const M = {
    plank: () => mat("plank", game("plank")), boards: () => mat("boards", game("boards")), timber: () => mat("timber", game("timber")),
    iron: () => mat("iron", game("iron")), rope: () => mat("rope", game("rope")),
    warp: () => mat("warp", tex("tex_warp")), woven: () => mat("woven", tex("tex_woven")),
    linen: c => mat("linen" + c, game("linen"), c),
    dye: c => mat("dye" + c, game("still_water"), c, { roughness: 0.4 }),
  };
  const glowMat = new THREE.MeshBasicMaterial({ color: 0x3a3832 });

  // ================================================================ scene: a workshop at the edge of a field
  const view = $("lview");
  const scene = new THREE.Scene(); scene.fog = new THREE.Fog(0x9fc6e2, 40, 140);
  const camera = new THREE.PerspectiveCamera(50, 1, 0.05, 500);
  const sun = new THREE.DirectionalLight(0xffffff, 1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048);
  Object.assign(sun.shadow.camera, { left: -9, right: 9, top: 9, bottom: -9, near: 1, far: 120 }); sun.shadow.bias = -0.0004; sun.shadow.normalBias = 0.02;
  scene.add(sun, sun.target);
  const hemi = new THREE.HemisphereLight(0xffffff, 0x1a1a22, 0.2); scene.add(hemi);
  const W = PBD.W, R = PBD.R, ROW = PBD.ROW;
  const hx = (c, r) => W * (c + 0.5 * PBD.par(r)), hz = (c, r) => ROW * r;
  const corner = (c, r, k) => { const a = (60 * k - 30) * Math.PI / 180; return [hx(c, r) + R * Math.cos(a), hz(c, r) + R * Math.sin(a)]; };
  const hexPts = (c, r) => [0, 1, 2, 3, 4, 5].map(k => corner(c, r, k));
  const GS = new PBD.GeoSet();
  for (let r = -8; r <= 6; r++) for (let c = -7; c <= 7; c++) {
    const x = hx(c, r), z = hz(c, r), path = z > 3.2 && z < 5.6;
    GS.g(path ? "a:path" : "a:grass").face(hexPts(c, r).map(p => [p[0], 0, p[1]]), [0, 1, 0], PBD.cellUV(x, z));
    const d = Math.hypot(x, z + 2);
    if (!path && d > 9 && PBD.hash2(c * 3 + 11, r * 7 + 5) < 0.22) PBD.tree(GS, hexPts(c, r), x, z, 0, c * 97 + r * 13, "a:bark", "a:leaves");
  }
  { const g = GS.g("a:grass"), S = 10; for (let x = -200; x < 200; x += S) for (let z = -200; z < 200; z += S) { if (x >= -20 && x + S <= 20 && z >= -24 && z + S <= 16) continue; g.face([[x, -0.03, z], [x + S, -0.03, z], [x + S, -0.03, z + S], [x, -0.03, z + S]], [0, 1, 0], p => [p[0] / 2.78, p[2] / 2.78]); } }
  PBD.addMeshes(GS, scene, { cast: k => k !== "a:grass" && k !== "a:path" });
  const stars = (() => { const n = 700, p = new Float32Array(n * 3); let s = 9; const rn = () => ((s = (s * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < n; i++) { const a = rn() * 6.283, e = 0.06 + rn() * 1.4; p[3 * i] = Math.cos(a) * Math.cos(e) * 300; p[3 * i + 1] = Math.sin(e) * 300; p[3 * i + 2] = Math.sin(a) * Math.cos(e) * 300; }
    const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(p, 3));
    const m = new THREE.Points(g, new THREE.PointsMaterial({ color: 0xdfe6ff, size: 1.3, sizeAttenuation: false, fog: false, transparent: true, opacity: 0 })); scene.add(m); return m; })();

  const SHOP = new THREE.Group(); scene.add(SHOP);
  const FLOOR = 0.12;
  // the floor: boards laid across sleepers; the back wall of boards between timber posts; a lean-to roof
  for (let i = 0; i < 9; i++) slab(SHOP, M.plank(), 6.6, 0.06, 0.58, 0, FLOOR - 0.03, -2.55 + i * 0.6, 0, 2);
  for (const x of [-3, 0, 3]) slab(SHOP, M.timber(), 0.16, 0.08, 5.5, x, 0.04, -0.2, 0, 2);
  for (let i = 0; i < 11; i++) slab(SHOP, M.boards(), 0.6, 2.7, 0.05, -3 + i * 0.6, FLOOR + 1.35, -2.82, 0, 2);
  for (let i = 0; i < 7; i++) slab(SHOP, M.boards(), 0.05, 1.1, 0.6, -3.3, FLOOR + 0.55, -2.5 + i * 0.6, 0, 2);
  for (const [x, z, hh] of [[-3.3, -2.85, 2.9], [3.3, -2.85, 2.9], [-3.3, 1.75, 2.45], [3.3, 1.75, 2.45]]) slab(SHOP, M.timber(), 0.16, hh, 0.16, x, FLOOR + hh / 2, z, 0, 2);
  slab(SHOP, M.timber(), 6.9, 0.16, 0.16, 0, FLOOR + 2.4, 1.75, 0, 2);
  slab(SHOP, M.timber(), 6.9, 0.16, 0.16, 0, FLOOR + 2.85, -2.85, 0, 2);
  for (let i = 0; i < 12; i++) { const o = slab(SHOP, M.boards(), 0.6, 0.05, 5.2, -3.3 + i * 0.6, FLOOR + 2.68, -0.55, 0, 2, 0); o.rotation.x = Math.atan2(0.48, 4.6); }

  // ---- the loom: a floor loom facing +z, its weaver's bench in front
  const LOOM = new THREE.Group(); LOOM.position.set(-1.85, FLOOR, -1.25); LOOM.rotation.y = 0.32; SHOP.add(LOOM);
  {
    const g = LOOM, hw = 0.66;
    for (const s of [-1, 1]) {
      const x = s * hw;
      slab(g, M.timber(), 0.08, 0.07, 1.16, x, 0.035, 0, 0, 2);                         // the foot runner
      slab(g, M.timber(), 0.08, 1.42, 0.08, x, 0.71, -0.5, 0, 2);                       // the back post
      slab(g, M.timber(), 0.08, 0.98, 0.08, x, 0.49, 0.5, 0, 2);                        // the front post
      slab(g, M.timber(), 0.07, 0.07, 1.1, x, 1.38, -0.02, 0, 2, -0.02);                // the top rail
      mk(sweep([[x, 1.36, 0.46, 0.035], [x, 1.16, 0.52, 0.04], [x, 0.98, 0.5, 0.042]], { side: v(1, 0, 0), seg: 8 }), M.timber(), g);   // a brace curving down to the front post
    }
    slab(g, M.timber(), 2 * hw + 0.14, 0.08, 0.08, 0, 1.4, -0.5, 0, 2);                // the castle's top cross rail
    slab(g, M.timber(), 2 * hw + 0.14, 0.1, 0.11, 0, 0.94, 0.5, 0, 2);                 // the breast beam
    const X = v(1, 0, 0);
    // the warp beam, wound with warp; the cloth beam, wound with what is woven
    mk(rodGeo(v(-hw - 0.05, 0.74, -0.5), v(hw + 0.05, 0.74, -0.5), 0.045, 0.045, 12, { side: X }), M.timber(), g);
    mk(sweep([[-0.52, 0.74, -0.5, 0.06], [-0.5, 0.74, -0.5, 0.11], [0.5, 0.74, -0.5, 0.11], [0.52, 0.74, -0.5, 0.06]], { side: X, seg: 18, samples: 12, uAlong: true, rep: 0.25 }), M.warp(), g);
    mk(rodGeo(v(-hw - 0.05, 0.46, 0.42), v(hw + 0.05, 0.46, 0.42), 0.04, 0.04, 12, { side: X }), M.timber(), g);
    mk(sweep([[-0.52, 0.46, 0.42, 0.05], [-0.5, 0.46, 0.42, 0.085], [0.5, 0.46, 0.42, 0.085], [0.52, 0.46, 0.42, 0.05]], { side: X, seg: 18, samples: 12, uAlong: true, rep: 0.25 }), M.woven(), g);
    // the warp runs from its beam up through the heddles to the fell, and the cloth on over the breast beam and down
    const sheet = (pts, m, rep) => { const rings = pts.map(([y, z]) => [v(-0.5, y, z), v(0.5, y, z)]); const o = mk(gridGeo(rings, { closed: false, rep }), m, g); o.castShadow = false; return o; };
    sheet([[0.85, -0.5], [0.9, -0.3], [0.95, -0.02], [0.97, 0.16]], M.warp(), 0.25);
    sheet([[0.97, 0.16], [0.985, 0.4], [1.0, 0.5], [0.95, 0.56], [0.7, 0.52], [0.54, 0.47]], M.woven(), 0.25);
    // the shaft with its heddles, hung from the top rail by cords
    for (const y of [1.12, 0.8]) mk(rodGeo(v(-0.56, y, -0.08), v(0.56, y, -0.08), 0.018, 0.018, 8, { side: X }), M.timber(), g);
    for (const s of [-1, 1]) mk(rodGeo(v(s * 0.55, 1.4, -0.08), v(s * 0.55, 1.12, -0.08), 0.007), M.rope(), g);
    { const rings = [[v(-0.5, 1.12, -0.08), v(0.5, 1.12, -0.08)], [v(-0.5, 0.8, -0.08), v(0.5, 0.8, -0.08)]]; mk(gridGeo(rings, { closed: false, rep: 0.18 }), mat("heddle", tex("tex_warp"), 0xb8a080), g, 0, 0, 0, false); }
    // the beater: two swords hung from the top rail, the reed's bar between them at the fell
    for (const s of [-1, 1]) mk(sweep([[s * 0.6, 1.39, 0.08, 0.025, 0.03], [s * 0.6, 1.15, 0.13, 0.022, 0.035], [s * 0.6, 0.95, 0.18, 0.024, 0.04]], { side: X, seg: 8 }), M.timber(), g);
    mk(sweep([[-0.62, 0.95, 0.19, 0.03, 0.04], [0, 0.95, 0.19, 0.032, 0.045], [0.62, 0.95, 0.19, 0.03, 0.04]], { side: v(0, 1, 0), seg: 10 }), M.timber(), g);
    mk(sweep([[-0.62, 1.1, 0.15, 0.02, 0.025], [0, 1.1, 0.15, 0.022, 0.028], [0.62, 1.1, 0.15, 0.02, 0.025]], { side: v(0, 1, 0), seg: 8 }), M.timber(), g);
    // two treadles under the loom, and the shuttle resting on the cloth
    for (const s of [-1, 1]) { const o = slab(g, M.plank(), 0.1, 0.04, 0.9, s * 0.16, 0.08, 0.0, 0, 2); o.rotation.x = 0.06; }
    mk(sweep([[-0.18, 1.02, 0.3, 0.005, 0.004], [-0.12, 1.03, 0.3, 0.03, 0.018], [0.12, 1.03, 0.3, 0.03, 0.018], [0.18, 1.02, 0.3, 0.005, 0.004]], { side: v(0, 1, 0), seg: 10 }), M.plank(), g);
    // the weaver's bench: a seat board on four splayed legs
    slab(g, M.plank(), 1.0, 0.06, 0.32, 0, 0.52, 0.98, 0, 2);
    for (const [sx, sz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) mk(rodGeo(v(sx * 0.4, 0.5, 0.98 + sz * 0.1), v(sx * 0.46, 0, 0.98 + sz * 0.16), 0.03, 0.026, 8), M.timber(), g);
  }

  // ---- the dye station: a stave vat of kelp blue, a bucket of madder red, a rack of dyed cloth
  const vat = (g, x, z, r, hh, liquid) => {
    const p = new THREE.Group(); p.position.set(x, 0, z); g.add(p);
    mk(sweep([[0, 0, 0, r * 0.9], [0, hh * 0.5, 0, r], [0, hh, 0, r * 0.94]], { side: v(1, 0, 0), seg: 22, cap1: false, rep: 0.5 }), M.plank(), p);
    for (const y of [hh * 0.16, hh * 0.84]) mk(ringGeo(v(0, y, 0), v(0, 1, 0), r * (y < hh * 0.5 ? 0.94 : 0.98) + 0.008, 0.008, 0.02, 36, 6), M.iron(), p);
    const top = mk(new THREE.CircleGeometry(r * 0.9, 24).rotateX(-Math.PI / 2), M.dye(liquid), p, 0, hh * 0.86, 0, false); top.receiveShadow = true;
    return p;
  };
  const DYEST = new THREE.Group(); DYEST.position.set(1.75, FLOOR, -1.2); DYEST.rotation.y = -0.3; SHOP.add(DYEST);
  vat(DYEST, 0, 0, 0.46, 0.68, 0x15578a);
  vat(DYEST, 0.72, 0.42, 0.22, 0.36, 0xa61e1f);
  { // a paddle across the vat's rim
    mk(sweep([[-0.38, 0.72, 0.05, 0.02, 0.012], [0.2, 0.7, -0.04, 0.02, 0.012], [0.32, 0.7, -0.06, 0.06, 0.01], [0.48, 0.69, -0.08, 0.055, 0.01]], { side: v(0, 1, 0), seg: 8 }), M.plank(), DYEST); }
  { // the rack: two posts, a pole, and cloth hung over it to dry, each piece one draped sheet
    const g = new THREE.Group(); g.position.set(1.0, FLOOR, -2.35); SHOP.add(g);
    for (const x of [-1.1, 1.3]) { mk(rodGeo(v(x, 0, 0), v(x, 1.95, 0), 0.04, 0.035, 8), M.timber(), g); mk(rodGeo(v(x - 0.18, 0, 0), v(x, 0.5, 0), 0.025, 0.022, 6), M.timber(), g); }
    mk(rodGeo(v(-1.2, 1.88, 0), v(1.4, 1.88, 0), 0.03, 0.03, 10, { side: v(0, 1, 0) }), M.timber(), g);
    for (const [x0, x1, drop, col] of [[-0.95, -0.35, 1.0, 0xd4462b], [-0.25, 0.3, 0.8, 0xfaaf5c], [0.4, 1.1, 1.15, 0x297537]]) {
      const rings = [];
      for (let j = 0; j <= 8; j++) { const t = j / 8, y = 1.92 - t * drop, ring = [];
        for (let i = 0; i <= 8; i++) { const s = i / 8, x = x0 + (x1 - x0) * s; ring.push(v(x, y - Math.sin(s * Math.PI) * 0.04 * t, 0.04 + Math.sin(s * 9 + j) * 0.025 * t + (t < 0.12 ? 0 : 0.01))); }
        rings.push(ring); }
      // over the pole and down the back a little
      rings.unshift(rings[0].map(p => v(p.x, 1.93, -0.02)), rings[0].map(p => v(p.x, 1.85, -0.05)));
      mk(gridGeo([rings[1], rings[0], ...rings.slice(2)], { closed: false, rep: 0.6 }), M.linen(col), g);
    }
  }

  // ---- lanterns: hung from the roof beam over each station, one on a post by the path
  const LAMPS = [];
  function lantern(parent, x, y, z, s = 1) {
    const g = new THREE.Group(); g.position.set(x, y, z); g.scale.setScalar(s); parent.add(g);
    mk(sweep([[0, 0.11, 0, 0.1], [0, 0.15, 0, 0.085], [0, 0.19, 0, 0.035], [0, 0.23, 0, 0.012]], { side: v(1, 0, 0) }), M.iron(), g);
    mk(sweep([[0, -0.15, 0, 0.03], [0, -0.14, 0, 0.095], [0, -0.11, 0, 0.1]], { side: v(1, 0, 0) }), M.iron(), g);
    mk(sweep([[0, -0.11, 0, 0.078], [0, 0, 0, 0.088], [0, 0.11, 0, 0.078]], { side: v(1, 0, 0), seg: 10 }), glowMat, g, 0, 0, 0, false);
    for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2 + Math.PI / 4; mk(rodGeo(v(Math.cos(a) * 0.09, -0.11, Math.sin(a) * 0.09), v(Math.cos(a) * 0.09, 0.12, Math.sin(a) * 0.09), 0.009), M.iron(), g); }
    return g;
  }
  function hang(x, y, z, top, R0, p) {
    mk(rodGeo(v(x, top, z), v(x, y + 0.24, z), 0.006), M.rope(), SHOP);
    lantern(SHOP, x, y, z, 0.9);
    LAMPS.push({ x, y, z, R: R0, c: lin(0xffd27a), p });
  }
  hang(-1.6, FLOOR + 1.95, -0.55, FLOOR + 2.62, 4.2, 1.15);
  hang(1.5, FLOOR + 1.95, -0.6, FLOOR + 2.62, 4.2, 1.15);
  { const x = 4.4, z = 2.6; mk(rodGeo(v(x, 0, z), v(x, 2.5, z), 0.06, 0.05, 8), M.timber(), scene); mk(rodGeo(v(x, 2.45, z), v(x - 0.45, 2.45, z), 0.03), M.timber(), scene);
    lantern(scene, x - 0.42, 2.12, z, 0.9); LAMPS.push({ x: x - 0.42, y: 2.1, z, R: 5.2, c: lin(0xffd27a), p: 1.5 }); }
  // a window's glow on the back wall would be a lamp of its own; the workshop is lit by its two lanterns

  // ================================================================ the figure: the player's own, its cloth textured
  const SENT = { shirt: 0x7a1b4e, pants: 0x1b4e7a };
  const sh = (hex, k) => { const c = new THREE.Color(hex); return new THREE.Color(c.r * k, c.g * k, c.b * k).getHex(); };
  const MASK = { shirt: null, pants: null };
  let F = null;
  const FIG = new THREE.Group(); FIG.position.set(0.15, FLOOR, 0.1); scene.add(FIG);
  function look() {
    let L = null; try { L = window.CHAR3D && window.CHAR3D._look(); } catch (e) { L = null; }
    if (!L) { const S = FK.genSpec(20261127, 0, Object.values(window.FK_PEOPLES.PEOPLES)[0]); L = { build: S.build, h: S.h, head: S.head, eye: S.eye, gap: S.gap, nose: S.nose, ears: S.ears, skin: S.skin, hairStyle: S.hair === "hat" ? "crop" : S.hair, hairC: S.hairC, beard: S.beard, shoe: S.shoe, mood: "happy" }; }
    return L;
  }
  function buildFigure() {
    if (F) { FIG.remove(F.g); F.g.traverse(o => { if (o.isMesh && o.geometry) o.geometry.dispose(); }); }
    const L = look();
    const spec = { build: L.build, h: L.h, head: L.head, eye: L.eye, gap: L.gap, nose: L.nose, ears: L.ears, hair: L.hairStyle, hatKind: "none", hatC: 0, beard: L.beard,
      skin: L.skin, hairC: L.hairC, shirt: SENT.shirt, pants: SENT.pants, shoe: L.shoe, mood: L.mood || "happy" };
    F = FK.friend(spec); FK.setExprOn(F, spec.mood, true); FK.liveFace(F, 0);
    FIG.add(F.g); F.g.updateMatrixWorld(true);
    const inv = new THREE.Matrix4().copy(F.g.matrixWorld).invert();
    const want = { shirt: lin(SENT.shirt).getHex(), pants: lin(SENT.pants).getHex() }, trim = { shirt: lin(sh(SENT.shirt, 0.74)).getHex(), pants: lin(sh(SENT.pants, 0.72)).getHex() };
    const parts = { shirt: [], pants: [] };
    F.g.traverse(o => {
      if (!o.isMesh) return; o.castShadow = true; o.receiveShadow = true;
      const c = o.material && o.material.color && o.material.color.getHex();
      for (const k of ["shirt", "pants"]) {
        if (c === want[k]) parts[k].push(o);
        else if (c === trim[k]) { TILE[k].trim = TILE[k].trim || PBD.litMaterial(null, lin(0x888888)); o.material = TILE[k].trim; }
      }
    });
    // UVs projected from the front over the garment's own box, figure space; the tile's top row at the top
    for (const k of ["shirt", "pants"]) {
      const box = new THREE.Box3(), rel = parts[k].map(o => new THREE.Matrix4().multiplyMatrices(inv, o.matrixWorld));
      parts[k].forEach((o, i) => { const P0 = o.geometry.attributes.position; for (let j = 0; j < P0.count; j++) box.expandByPoint(v(P0.getX(j), P0.getY(j), P0.getZ(j)).applyMatrix4(rel[i])); });
      const sx = box.max.x - box.min.x, sy = box.max.y - box.min.y, mask = new Uint8Array(256);
      parts[k].forEach((o, i) => {
        const P0 = o.geometry.attributes.position, N0 = o.geometry.attributes.normal, uv = o.geometry.attributes.uv, nm = new THREE.Matrix3().getNormalMatrix(rel[i]);
        const U = [];
        for (let j = 0; j < P0.count; j++) { const p = v(P0.getX(j), P0.getY(j), P0.getZ(j)).applyMatrix4(rel[i]); const a = (p.x - box.min.x) / sx, b = (p.y - box.min.y) / sy; uv.setXY(j, a, b); U.push([a, b]); }
        uv.needsUpdate = true;
        // the cells a front face covers (the canvas's live area)
        for (let j = 0; j + 2 < P0.count; j += 3) {
          const n = v(N0.getX(j), N0.getY(j), N0.getZ(j)).applyMatrix3(nm).normalize(); if (n.z < 0.25) continue;
          const [A, B, C] = [U[j], U[j + 1], U[j + 2]];
          for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) { if (mask[y * 16 + x]) continue; const px = (x + 0.5) / 16, py = 1 - (y + 0.5) / 16; if (inTri(px, py, A, B, C)) mask[y * 16 + x] = 1; }
        }
        o.material = MT["wear" + k] || (MT["wear" + k] = PBD.litMaterial(TILE[k].tex, 0xffffff));
      });
      MASK[k] = mask;
    }
    dressFigure();
    dirty = true;
  }
  function inTri(px, py, A, B, C) {
    const e = (P1, P2) => (px - P2[0]) * (P1[1] - P2[1]) - (P1[0] - P2[0]) * (py - P2[1]);
    const e1 = e(A, B), e2 = e(B, C), e3 = e(C, A);
    return !((e1 < 0 || e2 < 0 || e3 < 0) && (e1 > 0 || e2 > 0 || e3 > 0));
  }

  // ================================================================ the camera per station; drag turns, nothing on its own
  const CAM = {
    loom: { t: v(-1.25, 0.95, -0.95), yaw: 0.5, pitch: 0.26, dist: 3.9 },
    wardrobe: { t: v(0.15, 0.95, 0.1), yaw: 0.05, pitch: 0.12, dist: 2.9 },
    dye: { t: v(0.4, 0.95, -0.2), yaw: -0.18, pitch: 0.14, dist: 3.0 },
  };
  function aim() { dirty = true; }
  let renderer = null, running = false, raf = 0, last = 0, dirty = true, shownAt = 0, wasBlink = false;
  function setSun() { const t = CAM[ST.mode].t, d = ST.night ? v(-0.4, 0.7, 0.55) : v(0.55, 0.78, 0.42); sun.position.copy(d.normalize()).multiplyScalar(50).add(t); sun.target.position.copy(t); sun.target.updateMatrixWorld(); }
  function setNight(n) {
    ST.night = n;
    const cA = new THREE.Color(n ? 0x0e1424 : 0x9fc6e2);
    scene.background = cA.clone(); scene.fog.color.copy(cA);
    if (!n) { sun.color.setHSL(0.09, 0.5, 0.85); sun.intensity = 1.8; } else { sun.color.set(0x8fa6d8); sun.intensity = 0.035; }   // the moon, dim enough that the lamps read
    hemi.intensity = n ? 0.008 : 0.57; hemi.color.copy(cA).lerp(new THREE.Color(0xffffff), 0.35); hemi.groundColor.set(n ? 0x1a1a22 : 0x5a5040);
    glowMat.color.set(n ? 0xffd9a0 : 0x3a3832); stars.material.opacity = n ? 1 : 0;
    PBD.setLights(LAMPS); PBD.LU.uLamp.value = n ? 0.85 : 0;
    setSun(); dirty = true;
  }
  function makeRenderer() {
    renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(2, devicePixelRatio)); renderer.outputEncoding = THREE.sRGBEncoding;
    renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    const cv = renderer.domElement; cv.tabIndex = 0; cv.setAttribute("aria-label", "The workshop: the loom, the dye vat and you. Drag to turn the view.");
    view.prepend(cv);
    const pts = new Map(); let pinch = 0;
    cv.addEventListener("pointerdown", e => { cv.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY]); if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = Math.hypot(a[0] - b[0], a[1] - b[1]); } });
    cv.addEventListener("pointermove", e => {
      const p = pts.get(e.pointerId); if (!p) return; const O = CAM[ST.mode];
      if (pts.size === 2) { p[0] = e.clientX; p[1] = e.clientY; const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) O.dist = clamp(O.dist * pinch / d, 1.4, 9); pinch = d; dirty = true; return; }
      const dx = e.clientX - p[0], dy = e.clientY - p[1]; p[0] = e.clientX; p[1] = e.clientY;
      O.yaw -= dx * 0.008; O.pitch = clamp(O.pitch + dy * 0.006, -0.1, 1.2); dirty = true;
    });
    const up = e => { pts.delete(e.pointerId); pinch = 0; };
    cv.addEventListener("pointerup", up); cv.addEventListener("pointercancel", up);
    cv.addEventListener("wheel", e => { e.preventDefault(); const O = CAM[ST.mode]; O.dist = clamp(O.dist * (e.deltaY > 0 ? 1.12 : 0.89), 1.4, 9); dirty = true; }, { passive: false });
    cv.addEventListener("keydown", e => {
      const O = CAM[ST.mode], k = e.key, st = 0.06;
      if (k === "ArrowLeft") O.yaw += st; else if (k === "ArrowRight") O.yaw -= st; else if (k === "ArrowUp") O.pitch = clamp(O.pitch + st, -0.1, 1.2); else if (k === "ArrowDown") O.pitch = clamp(O.pitch - st, -0.1, 1.2);
      else if (k === "+" || k === "=") O.dist = clamp(O.dist * 0.89, 1.4, 9); else if (k === "-") O.dist = clamp(O.dist * 1.12, 1.4, 9); else return;
      e.preventDefault(); dirty = true;
    });
    new ResizeObserver(() => { dirty = true; resize(); }).observe(view);
    resize();
  }
  function resize() { if (!renderer) return; const w = view.clientWidth, hh = view.clientHeight; renderer.setSize(w, hh, false); camera.aspect = w / Math.max(1, hh); camera.updateProjectionMatrix(); }
  function placeCamera() {
    const O = CAM[ST.mode], t = O.t, cp = Math.cos(O.pitch);
    camera.position.set(t.x + Math.sin(O.yaw) * cp * O.dist, t.y + Math.sin(O.pitch) * O.dist, t.z + Math.cos(O.yaw) * cp * O.dist);
    camera.position.y = Math.max(camera.position.y, FLOOR + 0.3); camera.lookAt(t);
  }
  let lastMode = null;
  function tick(t) {
    if (!running) return;
    raf = requestAnimationFrame(tick);
    const dt = Math.min(0.05, (t - last) / 1000 || 0); last = t;
    if (ST.mode !== lastMode) { lastMode = ST.mode; setSun(); dirty = true; }
    FK.liveFace(F, dt);
    const blink = F.blinkT >= 0;
    if (!dirty && !blink && !wasBlink && t - shownAt > 3000) return;   // the first seconds draw while the textures load
    wasBlink = blink; dirty = false;
    placeCamera(); renderer.render(scene, camera);
  }

  window.LOOM3D = {
    show() {
      if (!renderer) { makeRenderer(); buildFigure(); }
      PBD.setLights(LAMPS); PBD.LU.uLamp.value = ST.night ? 0.85 : 0;
      if (!running) { running = true; dirty = true; last = shownAt = performance.now(); raf = requestAnimationFrame(tick); }
    },
    hide() { running = false; cancelAnimationFrame(raf); },
    setNight,
    // for the page's checks and the screenshots
    _mode(m) { setMode(m); }, _orbit(yaw, pitch, dist) { Object.assign(CAM[ST.mode], { yaw, pitch, dist }); dirty = true; },
    _paint(fn) { if (!ST.work) return; ST.undo.push(ST.work.slice()); for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) { const c = fn(x, y, ST.work[y * 16 + x]); if (c != null) ST.work[y * 16 + x] = c; } painted(); render(); },
    _pal: PAL, _ward: WARD, _wear: WEAR, _mask: MASK, ST,
  };
  render(); setNight(false);
})();
