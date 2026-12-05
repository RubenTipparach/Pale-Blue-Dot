//! The intro cutscene's words and sound (`intro-cutscene` design 16, 20 and
//! 21; design 23j): the aliens' lines typed out in a bar with the speaker's
//! name while their warble plays at their pitch, the music on the music bus
//! and the effects at their moments, all from the cutscene's own clock as
//! M41 plays them (`SCRIPT`, `DLG`, `MUSIC`, `SFX_LOOPS`, `SFX_AT`).

use bevy::prelude::*;
use bevy::ui::Val::Px as px_val;
use pbd_app::audio::{MusicCue, Sfx, Where};
use pbd_app::ui_kit::{self, Localized, Set, UiKit, tr};
use pbd_core::intro::Voyage;

use super::intro_shots::{
    ABOARD_AT, BEAM_AT, DISH_AT, DISH_S, MORNING_S, QUESTION_S, VORTEX_S, VOYAGE_AT,
};

/// When the shots after the voyage begin, s into the cutscene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct After {
    pub question: f64,
    pub vortex: f64,
    pub morning: f64,
    pub end: f64,
}

impl After {
    pub fn of(voyage: &Voyage) -> Self {
        let question = VOYAGE_AT + voyage.duration;
        let vortex = question + QUESTION_S;
        let morning = vortex + VORTEX_S;
        Self {
            question,
            vortex,
            morning,
            end: morning + MORNING_S,
        }
    }
}

/// Characters typed a second (M41's `CPS`).
pub const CPS: f64 = 30.0;

/// Each speaker's warble's pitch: Zib (0) the elder, higher; Quo (1) lower.
pub const PITCH: [f32; 2] = [2.0, 1.45];

/// A speaker's name over the bar.
pub fn name(who: usize) -> Localized {
    if who == 0 {
        tr("intro.name.zib")
    } else {
        tr("intro.name.quo")
    }
}

/// One line: when it starts and ends, who says it, what they say.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub t0: f64,
    pub t1: f64,
    pub who: usize,
    pub text: Localized,
}

impl Line {
    fn len(&self) -> usize {
        self.text.as_str().chars().count()
    }
}

/// The lines, timed as M41 times them: each starts at its time or 0.4 s
/// after the one before has gone, whichever is later, and stays its typing
/// time plus 1.4 s and 0.035 s a character.
pub fn schedule(voyage: &Voyage) -> Vec<Line> {
    let v = |t: f64| VOYAGE_AT + t;
    let chapter = |id: &str| v(voyage.chapter(id).unwrap_or(voyage.duration));
    let land = |k: usize| {
        voyage
            .landings
            .get(k)
            .map_or((voyage.duration, voyage.duration), |l| (l.t_app, l.t_low))
    };
    let (seq_app, _) = land(0);
    let (_, dead_low) = land(1);
    let (city_app, city_low) = land(2);
    let (_, green_low) = land(3);
    let (_, pee_end) = voyage.pee;
    let after = After::of(voyage);
    // M41's SCRIPT, in its order
    let script = [
        (ABOARD_AT + 1.0, 0, tr("intro.line.welcome")),
        (chapter("sequoia") - 3.0, 1, tr("intro.line.pee")),
        (v(seq_app + 4.0), 1, tr("intro.line.trees")),
        (v(pee_end + 0.4), 1, tr("intro.line.better")),
        (chapter("necromoria") + 1.5, 0, tr("intro.line.necromoria")),
        (v(dead_low - 1.0), 1, tr("intro.line.warm")),
        (v(dead_low), 0, tr("intro.line.windmills")),
        (
            chapter("metropoline") + 1.5,
            0,
            tr("intro.line.metropoline"),
        ),
        (v(city_app + 1.0), 0, tr("intro.line.oooh")),
        (v(city_low - 1.0), 1, tr("intro.line.air")),
        (v(city_low), 1, tr("intro.line.cards")),
        (chapter("solaria") + 1.5, 0, tr("intro.line.solaria")),
        (chapter("solaria") + 2.0, 1, tr("intro.line.boring")),
        (v(green_low - 1.0), 0, tr("intro.line.utopia")),
        (v(green_low), 1, tr("intro.line.mall")),
        (after.question + 0.8, 0, tr("intro.line.question")),
        (after.morning + 0.4, 1, tr("intro.line.goodbye")),
    ];
    let mut end = 0.0_f64;
    script
        .into_iter()
        .map(|(t, who, text)| {
            let n = text.as_str().chars().count() as f64;
            let t0 = t.max(end + 0.4);
            let t1 = t0 + n / CPS + 1.4 + 0.035 * n;
            end = t1;
            Line { t0, t1, who, text }
        })
        .collect()
}

