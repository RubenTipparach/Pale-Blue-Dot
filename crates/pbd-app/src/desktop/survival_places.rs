//! Survival's places at hand (`survival-mode` tasks 4.2, 6.3, 6.6; design
//! "The rest of the non-combat pieces"): F at a still, a bucket's sip, a
//! cactus sipped through a straw, the bedroll laid with the right button and
//! taken up with F, the stills boiling beside their fires, and the laid
//! bedroll drawn as one shaped, textured piece lit as the ground. The rules
//! are `pbd_app::survival::places`'; nothing here acts in Explorer.

use super::digging::{Aim, material_of};
use super::menu::Screen;
use super::slots::Hotbar;
use bevy::prelude::*;
use pbd_app::interact::{Act as Verb, Interact, Offer};
use pbd_app::planet::{PlanetContact, PlanetFine, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_app::survival::places::{self, StillUse};
use pbd_app::survival::{self as play, Survival};
use pbd_app::walking::{EYE_HEIGHT, HALF_HEIGHT, Walker, WalkingState};
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::locale::tr;
use pbd_core::survival::WaterSource;
use pbd_core::survival::water::Still;
use pbd_core::terrain::Material;
use pbd_server::survival::Act;
use std::collections::HashMap;

/// How far a hand reaches for a cactus or a bedroll, m.
const REACH_M: f32 = 3.0;
/// How near the eye ray passes a cactus's trunk or a bedroll to name it, m.
const NEAR_RAY_M: f32 = 0.6;
/// Seconds between the stills' steps.
const STILL_EVERY_S: f32 = 1.0;

/// The laid bedroll drawn in the world.
#[derive(Component)]
pub struct BedrollShown;

/// The fresh water standing in a still's cup, a child of the still's own
/// drawing.
#[derive(Component)]
pub struct StillWater;

pub struct SurvivalPlacesPlugin;

impl Plugin for SurvivalPlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                offer_places.in_set(pbd_app::interact::InteractSet::Offer),
                use_places.after(pbd_app::interact::InteractSet::Resolve),
                lay_bedroll,
                scripted_bedroll.before(lay_bedroll),
                step_stills,
                draw_bedroll,
                draw_still_water,
                hit_bedroll.before(super::digging::dig_and_place),
                (press_sleep, paint_sleep, run_sleep.after(use_places)).chain(),
            )
                .run_if(pbd_app::world_open),
        )
        .add_message::<SleepFor>()
        .init_resource::<SleepPicker>()
        .add_systems(Startup, spawn_sleep_panel);
    }
}

/// A sleep of so many world seconds, through the one sleep path: from the
/// picker's SLEEP, or the first night's F.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct SleepFor(pub f32);

/// The sleep picker's hours, set when it opens.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepPicker(pub u8);

impl Default for SleepPicker {
    fn default() -> Self {
        SleepPicker(places::sleep_hours_start(22.0))
    }
}

/// The picker's buttons.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepButton {
    Less,
    More,
    Sleep,
    Back,
}

/// The line that names the chosen hours.
#[derive(Component)]
pub struct SleepHoursText;

/// Whether "A night's sleep" still waits on its sleep: the first night,
/// which runs to midnight without the picker.
pub fn first_night(missions: Option<&pbd_app::missions::Missions>) -> bool {
    missions.is_some_and(|m| !m.progress.is_done(pbd_core::missions::PATHS_FROM))
}

/// What F on the bedroll does: the first night's sleep to midnight, or
/// `None`, the hours picker.
pub fn sleep_on_f(first_night: bool, hour: f32) -> Option<SleepFor> {
    first_night.then(|| SleepFor(places::first_sleep_secs(hour)))
}

