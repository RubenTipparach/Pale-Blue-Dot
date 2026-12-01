# Music

Pale Blue Dot's music, written down as notes before any score
(`music-authoring` skill). Every motif here is also Strudel in the
`MOTIF LIBRARY` block of `music/motifs.strudel`, and every score copies that
block word for word (`node tools/music/check_motifs.mjs`).

## Direction

Not chosen by the owner yet. The skill's recommendation is taken until then
(recommendation taken, ask only with screenshots): **quiet and sparse, a small
planet walked and flown alone.** Few voices, soft attacks, room around them.
The intro cutscene keeps that as its base (the camp, the morning) and lets the
voyage open up into a small orchestra, with a light comic touch where the
aliens are being comic.

## The key and the colour

- **Home is D major.** Night and morning sit in it.
- **Wonder is D lydian**: D major with G sharp. The raised fourth is the sound
  of the sky opening. It first appears as `LIFT` (E major over a D bass) when
  the light grows over the camp, and it runs through `WONDER`.
- **Loss is D minor** (B flat), used once, for the dead world.
- Every cue ends on a held chord (LMMS renders to the last note): the camp on
  `LIFT`, open; the voyage on A, so it loops home to D; the vortex on `HOME`,
  resolved.

## The motifs

Notes are scientific pitch (C4 is middle C); lengths are in quarter notes of a
4/4 bar.

### NIGHT: the camp under the stars

Four bars, a sentence of two halves. The first falls home to D, the second
rises and stops on C sharp, a question left open.

| Bar | Notes (length) | Chord |
| --- | --- | --- |
| 1 | A4 (2) F#4 (1) E4 (1) | Dmaj9 (D A E F#) |
| 2 | D4 (3) rest (1) | Gmaj7 (G D B F#) |
| 3 | A4 (2) B4 (1) D5 (1) | Dmaj9 |
| 4 | C#5 (3) rest (1) | Gmaj7 with C# (the lydian colour, early) |

Plays on the music box over a warm pad and a slow harp; in the morning its
first bar comes back on the music box over `HOME`.

### LIFT: the light overhead

One chord: **E major over D** (D E G# B). The moment the night opens to the
sky. Held under the abduction, glittering celesta and glockenspiel climbing
through it.

### WONDER: the voyage theme

Eight bars in D lydian, built as a sentence: an idea (bars 1-2), the idea
again (3-4), a continuation that climbs to the one high point (A5, bar 5) and
comes down by step (5-7), and a half cadence on A (bar 8). It opens on NIGHT's
rising fifth (D to A) and turns on the G sharp.

| Bar | Notes (length) | Chord |
| --- | --- | --- |
| 1 | D4 (1) A4 (2) G#4 (½) A4 (½) | Dmaj7 |
| 2 | B4 (1) C#5 (1) E5 (2) | E/D |
| 3 | D4 (1) A4 (2) G#4 (½) A4 (½) | Bm7 |
| 4 | B4 (1) D5 (1) C#5 (2) | Gmaj7 (C# is its #11) |
| 5 | E5 (1) F#5 (1) **A5** (2) | D/F# |
| 6 | G#5 (1) F#5 (1) E5 (2) | E |
| 7 | D5 (1) C#5 (1) B4 (1) G#4 (1) | E7 |
| 8 | A4 (4) | A |

The voyage plays it seven times, one pass per world, on a different voice each
time and louder each time but once (below).

### WONDER_DARK: the dead world

WONDER's opening in D minor, slowed and broken off, on the low horn over
tremolo strings: D4 (2) A4 (2) | G4 A4 B♭4 (2) | A4 (4) | rest | D4 (2) B♭4 (2) |
A4 G4 F4 (2) | E4 (4) | C#4 (2) E4 (2). Chords Dm, Dm, B♭, B♭, Gm, Gm, A, A.
The A at the end leads back into D major for the next world.

### VORTEX: the swell

The bass climbs D lydian a step a bar, D E F# G# A B, then lands on A
(`VORTEX_BASS`), under D, E, F#m, G#ø, A, Bm and A with D and G above it (an
A7sus4, `VORTEX_CHORDS`). Over it the horns sing WONDER's first two bars at half
speed and the trumpets its high point, and the harp's broken chords speed up
bar by bar (eighths, triplets, sixteenths, sextuplets) as the eras pass.

### HOME: morning

D major with the added ninth, open and low: D2 A2 F#3 A3 D4 E4 F#4. The vortex
lands on it.

## The cues

| Cue | Score | Tempo, bars, length | Plays under |
| --- | --- | --- | --- |
| Intro, Night | `music/intro-night.strudel` | 72 bpm, 12 bars, 40 s (43 s with its ring) | shots 1-2: the camp, the light, the beam |
| Intro, Voyage | `music/intro-voyage.strudel` | 84 bpm, 56 bars, 160 s, loops | shots 3-4: aboard and the voyage |
| Intro, Vortex | `music/intro-vortex.strudel` | 108 bpm, 9 bars, 20 s (22 s with its ring) | shots 6-7: the dish, the vortex, morning |

The voyage's passes, 8 bars (22.9 s) each:

| Pass | Starts | World | Voices |
| --- | --- | --- | --- |
| 1 | 0:00 | lift-off, the orbit of home | flute, harp, pad, double bass; strings from bar 5 |
| 2 | 0:23 | Sequoia, the pee break | bassoon (staccato), pizzicato, a rim tick, the celesta's trickle |
| 3 | 0:46 | the frozen world | celesta and glockenspiel, high strings, harp |
| 4 | 1:09 | the ringed giant, the sun | horns, flute, choir and a cymbal as the sun comes, timpani |
| 5 | 1:31 | Necromoria | WONDER_DARK on the low horn, tremolo, choir, D minor |
| 6 | 1:54 | Metropoline | vibraphone, walking pizzicato, muted trumpet answers, the choir's "ooh, ahh" |
| 7 | 2:17 | Solaria | everyone: flute and horn, strings, choir, harp, timpani |

Measured short-term loudness by pass (after the cue is brought to -16 LUFS):
about -20, -18, -16.5, -14.5, -20, -17.5 and -12 LUFS, so each world builds on
the one before and the dead world is the one dip.

## Instruments

General MIDI, through the soundfont in `music/instruments.json`:
FluidR3_GM (Frank Wen, MIT licence; the Debian/Ubuntu package
`fluid-soundfont-gm`). The skill names GeneralUser GS 2.0.3; it could not be
fetched in the session that made these cues, so FluidR3_GM stands in until it
is.

Used so far: music box, celesta, glockenspiel, vibraphone, orchestral harp,
warm pad, string ensemble, tremolo strings, pizzicato strings, double bass,
flute, bassoon, French horn, trumpet, muted trumpet, choir aahs, timpani,
reverse cymbal, and the GM kit's crash, rim and shaker.

## Rules for new music

- Write the motif here first, then in the MOTIF LIBRARY block, then the score.
- A melody is one short idea built into a sentence (idea, idea again,
  continuation, cadence), rhythm first, one high point, mostly steps.
- Quiet and sparse by default: at most four things at once outside a climax.
- The comic touch is a voice and an articulation (bassoon staccato, pizzicato,
  a rim tick, a muted trumpet's answer), never a joke in the harmony.
- At most 15 melodic instruments per score (MIDI's 16 channels, one for drums).
- Only the owner's ears approve music: a render that passes the measurements is
  checked, not approved.
