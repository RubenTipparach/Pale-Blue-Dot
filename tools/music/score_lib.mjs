// Shared by the exporters: read a Strudel score's header, evaluate it with
// Strudel's own pattern engine, and split its notes into parts by the
// instrument each layer names with s(...).
//
// After Tom Lander's tools/strudel (dea3d50) as Crab Breeze rebuilt it: the
// instrument rides on the note, so one exporter serves every score. Ported
// for Pale Blue Dot from the music-authoring skill's description (Fleet
// Command's tools/music was not available to the porting session).
import fs from 'fs';
import path from 'path';
import { evalScope, noteToMidi } from '@strudel/core';

export const ROOT = path.resolve(import.meta.dirname, '..', '..');

// Strudel's General MIDI soundfont names, in program order (0..127).
export const GM_NAMES = [
  'gm_piano', 'gm_bright_acoustic_piano', 'gm_electric_grand_piano',
  'gm_honky_tonk_piano', 'gm_epiano1', 'gm_epiano2', 'gm_harpsichord', 'gm_clavinet',
  'gm_celesta', 'gm_glockenspiel', 'gm_music_box', 'gm_vibraphone', 'gm_marimba',
  'gm_xylophone', 'gm_tubular_bells', 'gm_dulcimer', 'gm_drawbar_organ',
  'gm_percussive_organ', 'gm_rock_organ', 'gm_church_organ', 'gm_reed_organ',
  'gm_accordion', 'gm_harmonica', 'gm_bandoneon', 'gm_acoustic_guitar_nylon',
  'gm_acoustic_guitar_steel', 'gm_electric_guitar_jazz', 'gm_electric_guitar_clean',
  'gm_electric_guitar_muted', 'gm_overdriven_guitar', 'gm_distortion_guitar',
  'gm_guitar_harmonics', 'gm_acoustic_bass', 'gm_electric_bass_finger',
  'gm_electric_bass_pick', 'gm_fretless_bass', 'gm_slap_bass_1', 'gm_slap_bass_2',
  'gm_synth_bass_1', 'gm_synth_bass_2', 'gm_violin', 'gm_viola', 'gm_cello',
  'gm_contrabass', 'gm_tremolo_strings', 'gm_pizzicato_strings',
  'gm_orchestral_harp', 'gm_timpani', 'gm_string_ensemble_1',
  'gm_string_ensemble_2', 'gm_synth_strings_1', 'gm_synth_strings_2',
  'gm_choir_aahs', 'gm_voice_oohs', 'gm_synth_choir', 'gm_orchestra_hit',
  'gm_trumpet', 'gm_trombone', 'gm_tuba', 'gm_muted_trumpet', 'gm_french_horn',
  'gm_brass_section', 'gm_synth_brass_1', 'gm_synth_brass_2', 'gm_soprano_sax',
  'gm_alto_sax', 'gm_tenor_sax', 'gm_baritone_sax', 'gm_oboe', 'gm_english_horn',
  'gm_bassoon', 'gm_clarinet', 'gm_piccolo', 'gm_flute', 'gm_recorder',
  'gm_pan_flute', 'gm_blown_bottle', 'gm_shakuhachi', 'gm_whistle', 'gm_ocarina',
  'gm_lead_1_square', 'gm_lead_2_sawtooth', 'gm_lead_3_calliope', 'gm_lead_4_chiff',
  'gm_lead_5_charang', 'gm_lead_6_voice', 'gm_lead_7_fifths', 'gm_lead_8_bass_lead',
  'gm_pad_new_age', 'gm_pad_warm', 'gm_pad_poly', 'gm_pad_choir', 'gm_pad_bowed',
  'gm_pad_metallic', 'gm_pad_halo', 'gm_pad_sweep', 'gm_fx_rain', 'gm_fx_soundtrack',
  'gm_fx_crystal', 'gm_fx_atmosphere', 'gm_fx_brightness', 'gm_fx_goblins',
  'gm_fx_echoes', 'gm_fx_sci_fi', 'gm_sitar', 'gm_banjo', 'gm_shamisen', 'gm_koto',
  'gm_kalimba', 'gm_bagpipe', 'gm_fiddle', 'gm_shanai', 'gm_tinkle_bell', 'gm_agogo',
  'gm_steel_drums', 'gm_woodblock', 'gm_taiko_drum', 'gm_melodic_tom',
  'gm_synth_drum', 'gm_reverse_cymbal', 'gm_guitar_fret_noise', 'gm_breath_noise',
  'gm_seashore', 'gm_bird_tweet', 'gm_telephone', 'gm_helicopter', 'gm_applause',
  'gm_gunshot',
];
if (GM_NAMES.length !== 128) throw new Error(`GM_NAMES has ${GM_NAMES.length} names, not 128`);