/// The hours picker (owner, 2026-12-02): a stone panel of its own screen,
/// so it holds the pointer.
fn spawn_sleep_panel(mut commands: Commands, kit: Res<pbd_app::ui_kit::UiKit>) {
    use pbd_app::ui_kit::{self, KitText, Set};
    let kit = &*kit;
    let button = |row: &mut ChildSpawnerCommands,
                  which: SleepButton,
                  label: pbd_core::locale::Localized,
                  w: f32| {
        row.spawn((ui_kit::plaque(kit, Set::Stone, w), which))
            .with_children(|p| {
                p.spawn(ui_kit::plaque_label(Set::Stone, label));
            });
    };
    commands
        .spawn((
            super::menu::layer(),
            GlobalZIndex(10),
            super::menu::Panel(Screen::Sleep),
        ))
        .with_children(|layer| {
            layer
                .spawn(super::menu::framed(kit, Set::Stone, 180.0))
                .with_children(|col| {
                    col.spawn(KitText::new(tr("sleep.title"), ui_kit::TITLE).shadow(ui_kit::INK));
                    col.spawn(Node {
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        margin: UiRect::vertical(px(4)),
                        ..default()
                    })
                    .with_children(|row| {
                        button(row, SleepButton::Less, tr("sleep.less"), 22.0);
                        row.spawn((
                            KitText::new(pbd_core::locale::Localized::empty(), ui_kit::LABEL)
                                .shadow(ui_kit::INK),
                            SleepHoursText,
                            Node {
                                min_width: px(70),
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                        ));
                        button(row, SleepButton::More, tr("sleep.more"), 22.0);
                    });
                    col.spawn(Node {
                        column_gap: px(4),
                        ..default()
                    })
                    .with_children(|row| {
                        button(row, SleepButton::Sleep, tr("sleep.sleep"), 60.0);
                        button(row, SleepButton::Back, tr("sleep.back"), 60.0);
                    });
                });
        });
}

/// The picker's presses: - and + (or the wheel), SLEEP (or Enter), BACK.
fn press_sleep(
    presses: Query<(&Interaction, &SleepButton), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut picker: ResMut<SleepPicker>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut sleep: MessageWriter<SleepFor>,
) {
    if *screen != Screen::Sleep {
        wheel.clear();
        return;
    }
    for w in wheel.read() {
        if w.y != 0.0 {
            picker.0 = places::step_sleep_hours(picker.0, w.y.signum() as i32);
        }
    }
    let mut go = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    for (interaction, which) in &presses {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match which {
            SleepButton::Less => picker.0 = places::step_sleep_hours(picker.0, -1),
            SleepButton::More => picker.0 = places::step_sleep_hours(picker.0, 1),
            SleepButton::Sleep => go = true,
            SleepButton::Back => *screen = Screen::Playing,
        }
    }
    if go {
        *screen = Screen::Playing;
        sleep.write(SleepFor(places::sleep_hours_secs(picker.0)));
    }
}

/// The picker's hours line.
fn paint_sleep(
    picker: Res<SleepPicker>,
    mut texts: Query<&mut pbd_app::ui_kit::KitText, With<SleepHoursText>>,
) {
    if !picker.is_changed() && texts.iter().all(|t| !t.text.is_empty()) {
        return;
    }
    let text = pbd_core::locale::tr_with("sleep.hours", &[("count", &picker.0.to_string())]);
    for mut t in &mut texts {
        t.text = text.clone();
    }
}

/// A hit on the laid bedroll takes it up (owner, 2026-12-02: "I should be
/// able to hit the bed roll to pick it up"): the left button, any tool or
/// none, before the swing digs the cell under it, whose click it takes.
#[allow(clippy::too_many_arguments)]
fn hit_bedroll(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    screen: Res<Screen>,
    readout: Option<Res<pbd_app::walking::WalkingReadout>>,
    walking: Option<Res<WalkingState>>,
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    space: pbd_app::SimSpace,
    mut save: ResMut<WorldSave>,
    mut hotbar: ResMut<Hotbar>,
) {
    if *screen != Screen::Playing || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if !readout.is_some_and(|w| w.active && w.captured) {
        return;
    }
    let Some(eye) = walking.as_deref().and_then(|w| eye_of(w, &walkers, &space)) else {
        return;
    };
    if !aimed_bedroll(&save, &eye, &space) {
        return;
    }
    if places::take_up_bedroll(&mut save, &mut hotbar.0) {
        info!("SURVIVAL bedroll taken up by a hit");
        buttons.reset(MouseButton::Left);
    }
}

/// The eye and the way it looks, in the planet's frame (a query point), and
/// the walker's local eye and up.
struct Eye {
    planet: Vec3,
    look: Vec3,
    local: Vec3,
    up: Vec3,
}

fn eye_of(
    walking: &WalkingState,
    walkers: &Query<&avian3d::prelude::Position, With<Walker>>,
    space: &pbd_app::SimSpace,
) -> Option<Eye> {
    let position = walkers.single().ok()?;
    let o = space.origin();
    let up = o.up_at(position.0);
    let rise = up * (EYE_HEIGHT - HALF_HEIGHT);
    let (heading, pitch) = walking.view();
    Some(Eye {
        planet: o.query_point(position.0) + rise,
        look: heading * pitch.cos() + up * pitch.sin(),
        local: position.0 + rise,
        up,
    })
}

/// How far along a ray from `eye` toward `look` (unit) it passes nearest
/// the segment `a`..`b`, if it passes within `near` of it within `reach`.
fn ray_meets_segment(
    eye: Vec3,
    look: Vec3,
    a: Vec3,
    b: Vec3,
    near: f32,
    reach: f32,
) -> Option<f32> {
    let mut best: Option<f32> = None;
    for k in 0..=8 {
        let p = a.lerp(b, k as f32 / 8.0);
        let along = (p - eye).dot(look);
        if !(0.0..=reach).contains(&along) {
            continue;
        }
        if (eye + look * along).distance(p) <= near && best.is_none_or(|d| along < d) {
            best = Some(along);
        }
    }
    best
}

/// The cactus the eye is on within reach: its cell's key.
fn aimed_cactus(fine: &PlanetFine, contact: &PlanetContact, eye: &Eye) -> Option<u32> {
    let toward = eye.planet.normalize_or(Vec3::Y);
    let cos_near = (8.0 / planet_radius()).cos();
    let mut best: Option<(f32, u32)> = None;
    for record in fine.set.finest_records() {
        let d = Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y);
        if d.dot(toward) < cos_near {
            continue;
        }
        if !pbd_core::tree_kit::grows_cactus_in(
            pbd_app::planet::terrain_config()
                .flora
                .roster()
                .cactus_density,
            record.spare[0],
            record.metadata[1],
        ) {
            continue;
        }
        let base = d * contact.sample(d).radius;
        let top = base + d * 2.0;
        if let Some(along) = ray_meets_segment(eye.planet, eye.look, base, top, NEAR_RAY_M, REACH_M)
            && best.is_none_or(|(b, _)| along < b)
        {
            best = Some((along, record.key()));
        }
    }
    best.map(|(_, key)| key)
}

