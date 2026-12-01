// Strudel score -> multitrack General MIDI file, one track and channel per
// instrument named with s(...), drums on channel 10.
//
// Usage: node tools/music/strudel_to_midi.mjs music/<cue>.strudel music/<cue>.mid
import fs from 'fs';
import { loadScore } from './score_lib.mjs';

const [infile, outfile] = process.argv.slice(2);
if (!infile || !outfile) {
  console.error('usage: node strudel_to_midi.mjs in.strudel out.mid');
  process.exit(1);
}
const { header, bpm, parts, drums } = await loadScore(infile);
const PPQ = 480, TPC = PPQ * 4;

const vlq = (n) => { const o = [n & 0x7f]; n >>= 7; while (n > 0) { o.unshift((n & 0x7f) | 0x80); n >>= 7; } return o; };
const be16 = (n) => [(n >> 8) & 0xff, n & 0xff];
const be32 = (n) => [(n >>> 24) & 0xff, (n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff];
const chunk = (id, d) => [...id].map((c) => c.charCodeAt(0)).concat(be32(d.length), d);
const text = (type, s) => { const b = [...Buffer.from(s, 'utf8')]; return [0xff, type, ...vlq(b.length), ...b]; };
const track = (events) => {
  events.sort((a, b) => a.tick - b.tick || a.order - b.order);
  const d = []; let last = 0;
  for (const ev of events) { d.push(...vlq(ev.tick - last), ...ev.bytes); last = ev.tick; }
  d.push(...vlq(0), 0xff, 0x2f, 0x00);
  return chunk('MTrk', d);
};

const us = Math.round(60000000 / bpm);
const tracks = [track([
  { tick: 0, order: -3, bytes: [0xff, 0x51, 0x03, (us >> 16) & 0xff, (us >> 8) & 0xff, us & 0xff] },
  { tick: 0, order: -2, bytes: [0xff, 0x58, 0x04, 4, 2, 24, 8] },
  { tick: 0, order: -1, bytes: text(0x03, header.title || 'Pale Blue Dot') },
])];

const rev = Math.round(Math.max(0, Math.min(1, header.reverb)) * 127);
const toTick = (c) => Math.round(c * TPC);
let ch = 0;
for (const p of parts) {
  if (ch === 9) ch++;
  const mix = header.mix[p.name] ?? {};
  const vol = Math.round(Math.min(127, 100 * (mix.vol ?? 100) / 100));
  const pan = Math.round(64 + 63 * Math.max(-1, Math.min(1, (mix.pan ?? 0) / 100)));
  const ev = [
    { tick: 0, order: -4, bytes: text(0x03, p.name) },
    { tick: 0, order: -3, bytes: [0xc0 | ch, p.program] },
    { tick: 0, order: -2, bytes: [0xb0 | ch, 7, vol] },
    { tick: 0, order: -2, bytes: [0xb0 | ch, 10, pan] },
    { tick: 0, order: -2, bytes: [0xb0 | ch, 91, rev] },
  ];
  for (const n of p.notes) {
    const t0 = toTick(n.b), t1 = Math.max(t0 + 10, toTick(n.e) - 2);
    ev.push({ tick: t0, order: 1, bytes: [0x90 | ch, n.midi, n.vel] });
    ev.push({ tick: t1, order: 0, bytes: [0x80 | ch, n.midi, 0] });
  }
  tracks.push(track(ev));
  console.log(`  ${p.name.padEnd(26)} ch${String(ch + 1).padStart(2)} prog ${String(p.program).padStart(3)}  ${p.notes.length} notes`);
  ch++;
}
if (drums.length) {
  const ev = [
    { tick: 0, order: -4, bytes: text(0x03, 'drums') },
    { tick: 0, order: -3, bytes: [0xc9, header.drumkit] },
    { tick: 0, order: -2, bytes: [0xb9, 91, rev] },
  ];
  for (const n of drums) {
    const t0 = toTick(n.b);
    ev.push({ tick: t0, order: 1, bytes: [0x99, n.midi, n.vel] });
    ev.push({ tick: t0 + 60, order: 0, bytes: [0x89, n.midi, 0] });
  }
  tracks.push(track(ev));
  console.log(`  ${'drums'.padEnd(26)} ch10          ${drums.length} hits`);
}
const head = chunk('MThd', [...be16(1), ...be16(tracks.length), ...be16(PPQ)]);
fs.writeFileSync(outfile, Buffer.from([...head, ...tracks.flat()]));
console.log(`wrote ${outfile}: ${bpm.toFixed(1)} bpm, ${header.cycles} bars, ${(header.cycles * 240 / bpm).toFixed(1)} s`);