/// The line on at `t` and how many of its characters are typed.
pub fn line_at(lines: &[Line], t: f64) -> Option<(&Line, usize)> {
    let l = lines.iter().find(|l| t >= l.t0 && t < l.t1)?;
    Some((l, ((t - l.t0) * CPS).floor().max(0.0) as usize))
}

/// Who is speaking at `t`: the line's speaker while it types.
pub fn speaking(lines: &[Line], t: f64) -> Option<usize> {
    line_at(lines, t).and_then(|(l, n)| (n < l.len()).then_some(l.who))
}

/// The music at `t` (M41's `MUSIC`): the night cue under the camp, the
/// beam and the cabin; the voyage's loop under the voyage, to the dish's
/// start; the vortex swell from just before the vortex through the
/// morning. Each fades out into the next.
pub fn music_at(t: f64, after: &After) -> Option<MusicCue> {
    let level = 20.0 * 0.55_f32.log10();
    let cue = |name, from_s, looped, fade_s| MusicCue {
        name,
        from_s,
        looped,
        db: level,
        fade_s,
    };
    if t < VOYAGE_AT {
        Some(cue("intro-night", t, false, 2.5))
    } else if t < after.question + DISH_AT {
        Some(cue("intro-voyage", t - VOYAGE_AT, true, 3.0))
    } else if t >= after.vortex - 2.2 && t < after.end {
        Some(cue("intro-vortex", t - (after.vortex - 2.2), false, 2.0))
    } else {
        None
    }
}

/// The effects' loops on at `t` (M41's `SFX_LOOPS`): their cue and level.
pub fn loops_at(t: f64, after: &After, pee: (f64, f64)) -> Vec<(&'static str, f32)> {
    let db = |g: f32| 20.0 * g.log10();
    let mut on = Vec::new();
    if (5.8..ABOARD_AT).contains(&t) {
        on.push(("saucer_hum", db(0.5)));
    }
    // aboard and in the question, the cabin's own hum, alone (design 30:
    // "Silence only ship humm")
    if (ABOARD_AT..VOYAGE_AT).contains(&t) || (after.question..after.vortex).contains(&t) {
        on.push(("saucer_hum", db(0.4)));
    }
    if (VOYAGE_AT..after.question).contains(&t) {
        on.push(("saucer_hum", db(0.35)));
    }
    if (BEAM_AT + 0.3..ABOARD_AT - 0.6).contains(&t) {
        on.push(("tractor_beam", db(0.55)));
    }
    let (a, b) = (VOYAGE_AT + pee.0, VOYAGE_AT + pee.1);
    if (a..a + 0.9 * (b - a)).contains(&t) {
        on.push(("tractor_beam", db(0.45)));
    }
    if (after.vortex..after.morning - 0.4).contains(&t) {
        on.push(("vortex_rush", db(0.5)));
    }
    on
}