/// Whether the eye is on the laid bedroll within reach.
fn aimed_bedroll(save: &WorldSave, eye: &Eye, space: &pbd_app::SimSpace) -> bool {
    let Some(at) = places::bedroll(save).and_then(|b| b.at) else {
        return false;
    };
    let o = space.origin();
    let centre = o.to_local(at);
    ray_meets_segment(
        eye.local,
        eye.look,
        centre,
        centre + eye.up * 0.1,
        NEAR_RAY_M + 0.4,
        REACH_M,
    )
    .is_some()
}

/// The still the aim is on, its cell and layer.
fn aimed_still(aim: &Aim, fine: &PlanetFine, save: &WorldSave) -> Option<(u32, u16)> {
    let target = aim.target?;
    let block = (target.dig.cell, target.dig.layer);
    (material_of(fine, save, block) == Some(Material::Still))
        .then_some((target.dig.cell, target.dig.layer as u16))
}

/// What the survival places offer F (the still's own offer is the farm's,
/// which names it `UseStill`): a full bucket in hand to drink, a cactus with
/// a straw in hand, the laid bedroll to take up.
#[allow(clippy::too_many_arguments)]
fn offer_places(
    save: Res<WorldSave>,
    walking: Option<Res<WalkingState>>,
    hotbar: Res<Hotbar>,
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    mut interact: ResMut<Interact>,
    space: pbd_app::SimSpace,
) {
    // The laid bedroll, in either mode ("A night's sleep"): F sleeps in it
    // at any hour (owner, 2026-12-02: "F should sleep in bedroll"); a hit
    // takes it up (`hit_bedroll`).
    if let Some(eye) = walking.as_deref().and_then(|w| eye_of(w, &walkers, &space))
        && aimed_bedroll(&save, &eye, &space)
    {
        interact.offer(Offer::new(Verb::Sleep, Good::BEDROLL.name()));
    }
    if !save.mode().is_survival() {
        return;
    }
    let held = hotbar.0.held().map(|s| s.item);
    if let Some(Item::Good(good)) = held
        && (good == Good::WATER_BUCKET || good == Good::SEA_BUCKET)
    {
        interact.offer(Offer::new(Verb::Drink, good.name()));
    }
    let Some(eye) = walking.as_deref().and_then(|w| eye_of(w, &walkers, &space)) else {
        return;
    };
    if held == Some(Item::Good(Good::STRAW))
        && let (Some(fine), Some(contact)) = (fine, contact)
        && aimed_cactus(&fine, &contact, &eye).is_some()
    {
        interact.offer(Offer::new(Verb::Sip, tr("survival.cactus")));
    }
}

/// A sip's water into the bar through the server, its note said, and a
/// drink counted for the missions where it is fresh.
fn take_sip(
    save: &mut WorldSave,
    survival: &mut Survival,
    did: &mut MessageWriter<pbd_app::missions::Did>,
    sipped: pbd_core::survival::water::Sip,
    source: WaterSource,
) {
    info!("SURVIVAL drink {source:?}: +{}", sipped.water);
    if let Some(note) = sipped.note {
        survival.say(note.text());
    }
    let counts = sipped.counts;
    save.survival_act(Act::Drink(sipped));
    survival.vitals = save.vitals();
    if counts && let Some(name) = pbd_core::missions::drink_name(source) {
        did.write(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Drink,
            name,
            1,
        ));
    }
}

