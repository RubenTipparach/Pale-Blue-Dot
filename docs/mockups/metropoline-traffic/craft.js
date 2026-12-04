// craft.js: M42's craft (Metropoline's flying traffic). Every design is ONE lofted hull, the way
// tools/art/metropoline_ships.py bakes the five in the game: a ring at each station along the
// hull, a superellipse whose sides draw out into wings, whose top draws up into a fin, whose
// belly drops into a keel and whose corners swell into fan pods or pontoons. The ring has 24
// points and the stations are eased between with Catmull-Rom, so a hull is curved and smooth
// shaded, hard only at its engine face. Nothing is a primitive stuck on: a canopy, a wing, a pod
// is the hull's own section changing.
//
// Each hull's texture is painted here in the game's pixel style, unwrapped as the game's ship
// texture is (u round the hull from the right tip over the top, v from the nose to the stern),
// nearest sampled, with a glow twin that burns at night: windows, canopy, running lights, engine.
//
// A station: [x, half width, half height, wing, lift, fin, keel, corner pods, belly pontoons, p]
// (x from the stern, metres; p overrides the design's superellipse power).
"use strict";
(function () {
  const N = 24;
  const C = {
    GLASS: [46, 40, 38], GLASS_HI: [104, 86, 70], PALE: [255, 230, 186], TEAL: [112, 222, 206],
    RED: [255, 64, 52], GREEN: [70, 255, 120], WHITE: [255, 255, 255], BLUE: [80, 140, 255], BLACK: [0, 0, 0],
  };
  const M32 = 0xffffffff;
  function h(x, y, s) {
    let v = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 2246822519 | 0)) >>> 0;
    v = Math.imul(v ^ (v >>> 13), 1274126177) >>> 0;
    return ((v ^ (v >>> 16)) >>> 0) / 4294967296;
  }
  const mul = (c, k) => c.map(a => Math.max(0, Math.min(255, Math.round(a * k))));
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const hex = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16));

  // ---- the designs ------------------------------------------------------------------------------
  // fam: shuttles | cars | cargo | freighters. game: the mesh's name in metropoline_ships.glb.
  // tex: what the painter draws. alt: the variant toggle (its name, and stations or tex changes).
  const S = (x, w, hh, wing = 0, lift = 0, fin = 0, keel = 0, cn = 0, pont = 0, p) => [x, w, hh, wing, lift, fin, keel, cn, pont, p];
  // the five in the game, their stations as tools/art/metropoline_ships.py has them
  const GAME = {
    shuttle: [2.6, [S(0, 1.3, 1.1), S(2, 1.6, 1.3, .5), S(6, 1.7, 1.4, .9, .1), S(9.5, 1.4, 1.2, .3, .2), S(12.5, .8, .7, 0, .1), S(14, .15, .12)]],
    courier: [2.2, [S(0, .9, .7), S(2.5, 1.1, .8, 1.6), S(6, 1, .8, 2.4), S(10, .9, .7, .8, .1), S(15, .6, .5, 0, .1), S(18, .1, .1)]],
    hauler: [4.5, [S(0, 3.4, 3.2), S(3, 4, 3.8, .15), S(14, 4.2, 4, .2), S(26, 4, 3.8, .15, .2), S(31, 2.8, 2.6, 0, .4), S(34, .6, .6, 0, .4)]],
    lifter: [3.0, [S(0, 4, 1.4), S(3, 5.5, 1.9, .4), S(11, 6.2, 2.1, .7), S(19, 5.2, 1.9, .3, .1), S(24, 2.6, 1.2, 0, .2), S(26, .4, .3, 0, .2)]],
    liner: [2.4, [S(0, 3.6, 3), S(5, 4.4, 3.6, .5), S(20, 4.6, 3.8, 1.1), S(38, 4.4, 3.6, .6, .2), S(50, 3.4, 2.8, .1, .4), S(57, 1.6, 1.3, 0, .4), S(60, .2, .2, 0, .3)]],
  };
  // the redraws of the game's five: the same stations with a rounder nose and a canopy where the
  // game has a pale patch; their texture lighter (the owner: "dark silhouettes")
  const REDRAW = {
    shuttle: [S(0, 1.3, 1.1, 0, 0, .25), S(2, 1.6, 1.3, .5, 0, .2), S(6, 1.7, 1.4, .9, .1), S(9.5, 1.45, 1.25, .3, .2), S(12.2, 1.0, .85, 0, .15), S(13.6, .55, .45, 0, .1), S(14.3, .12, .1, 0, .08)],
    courier: [S(0, .9, .7, 0, 0, .3), S(2.5, 1.1, .8, 1.6, 0, .25), S(6, 1, .8, 2.4), S(10, .9, .72, .8, .1), S(14.6, .7, .55, 0, .1), S(17.2, .38, .3, 0, .08), S(18.2, .08, .07, 0, .06)],
    hauler: [S(0, 3.4, 3.2), S(3, 4, 3.8, .15), S(14, 4.2, 4, .2), S(26, 4, 3.8, .15, .2), S(31, 3.2, 3, 0, .4), S(33.4, 1.9, 1.8, 0, .4), S(34.6, .5, .5, 0, .4)],
    lifter: [S(0, 4, 1.4, 0, 0, .3), S(3, 5.5, 1.9, .4), S(11, 6.2, 2.1, .7), S(19, 5.2, 1.9, .3, .1), S(23.6, 3.2, 1.4, 0, .2), S(25.6, 1.4, .8, 0, .2), S(26.4, .3, .25, 0, .2)],
    liner: [S(0, 3.6, 3, 0, 0, .35), S(5, 4.4, 3.6, .5, 0, .2), S(20, 4.6, 3.8, 1.1), S(38, 4.4, 3.6, .6, .2), S(50, 3.6, 3, .1, .4), S(56, 2.6, 2.1, 0, .45), S(59, 1.4, 1.1, 0, .4), S(60.6, .2, .2, 0, .35)],
  };
  const D = [];
  const add = d => { d.p = d.p || 2.6; D.push(d); return d; };
  const BRONZE = "#96 6c 42".replace(/ /g, ""), PLATE = "#b9a78f", BONE = "#cdbfa6", UMBER = "#7a6a5a";

  // shuttles: people movers
  add({ id: "shuttle", fam: "shuttles", name: "Shuttle", role: "14 m, 12 seats", game: "ship_shuttle", p: GAME.shuttle[0], st: GAME.shuttle[1], redraw: REDRAW.shuttle,
    hull: PLATE, accent: "#966c42", light: "#ffbe68", tex: { win: [[.125, .19, .78, 2]], canopy: [.03, .14, .17, .33], nav: .55, stripe: .07, nose: 0 } });
  add({ id: "commuter", fam: "shuttles", name: "Commuter", role: "24 m, 40 seats, two doors a side", p: 3.2,
    st: [S(0, 1.4, 1.3, 0, 0, .3), S(2, 1.8, 1.6, .2, 0, .25), S(6, 1.9, 1.7, .35), S(16, 1.9, 1.7, .35), S(20, 1.75, 1.55, .1, .1), S(22.6, 1.2, 1.05, 0, .15), S(23.8, .55, .5, 0, .12), S(24.4, .12, .1, 0, .1)],
    alt: { name: "Stub wings", st: [S(0, 1.4, 1.3, 0, 0, .3), S(2, 1.8, 1.6, .5, 0, .25), S(6, 1.9, 1.7, 1.1), S(12, 1.9, 1.7, .9), S(18, 1.85, 1.6, .2, .1), S(22.6, 1.2, 1.05, 0, .15), S(23.8, .55, .5, 0, .12), S(24.4, .12, .1, 0, .1)] },
    hull: BONE, accent: "#3f7f78", light: "#ffbe68", tex: { win: [[.1, .12, .86, 2], [.15, .12, .86, 2]], doors: [.3, .62], canopy: [.02, .09, .14, .36], nav: .7, stripe: .05, nose: .015 } });
  add({ id: "skybus", fam: "shuttles", name: "Sky bus", role: "18 m, two decks, 60 seats", p: 2.9,
    st: [S(0, 1.6, 2.2, 0, .3, .5), S(2, 1.8, 2.5, .25, .3, .3), S(10, 1.85, 2.6, .3, .3), S(14.5, 1.7, 2.3, .1, .3), S(17, 1.1, 1.5, 0, .35), S(18.3, .25, .3, 0, .35)],
    alt: { name: "Glass roof", tex: { roof: [.1, .82] } },
    hull: "#c3ab84", accent: "#8a4a32", light: "#ffd9a0", tex: { win: [[.07, .14, .84, 2], [.15, .12, .84, 2]], canopy: [.02, .1, .13, .37], nav: .6, stripe: .03, nose: .02 } });
  add({ id: "gondola", fam: "shuttles", name: "Air gondola", role: "9 m, 8 seats, a glass front", p: 2.4,
    st: [S(0, 1.1, .9, 0, 0, .2, 0, .25), S(1.2, 1.45, 1.15, 0, 0, 0, 0, .4), S(4.5, 1.6, 1.3, 0, 0, 0, 0, .45), S(7.2, 1.45, 1.2, 0, .05, 0, 0, .35), S(8.6, .85, .75, 0, .05, 0, 0, .1), S(9.3, .15, .12, 0, .05)],
    alt: { name: "Stub wings", st: [S(0, 1.1, .9, 0, 0, .2), S(1.2, 1.45, 1.15, .4), S(4.5, 1.6, 1.3, .9), S(7.2, 1.45, 1.2, .3, .05), S(8.6, .85, .75, 0, .05), S(9.3, .15, .12, 0, .05)] },
    hull: "#d2c6b0", accent: "#3f7f78", light: "#ffe2b8", tex: { canopy: [.01, .38, .04, .46], win: [[.12, .42, .8, 2]], fans: [.22, .78], nav: .5, nose: 0 } });

  // flying cars: small personal craft
  const fanCar = (len, w, hh, canopyH) => [S(0, w * .8, hh * .8, 0, 0, 0, 0, .35), S(len * .12, w, hh, 0, 0, 0, 0, .55), S(len * .5, w, hh * 1.05, 0, .03, canopyH, 0, .5),
    S(len * .78, w * .85, hh * .85, 0, .02, canopyH * .6, 0, .4), S(len * .94, w * .5, hh * .5, 0, 0, 0, 0, .15), S(len, .08, .07)];
  const wingCar = (len, w, hh, canopyH) => [S(0, w * .8, hh * .8, .5), S(len * .12, w, hh, 1.1), S(len * .45, w, hh * 1.05, .7, .03, canopyH),
    S(len * .78, w * .85, hh * .85, .1, .02, canopyH * .6), S(len * .94, w * .5, hh * .5), S(len, .08, .07)];
  add({ id: "runabout", fam: "cars", name: "Runabout", role: "4.4 m, two seats", p: 2.3, st: fanCar(4.4, .78, .5, .55), alt: { name: "Swept wings", st: wingCar(4.4, .72, .48, .55) },
    hull: "#c9b48e", accent: "#966c42", light: "#ffbe68", tex: { canopy: [.2, .58, .12, .38], fans: [.16, .78], nav: .2, stripe: .04 } });
  add({ id: "sedan", fam: "cars", name: "Sedan", role: "5.2 m, four seats", p: 2.6, st: fanCar(5.2, .85, .52, .5), alt: { name: "Swept wings", st: wingCar(5.2, .8, .5, .5) },
    hull: "#8d9a94", accent: "#cdbfa6", light: "#ffd9a0", tex: { canopy: [.16, .66, .1, .4], fans: [.15, .8], nav: .2, stripe: .05 } });
  add({ id: "sport", fam: "cars", name: "Sport", role: "4.8 m, two seats, low", p: 2.0,
    st: [S(0, .7, .32, .9), S(.6, .85, .38, 1.3), S(2.2, .8, .42, .7, 0, .7), S(3.6, .6, .3, .1, 0, .2), S(4.5, .3, .15), S(4.9, .05, .04)],
    alt: { name: "Fan pods", st: [S(0, .7, .34, 0, 0, 0, 0, .5), S(.6, .85, .4, 0, 0, 0, 0, .6), S(2.2, .8, .42, 0, 0, .7, 0, .45), S(3.6, .6, .3, 0, 0, .2, 0, .3), S(4.5, .3, .15), S(4.9, .05, .04)] },
    hull: "#a8503a", accent: "#2e2622", light: "#ffbe68", tex: { canopy: [.3, .6, .15, .35], nav: .85, stripe: .09, nose: .04 } });
  add({ id: "van", fam: "cars", name: "Family van", role: "5.8 m, seven seats", p: 3.4, st: fanCar(5.8, .95, .8, .15), alt: { name: "Swept wings", st: wingCar(5.8, .9, .78, .15) },
    hull: "#d2c6b0", accent: "#3f7f78", light: "#ffe2b8", tex: { canopy: [.06, .2, .1, .4], win: [[.12, .26, .72, 3]], fans: [.15, .82], nav: .2, stripe: .03 } });
  add({ id: "taxi", fam: "cars", name: "Taxi", role: "5 m, four seats, a lit roof sign", p: 2.6, st: fanCar(5, .84, .54, .5), alt: { name: "Swept wings", st: wingCar(5, .8, .52, .5) },
    hull: "#d0a050", accent: "#2e2622", light: "#ffbe68", tex: { canopy: [.16, .62, .1, .4], fans: [.15, .8], sign: [.42, .52], nav: .2, checks: true } });
  add({ id: "patrol", fam: "cars", name: "Patrol", role: "5.4 m, two seats, a light bar", p: 2.4, st: fanCar(5.4, .86, .52, .45), alt: { name: "Swept wings", st: wingCar(5.4, .82, .5, .45) },
    hull: "#4a4440", accent: "#d2c6b0", light: "#ffd9a0", tex: { canopy: [.18, .6, .11, .39], fans: [.15, .8], bar: [.44, .5], nav: .2, stripe: .06 } });

  // couriers and haulers: small and medium cargo
  add({ id: "courier", fam: "cargo", name: "Courier", role: "18 m, fast parcels", game: "ship_courier", p: GAME.courier[0], st: GAME.courier[1], redraw: REDRAW.courier,
    hull: PLATE, accent: "#966c42", light: "#70dece", tex: { win: [[.125, .22, .4, 2]], canopy: [.04, .16, .18, .32], nav: .62, stripe: .1 } });
  add({ id: "drone", fam: "cargo", name: "Parcel drone", role: "2.6 m, no crew", p: 2.4,
    st: [S(0, .7, .3, 0, 0, 0, .3, .6), S(.5, .85, .34, 0, 0, 0, .5, .7), S(1.9, .85, .34, 0, 0, 0, .5, .7), S(2.4, .55, .25, 0, 0, 0, .2, .4), S(2.7, .06, .05)],
    alt: { name: "Long range", st: [S(0, .6, .3, .4, 0, .3, .3), S(.5, .7, .34, 1.4, 0, 0, .5), S(2.4, .7, .34, 1.0, 0, 0, .5), S(3.4, .45, .25, 0, 0, 0, .2), S(3.8, .05, .05)] },
    hull: "#d0a050", accent: "#2e2622", light: "#70dece", tex: { fans: [.15, .78], nav: .2, chevrons: [.75, .95], nose: .05 } });
  add({ id: "cvan", fam: "cargo", name: "Courier van", role: "8 m, a ton of parcels", p: 3.0,
    st: [S(0, 1.05, 1.0, 0, .05, 0, 0, .3), S(.8, 1.2, 1.15, 0, .05, 0, 0, .45), S(5.4, 1.2, 1.15, 0, .05, 0, 0, .45), S(6.8, 1.05, .95, 0, 0, 0, 0, .3), S(7.7, .6, .55), S(8.2, .1, .1)],
    alt: { name: "Stub wings", st: [S(0, 1.05, 1.0, .3, .05), S(.8, 1.2, 1.15, .7, .05), S(5.4, 1.2, 1.15, .6, .05), S(6.8, 1.05, .95, .1), S(7.7, .6, .55), S(8.2, .1, .1)] },
    hull: "#cdbfa6", accent: "#a8503a", light: "#ffbe68", tex: { canopy: [.03, .2, .12, .38], fans: [.14, .7], nav: .3, stripe: .02, chevrons: [.8, .96], hatch: [.3, .7] } });
  add({ id: "boxhauler", fam: "cargo", name: "Box hauler", role: "14 m, a cab and a cargo box", p: 2.6,
    st: [S(0, 1.8, 1.8, 0, .2, 0, 0, 0, 0, 7), S(1, 1.9, 1.9, .1, .2, 0, 0, 0, 0, 7), S(9.5, 1.9, 1.9, .1, .2, 0, 0, 0, 0, 7), S(10.3, 1.45, 1.4, 0, 0, 0, 0, 0, 0, 3.2), S(12.6, 1.35, 1.25, 0, 0, 0, 0, 0, 0, 2.8), S(13.7, .75, .65, 0, 0, 0, 0, 0, 0, 2.4), S(14.3, .12, .1)],
    alt: { name: "Pontoons", st: [S(0, 1.8, 1.8, 0, .2, 0, 0, 0, .6, 6), S(1, 1.9, 1.9, 0, .2, 0, 0, 0, .7, 6), S(9.5, 1.9, 1.9, 0, .2, 0, 0, 0, .7, 6), S(10.3, 1.45, 1.4, 0, 0, 0, 0, 0, .4, 3.2), S(12.6, 1.35, 1.25, 0, 0, 0, 0, 0, .2, 2.8), S(13.7, .75, .65, 0, 0, 0, 0, 0, 0, 2.4), S(14.3, .12, .1)] },
    hull: "#b9a78f", accent: "#3f7f78", light: "#ffbe68", tex: { canopy: [.02, .14, .14, .36], nav: .6, chevrons: [.88, .97], hatch: [.3, .9], stripe: .03 } });
  add({ id: "tanker", fam: "cargo", name: "Tanker", role: "16 m, water or fuel", p: 2.0,
    st: [S(0, 1.7, 1.7, 0, 0, .3), S(1.5, 2.1, 2.1, .2), S(12, 2.1, 2.1, .2), S(14, 1.7, 1.6, 0, .1), S(15.4, .9, .8, 0, .12), S(16.2, .14, .12, 0, .1)],
    alt: { name: "Twin tanks", st: [S(0, 2.2, 1.3, 0, 0, .3, 0, 0, .8), S(1.5, 2.6, 1.6, .1, 0, 0, 0, 0, .9), S(12, 2.6, 1.6, .1, 0, 0, 0, 0, .9), S(14, 1.9, 1.4, 0, .1, 0, 0, 0, .3), S(15.4, .9, .8, 0, .12), S(16.2, .14, .12, 0, .1)] },
    hull: "#8d9a94", accent: "#d0a050", light: "#70dece", tex: { canopy: [.02, .1, .16, .34], nav: .6, rings: [.2, .4, .6, .8], stripe: .1 } });

  // freighters: big cargo lifters and haulers
  add({ id: "hauler", fam: "freighters", name: "Hauler", role: "34 m, bulk cargo", game: "ship_hauler", p: GAME.hauler[0], st: GAME.hauler[1], redraw: REDRAW.hauler,
    hull: PLATE, accent: "#966c42", light: "#ffbe68", tex: { win: [[.125, .06, .14, 2]], canopy: [.02, .07, .18, .32], nav: .5, chevrons: [.9, .97], hatch: [.25, .85], stripe: .05 } });
  add({ id: "lifter", fam: "freighters", name: "Lifter", role: "26 m, a flat lifting body", game: "ship_lifter", p: GAME.lifter[0], st: GAME.lifter[1], redraw: REDRAW.lifter,
    hull: PLATE, accent: "#966c42", light: "#70dece", tex: { win: [[.125, .1, .25, 2]], canopy: [.03, .1, .19, .31], nav: .55, hatch: [.3, .8], stripe: .08 } });
  add({ id: "liner", fam: "freighters", name: "Liner", role: "60 m, 400 passengers", game: "ship_liner", p: GAME.liner[0], st: GAME.liner[1], redraw: REDRAW.liner,
    hull: BONE, accent: "#966c42", light: "#ffbe68", tex: { win: [[.1, .08, .9, 2], [.15, .1, .88, 2]], canopy: [.01, .05, .17, .33], nav: .6, stripe: .05, nose: 0 } });
  add({ id: "container", fam: "freighters", name: "Container lifter", role: "48 m, 40 containers on its back", p: 5,
    st: [S(0, 6.5, 1.8, 0, 0, .5, 0, 0, 0, 5), S(3, 7.2, 2.1, .3, 0, .2, 0, 0, 0, 5), S(40, 7.2, 2.1, .3, 0, 0, 0, 0, 0, 5), S(44.5, 5.5, 1.8, 0, .2, 0, 0, 0, 0, 3.5), S(47, 2.8, 1.2, 0, .3, 0, 0, 0, 0, 2.6), S(48.4, .4, .3, 0, .3)],
    alt: { name: "Pontoons", st: [S(0, 6.5, 1.8, 0, 0, .5, 0, 0, .8, 4), S(3, 7.2, 2.1, 0, 0, .2, 0, 0, 1, 4), S(40, 7.2, 2.1, 0, 0, 0, 0, 0, 1, 4), S(44.5, 5.5, 1.8, 0, .2, 0, 0, 0, .5, 3.5), S(47, 2.8, 1.2, 0, .3, 0, 0, 0, 0, 2.6), S(48.4, .4, .3, 0, .3)] },
    hull: "#8d8478", accent: "#d0a050", light: "#ffbe68", tex: { canopy: [.01, .06, .18, .32], containers: [.08, .9], nav: .5, chevrons: [.92, .98] } });
  add({ id: "bulk", fam: "freighters", name: "Bulk freighter", role: "80 m, ore and grain", p: 3.4,
    st: [S(0, 5.2, 5.4, 0, 0, .45, .2), S(4, 6, 6.2, .2, 0, .2, .3), S(62, 6, 6.2, .2, 0, 0, .3), S(72, 5.2, 5.3, 0, .4, 0, .2), S(77.5, 3, 3, 0, .6), S(80.5, .5, .5, 0, .6)],
    alt: { name: "Keel fins", st: [S(0, 5.2, 5.4, .6, 0, .45, .6), S(4, 6, 6.2, .6, 0, .2, .5), S(62, 6, 6.2, .3, 0, 0, .3), S(72, 5.2, 5.3, 0, .4, 0, .2), S(77.5, 3, 3, 0, .6), S(80.5, .5, .5, 0, .6)] },
    hull: "#7a6a5a", accent: "#d0a050", light: "#ffbe68", tex: { canopy: [.01, .04, .19, .31], win: [[.12, .04, .1, 2]], nav: .5, rings: [.2, .35, .5, .65, .8], hatch: [.12, .88], chevrons: [.94, .985] } });
  add({ id: "heavy", fam: "freighters", name: "Heavy crane lifter", role: "40 m, twin hulls, lifts tower sections", p: 3.2,
    st: [S(0, 7, 2.2, 0, 0, .3, 0, 0, 1.1), S(3, 7.6, 2.4, 0, 0, .2, 0, 0, 1.3), S(30, 7.6, 2.4, 0, 0, 0, 0, 0, 1.3), S(35, 6, 2.1, 0, .2, 0, 0, 0, .8), S(38.6, 3, 1.4, 0, .3, 0, 0, 0, .2), S(40.2, .4, .3, 0, .3)],
    alt: { name: "Single hull", st: [S(0, 4.4, 2.6, 0, 0, .3, .4), S(3, 5, 3, .3, 0, .2, .5), S(30, 5, 3, .3, 0, 0, .5), S(35, 4.2, 2.6, 0, .2, 0, .3), S(38.6, 2.2, 1.4, 0, .3), S(40.2, .4, .3, 0, .3)] },
    hull: "#c9a050", accent: "#2e2622", light: "#ffe2b8", tex: { canopy: [.01, .06, .17, .33], nav: .45, chevrons: [.05, .2], hatch: [.25, .85], stripe: .06 } });

  // ---- the hull ---------------------------------------------------------------------------------
  function ring(st, pp) {
    const [x, w, hh, wing, lift, fin, keel, cn, pont, pOver] = st;
    const p = pOver || pp, out = [];
    for (let k = 0; k < N; k++) {
      const a = 2 * Math.PI * k / N, c = Math.cos(a), s = Math.sin(a);
      let z = Math.sign(c) * Math.pow(Math.abs(c), 2 / p) * w;
      let y = Math.sign(s) * Math.pow(Math.abs(s), 2 / p) * hh;
      const fl = wing * Math.pow(Math.abs(c), 6);
      z *= 1 + fl; y /= 1 + .6 * fl;
      if (s > 0 && fin) { const f = fin * Math.pow(s, 8); y *= 1 + f; z /= 1 + .7 * f; }
      if (s < 0 && keel) { const f = keel * Math.pow(-s, 8); y *= 1 + f; z /= 1 + .7 * f; }
      if (cn) { const f = cn * Math.pow(Math.abs(c * s) * 2, 4); z *= 1 + f; y *= 1 + .7 * f; }
      if (s < 0 && pont) { const f = pont * Math.pow(Math.abs(c * s) * 2, 5); z *= 1 + .5 * f; y *= 1 + f; }
      out.push([x, y + lift, z]);
    }
    return out;
  }
  // Catmull-Rom between stations: three rings per span, so the hull's long curves are smooth
  function ease(st) {
    const out = [];
    for (let i = 0; i < st.length - 1; i++) {
      const a = st[Math.max(0, i - 1)], b = st[i], c = st[i + 1], d = st[Math.min(st.length - 1, i + 2)];
      for (let j = 0; j < 3; j++) {
        const t = j / 3, t2 = t * t, t3 = t2 * t;
        out.push(b.map((_, k) => {
          if (k === 9) return b[9] && c[9] ? b[9] + (c[9] - b[9]) * t : (b[9] || c[9] || undefined);
          const p0 = a[k] || 0, p1 = b[k] || 0, p2 = c[k] || 0, p3 = d[k] || 0;
          const v = .5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
          return k === 0 ? v : Math.max(k <= 2 ? .03 : 0, v);
        }));
      }
    }
    out.push(st[st.length - 1]);
    return out;
  }
  function hull(st, p, TH) {
    const rings = ease(st).map(s => ring(s, p));
    const len = st[st.length - 1][0], R = rings.length;
    const pos = [], nrm = [], uv = [], idx = [];
    const acc = rings.map(() => Array.from({ length: N }, () => [0, 0, 0]));
    const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const flip = [];
    for (let j = 0; j < R - 1; j++) for (let k = 0; k < N; k++) {
      const a = rings[j][k], b = rings[j][(k + 1) % N], c = rings[j + 1][(k + 1) % N], d = rings[j + 1][k];
      let n = cross(sub(c, a), sub(d, b));
      const mid = [(a[0] + c[0]) / 2, (a[1] + c[1]) / 2, (a[2] + c[2]) / 2];
      const lift = (rings[j][0][1] + rings[j][N / 2][1]) / 2;
      const out = n[1] * (mid[1] - lift) + n[2] * mid[2];
      flip.push(out < 0);
      if (out < 0) n = n.map(q => -q);
      for (const [jj, kk] of [[j, k], [j, (k + 1) % N], [j + 1, k], [j + 1, (k + 1) % N]]) for (let i = 0; i < 3; i++) acc[jj][kk][i] += n[i];
    }
    const id = [];
    for (let j = 0; j < R; j++) {
      const row = [], v = (1 - rings[j][0][0] / len) * (TH - 1.5) / TH + .5 / TH;
      for (let k = 0; k <= N; k++) {
        const pt = rings[j][k % N], n = acc[j][k % N], l = Math.hypot(...n) || 1;
        row.push(pos.length / 3); pos.push(...pt); nrm.push(n[0] / l, n[1] / l, n[2] / l); uv.push(k / N, v);
      }
      id.push(row);
    }
    let q = 0;
    for (let j = 0; j < R - 1; j++) for (let k = 0; k < N; k++) {
      const a = id[j][k], b = id[j][k + 1], c = id[j + 1][k + 1], d = id[j + 1][k];
      if (flip[q++]) idx.push(a, c, b, a, d, c); else idx.push(a, b, c, a, c, d);
    }
    // the nose: the last ring drawn in to a point, smooth
    const last = st[st.length - 1], tipI = pos.length / 3;
    pos.push(len + .4 * (last[1] + .1), last[4], 0); nrm.push(1, 0, 0); uv.push(.5, .25 / TH);
    const t0 = rings[R - 1];
    const fwd = (k) => { const a = t0[k % N], b = t0[(k + 1) % N]; const n = cross(sub(b, a), sub([pos[tipI * 3], pos[tipI * 3 + 1], 0], a)); return n[0] > 0; };
    for (let k = 0; k < N; k++) fwd(k) ? idx.push(id[R - 1][k], id[R - 1][k + 1], tipI) : idx.push(id[R - 1][k + 1], id[R - 1][k], tipI);
    // the stern: a flat engine face with its own hard normal, painted in the engine's glow
    const cI = pos.length / 3, r0 = rings[0];
    pos.push(0, (r0[0][1] + r0[N / 2][1]) / 2, 0); nrm.push(-1, 0, 0); uv.push(.5, (TH - .5) / TH);
    const f0 = pos.length / 3;
    for (let k = 0; k <= N; k++) { pos.push(...r0[k % N]); nrm.push(-1, 0, 0); uv.push(k / N, (TH - .5) / TH); }
    for (let k = 0; k < N; k++) {
      const a = r0[k % N], b = r0[(k + 1) % N];
      const n = cross(sub(b, a), sub([0, pos[cI * 3 + 1], 0], a));
      n[0] < 0 ? idx.push(f0 + k, f0 + k + 1, cI) : idx.push(f0 + k + 1, f0 + k, cI);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    g.computeBoundingBox();
    return g;
  }

  // ---- the texture ------------------------------------------------------------------------------
  function texSize(d, st) {
    let wmax = 0; for (const s of st) wmax = Math.max(wmax, s[1] * (1 + s[3]), s[2]);
    const len = st[st.length - 1][0];
    const TW = wmax * 6.5 > 20 ? 64 : 32;
    const TH = Math.min(256, Math.max(32, Math.pow(2, Math.round(Math.log2(len * 2.6)))));
    return [TW, TH];
  }
  const near = (u, a, w) => Math.abs((((u - a) % 1) + 1.5) % 1 - .5) < w;
  function paint(d, look, TW, TH, variant) {
    const t = Object.assign({}, d.tex, variant && variant.tex || {});
    const hull = hex(look.hull), acc = hex(look.accent), light = hex(look.light);
    const cv = document.createElement("canvas"), gv = document.createElement("canvas");
    cv.width = gv.width = TW; cv.height = gv.height = TH;
    const ci = cv.getContext("2d").createImageData(TW, TH), gi = gv.getContext("2d").createImageData(TW, TH);
    const pu = 1 / TW, seed = d.id.length * 7 + d.id.charCodeAt(0);
    for (let y = 0; y < TH; y++) for (let x = 0; x < TW; x++) {
      const u = (x + .5) / TW, v = (y + .5) / TH;
      const belly = u > .6 && u < .9;
      let c = belly ? mul(hull, .74) : hull, g = null;
      if (!belly && Math.abs(u - .25) < .12) c = mul(c, 1.05); // the top catches the sky
      if (((x >> 2) + (y >> 3)) & 1) c = mul(c, .95);
      if (y % 8 === 0 || x % 8 === 4) c = mul(c, .82); // panel lines
      c = mul(c, .95 + .09 * h(x, y, seed));
      if (t.nose && v < t.nose) c = mul(acc, .95 + .08 * h(x, y, 3));
      if (t.stripe && v > .06 && v < .96 && (near(u, t.stripe, pu) || near(u, .5 - t.stripe, pu))) c = mul(acc, .95 + .08 * h(x, y, 4));
      if (t.checks && v > .1 && v < .94 && (near(u, .04, pu) || near(u, .46, pu))) c = ((x + y) & 1) ? [40, 34, 30] : [235, 220, 190];
      if (t.rings) for (const r of t.rings) if (Math.abs(v - r) < 1.2 / TH && !belly) c = mul(acc, .95);
      if (t.hatch && v > t.hatch[0] && v < t.hatch[1] && !belly) {
        const yy = Math.floor((v - t.hatch[0]) * TH);
        if (yy % 10 === 0 && (near(u, .07, 2.5 * pu) || near(u, .43, 2.5 * pu))) c = mul(c, .7);
      }
      if (t.chevrons && v > t.chevrons[0] && v < t.chevrons[1] && (u < .12 || (u > .38 && u < .62))) c = (((x + y) >> 1) & 1) ? acc : [46, 40, 36];
      if (t.containers && v > t.containers[0] && v < t.containers[1] && u > .08 && u < .42) {
        const cx = Math.floor((u - .08) / .085), cy = Math.floor((v - t.containers[0]) * TH / 6);
        const k = h(cx, cy, 77), cols = [[150, 70, 46], [63, 127, 120], [208, 160, 80], [122, 106, 90], [170, 160, 140]];
        c = mul(cols[Math.floor(k * cols.length)], ((y % 6 === 0) || (x % 4 === 0)) ? .72 : .95 + .08 * h(x, y, 8));
      }
      // windows: rows down each upper flank, mirrored, each window a texel, most lit at night
      if (t.win) for (const [wu, v0, v1, every] of t.win) {
        if (v > v0 && v < v1 && (near(u, wu, pu * .55) || near(u, .5 - wu, pu * .55)) && y % every === 0) {
          const r = h(x, y, 97);
          c = (x + y) % 5 ? C.GLASS : C.GLASS_HI;
          if (r < .86) g = mul(r < .05 ? C.TEAL : r < .3 ? mix(light, C.PALE, .6) : light, .82 + .18 * h(x, y, 62));
        }
      }
      if (t.doors) for (const dv of t.doors) if (Math.abs(v - dv) < 2 / TH && (near(u, .12, 2 * pu) || near(u, .38, 2 * pu))) { c = mul(acc, .8); g = mul(light, .5); }
      if (t.roof && v > t.roof[0] && v < t.roof[1] && near(u, .25, .07)) { c = (x + y) % 4 ? C.GLASS : C.GLASS_HI; g = h(x, y, 5) < .6 ? mul(light, .55) : null; }
      // the canopy: smoked glass with a reflection streak, its cabin glowing faintly at night
      if (t.canopy && v >= t.canopy[0] && v <= t.canopy[1] && u >= t.canopy[2] && u <= t.canopy[3]) {
        const edge = v - t.canopy[0] < 1 / TH || t.canopy[1] - v < 1 / TH || u - t.canopy[2] < pu || t.canopy[3] - u < pu;
        c = edge ? mul(acc, .7) : ((x - y + 64) % 7 === 0 || (x - y + 64) % 7 === 1) ? C.GLASS_HI : C.GLASS;
        if (!edge) g = mul(mix(light, C.PALE, .4), .32);
      }
      if (t.sign && v > t.sign[0] && v < t.sign[1] && near(u, .25, 1.5 * pu)) { c = mix(light, C.PALE, .3); g = c; }
      if (t.bar && v > t.bar[0] && v < t.bar[1] && near(u, .25, 2.5 * pu)) { c = u < .25 ? C.RED : C.BLUE; g = c; }
      // fans: lit rings under the pods
      if (t.fans) for (const fv of t.fans) for (const fu of [.625, .875]) {
        const du = Math.abs(u - fu) * TW, dv = Math.abs(v - fv) * TH;
        const r = Math.hypot(du, dv * .7);
        if (r < 2.4) { c = r < 1.2 ? [30, 26, 24] : mul(acc, .55); g = r < 1.2 ? null : light; }
      }
      // running lights: red to port (left, u .5), green to starboard (right, u 0), a white strobe on the spine
      if (t.nav !== undefined && y === Math.floor(t.nav * TH)) {
        if (near(u, 0, pu * .6)) { c = mul(C.GREEN, .45); g = C.GREEN; }
        else if (near(u, .5, pu * .6)) { c = mul(C.RED, .5); g = C.RED; }
      }
      if (t.nav !== undefined && Math.abs(v - Math.min(.9, t.nav + .25)) < 1 / TH && near(u, .25, pu * .6)) c = g = C.WHITE;
      // the engine's glow at the stern
      if (y >= TH - 2) { c = mul(light, .55); g = light; }
      const o = (y * TW + x) * 4;
      ci.data.set([c[0], c[1], c[2], 255], o);
      const gg = g || C.BLACK; gi.data.set([gg[0], gg[1], gg[2], 255], o);
    }
    cv.getContext("2d").putImageData(ci, 0, 0); gv.getContext("2d").putImageData(gi, 0, 0);
    return [cv, gv];
  }
  function canvasTex(cv) {
    const t = new THREE.CanvasTexture(cv);
    t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.flipY = false;
    t.encoding = THREE.sRGBEncoding; t.wrapS = THREE.RepeatWrapping;
    return t;
  }

  // the look of a design: its defaults under the owner's saved picks
  function look(d, pick) {
    const p = pick || {};
    return { hull: p.hull || d.hull, accent: p.accent || d.accent, light: p.light || d.light, size: +p.size || 1,
      variant: p.variant || (d.game ? "game" : "a"), verdict: p.verdict || "", note: p.note || "" };
  }
  // the variants a design has: [key, label]
  function variants(d) {
    if (d.game) return [["game", "In the game"], ["redraw", "Redraw"]];
    return d.alt ? [["a", "A"], ["b", d.alt.name]] : [["a", "A"]];
  }
  // build a design's geometry and textures for a look; game meshes come from the .glb
  function build(d, lk, glbMeshes) {
    if (d.game && lk.variant === "game" && glbMeshes && glbMeshes[d.game]) return { geo: glbMeshes[d.game], game: true };
    const st = d.game ? d.redraw : (lk.variant === "b" && d.alt && d.alt.st) ? d.alt.st : d.st;
    const [TW, TH] = texSize(d, st);
    const [cv, gv] = paint(d, lk, TW, TH, lk.variant === "b" ? d.alt : null);
    return { geo: hull(st, d.p, TH), map: canvasTex(cv), glow: canvasTex(gv), cv, gv };
  }
  window.CRAFT = { DESIGNS: D, build, look, variants, hex, canvasTex };
})();