/// The one-shot effects (M41's `SFX_AT`): when, the cue, the level.
pub fn shots(voyage: &Voyage) -> Vec<(f64, &'static str, f32)> {
    let db = |g: f32| 20.0 * g.log10();
    let after = After::of(voyage);
    let dish = after.question + DISH_AT;
    let mut out = vec![
        (BEAM_AT + 0.34 * 11.0, "beam_lift", db(0.8)),
        (dish + 0.62 * DISH_S, "dish_charge", db(0.7)),
        (dish + 0.84 * DISH_S, "dish_fire", db(0.85)),
        (after.morning + 0.2, "morning_wake", db(0.6)),
    ];
    // The pee break (design 17): down the beam, the trickle, back up.
    let (a, b) = voyage.pee;
    let ps = b - a;
    out.push((VOYAGE_AT + a + 0.01 * ps, "beam_down", db(0.7)));
    out.push((VOYAGE_AT + a + 0.25 * ps, "trickle", db(0.6)));
    out.push((VOYAGE_AT + a + 0.76 * ps, "beam_up", db(0.7)));
    // A jump at each crossing between stars.
    for t in voyage.jumps() {
        out.push((VOYAGE_AT + t, "star_jump", db(0.75)));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The dialog bar.
#[derive(Component)]
pub struct DialogBar;

/// The speaker's name in it.
#[derive(Component)]
pub struct DialogName;

/// The typed part of the line, in VT323 (design 38: lower case reads; the
/// kit's font has capitals only).
#[derive(Component)]
pub struct DialogTyped;

/// The rest of the line, not yet typed: laid out but clear, so the words
/// keep their rows while it types and the bar never grows (design 30).
#[derive(Component)]
pub struct DialogRest;

/// The whole line, hidden: laid out in the bar's flow so the bar takes its
/// measured size from the first letter (design 44).
#[derive(Component)]
pub struct DialogFull;

/// The bar's gap from the bottom, UI units: clear above the skip hint in
/// the corner below it (design 59; its 12 pt row, bar and frame, and its
/// 8-unit edge, about 40 units), so the two never overlap at any width.
pub const BAR_BOTTOM: f32 = 52.0;

/// The bar's margins from the sides, per cent of the screen (design 44:
/// the owner, "more padding on left and right too").
const SIDE_PCT: f32 = 14.0;

/// The bar's padding inside its frame, native pixels: the frame's border
/// and a little air, no more.
const PAD: f32 = 6.0;

/// The room above the name and below the last row, UI units, clear of the
/// frame's border (design 44: the owner, "better top and bottom padding
/// needed for text").
const PAD_V: f32 = 13.0;

/// The bar's letters, VT323 at this size in UI units (design 44: 40 made
/// the bar cover half the screen, 22 still a quarter; 1080p has a UI
/// scale of 2).
const TEXT_PT: f32 = 15.0;

/// The bar: low across the bottom of the screen (M41's: 4% from the sides
/// and the bottom), the stone frame, hidden until a line is said. Its
/// height is the layout's measure of the whole line (the typed text and the
/// clear rest, [`DialogRest`]), so every line fits and the bar holds still
/// while it types (design 44: a fixed height spilt the longest line).
pub fn spawn_bar(commands: &mut Commands, kit: &UiKit) -> Entity {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(SIDE_PCT),
                right: Val::Percent(SIDE_PCT),
                bottom: px_val(BAR_BOTTOM),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(5_100),
            Visibility::Hidden,
            DialogBar,
        ))
        .with_children(|layer| {
            layer
                .spawn(super::menu::framed(kit, Set::Stone, 0.0))
                .insert(Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(px_val(PAD + 12.0), px_val(PAD_V)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px_val(1.0),
                    ..default()
                })
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(String::new()),
                        TextFont {
                            font_size: TEXT_PT,
                            ..default()
                        },
                        TextColor(ui_kit::TITLE),
                        ui_kit::text_shadow(),
                        DialogName,
                    ));
                    // The line's box: a hidden copy of the whole line is laid
                    // out in the flow and gives the box its measured size; the
                    // typed text lies over it at the same width, so it wraps
                    // the same and the box never grows while it types (design
                    // 44).
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            margin: UiRect::top(px_val(1.0)),
                            ..default()
                        })
                        .with_children(|cell| {
                            cell.spawn((
                                Text::new(String::new()),
                                TextFont {
                                    font_size: TEXT_PT,
                                    ..default()
                                },
                                TextColor(ui_kit::TEXT),
                                Visibility::Hidden,
                            ))
                            .with_children(|full| {
                                full.spawn((
                                    TextSpan::new(String::new()),
                                    TextFont {
                                        font_size: TEXT_PT,
                                        ..default()
                                    },
                                    DialogFull,
                                ));
                            });
                            cell.spawn((
                                Text::new(String::new()),
                                TextFont {
                                    font_size: TEXT_PT,
                                    ..default()
                                },
                                TextColor(ui_kit::TEXT),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Percent(100.0),
                                    ..default()
                                },
                                DialogTyped,
                            ))
                            .with_children(|line| {
                                line.spawn((
                                    TextSpan::new(String::new()),
                                    TextFont {
                                        font_size: TEXT_PT,
                                        ..default()
                                    },
                                    TextColor(Color::NONE),
                                    DialogRest,
                                ));
                            });
                        });
                });
        })
        .id()
}