/// F on what the places offered: the still, the bucket, the cactus, the
/// bedroll.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn use_places(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    interact: Option<Res<Interact>>,
    mut save: ResMut<WorldSave>,
    mut hotbar: ResMut<Hotbar>,
    mut survival: ResMut<Survival>,
    mut did: MessageWriter<pbd_app::missions::Did>,
    (aim, fine, contact, walking, sun, missions, mut sleep_for): (
        Res<Aim>,
        Option<Res<PlanetFine>>,
        Option<Res<PlanetContact>>,
        Option<Res<WalkingState>>,
        Res<pbd_app::sky::Sun>,
        Option<Res<pbd_app::missions::Missions>>,
        MessageWriter<SleepFor>,
    ),
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    space: pbd_app::SimSpace,
    farm: Option<Res<pbd_app::config::FarmConfig>>,
    mut picker: ResMut<SleepPicker>,
) {
    if !keys.just_pressed(KeyCode::KeyF) || *screen != Screen::Playing {
        return;
    }
    let Some(act) = interact
        .as_deref()
        .and_then(|i| i.now.as_ref())
        .map(|o| o.act)
    else {
        return;
    };
    // The bedroll's, in either mode ("A night's sleep").
    match act {
        Verb::TakeUpBedroll => {
            if places::take_up_bedroll(&mut save, &mut hotbar.0) {
                info!("SURVIVAL bedroll taken up");
            }
            return;
        }
        Verb::Sleep => {
            // The first night runs to midnight, no picker (owner,
            // 2026-12-02); every later sleep chooses its hours.
            match sleep_on_f(first_night(missions.as_deref()), sun.clock.hour()) {
                Some(sleep) => {
                    sleep_for.write(sleep);
                }
                None => {
                    picker.0 = places::sleep_hours_start(sun.clock.hour());
                    *screen = Screen::Sleep;
                }
            }
            return;
        }
        _ => {}
    }
    if !save.mode().is_survival() {
        return;
    }
    let water_now = save.vitals().map_or(0.0, |v| v.water as f32);
    match act {
        Verb::UseStill => {
            let Some(fine) = fine.as_deref() else { return };
            let Some(at) = aimed_still(&aim, fine, &save) else {
                return;
            };
            match places::use_still(&mut save, &mut hotbar.0, at, water_now) {
                Some(StillUse::Drank(sipped)) => {
                    take_sip(
                        &mut save,
                        &mut survival,
                        &mut did,
                        sipped,
                        WaterSource::Still,
                    );
                }
                Some(StillUse::Poured) => info!("SURVIVAL still poured at {at:?}"),
                Some(StillUse::NeedsFire) => survival.say(tr("survival.note.needs_fire")),
                Some(StillUse::Empty) => survival.say(tr("survival.note.empty")),
                None => {}
            }
        }
        Verb::Drink => {
            let held = hotbar.0.held().map(|s| s.item);
            let salt = held == Some(Item::Good(Good::SEA_BUCKET));
            if let Some(sipped) = places::drink_bucket(
                &mut save,
                &mut hotbar.0,
                water_now,
                farm.as_deref().map_or_else(
                    || pbd_core::farming::FarmSettings::default().bucket_waterings,
                    |f| f.0.bucket_waterings,
                ),
            ) {
                take_sip(
                    &mut save,
                    &mut survival,
                    &mut did,
                    sipped,
                    WaterSource::Bucket { salt },
                );
            }
        }
        Verb::Sip => {
            let (Some(fine), Some(contact), Some(walking)) =
                (fine.as_deref(), contact.as_deref(), walking.as_deref())
            else {
                return;
            };
            let Some(eye) = eye_of(walking, &walkers, &space) else {
                return;
            };
            let Some(key) = aimed_cactus(fine, contact, &eye) else {
                return;
            };
            let day = places::world_day(sun.clock.seconds);
            if let Some((sipped, broke)) =
                places::sip_cactus(&mut save, &mut hotbar.0, key, day, water_now)
            {
                take_sip(
                    &mut save,
                    &mut survival,
                    &mut did,
                    sipped,
                    WaterSource::Cactus,
                );
                if broke {
                    info!("SURVIVAL a straw is used up");
                }
            }
        }

        _ => {}
    }
}

/// The one sleep path (`SleepFor`): the hours on the body at the resting
/// rate, the clock moved on (or the intro's, on the world's first sleep),
/// the sleep counted.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn run_sleep(
    mut sleeps: MessageReader<SleepFor>,
    mut save: ResMut<WorldSave>,
    mut survival: ResMut<Survival>,
    mut did: MessageWriter<pbd_app::missions::Did>,
    mut sun: ResMut<pbd_app::sky::Sun>,
    (air, mut intro, fires_near): (
        Option<Res<pbd_app::atmosphere::Air>>,
        Option<ResMut<super::intro::IntroCutscene>>,
        Option<Res<pbd_app::survival::FiresNear>>,
    ),
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    space: pbd_app::SimSpace,
) {
    for &SleepFor(secs) in sleeps.read() {
        let hour = sun.clock.hour();
        let before = save.vitals();
        // The night's hours on the body, as it lies still where it is.
        if save.mode().is_survival() {
            let mut conditions = pbd_core::survival::Conditions::default();
            if let (Some(air), Ok(position)) = (air.as_deref(), walkers.single()) {
                let up = space.origin().up_at(position.0);
                conditions.exposure =
                    pbd_core::survival::temperature::Exposure::from_sample(&air.now.sample(up));
            }
            conditions.exposure.worn = play::WornRecord::of(&save).worn();
            // A fire in reach keeps the sleeper warm (validation pass 4).
            if let Some(f) = fires_near.as_deref() {
                conditions.exposure.fires = f.0.clone();
            }
            places::sleep_through(&mut save, &conditions, secs);
            survival.vitals = save.vitals();
        }
        // The world's first sleep plays the intro cutscene (`intro-cutscene`
        // design 23g); it moves the clock on, counts the sleep and marks it
        // played when it ends (design 59: left part way, it plays again).
        if !save.intro_played()
            && let Some(intro) = intro.as_deref_mut()
            && intro.can_start()
        {
            intro.start_after_sleep(secs);
            info!("SLEEP at {hour:.2} plays the intro");
            continue;
        }
        sun.clock.advance(secs);
        let after = save.vitals();
        let num = |v: &Option<pbd_core::survival::Vitals>, k: usize| {
            v.as_ref().map_or(f64::NAN, |v| match k {
                0 => v.water,
                1 => v.food_fp,
                _ => f64::from(v.body_c),
            })
        };
        info!(
            "SLEPT from {hour:.2} to {:.2} ({:.1} h); water {:.0} -> {:.0}, food {:.0} -> {:.0}, body {:.2} -> {:.2} C",
            sun.clock.hour(),
            secs / (pbd_core::daylight::DAY_S / 24.0),
            num(&before, 0),
            num(&after, 0),
            num(&before, 1),
            num(&after, 1),
            num(&before, 2),
            num(&after, 2)
        );
        did.write(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Sleep,
            "bedroll",
            1,
        ));
    }
}

