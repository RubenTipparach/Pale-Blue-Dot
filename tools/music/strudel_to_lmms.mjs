// Strudel score -> LMMS 1.2 project (.mmp), one instrument track per part.
// Every GM part plays through Sf2Player on the soundfont named in
// music/instruments.json; drums play the soundfont's kit (bank 128, patch
// @drumkit). Render headless with tools/music/render.sh.
//
// Not ported (the skill's fuller exporter has them): LMMS synth presets for
// voiced parts (@voice), ReverbSC (@space), drum layers (@layer) and effects
// (@fx). This set of cues uses soundfont instruments only.
//
// Usage: node tools/music/strudel_to_lmms.mjs music/<cue>.strudel music/<cue>.mmp
import fs from 'fs';
import { loadScore, instruments } from './score_lib.mjs';

const [infile, outfile] = process.argv.slice(2);
if (!infile || !outfile) {
  console.error('usage: node strudel_to_lmms.mjs in.strudel out.mmp');
  process.exit(1);
}
const { header, bpm, parts, drums } = await loadScore(infile);
const LT = 192; // LMMS ticks per 4/4 bar
const SF2 = instruments.soundfont;
const BASEVEL = 63; // LMMS: MIDI velocity = note vol * basevelocity / 100
const esc = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

const env = `<eldata fwet="0" ftype="0" fcut="14000" fres="0.5">
<elvol pdel="0" amt="0" latt="0" rel="0.1" sustain="0.5" hold="0.5" dec="0.5" att="0" lamt="0" x100="0" lshp="0" ctlenvamt="0" lspd="0.1" userwavefile=""/>
<elcut pdel="0" amt="0" latt="0" rel="0.1" sustain="0.5" hold="0.5" dec="0.5" att="0" lamt="0" x100="0" lshp="0" ctlenvamt="0" lspd="0.1" userwavefile=""/>
<elres pdel="0" amt="0" latt="0" rel="0.1" sustain="0.5" hold="0.5" dec="0.5" att="0" lamt="0" x100="0" lshp="0" ctlenvamt="0" lspd="0.1" userwavefile=""/>
</eldata>`;

function trackXml(name, bank, patch, notes, vol, pan) {
  const rv = Math.max(0, Math.min(1, header.reverb));
  let body = '';
  let last = 0;
  for (const n of notes) {
    const pos = Math.round(n.b * LT);
    const len = Math.max(3, Math.round((n.e - n.b) * LT));
    last = Math.max(last, pos + len);
    const nv = Math.max(1, Math.min(200, Math.round(n.vel * 100 / BASEVEL)));
    body += `<note pan="0" key="${n.midi - 12}" vol="${nv}" pos="${pos}" len="${len}"/>\n`;
  }
  return `<track muted="0" type="0" name="${esc(name)}" solo="0">
<instrumenttrack pitch="0" pitchrange="1" vol="${vol}" basenote="57" pan="${pan}" fxch="0" usemasterpitch="1">
<instrument name="sf2player">
<sf2player src="${esc(SF2)}" patch="${patch}" bank="${bank}" gain="1" reverbOn="${rv > 0 ? 1 : 0}" reverbLevel="${rv}" reverbRoomSize="0.8" reverbDamping="0.35" reverbWidth="0.9" chorusOn="0" chorusNum="3" chorusLevel="2" chorusSpeed="0.3" chorusDepth="8"/>
</instrument>
${env}
<chordcreator chordrange="1" chord="0" chord-enabled="0"/>
<arpeggiator arprange="1" arptime="100" arpmode="0" arpdir="0" arp="0" arpgt="100" arp-enabled="0" arpskip="0" arpmiss="0" arpcycle="0"/>
<midiport inputchannel="0" outputchannel="0" fixedoutputnote="-1" outputprogram="1" readable="0" writable="0" inputcontroller="0" outputcontroller="0" fixedinputvelocity="-1" fixedoutputvelocity="-1" basevelocity="${BASEVEL}" receive="0" default-velocity="0"/>
<fxchain numofeffects="0" enabled="0"/>
</instrumenttrack>
<pattern muted="0" type="1" name="${esc(name)}" pos="0" len="${Math.ceil(last / LT) * LT}" steps="16">
${body}</pattern>
</track>
`;
}

const mixOf = (name) => {
  const m = { ...(instruments.mix?.[name] ?? {}), ...(header.mix[name] ?? {}) };
  return { vol: Math.round(m.vol ?? 100), pan: Math.round(m.pan ?? 0) };
};
let tracks = '';
for (const p of parts) {
  const { vol, pan } = mixOf(p.name);
  tracks += trackXml(p.name, 0, p.program, p.notes, vol, pan);
  console.log(`  ${p.name.padEnd(26)} patch ${String(p.program).padStart(3)} vol ${vol} pan ${pan}  ${p.notes.length} notes`);
}
if (drums.length) {
  const { vol, pan } = mixOf('drums');
  tracks += trackXml('drums', 128, header.drumkit, drums, vol, pan);
  console.log(`  ${'drums'.padEnd(26)} kit ${header.drumkit} vol ${vol}  ${drums.length} hits`);
}

const mmp = `<?xml version="1.0"?>
<!DOCTYPE lmms-project>
<lmms-project version="1.0" type="song" creator="LMMS" creatorversion="1.2.2">
<head timesig_numerator="4" mastervol="100" masterpitch="0" timesig_denominator="4" bpm="${Math.round(bpm)}"/>
<song>
<trackcontainer type="song" width="600" maximized="0" height="300" x="5" y="5" visible="1">
${tracks}</trackcontainer>
<fxmixer>
<fxchannel num="0" name="Master" volume="1" muted="0">
<fxchain numofeffects="0" enabled="0"/>
</fxchannel>
</fxmixer>
<controllers/>
<timeline lp0pos="0" lpstate="0" lp1pos="${LT}" stopbehaviour="0"/>
</song>
</lmms-project>
`;
fs.writeFileSync(outfile, mmp);
if (Math.abs(bpm - Math.round(bpm)) > 0.01) console.warn(`WARN bpm ${bpm} rounded to ${Math.round(bpm)} in LMMS`);
console.log(`wrote ${outfile}: ${Math.round(bpm)} bpm, ${header.cycles} bars`);