/// `text` broken into rows no wider than `width` in the kit's font.
pub fn wrap(kit: &UiKit, text: &str, width: u32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut row = String::new();
    for word in text.split(' ') {
        let tried = if row.is_empty() {
            word.to_string()
        } else {
            format!("{row} {word}")
        };
        if !row.is_empty() && kit.font.width(&tried) > width {
            rows.push(std::mem::take(&mut row));
            row = word.to_string();
        } else {
            row = tried;
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

/// What the bar shows: the line (by its start), how much of it and the
/// width it is wrapped to, for redrawing only on a change.
#[derive(Default)]
pub struct Shown(Option<(u64, usize, u32)>);

/// Show the line on at `t`, typed so far, and keep its warble going while
/// it types; none hides the bar. `t` is `None` when the cutscene is not
/// playing; `held` while its clock waits on a world (no warble then).
///
/// The line's rows are laid out once, from the whole line, when it starts,
/// and its typing only shows their glyphs ([`KitText::typed`]): nothing is
/// built again while it types, so the words neither blink nor move from
/// one row to the next (design 30). The bar is shown from its first typed
/// character, never empty.
#[allow(clippy::too_many_arguments)]
pub fn show(
    lines: &[Line],
    t: Option<f64>,
    held: bool,
    shown: &mut Shown,
    bar: &mut Query<&mut Visibility, (With<DialogBar>, Without<super::intro_models::SaucerBeam>)>,
    names: &mut Query<(&mut Text, &mut TextColor), (With<DialogName>, Without<DialogTyped>)>,
    typed: &mut Query<&mut Text, (With<DialogTyped>, Without<DialogName>)>,
    rest: &mut Query<(&mut TextSpan, Has<DialogFull>), Or<(With<DialogRest>, With<DialogFull>)>>,
    sfx: &mut Sfx,
    _eye: Vec3,
) -> Option<usize> {
    let on = t.and_then(|t| line_at(lines, t)).filter(|(_, n)| *n >= 1);
    let typing = on.and_then(|(l, n)| (n < l.len()).then_some(l.who));
    if let (Some((l, _)), Some(who), false) = (on, typing, held) {
        let index = lines.iter().position(|x| x == l).unwrap_or(0) as u64;
        sfx.keep(("intro_talk", index), "talk", Where::Menu, 0.0, PITCH[who]);
    }
    let want = on.map(|(l, n)| (l.t0.to_bits(), n.min(l.len()), 0));
    if shown.0 == want {
        return typing;
    }
    let first = shown.0.map(|s| (s.0, s.2)) != want.map(|w| (w.0, w.2));
    shown.0 = want;
    for mut v in bar.iter_mut() {
        let next = if on.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != next {
            *v = next;
        }
    }
    let Some((line, n)) = on else {
        return typing;
    };
    if first {
        for (mut text, mut colour) in names.iter_mut() {
            text.0 = name(line.who).as_str().to_string();
            colour.0 = if line.who == 0 {
                ui_kit::TITLE
            } else {
                ui_kit::RUNE
            };
        }
    }
    // the whole line is laid out from its first letter, the untyped rest
    // clear, so it neither blinks nor moves between rows (design 30, 38)
    let words = line.text.as_str();
    let cut = words
        .char_indices()
        .nth(n.min(line.len()))
        .map_or(words.len(), |(i, _)| i);
    for mut text in typed.iter_mut() {
        if text.0 != words[..cut] {
            text.0 = words[..cut].to_string();
        }
    }
    for (mut span, full) in rest.iter_mut() {
        let want = if full { words } else { &words[cut..] };
        if span.0 != want {
            span.0 = want.to_string();
        }
    }
    typing
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::daylight::Clock;
    use pbd_core::intro::{Start, Voyage};
    use pbd_core::system::System;

    fn voyage() -> Voyage {
        let clock = Clock::at(0, 22.0);
        Voyage::new(
            &System::shipped(),
            Start {
                clock,
                camp_up: bevy::math::DVec3::new(0.2, 0.9, 0.1).normalize(),
                ground_m: 4_860.0,
                home_generator: None,
            },
        )
    }

    /// Every line ends inside its shot (M41's check) and none overlaps the
    /// next; the first is in the cabin.
    #[test]
    fn the_lines_fit_their_shots() {
        let v = voyage();
        let lines = schedule(&v);
        assert_eq!(lines.len(), 17);
        let n = lines.len();
        assert!(lines[0].t0 >= ABOARD_AT && lines[0].t1 <= VOYAGE_AT);
        for pair in lines.windows(2) {
            assert!(pair[1].t0 >= pair[0].t1 + 0.39);
        }
        let after = After::of(&v);
        // the voyage's lines inside the voyage, the question's in the question
        for l in &lines[1..n - 2] {
            assert!(
                l.t0 >= VOYAGE_AT && l.t1 <= after.question,
                "{:?}",
                l.text.as_str()
            );
        }
        assert!(lines[n - 2].t0 >= after.question && lines[n - 2].t1 <= after.vortex);
        let last = lines.last().unwrap();
        assert!(last.t0 >= after.morning);
        // half a line in, half of it is typed
        let (l, n) = line_at(&lines, lines[0].t0 + 1.0).unwrap();
        assert_eq!((l.who, n), (0, 30));
    }

    /// Aboard and in the question only the ship's hum loops (design 30).
    #[test]
    fn the_cabin_hears_only_its_hum() {
        let after = After::of(&voyage());
        for t in [ABOARD_AT + 1.0, VOYAGE_AT - 0.5, after.question + 3.0] {
            let on = loops_at(t, &after, (0.0, 0.0));
            assert_eq!(on.len(), 1, "{t}: {on:?}");
            assert_eq!(on[0].0, "saucer_hum");
        }
    }

    /// The music is the night's under the opening and the voyage's after.
    #[test]
    fn the_music_follows_the_shots() {
        let after = After::of(&voyage());
        assert_eq!(music_at(1.0, &after).unwrap().name, "intro-night");
        assert_eq!(
            music_at(VOYAGE_AT + 1.0, &after).unwrap().name,
            "intro-voyage"
        );
        assert_eq!(music_at(after.vortex, &after).unwrap().name, "intro-vortex");
        assert!(music_at(after.end, &after).is_none());
        assert!(
            loops_at(BEAM_AT + 1.0, &after, (0.0, 0.0))
                .iter()
                .any(|l| l.0 == "tractor_beam")
        );
    }
}