/// The right button with a bedroll in hand, on foot: lay it on the ground a
/// step ahead, its head away from the player (task 6.3), or under the feet
/// where there is no ground a step ahead.
#[allow(clippy::too_many_arguments)]
fn lay_bedroll(
    buttons: Res<ButtonInput<MouseButton>>,
    screen: Res<Screen>,
    readout: Option<Res<pbd_app::walking::WalkingReadout>>,
    walking: Option<Res<WalkingState>>,
    contact: Option<Res<PlanetContact>>,
    mut save: ResMut<WorldSave>,
    mut hotbar: ResMut<Hotbar>,
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    space: pbd_app::SimSpace,
    mut did: MessageWriter<pbd_app::missions::Did>,
) {
    if *screen != Screen::Playing || !buttons.just_pressed(MouseButton::Right) {
        return;
    }
    if !readout.is_some_and(|w| w.active && w.captured) {
        return;
    }
    if hotbar.0.held().map(|s| s.item) != Some(Item::Good(Good::BEDROLL)) {
        return;
    }
    let (Some(walking), Some(contact), Ok(position)) = (walking, contact, walkers.single()) else {
        return;
    };
    let o = space.origin();
    let up = o.up_at(position.0);
    let (heading, _) = walking.view();
    // A wall or a drop a step ahead: laid where the player stands
    // (validation pass 3: at a ledge's edge the right button did nothing).
    let Some(ground) = ground_ahead(&contact, &space, position.0, up, heading)
        .or_else(|| ground_ahead(&contact, &space, position.0, up, Vec3::ZERO))
    else {
        info!("SURVIVAL bedroll refused: no ground ahead");
        return;
    };
    let raw = o.to_world(ground);
    let at = on_cell_centre(&contact, raw);
    // MEASUREMENT (the bedroll on its hex): how far the snap moved it, and
    // the cell under it before and after.
    info!(
        "SURVIVAL bedroll snap {:.2} m, cell {:?} -> {:?}",
        (at.pos - raw.pos).length(),
        contact.finest_key(raw.pos.as_vec3().normalize_or(Vec3::Y)),
        contact.finest_key(at.pos.as_vec3().normalize_or(Vec3::Y))
    );
    if places::lay_bedroll(&mut save, &mut hotbar.0, at, heading) {
        info!("SURVIVAL bedroll laid");
        did.write(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Place,
            "bedroll",
            1,
        ));
    }
}

/// `at` moved to the centre of the hex it lies on, at the same height
/// (owner, 2026-12-03: "bedroll needs to be centered on a hex"). Unmoved
/// where the fine tier is not resident.
fn on_cell_centre(
    contact: &PlanetContact,
    mut at: pbd_core::world_frame::WorldPos,
) -> pbd_core::world_frame::WorldPos {
    let Some(cell) = contact.finest_record(at.pos.as_vec3().normalize_or(Vec3::Y)) else {
        return at;
    };
    let Some(centre) = Vec3::from_slice(&cell.direction_height[..3]).try_normalize() else {
        return at;
    };
    at.pos = centre.as_dvec3() * at.pos.length();
    at
}

/// MEASUREMENT (`intro-cutscene` design 23o, the first sleep played through):
/// `PBD_LAY_BEDROLL=<capture frame>` gives the player a bedroll in the
/// selected slot on that frame and lays it a step ahead as the right button
/// would, so a `PBD_KEY_SCRIPT` F a little later sleeps in it through the
/// game's own Sleep. Nothing reads it in the game.
#[allow(clippy::too_many_arguments)]
fn scripted_bedroll(
    state: Option<Res<super::CaptureState>>,
    walking: Option<Res<WalkingState>>,
    contact: Option<Res<PlanetContact>>,
    mut save: ResMut<WorldSave>,
    mut hotbar: ResMut<Hotbar>,
    walkers: Query<&avian3d::prelude::Position, With<Walker>>,
    space: pbd_app::SimSpace,
    at_frame: Local<std::sync::OnceLock<Option<u32>>>,
    mut gained: MessageWriter<pbd_app::hotbar::Gained>,
    mut did: MessageWriter<pbd_app::missions::Did>,
) {
    let Some(frame) = *at_frame.get_or_init(|| {
        std::env::var("PBD_LAY_BEDROLL")
            .ok()
            .and_then(|f| f.trim().parse().ok())
    }) else {
        return;
    };
    if state.is_none_or(|s| s.frame != frame) {
        return;
    }
    let (Some(walking), Some(contact), Ok(position)) = (walking, contact, walkers.single()) else {
        return;
    };
    let held = hotbar.0.selected();
    if hotbar.0.give(Item::Good(Good::BEDROLL), 1) > 0 {
        return;
    }
    let slot =
        (0..10).find(|&i| hotbar.0.get(i).map(|s| s.item) == Some(Item::Good(Good::BEDROLL)));
    hotbar.0.select(slot.unwrap_or(held));
    let o = space.origin();
    let up = o.up_at(position.0);
    let (heading, _) = walking.view();
    if let Some(ground) = ground_ahead(&contact, &space, position.0, up, heading) {
        let laid = places::lay_bedroll(&mut save, &mut hotbar.0, o.to_world(ground), heading);
        info!("SCRIPTED bedroll laid: {laid}");
        if laid {
            // as the game's own making and laying count it for the missions
            gained.write(pbd_app::hotbar::Gained {
                item: Item::Good(Good::BEDROLL),
                count: 1,
                how: pbd_app::hotbar::How::Made,
            });
            did.write(pbd_app::missions::Did::new(
                pbd_core::missions::Kind::Place,
                "bedroll",
                1,
            ));
        }
    }
}

