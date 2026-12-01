// Every score carries the MOTIF LIBRARY block of music/motifs.strudel word for word.
// Usage: node tools/music/check_motifs.mjs     (exit 1 on any score that differs)
import fs from 'fs';
import path from 'path';

const MUSIC = path.resolve(import.meta.dirname, '..', '..', 'music');
const START = '// ---- MOTIF LIBRARY', END = '// ---- END MOTIF LIBRARY ----';
const block = (text) => {
  const a = text.indexOf(START), b = text.indexOf(END);
  return a < 0 || b < a ? null : text.slice(a, b + END.length);
};
const lib = block(fs.readFileSync(path.join(MUSIC, 'motifs.strudel'), 'utf8'));
if (!lib) { console.error('music/motifs.strudel has no MOTIF LIBRARY block'); process.exit(1); }
let bad = 0;
for (const f of fs.readdirSync(MUSIC).filter((f) => f.endsWith('.strudel') && f !== 'motifs.strudel').sort()) {
  const b = block(fs.readFileSync(path.join(MUSIC, f), 'utf8'));
  const ok = b === lib;
  if (!ok) bad++;
  console.log(`${ok ? 'ok  ' : 'DIFF'} music/${f}${b ? '' : ' (no MOTIF LIBRARY block)'}`);
}
process.exit(bad ? 1 : 0);