// Strudel drum names -> GM percussion keys (channel 10).
export const DRUM_MAP = {
  bd: 36, bd2: 35, sd: 38, sd2: 40, rim: 37, cp: 39,
  hh: 42, ph: 44, oh: 46,
  ft: 41, lt: 45, mt: 47, ht: 50,
  cr: 49, cr2: 57, sp: 55,
  rd: 51, rb: 53, rd2: 59,
  tb: 54, sh: 70, cow: 56, clav: 75, cga: 63, bon: 60, wb: 76,
};

export const instruments = JSON.parse(
  fs.readFileSync(path.join(ROOT, 'music', 'instruments.json'), 'utf8'));

// Header lines: // @key value...
export function readHeader(code) {
  const h = { title: '', cycles: 0, reverb: 0.3, drumkit: 0, loop: false, mix: {} };
  for (const line of code.split('\n')) {
    const m = line.match(/^\s*\/\/\s*@(\w+)\s*(.*)$/);
    if (!m) continue;
    const [, key, rest] = m;
    if (key === 'title') h.title = rest.trim();
    else if (key === 'cycles') h.cycles = parseInt(rest, 10);
    else if (key === 'reverb') h.reverb = parseFloat(rest);
    else if (key === 'drumkit') h.drumkit = parseInt(rest, 10);
    else if (key === 'loop') h.loop = true;
    else if (key === 'mix') {
      const [name, ...kv] = rest.trim().split(/\s+/);
      const o = {};
      for (const p of kv) { const [k, v] = p.split('='); o[k] = parseFloat(v); }
      h.mix[name] = o;
    }
  }
  if (!h.cycles) throw new Error('score header has no // @cycles N');
  return h;
}

// Evaluate the score and return { header, bpm, parts, drums }.
// parts: Map name -> { name, program, notes: [{b, e, midi, vel}] } (b, e in cycles)
export async function loadScore(file) {
  const code = fs.readFileSync(file, 'utf8');
  const header = readHeader(code);
  let cps = 0.5;
  await evalScope(import('@strudel/core'), import('@strudel/mini'),
    { setcps: (x) => { cps = x; }, setCps: (x) => { cps = x; } });
  const { evaluate } = await import('@strudel/transpiler');
  const { pattern } = await evaluate(code);
  const bpm = cps * 240;
  const synths = instruments.synths ?? {};
  const parts = new Map();
  const drums = [];
  const toMidi = (v) => (typeof v === 'number' ? Math.round(v) : noteToMidi(v));
  for (const hap of pattern.queryArc(0, header.cycles)) {
    if (!hap.hasOnset()) continue;
    const v = hap.value ?? {};
    const b = hap.whole.begin.valueOf();
    // clip / legato shorten a note inside its step (staccato), as strudel.cc plays it
    const e = b + (hap.whole.end.valueOf() - b) * (v.clip ?? v.legato ?? 1);
    const vel = Math.max(1, Math.min(127,
      Math.round(100 * (v.velocity ?? 1) * (v.gain ?? 1))));
    const s = v.s;
    if (s === undefined) throw new Error(`a note at cycle ${b.toFixed(2)} has no s(...): every layer names its instrument`);
    if (DRUM_MAP[s] !== undefined && v.note === undefined) {
      drums.push({ b, e: b + 1 / 16, midi: DRUM_MAP[s], vel });
      continue;
    }
    let name = s, program = GM_NAMES.indexOf(s);
    if (program < 0 && synths[s]) program = GM_NAMES.indexOf(synths[s].gm);
    if (program < 0) throw new Error(`unknown instrument s("${s}"): not a GM name, a drum or a synth in music/instruments.json`);
    if (v.note === undefined) throw new Error(`s("${s}") at cycle ${b.toFixed(2)} has no note`);
    const midi = toMidi(v.note);
    if (!Number.isFinite(midi)) throw new Error(`bad note ${v.note} on ${s}`);
    if (!parts.has(name)) parts.set(name, { name, program, notes: [] });
    parts.get(name).notes.push({ b, e, midi, vel });
  }
  const melodic = [...parts.values()].sort((a, b) => a.program - b.program);
  if (melodic.length > 15) throw new Error(`${melodic.length} melodic instruments: at most 15 (MIDI's 16 channels, one for drums)`);
  return { header, bpm, parts: melodic, drums };
}