/// The ground's top a step ahead of the walker at `centre` (local), within
/// a step up or down: where a bedroll lies.
pub fn ground_ahead(
    contact: &PlanetContact,
    space: &pbd_app::SimSpace,
    centre: Vec3,
    up: Vec3,
    heading: Vec3,
) -> Option<Vec3> {
    let o = space.origin();
    let feet = centre - up * HALF_HEIGHT;
    let start = feet + heading * 1.4 + up * 1.2;
    let mut down = 0.0;
    while down < 3.0 {
        let p = start - up * down;
        if play::solid_at(contact, o.query_point(p)) {
            // Back up to the top of what was met.
            let mut top = p;
            for _ in 0..10 {
                let q = top + up * 0.01;
                if play::solid_at(contact, o.query_point(q)) {
                    top = q;
                } else {
                    break;
                }
            }
            return (down > 0.05).then_some(top + up * 0.01);
        }
        down += 0.05;
    }
    None
}

/// The planet direction of a fine cell, where the tier has it.
fn cell_direction(fine: &PlanetFine, cell: u32) -> Option<Vec3> {
    let i = fine.set.finest_index_of(cell)?;
    let record = fine.set.finest_records().get(i)?;
    Some(Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y))
}

/// Once a second of play, each still on the fine tier boils a sip of salt
/// into fresh beside a lit campfire and catches rain under open sky
/// (design 18). What each holds is the save's; the boil's seconds are kept
/// here between steps.
#[allow(clippy::too_many_arguments)]
fn step_stills(
    time: Res<Time>,
    mut save: ResMut<WorldSave>,
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    air: Option<Res<pbd_app::atmosphere::Air>>,
    mut every: Local<f32>,
    mut boiling: Local<HashMap<(u32, u16), Still>>,
) {
    if !save.mode().is_survival() {
        boiling.clear();
        return;
    }
    *every += time.delta_secs().min(0.25);
    if *every < STILL_EVERY_S {
        return;
    }
    let dt = std::mem::take(&mut *every);
    let Some(fine) = fine else { return };
    let edits = save.edits.all();
    let stills: Vec<(u32, u16)> = edits
        .iter()
        .filter(|e| e.material == Material::Still)
        .map(|e| (e.cell, e.layer))
        .collect();
    if stills.is_empty() {
        return;
    }
    let fires: Vec<(Vec3, u16)> = edits
        .iter()
        .filter(|e| e.material == Material::Campfire)
        .filter_map(|e| Some((cell_direction(&fine, e.cell)?, e.layer)))
        .collect();
    let cfg = play::rules();
    let reach_m = cfg.still.fire_reach_cells as f32 * places::CELL_M + 0.5;
    for (cell, layer) in stills {
        // A still the tier does not hold now is not boiling: the world is
        // played where the player is.
        let Some(d) = cell_direction(&fine, cell) else {
            continue;
        };
        let lit = fires.iter().any(|&(f, fl)| {
            f.angle_between(d) * planet_radius() <= reach_m && fl.abs_diff(layer) <= 1
        });
        let raining = match (air.as_deref(), contact.as_deref()) {
            (Some(air), Some(contact)) => {
                let s = air.now.sample(d);
                let top = d * (contact.sample(d).radius + 2.5);
                (s.rain_rate > 0.0 || s.rain_seen > 0.05) && contact.open_to_sky(top)
            }
            _ => false,
        };
        let mut still = boiling
            .remove(&(cell, layer))
            .unwrap_or_else(|| places::still_at(&save, cell, layer));
        // The save's counts win (a sip drunk, a bucket poured); the boil's
        // seconds are ours.
        let saved = places::still_at(&save, cell, layer);
        still.salt_sips = saved.salt_sips;
        still.fresh_sips = saved.fresh_sips;
        if places::step_still(&mut save, (cell, layer), &mut still, lit, raining, dt) {
            info!(
                "SURVIVAL still at {cell}/{layer}: {} salt, {} fresh",
                still.salt_sips, still.fresh_sips
            );
        }
        boiling.insert((cell, layer), still);
    }
}

// --------------------------------------------------------- the still's water

/// The still's cup, in the still's own frame (`roads::models::still`): its
/// centre, the floor of its inside and its rim, and the inside's radius at
/// each, m.
const CUP_AT: Vec3 = Vec3::new(0.66, 0.0, 0.05);
const CUP_FLOOR: (f32, f32) = (0.06, 0.06);
const CUP_RIM: (f32, f32) = (0.135, 0.078);

