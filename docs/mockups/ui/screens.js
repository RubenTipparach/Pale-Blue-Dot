// The Screens tab of docs/mockups/ui.html (ui-cleanup design 10): the game's screens laid out as
// the game lays them out after the UI cleanup, drawn on a canvas at UI scale 2 from the kit's own
// pieces as the game bakes them (ui/screens/*.png, written by tools/art/ui_slice_check.py --export
// from assets/ui: Catmull-Rom to 2 texels a native pixel, a sliced piece's outer pixel cleared).
// Every size, inset and gap is the code's (pack.rs, craft.rs, missions.rs, menu.rs, interact.rs,
// ui_kit.rs); every word is from assets/locale/locale_en.yaml. Nothing here moves on its own.
(function () {
  'use strict';
  const S = 2; // UI scale: screen px a native px (a 900 px tall window)
  const W = 800, H = 450; // the window in native px at that scale (1600 x 900)

  // slices.json: slice (top, right, bottom, left) and tiled sides, for the pieces drawn here.
  const SL = {
    frame: [[14, 14, 14, 14], true], 'oak-frame': [[14, 14, 14, 14], false],
    lintel: [[5, 9, 5, 9], true], 'button-idle': [[8, 8, 8, 8], false], 'button-focus': [[8, 8, 8, 8], false],
    'oak-button-idle': [[8, 8, 8, 8], false], 'oak-button-focus': [[8, 8, 8, 8], false],
    bar: [[4, 4, 4, 4], true], key: [[3, 2, 2, 3], false], 'oak-key': [[3, 2, 2, 3], false],
  };
  const C = { TEXT: '#eab798', TEXT_DIM: '#cfaa81', TITLE: '#faaf5c', LABEL: '#fffefe', OAK_LABEL: '#010000',
    INK: '#010000', WELL: '#011c34', STONE_MID: '#5d778d', RUNE: '#84e3b5' };
  const INSET = 13, S1 = 2, CLOSE = 16, RIM = INSET + S1, SLOT = 24;

  // ---------------------------------------------------------------- images and the font
  const IMG = {};
  function load(key, src) {
    return new Promise((ok) => { const i = new Image(); i.onload = () => { IMG[key] = i; ok(); }; i.onerror = () => ok(); i.src = src; });
  }
  let FONT = null;
  const tinted = {};
  function glyphs(colour) {
    if (tinted[colour]) return tinted[colour];
    const f = IMG.font, c = document.createElement('canvas'); c.width = f.width; c.height = f.height;
    const x = c.getContext('2d'); x.drawImage(f, 0, 0); x.globalCompositeOperation = 'source-in';
    x.fillStyle = colour; x.fillRect(0, 0, c.width, c.height);
    return (tinted[colour] = c);
  }
  function textW(t) {
    let w = 0, n = 0;
    for (const ch of String(t).toUpperCase()) { const g = FONT.glyphs[ch] || FONT.glyphs['?']; w += ch === ' ' ? FONT.space : g.w; n++; }
    return w + FONT.spacing * Math.max(n - 1, 0);
  }
  function wrap(t, width) {
    const out = []; let line = '';
    for (const word of String(t).split(' ')) {
      const next = line ? line + ' ' + word : word;
      if (textW(next) <= width || !line) line = next; else { out.push(line); line = word; }
    }
    if (line) out.push(line);
    return out;
  }
  // One line in the kit font at native (x, y): a shadow one px down and right, or an outline all
  // round, then the letters, whole texels.
  function text(g, t, x, y, colour, o = {}) {
    const draw = (col, dx, dy) => {
      const src = glyphs(col); let cx = x;
      for (const ch of String(t).toUpperCase()) {
        if (ch === ' ') { cx += FONT.space + FONT.spacing; continue; }
        const gl = FONT.glyphs[ch] || FONT.glyphs['?'];
        g.drawImage(src, gl.x, 0, gl.w, FONT.height, (cx + dx) * S, (y + dy) * S, gl.w * S, FONT.height * S);
        cx += gl.w + FONT.spacing;
      }
    };
    if (o.outline) for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, -1], [-1, 1], [1, 1]]) draw(o.outline, dx, dy);
    if (o.shadow) draw(o.shadow, 1, 1);
    draw(colour, 0, 0);
  }

  // ---------------------------------------------------------------- the 9-slice, as Bevy draws it
  // Corners at their native size; sides tiled at their own length from the start, the last tile
  // cut (`SliceScaleMode::Tile { stretch_value: 1.0 }`), or stretched; the centre stretched.
  function nine(g, key, x, y, w, h) {
    const img = IMG[key]; if (!img) return;
    const [[t, r, b, l], tile] = SL[key];
    const iw = img.width / S, ih = img.height / S;
    const part = (sx, sy, sw, sh, dx, dy, dw, dh, tx, ty) => {
      if (sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0) return;
      if (!tx && !ty) { g.drawImage(img, sx * S, sy * S, sw * S, sh * S, dx * S, dy * S, dw * S, dh * S); return; }
      if (tx) for (let o = 0; o < dw; o += sw) { const k = Math.min(sw, dw - o); g.drawImage(img, sx * S, sy * S, k * S, sh * S, (dx + o) * S, dy * S, k * S, dh * S); }
      if (ty) for (let o = 0; o < dh; o += sh) { const k = Math.min(sh, dh - o); g.drawImage(img, sx * S, sy * S, sw * S, k * S, dx * S, (dy + o) * S, dw * S, k * S); }
    };
    const mw = iw - l - r, mh = ih - t - b, dw = w - l - r, dh = h - t - b;
    part(0, 0, l, t, x, y, l, t); part(iw - r, 0, r, t, x + w - r, y, r, t);
    part(0, ih - b, l, b, x, y + h - b, l, b); part(iw - r, ih - b, r, b, x + w - r, y + h - b, r, b);
    part(l, 0, mw, t, x + l, y, dw, t, tile, false); part(l, ih - b, mw, b, x + l, y + h - b, dw, b, tile, false);
    part(0, t, l, mh, x, y + t, l, dh, false, tile); part(iw - r, t, r, mh, x + w - r, y + t, r, dh, false, tile);
    part(l, t, mw, mh, x + l, y + t, dw, dh);
  }
  const whole = (g, key, x, y, w, h) => { const i = IMG[key]; if (i) g.drawImage(i, x * S, y * S, (w || i.width / S) * S, (h || i.height / S) * S); };
  const icon = (g, key, x, y) => whole(g, key, x, y, 16, 16);

  // ---------------------------------------------------------------- the kit's builders
  // menu::title_board: the oak lintel pegged one px above the frame, centred over `cx`, its row
  // taking the X's height (menu::TITLE_ROW) in the column.
  function titleBoard(g, title, frameX, frameW, frameY) {
    const w = Math.max(40, 11 + textW(title) + 11), h = 16;
    const x = frameX + Math.round((frameW - w) / 2), y = frameY - 1;
    nine(g, 'lintel', x, y, w, h);
    text(g, title, x + 11, y + 5, C.OAK_LABEL);
  }
  // ui_kit::close_corner: the 16 px close inside the frame at the inset.
  const closeX = (g, set, fx, fy, fw) => whole(g, (set === 'oak' ? 'oak-' : '') + 'close-idle', fx + fw - INSET - CLOSE, fy + INSET, CLOSE, CLOSE);
  // ui_kit::plaque, a label centred, chalk on stone or cut dark in oak.
  function plaque(g, set, x, y, w, label, focus) {
    const key = (set === 'oak' ? 'oak-' : '') + (focus ? 'button-focus' : 'button-idle');
    nine(g, key, x, y, w, 22);
    const tx = x + Math.round((w - textW(label)) / 2);
    if (set === 'oak') text(g, label, tx, y + 8, C.OAK_LABEL); else text(g, label, tx, y + 8, C.LABEL, { shadow: C.WELL });
  }
  function slot(g, x, y, item, n, sel) {
    whole(g, sel ? 'slot-selected' : 'slot-idle', x, y, SLOT, SLOT);
    if (item) icon(g, item, x + 4, y + 4);
    if (n) text(g, String(n), x + SLOT - 3 - textW(String(n)), y + SLOT - 9, C.LABEL, { outline: C.INK });
  }
  function keyCap(g, set, x, y, label) {
    const w = Math.max(16, 4 + textW(label) + 3);
    nine(g, set === 'oak' ? 'oak-key' : 'key', x, y, w, 16);
    if (set === 'oak') text(g, label, x + 4, y + 3, C.OAK_LABEL); else text(g, label, x + 4, y + 3, C.LABEL, { shadow: C.WELL });
    return w;
  }

  // ---------------------------------------------------------------- the screens
  const L = {}; // locale lines used here, filled from LOCALE below
  function back(g, bg, dim) {
    const i = IMG[bg];
    if (i) { const k = Math.max(W * S / i.width, H * S / i.height); g.drawImage(i, (W * S - i.width * k) / 2, (H * S - i.height * k) / 2, i.width * k, i.height * k); }
    if (dim) { g.fillStyle = dim; g.fillRect(0, 0, W * S, H * S); }
  }
  // The pack and its craft panel (pack.rs `spawn`, craft.rs `spawn_pack_craft`), with the tab strip
  // (missions.rs TABS: oak plaques 70 wide, 4 apart, 10 from the top). Explorer: no stats panel.
  function pack(g) {
    back(g, 'meadow');
    const tabs = ['pack', 'missions', 'map', 'guide', 'menu'];
    const tw = tabs.map((t) => Math.max(70, 10 + textW(L['missions.tab.' + t]) + 10));
    let tx = Math.round((W - tw.reduce((a, b) => a + b, 0) - 4 * (tabs.length - 1)) / 2);
    tabs.forEach((t, i) => { plaque(g, 'oak', tx, 10, tw[i], L['missions.tab.' + t], i === 0); tx += tw[i] + 4; });
    const listH = 22 * 9 + 8; // list_height(14): nine rows shown
    const packW = 10 * SLOT + 2 * RIM, packH = 160;
    const craftW = 180 + 2 * RIM, craftH = Math.max(214, CLOSE + listH + 6 + 3 + SLOT + 4 + 10 + 2 * RIM);
    const pairW = packW + 8 + craftW, pairH = Math.max(packH, craftH);
    const px0 = Math.round((W - pairW) / 2), py0 = Math.round((H - pairH) / 2);
    // the pack
    nine(g, 'frame', px0, py0, packW, packH);
    titleBoard(g, L['pack.pack'], px0 + RIM, 10 * SLOT, py0);
    const items = [['pickaxe', 0], ['axe', 0], ['shovel', 0], ['torch', 6], ['rod', 0], ['grain', 12], ['bread', 3], ['ingot', 4], ['flour', 2]];
    for (let r = 0; r < 3; r++) for (let c = 0; c < 10; c++) {
      const it = r === 0 && c < 4 ? items[c + 5] : null;
      slot(g, px0 + RIM + c * SLOT, py0 + RIM + CLOSE + r * SLOT, it && it[0], it && it[1]);
    }
    const hotY = py0 + packH - RIM - SLOT;
    text(g, L['pack.hotbar'], px0 + RIM, hotY - 3 - 8, C.TEXT_DIM, { shadow: C.INK });
    for (let c = 0; c < 10; c++) { const it = items[c]; slot(g, px0 + RIM + c * SLOT, hotY, it && c < 5 ? it[0] : null, it && c < 5 ? it[1] : 0, c === 1); }
    // the craft panel; the one X is the rightmost panel's (menu::one_close_x)
    const cx = px0 + packW + 8, cy = py0;
    nine(g, 'frame', cx, cy, craftW, craftH);
    closeX(g, 'stone', cx, cy, craftW);
    titleBoard(g, L['craft.title'], cx + RIM, 180, cy);
    const rows = [['planks', 'X4'], ['rope', ''], ['survey stakes', 'X4'], ['workbench', ''], ['stone axe', ''], ['torch', 'X2'], ['straw', ''], ['stone spear', ''], ['stone arrow', 'X4']];
    const rIcon = { 'stone axe': 'axe', torch: 'torch', straw: 'grain' };
    rows.forEach(([name, n], k) => {
      const y = cy + RIM + CLOSE + k * 23;
      nine(g, k === 0 ? 'button-focus' : 'button-idle', cx + RIM, y, 180, 22);
      if (rIcon[name]) icon(g, rIcon[name], cx + RIM + 4, y + 3);
      text(g, name, cx + RIM + 24, y + 8, C.LABEL, { shadow: C.WELL });
      if (n) text(g, n, cx + RIM + 180 - 6 - textW(n), y + 8, C.LABEL, { shadow: C.WELL });
    });
    // the craft row under the list (craft_row): the inputs, an arrow, the output, CRAFT
    const fy = cy + RIM + CLOSE + listH + 6 + 3;
    let fx = cx + RIM;
    slot(g, fx, fy, null, 0); fx += SLOT + 3;
    text(g, '→', fx, fy + 9, C.TEXT, { shadow: C.INK }); fx += 7 + 3;
    slot(g, fx, fy, null, 0); fx += SLOT + 3;
    plaque(g, 'stone', cx + RIM + 180 - 56, fy + 1, 56, L['craft.craft']);
    return 'pack';
  }
  // The goals tracker (missions.rs `spawn`): the stone frame at left 6, top 62, padded by the
  // inset and a step, 150 to 200 wide; the title, a rule, then a row per objective (a 12 px check,
  // a 16 px icon, the words wrapped at 134 px). Two missions: one short, one that wraps.
  function tracker(g) {
    back(g, 'desert');
    const inner = 200 - 2 * RIM, rowWords = inner - 12 - 16 - 8;
    const box = (x, y, title, objs) => {
      const tl = wrap(title, inner);
      const rows = objs.map(([t, done, ic]) => ({ lines: wrap(t, rowWords), done, ic }));
      const wordsW = (r) => Math.max(...r.lines.map(textW));
      const contentW = Math.max(...tl.map(textW), ...rows.map((r) => 12 + 4 + 16 + 4 + wordsW(r)));
      const w = Math.min(200, Math.max(150, contentW + 2 * RIM));
      const rowH = (r) => Math.max(16, r.lines.length * 8 + (r.lines.length - 1));
      const h = RIM + tl.length * 7 + (tl.length - 1) + 3 + 1 + 1 + rows.reduce((a, r) => a + 3 + rowH(r), 0) + RIM;
      nine(g, 'frame', x, y, w, h);
      let cy = y + RIM;
      tl.forEach((ln, i) => text(g, ln, x + RIM, cy + i * 8, C.TITLE, { outline: C.INK }));
      cy += tl.length * 7 + (tl.length - 1) + 3;
      g.fillStyle = C.STONE_MID; g.fillRect((x + RIM) * S, cy * S, (w - 2 * RIM) * S, S); cy += 2;
      for (const r of rows) {
        cy += 3; const rh = rowH(r), mid = cy + rh / 2;
        whole(g, r.done ? 'check-on' : 'check-off', x + RIM, Math.round(mid - 6), 12, 12);
        if (r.ic) icon(g, r.ic, x + RIM + 16, Math.round(mid - 8));
        const th = r.lines.length * 8 + (r.lines.length - 1);
        r.lines.forEach((ln, i) => text(g, ln, x + RIM + 36, Math.round(mid - th / 2) + i * 9, C.TEXT, { shadow: C.INK }));
        cy += rh;
      }
      return h;
    };
    const m1 = L['mission.stone-tools'], m2 = L['mission.flock'];
    const h1 = box(6, 62, m1.title, [[m1.objective[0], true, 'pickaxe'], [m1.objective[1], false, 'shovel']]);
    box(6, 62 + h1 + 12, m2.title, [[m2.objective[0], false, null], [m2.objective[1], false, null]]);
    // the interact prompt (interact.rs `spawn_prompt`): the key cap, 5 px, the words outlined
    const words = L['interact.act.open'].replace('{thing}', 'workbench');
    const pw = Math.max(16, 4 + textW(L['interact.key']) + 3) + 5 + textW(words);
    const px0 = Math.round((W - pw) / 2), py0 = Math.round(H * 0.52);
    const kw = keyCap(g, 'stone', px0, py0, L['interact.key']);
    text(g, words, px0 + kw + 5, py0 + 2 + 2, C.LABEL, { outline: C.INK });
    // the crosshair
    g.fillStyle = 'rgba(255,254,254,.85)'; g.fillRect((W / 2 - 1) * S, (H / 2 - 4) * S, 2 * S, 8 * S); g.fillRect((W / 2 - 4) * S, (H / 2 - 1) * S, 8 * S, 2 * S);
    return 'hud';
  }
  // The workbench (craft.rs `spawn_station_bench`): the stone frame as wide as the pack's rock
  // (268), grown to fit; its lintel and X, its 78 recipes as wells ten to a row, the craft row,
  // the queue's line and bar.
  function bench(g) {
    back(g, 'meadow');
    const w = 268, count = 78, rows = Math.ceil(count / 10);
    const h = RIM + CLOSE + rows * SLOT + 3 + SLOT + 4 + 8 + 3 + 10 + 6 + RIM;
    const x = Math.round((W - w) / 2), y = Math.round((H - h) / 2);
    nine(g, 'frame', x, y, w, h);
    closeX(g, 'stone', x, y, w);
    titleBoard(g, L['craft.workbench'], x + RIM, w - 2 * RIM, y);
    const ic = ['pickaxe', 'shovel', 'axe', 'torch', 'rod', 'bread', 'ingot', 'flour', 'grain', 'hand'];
    for (let k = 0; k < count; k++) {
      const r = Math.floor(k / 10), c = k % 10;
      slot(g, x + RIM + c * SLOT, y + RIM + CLOSE + r * SLOT, k < 10 ? ic[k] : null, 0, k === 0);
    }
    let cy = y + RIM + CLOSE + rows * SLOT + 3, cx = x + RIM;
    for (let k = 0; k < 3; k++) { slot(g, cx, cy, k === 0 ? 'ingot' : null, k === 0 ? 2 : 0); cx += SLOT + 3; }
    text(g, '→', cx, cy + 9, C.TEXT, { shadow: C.INK }); cx += 10;
    slot(g, cx, cy, 'pickaxe', 0);
    plaque(g, 'stone', x + w - RIM - 56, cy + 1, 56, L['craft.craft']);
    cy += SLOT + 4;
    const line = L['craft.queue'] || '';
    if (line) text(g, line, x + RIM, cy, C.TEXT, { shadow: C.INK });
    cy += 8 + 3;
    nine(g, 'bar', x + RIM, cy, w - 2 * RIM, 10);
    whole(g, 'fill-progress', x + RIM + 5, cy + 3, Math.round((w - 2 * RIM - 10) * 0.4), 3);
    return 'bench';
  }
  // The pause menu (menu.rs): the world dimmed, the oak frame 120 wide, the lintel and the oak X,
  // five oak plaques the panel's width, three apart; RESUME has the focus.
  function pause(g) {
    back(g, 'desert', 'rgba(1,14,26,.45)');
    const w = 120, labels = ['menu.resume', 'menu.saves', 'menu.settings', 'menu.main_menu', 'menu.quit'];
    const h = RIM + CLOSE + 3 + labels.length * 22 + (labels.length - 1) * 3 + RIM;
    const x = Math.round((W - w) / 2), y = Math.round((H - h) / 2);
    nine(g, 'oak-frame', x, y, w, h);
    closeX(g, 'oak', x, y, w);
    titleBoard(g, L['menu.paused'], x + RIM, w - 2 * RIM, y);
    labels.forEach((k, i) => plaque(g, 'oak', x + RIM, y + RIM + CLOSE + 3 + i * 25, w - 2 * RIM, L[k], i === 0));
    return 'pause';
  }
  const SCREENS = { pack, tracker, bench, pause };

  // ---------------------------------------------------------------- the tab
  let ready = null;
  function prepare() {
    if (ready) return ready;
    const pieces = ['frame', 'oak-frame', 'lintel', 'button-idle', 'button-focus', 'oak-button-idle', 'oak-button-focus', 'bar', 'key', 'oak-key',
      'close-idle', 'oak-close-idle', 'slot-idle', 'slot-selected', 'check-off', 'check-on', 'fill-progress'];
    const jobs = pieces.map((p) => load(p, `ui/screens/${p}.png`));
    for (const n of ['pickaxe', 'axe', 'shovel', 'torch', 'rod', 'hand']) jobs.push(load(n, `ui/game/${n}.png`));
    for (const n of ['bread', 'grain', 'ingot', 'flour']) jobs.push(load(n, `ui/items/${n}.png`));
    jobs.push(load('meadow', 'ui/game/day-meadow.jpg'), load('desert', 'ui/game/day-desert.jpg'), load('font', 'ui/font/kit-font.png'));
    jobs.push(fetch('ui/font/kit-font.json').then((r) => r.json()).then((j) => { FONT = j; }));
    Object.assign(L, window.PBD_SCREENS_LOCALE || {});
    ready = Promise.all(jobs);
    return ready;
  }
  function draw() {
    const sel = document.getElementById('screensPick'), cv = document.getElementById('screensCanvas');
    if (!sel || !cv) return;
    prepare().then(() => {
      cv.width = W * S; cv.height = H * S;
      const g = cv.getContext('2d'); g.imageSmoothingEnabled = false;
      SCREENS[sel.value](g);
    });
  }
  function open() {
    const sel = document.getElementById('screensPick');
    if (sel && !sel.dataset.wired) { sel.dataset.wired = '1'; sel.addEventListener('change', draw); }
    draw();
  }
  window.PBDScreens = { open };
})();