/// The water's surface in the cup at `share` full (0..1): its height and
/// radius, following the cup's inside wall.
pub fn cup_water(share: f32) -> (f32, f32) {
    let t = share.clamp(0.0, 1.0);
    (
        CUP_FLOOR.0 + (CUP_RIM.0 - CUP_FLOOR.0) * t,
        CUP_FLOOR.1 + (CUP_RIM.1 - CUP_FLOOR.1) * t,
    )
}

/// Each still drawn on the tier shows its fresh water in its cup, rising as
/// it fills (one sip of `drinks.still.sips` a step) and gone when it is
/// drunk dry. Textured by `tools/art/still_water_texture.py`.
#[allow(clippy::too_many_arguments)]
fn draw_still_water(
    mut commands: Commands,
    save: Res<WorldSave>,
    assets: Res<AssetServer>,
    stills: Query<(Entity, &super::farm::ForgeView, Option<&Children>)>,
    mut water: Query<(&mut Transform, &mut Visibility), With<StillWater>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut look: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
) {
    if !save.mode().is_survival() {
        return;
    }
    let cap = f32::from(play::rules().drinks.still.sips.max(1));
    let still_cells: std::collections::HashSet<(u32, u16)> = save
        .edits
        .all()
        .into_iter()
        .filter(|e| e.material == Material::Still)
        .map(|e| (e.cell, e.layer))
        .collect();
    for (entity, view, children) in &stills {
        if !still_cells.contains(&view.at()) {
            continue;
        }
        let (cell, layer) = view.at();
        let fresh = f32::from(places::still_at(&save, cell, layer).fresh_sips);
        let (y, r) = cup_water(fresh / cap);
        let transform = Transform::from_translation(CUP_AT + Vec3::Y * y)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::splat(r));
        let shown = if fresh > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let mut found = false;
        for child in children.into_iter().flatten() {
            if let Ok((mut t, mut v)) = water.get_mut(*child) {
                found = true;
                if *t != transform {
                    *t = transform;
                }
                if *v != shown {
                    *v = shown;
                }
            }
        }
        if found {
            continue;
        }
        let (mesh, material) = look
            .get_or_insert_with(|| {
                (
                    meshes.add(Circle::new(1.0).mesh().resolution(20)),
                    materials.add(StandardMaterial {
                        base_color_texture: Some(pbd_app::towns::texture(&assets, "still_water")),
                        perceptual_roughness: 0.25,
                        ..default()
                    }),
                )
            })
            .clone();
        commands.entity(entity).with_children(|still| {
            still.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                transform,
                shown,
                StillWater,
            ));
        });
    }
}

// ------------------------------------------------------- the bedroll's look

/// The laid bedroll's baked model (`tools/art/bedroll_model.py`): one
/// shaped surface, x across, y up, z along with the head at -z.
const BEDROLL_GLB: &[u8] = include_bytes!("../../../../assets/models/props/bedroll.glb");

/// The bedroll's mesh, read from its baked file.
pub fn bedroll_mesh() -> Mesh {
    let meshes =
        pbd_app::models::read_glb(BEDROLL_GLB).unwrap_or_else(|e| panic!("bedroll.glb: {e}"));
    meshes
        .iter()
        .find(|m| m.name == "bedroll")
        .unwrap_or_else(|| panic!("bedroll.glb: no mesh bedroll"))
        .to_mesh()
}
/// The laid bedroll, drawn where it lies (render frame from its
/// body-relative f64 point, as a bag is), lit by the field as the ground.
#[allow(clippy::too_many_arguments)]
fn draw_bedroll(
    mut commands: Commands,
    save: Res<WorldSave>,
    frame: Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut look: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut shown: Query<(Entity, &mut Transform), With<BedrollShown>>,
) {
    let laid = places::bedroll(&save).and_then(|b| Some((b.at?, b.facing)));
    let (Some((at, facing)), Some(frame)) = (laid, frame) else {
        for (entity, _) in &shown {
            commands.entity(entity).despawn();
        }
        return;
    };
    let up64 = at.pos.normalize_or(bevy::math::DVec3::Y);
    let up = up64.as_vec3();
    let facing = Vec3::from_array(facing);
    let along = (facing - up * facing.dot(up)).normalize_or(up.any_orthonormal_vector());
    let transform =
        Transform::from_translation((frame.center + at.pos).as_vec3()).looking_to(along, up);
    if let Some((_, mut t)) = shown.iter_mut().next() {
        *t = transform;
        return;
    }
    let (mesh, material) = look
        .get_or_insert_with(|| {
            (
                meshes.add(bedroll_mesh()),
                materials.add(StandardMaterial {
                    base_color_texture: Some(pbd_app::towns::texture(&assets, "bedroll")),
                    perceptual_roughness: 0.95,
                    ..default()
                }),
            )
        })
        .clone();
    info!("SURVIVAL bedroll drawn");
    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        transform,
        BedrollShown,
        pbd_app::field_light::LitByField,
        pbd_app::field_light::LitLikeTerrain,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app with the picker's presses and the one sleep path, the clock
    /// at `hour` on day 3.
    fn sleep_app(hour: f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(pbd_app::sky::Sun {
                clock: pbd_core::daylight::Clock::at(3, hour),
                ..default()
            })
            .insert_resource(WorldSave::memory_only())
            .init_resource::<Survival>()
            .insert_resource(Screen::Playing)
            .init_resource::<SleepPicker>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<SleepFor>()
            .add_message::<bevy::input::mouse::MouseWheel>()
            .add_message::<pbd_app::missions::Did>()
            .add_systems(Update, (press_sleep, run_sleep).chain());
        app
    }

    fn hour_of(app: &App) -> f32 {
        app.world().resource::<pbd_app::sky::Sun>().clock.hour()
    }

    /// The first sleep, "A night's sleep" open, skips the picker and lands
    /// at 00:00 from whatever hour it is.
    #[test]
    fn the_first_sleep_runs_to_midnight() {
        let missions = pbd_app::missions::Missions::default();
        assert!(first_night(Some(&missions)));
        for hour in [10.0_f32, 18.0, 23.0] {
            let mut app = sleep_app(hour);
            let sleep = sleep_on_f(first_night(Some(&missions)), hour).unwrap();
            app.world_mut().write_message(sleep);
            app.update();
            let now = hour_of(&app);
            assert!(!(0.01..=23.99).contains(&now), "from {hour} to {now}");
            let day = app.world().resource::<pbd_app::sky::Sun>().clock.day();
            assert_eq!(day as u32, 4, "the next midnight, from {hour}");
            assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
        }
        // Begun after midnight (00:30, 03:00), it wakes at 06:00 the same
        // day, not the following midnight (`first_sleep_secs`, 58440f1e).
        for hour in [0.5_f32, 3.0] {
            let mut app = sleep_app(hour);
            let before = app.world().resource::<pbd_app::sky::Sun>().clock.day();
            let sleep = sleep_on_f(first_night(Some(&missions)), hour).unwrap();
            app.world_mut().write_message(sleep);
            app.update();
            let now = hour_of(&app);
            assert!((now - places::WAKE_H).abs() < 0.01, "from {hour} to {now}");
            let day = app.world().resource::<pbd_app::sky::Sun>().clock.day();
            assert_eq!(day, before, "the same day, from {hour}");
            assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
        }
    }

    /// Once the night's sleep is done, F opens the picker, and SLEEP moves
    /// the clock by the chosen hours.
    #[test]
    fn a_later_sleep_uses_the_chosen_hours() {
        let mut missions = pbd_app::missions::Missions::default();
        missions
            .progress
            .done
            .insert(pbd_core::missions::PATHS_FROM.to_string());
        assert!(!first_night(Some(&missions)));
        assert_eq!(sleep_on_f(false, 14.0), None, "the picker");
        let mut app = sleep_app(14.0);
        *app.world_mut().resource_mut::<Screen>() = Screen::Sleep;
        app.world_mut().resource_mut::<SleepPicker>().0 = 3;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        assert!((hour_of(&app) - 17.0).abs() < 0.01, "{}", hour_of(&app));
        assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
        // 12 h, the most + reaches, from 14:00 wakes at 02:00.
        let mut app = sleep_app(14.0);
        *app.world_mut().resource_mut::<Screen>() = Screen::Sleep;
        app.world_mut().resource_mut::<SleepPicker>().0 = places::step_sleep_hours(11, 5);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        assert!((hour_of(&app) - 2.0).abs() < 0.01);
    }

    /// One baked shape: the pad's long edges meet the ground, the head's
    /// roll rises out of the pad, and every normal faces up out of it (a
    /// smooth surface, no step or box anywhere).
    #[test]
    fn the_bedroll_is_one_shaped_piece() {
        let meshes = pbd_app::models::read_glb(BEDROLL_GLB).unwrap();
        let m = meshes.iter().find(|m| m.name == "bedroll").unwrap();
        let low = m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let high = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(low < 0.01, "the long edge meets the ground: {low}");
        assert!(high > 0.18 && high < 0.22, "the head is rolled: {high}");
        assert!(m.normals.iter().all(|n| n[1] > 0.3), "smooth, facing up");
        assert_eq!(m.uvs.len(), m.positions.len());
        assert!(bedroll_mesh().attribute(Mesh::ATTRIBUTE_UV_0).is_some());
    }
    /// The still's water rises in its cup as it fills, inside the cup's
    /// wall, from its floor to under its rim.
    #[test]
    fn the_stills_water_rises_in_its_cup() {
        let (y0, r0) = cup_water(0.0);
        let (y1, r1) = cup_water(0.5);
        let (y2, r2) = cup_water(1.0);
        assert!(y0 < y1 && y1 < y2 && r0 < r1 && r1 < r2);
        assert!(y2 < 0.14 && r2 < 0.08, "under the rim, inside the wall");
        assert_eq!(cup_water(2.0), cup_water(1.0));
    }

    #[test]
    fn a_ray_names_a_segment_it_passes() {
        let eye = Vec3::ZERO;
        let look = Vec3::Z;
        let met = ray_meets_segment(
            eye,
            look,
            Vec3::new(0.3, -1.0, 2.0),
            Vec3::new(0.3, 1.0, 2.0),
            0.6,
            3.0,
        );
        assert!(met.is_some_and(|d| (d - 2.0).abs() < 0.01));
        assert!(
            ray_meets_segment(
                eye,
                look,
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(2.0, 1.0, 2.0),
                0.6,
                3.0
            )
            .is_none()
        );
    }
}
