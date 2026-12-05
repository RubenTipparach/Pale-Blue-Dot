//! A finished shipyard worked in the game (`vehicle-yards` design 11, tasks
//! 10.2 and 10.3): F on its pump house opens the pump house panel (the
//! dock's state, Flood, Drain, Open gate, Shut gate), F on its gantry
//! crane's lever the same panel with the crane's four held buttons; the
//! gantry drawn where it stands, its trolley and hook moved by their
//! transforms; and the coping lamps drawn along both copings. The rules are
//! the core's (`building::dock`, `building::gantry`); the dock's record and
//! water are `pbd_app::dock`'s.

use super::farm::FarmNote;
use super::menu::{self, Panel, Screen};
use bevy::prelude::*;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::dock::{Reader as Cells, Yard, dock_of, store_dock};
use pbd_app::field_light::{LitByField, LitLikeTerrain};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetFine, PlanetRenderFrame};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitText, Localized, Set, UiKit, tr};
use pbd_core::building::dock::Action;
use pbd_core::building::gantry::{self, Lever, Place, Travel};
use pbd_core::building::shipyard::Part;
use std::collections::BTreeMap;

/// How near the eye a pump house or a lever is worked from, metres.
const REACH_M: f32 = 4.5;
/// How far from the eye a yard's gantry and lamps are drawn, metres.
const SHOWN_M: f32 = 300.0;

/// What the panel is open on.
#[derive(Resource, Default, Debug)]
pub struct DockPanel {
    /// The shipyard site.
    pub site: Option<u64>,
    /// The gantry crane's lever, not the pump house.
    pub gantry: bool,
    /// The last refusal, said under the buttons.
    pub said: Option<Localized>,
    /// The gantry's place while the panel is open, and whether it moved.
    pub place: Option<Place>,
    pub moved: bool,
    /// The pump's lever (design 17).
    pub lever: pbd_core::building::dock::PumpLever,
    /// The basin's water, 0 to 1 of its layers: the gauge.
    pub gauge: f32,
}

/// The gantry's places as drawn: each site's, read from its record when
/// the panel is shut.
#[derive(Resource, Default)]
pub struct GantryPlaces(pub BTreeMap<u64, Place>);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockButton {
    Act(Action),
    Move(i8, i8),
    /// Held: a hand at the pump (design 16).
    Pump,
    /// Crane mode (design 21).
    Work,
}

#[derive(Component)]
pub struct DockTitle;
#[derive(Component)]
pub struct DockLine;
#[derive(Component)]
pub struct DockSaid;
/// The basin's water while the pump house is open: "Water 5 layers".
#[derive(Component)]
pub struct DockWater;
#[derive(Component)]
pub struct PumpRow;
/// The basin's picture, its frame the water's layers (design 17).
#[derive(Component)]
pub struct PumpTank;
/// The pump's handle over its body, its frame the lever's (design 17).
#[derive(Component)]
pub struct PumpHandle;

/// The pump's pictures (`tools/art/ui_pump.py`), each in the stone kit:
/// the body, the handle's three frames (up, mid, down) and the basin with
/// 0 to 7 layers of water.
pub const PUMP_BODY: &str = "pump-body";
pub const PUMP_HANDLE: [&str; 3] = ["pump-handle-up", "pump-handle-mid", "pump-handle-down"];
pub const PUMP_TANK: [&str; 8] = [
    "pump-tank-0",
    "pump-tank-1",
    "pump-tank-2",
    "pump-tank-3",
    "pump-tank-4",
    "pump-tank-5",
    "pump-tank-6",
    "pump-tank-7",
];
/// The pictures' sizes, native px.
const PUMP_W: f32 = 32.0;
const PUMP_H: f32 = 48.0;
const TANK_W: f32 = 24.0;

/// The handle's frame for the lever's `down` (0 up, 1 down).
pub fn handle_frame(down: f32) -> &'static str {
    PUMP_HANDLE[((down.clamp(0.0, 1.0) * 3.0) as usize).min(2)]
}

/// The basin's frame for `full` (0 to 1 of its layers).
pub fn tank_frame(full: f32) -> &'static str {
    let last = PUMP_TANK.len() - 1;
    PUMP_TANK[((full.clamp(0.0, 1.0) * last as f32).round() as usize).min(last)]
}

#[derive(Component)]
pub struct GantryRow;

/// Build the panel, hidden. `PostStartup`.
pub fn spawn(mut commands: Commands, kit: Res<UiKit>) {
    let kit = &*kit;
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::Dock)))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    Node {
                        padding: kit.panel_padding(Set::Stone),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        min_width: px(300),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    // The title is the lintel's alone (the line under it
                    // said it again), the gantry's when the panel is on it.
                    menu::lintel_inside(panel, kit, tr("dock.title"), DockTitle);
                    panel.spawn((
                        KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                        DockLine,
                    ));
                    panel.spawn((
                        KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                        DockWater,
                    ));
                    // Two even columns, so every plaque fits and none is
                    // left alone on a wrapped row; Pump across both.
                    let grid = Node {
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                        column_gap: px(6),
                        row_gap: px(4),
                        ..default()
                    };
                    let row = Node {
                        column_gap: px(6),
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    };
                    // The pump's row: the basin and the pump with its handle
                    // (the pump's own pictures), then the buttons (design 17).
                    let pump = Node {
                        column_gap: px(8),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    };
                    panel.spawn((pump, PumpRow)).with_children(|pump| {
                        pump.spawn((
                            kit.whole(Set::Stone, "pump-tank-0"),
                            Node {
                                width: px(TANK_W),
                                height: px(PUMP_H),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            PumpTank,
                        ));
                        pump.spawn((
                            kit.whole(Set::Stone, "pump-body"),
                            Node {
                                width: px(PUMP_W),
                                height: px(PUMP_H),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .with_children(|body| {
                            body.spawn((
                                kit.whole(Set::Stone, "pump-handle-up"),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: px(0),
                                    top: px(0),
                                    width: px(PUMP_W),
                                    height: px(PUMP_H),
                                    ..default()
                                },
                                PumpHandle,
                            ));
                        });
                        pump.spawn(grid).with_children(|row| {
                            for action in Action::ALL {
                                button(row, kit, action.text(), DockButton::Act(action));
                            }
                            row.spawn(Node {
                                grid_column: GridPlacement::span(2),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|wide| {
                                button(wide, kit, tr("dock.pump"), DockButton::Pump);
                            });
                        });
                    });
                    panel.spawn((row, GantryRow)).with_children(|row| {
                        for (words, along, across) in [
                            (tr("gantry.landward"), -1, 0),
                            (tr("gantry.seaward"), 1, 0),
                            (tr("gantry.near"), 0, -1),
                            (tr("gantry.far"), 0, 1),
                        ] {
                            button(row, kit, words, DockButton::Move(along, across));
                        }
                        button(row, kit, tr("gantry.work"), DockButton::Work);
                    });
                    panel.spawn((
                        KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                        DockSaid,
                    ));
                });
        });
}

fn button(parent: &mut ChildSpawnerCommands, kit: &UiKit, text: Localized, act: DockButton) {
    parent
        .spawn((ui_kit::plaque(kit, Set::Stone, 70.0), act))
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(Set::Stone, text));
        });
}

/// Whether the aimed works may be worked: yes, or the pump's own refusal,
/// or `None` for a yard still unfinished.
type Ready = Result<(), Option<pbd_core::building::dock::Refused>>;

/// The built pump house or gantry of a finished shipyard the eye is on,
/// within reach: its site, and whether it is the gantry.
fn aimed(
    sites: &Sites,
    data: &PlannerData,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    eye: Vec3,
    look: Vec3,
) -> Option<(u64, bool, Ready)> {
    let mut best: Option<(f32, (u64, bool, Ready))> = None;
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(sites, &data.presets, id) else {
            continue;
        };
        for (part, gantry) in [(Part::PumpHouse, false), (Part::Gantry, true)] {
            let Some(piece) = yard.built(built, part) else {
                continue;
            };
            let Some(at) = super::build_mode::reference(&piece) else {
                continue;
            };
            let to = at - eye;
            if to.length() > REACH_M || to.normalize_or_zero().dot(look) < 0.85 {
                continue;
            }
            let score = to.length();
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                // The pump house works once it, the gate and the dock walls
                // stand (`dock::pump_ready`); the gantry with the whole yard.
                let ready = if gantry {
                    yard.working(built).then_some(()).ok_or(None)
                } else {
                    yard.pump_ready(built).map_err(Some)
                };
                best = Some((score, (id, gantry, ready)));
            }
        }
    }
    best.map(|(_, a)| a)
}

/// F on a finished yard's pump house or gantry lever opens the panel; on
/// an unfinished one, says why not.
#[allow(clippy::too_many_arguments)]
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut screen: ResMut<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    save: Option<Res<WorldSave>>,
    mut interact: ResMut<Interact>,
    mut panel: ResMut<DockPanel>,
    mut note: ResMut<FarmNote>,
) {
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    let Some(save) = save else {
        return;
    };
    if !on_foot {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let Some((site, gantry, working)) = aimed(&sites, &data, &builds.pieces, eye, look) else {
        return;
    };
    let name = tr(if gantry {
        "build.piece.gantry-crane"
    } else {
        "build.piece.pump-house"
    });
    interact.offer(Offer::new(Act::Work, name));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Yard) {
        return;
    }
    // The pump's own need ("Build the gate first"), or how many pieces the
    // gantry's yard still wants.
    if let Err(why) = working {
        let text = match why {
            Some(r) if r != pbd_core::building::dock::Refused::Unfinished => r.text(),
            _ => pbd_app::construction::unfinished_note(&sites, site, &builds.pieces),
        };
        note.say(time.elapsed_secs(), text);
        return;
    }
    let place = Yard::of(&sites, &data.presets, site).map(|yard| {
        let travel = Travel::of(&yard.laid.layout, yard.preset);
        dock_of(&save, site)
            .gantry_cm
            .map_or(Place::parked(travel), |cm| {
                Place::from_cm(cm, dock_of(&save, site).gantry_hook_cm, travel)
            })
    });
    *panel = DockPanel {
        site: Some(site),
        gantry,
        said: None,
        place,
        moved: false,
        lever: Default::default(),
        gauge: 0.0,
    };
    *screen = Screen::Dock;
    info!(
        "DOCK panel open on site {site}{}",
        if gantry { " (gantry)" } else { "" }
    );
}

/// A pump house button pressed: the core's rule on the dock, the record
/// written, or the refusal said.
#[allow(clippy::too_many_arguments)]
pub fn press(
    screen: Res<Screen>,
    buttons: Query<(&Interaction, &DockButton), Changed<Interaction>>,
    mut panel: ResMut<DockPanel>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    fine: Option<Res<PlanetFine>>,
    save: Option<ResMut<WorldSave>>,
    mut crane: ResMut<super::crane::Crane>,
) {
    let (Some(fine), Some(mut save)) = (fine, save) else {
        return;
    };
    if *screen != Screen::Dock {
        return;
    }
    let Some(site) = panel.site else {
        return;
    };
    for (interaction, button) in &buttons {
        if (*interaction, *button) == (Interaction::Pressed, DockButton::Work)
            && let Some(place) = panel.place
        {
            crane.asked = Some((site, place));
            continue;
        }
        let (Interaction::Pressed, DockButton::Act(action)) = (*interaction, *button) else {
            continue;
        };
        let Some(yard) = Yard::of(&sites, &data.presets, site) else {
            continue;
        };
        let basin = yard.basin();
        let refused = {
            let cells = Cells::new(&fine, &save, basin.iter().map(|&(c, _)| c));
            let materials: BTreeMap<(u32, u16), pbd_core::terrain::Material> = basin
                .iter()
                .filter_map(|&(c, l)| Some(((c, l), cells.material(c, l)?)))
                .collect();
            let read = move |c: u32, l: u16| materials.get(&(c, l)).copied();
            pbd_app::dock::act(&mut save, &yard, &builds.pieces, action, &read).err()
        };
        panel.said = refused.map(|r| r.text());
    }
}

/// The lever's times when no yard is read (a bare test app): the shipped
/// preset's.
const LEVER_S: (f32, f32) = (0.35, 0.25);

/// A hand at the pump (design 16, 17; the owner: "hold pump to squeeze the
/// pump down, let go of F for the lever to go up and press F again to push
/// it down"): while the pump house panel is open, F or the Pump plaque held
/// pushes the lever down over `lever_down_s`, and at the bottom a stroke
/// lands; held on there it does nothing more. Let go, the lever rises over
/// `lever_rise_s`. Each stroke the core allows is handed to the pump
/// ([`pbd_app::dock::DockDrives`]'s strokes) and costs a little stamina in
/// Survival; a refused one says why ("Shut the gate first", "The dock is
/// dry").
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn hand_at_pump(
    screen: Res<Screen>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    buttons: Query<(&Interaction, &DockButton)>,
    mut panel: ResMut<DockPanel>,
    (sites, data, builds): (
        Option<Res<Sites>>,
        Option<Res<PlannerData>>,
        Option<Res<pbd_app::builds::Builds>>,
    ),
    (fine, save): (Option<Res<PlanetFine>>, Option<ResMut<WorldSave>>),
    mut drives: ResMut<pbd_app::dock::DockDrives>,
) {
    let held = *screen == Screen::Dock
        && !panel.gantry
        && (keys.pressed(KeyCode::KeyF)
            || buttons
                .iter()
                .any(|(i, b)| *i == Interaction::Pressed && *b == DockButton::Pump));
    let now: std::collections::BTreeSet<u64> = panel.site.filter(|_| held).into_iter().collect();
    if drives.hands != now {
        drives.hands = now;
    }
    let Some(site) = panel.site.filter(|_| !panel.gantry) else {
        return;
    };
    let yard = match (sites.as_deref(), data.as_deref()) {
        (Some(s), Some(d)) => Yard::of(s, &d.presets, site),
        _ => None,
    };
    let (down_s, rise_s) = yard
        .as_ref()
        .map_or(LEVER_S, |y| (y.preset.lever_down_s, y.preset.lever_rise_s));
    if !panel.lever.step(held, time.delta_secs(), down_s, rise_s) {
        return;
    }
    // The lever reached the bottom: one stroke.
    let (Some(yard), Some(builds), Some(fine), Some(mut save)) = (yard, builds, fine, save) else {
        return;
    };
    let basin = yard.basin();
    let materials: BTreeMap<(u32, u16), pbd_core::terrain::Material> = {
        let cells = Cells::new(&fine, &save, basin.iter().map(|&(c, _)| c));
        basin
            .iter()
            .filter_map(|&(c, l)| Some(((c, l), cells.material(c, l)?)))
            .collect()
    };
    let read = move |c: u32, l: u16| materials.get(&(c, l)).copied();
    match pbd_app::dock::hand_stroke(&mut save, &yard, &builds.pieces, &read) {
        Ok(()) => {
            *drives.strokes.entry(site).or_insert(0) += 1;
            panel.said = None;
            let _ = save.survival_act(pbd_server::survival::Act::Burst(
                pbd_core::survival::stamina::Burst::PumpStroke,
            ));
        }
        Err(why) => panel.said = Some(why.text()),
    }
}

/// While the panel is open on the gantry: each held button drives it, by
/// the core's speeds and limits.
pub fn drive_gantry(
    screen: Res<Screen>,
    time: Res<Time>,
    buttons: Query<(&Interaction, &DockButton)>,
    mut panel: ResMut<DockPanel>,
    (sites, data): (Res<Sites>, Res<PlannerData>),
    mut places: ResMut<GantryPlaces>,
) {
    if *screen != Screen::Dock || !panel.gantry {
        return;
    }
    let (Some(site), Some(place)) = (panel.site, panel.place) else {
        return;
    };
    let mut lever = Lever::default();
    for (interaction, button) in &buttons {
        if let (Interaction::Pressed, DockButton::Move(along, across)) = (*interaction, *button) {
            lever.along += along;
            lever.across += across;
        }
    }
    if lever == Lever::default() {
        return;
    }
    let Some(yard) = Yard::of(&sites, &data.presets, site) else {
        return;
    };
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    let now = gantry::drive(place, lever, time.delta_secs(), yard.preset, travel);
    if now != place {
        panel.place = Some(now);
        panel.moved = true;
        places.0.insert(site, now);
    }
}

/// The panel's words: its title, the dock's state, the refusal; the pump
/// row or the gantry row shown. Shutting it keeps the gantry where it was
/// left, in the dock's record.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint(
    screen: Res<Screen>,
    mut panel: ResMut<DockPanel>,
    (sites, data): (Res<Sites>, Res<PlannerData>),
    fine: Option<Res<PlanetFine>>,
    save: Option<ResMut<WorldSave>>,
    mut texts: ParamSet<(
        Query<&mut KitText, With<DockTitle>>,
        Query<&mut KitText, With<DockLine>>,
        Query<&mut KitText, With<DockSaid>>,
        Query<&mut KitText, With<DockWater>>,
    )>,
    mut rows: Query<(&mut Node, Has<PumpRow>), Or<(With<PumpRow>, With<GantryRow>)>>,
    (mut since, mut needs): (Local<f32>, Local<bool>),
    time: Res<Time>,
    (drives, power): (
        Res<pbd_app::dock::DockDrives>,
        Option<Res<pbd_app::power::PowerNow>>,
    ),
) {
    let (Some(fine), Some(mut save)) = (fine, save) else {
        return;
    };
    let Some(site) = panel.site else {
        return;
    };
    if *screen != Screen::Dock {
        if panel.gantry
            && panel.moved
            && let Some(place) = panel.place
        {
            let mut body = dock_of(&save, site);
            body.gantry_cm = Some(place.to_cm());
            body.gantry_hook_cm = Some(place.hook_cm());
            if store_dock(&mut save, site, &body) {
                info!("DOCK gantry of site {site} left at {:?}", place.to_cm());
            }
        }
        *panel = DockPanel::default();
        return;
    }
    for (mut node, pump) in &mut rows {
        let show = pump != panel.gantry;
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let set = |text: &mut KitText, to: Localized| {
        if text.text != to {
            text.text = to;
        }
    };
    for mut t in &mut texts.p0() {
        set(
            &mut t,
            tr(if panel.gantry {
                "gantry.title"
            } else {
                "dock.title"
            }),
        );
    }
    // A draining pump says what works it (`early-power` design 15.6): its
    // shaft's share, or the hand.
    let draining =
        !panel.gantry && dock_of(&save, site).works == pbd_core::building::dock::Works::Drain;
    let said = panel
        .said
        .clone()
        .or_else(|| needs.then(|| tr("dock.needs_work")))
        .or_else(|| {
            power
                .as_deref()
                .filter(|_| draining)
                .map(|now| pbd_app::power::pump_line(now, site))
        });
    for mut t in &mut texts.p2() {
        set(&mut t, said.clone().unwrap_or_else(Localized::empty));
    }
    // The dock's state, read again four times a second.
    *since += time.delta_secs();
    if *since < 0.25 {
        return;
    }
    *since = 0.0;
    let Some(yard) = Yard::of(&sites, &data.presets, site) else {
        return;
    };
    let basin = yard.basin();
    let cells = Cells::new(&fine, &save, basin.iter().map(|&(c, _)| c));
    let read = |c, l| cells.material(c, l);
    let state = pbd_app::dock::state_of(&yard, &save, &read);
    *needs = !panel.gantry
        && pbd_core::building::dock::needs_work(
            dock_of(&save, site).works,
            yard.water(&read),
            yard.preset.pump_rates(),
            drives.drive(site),
        );
    for mut t in &mut texts.p1() {
        set(&mut t, state.text());
    }
    let water = if panel.gantry {
        Localized::empty()
    } else {
        let layers = pbd_app::dock::wet_layers(&yard, &read);
        panel.gauge =
            pbd_core::building::dock::gauge(layers, usize::from(yard.preset.basin_layers));
        ui_kit::tr_with("dock.water", &[("count", &layers)])
    };
    for mut t in &mut texts.p3() {
        set(&mut t, water.clone());
    }
}

/// The basin's picture at its water and the pump's handle at the lever's
/// frame (design 17).
#[allow(clippy::type_complexity)]
pub fn paint_pump(
    screen: Res<Screen>,
    panel: Res<DockPanel>,
    kit: Option<Res<UiKit>>,
    mut tanks: Query<&mut ImageNode, (With<PumpTank>, Without<PumpHandle>)>,
    mut handles: Query<&mut ImageNode, (With<PumpHandle>, Without<PumpTank>)>,
) {
    if *screen != Screen::Dock || panel.gantry {
        return;
    }
    let Some(kit) = kit else {
        return;
    };
    let tank = kit.image(&Set::Stone.key(tank_frame(panel.gauge)));
    for mut node in &mut tanks {
        if node.image != tank {
            node.image = tank.clone();
        }
    }
    let handle = kit.image(&Set::Stone.key(handle_frame(panel.lever.down)));
    for mut node in &mut handles {
        if node.image != handle {
            node.image = handle.clone();
        }
    }
}

/// A yard's drawn gantry or lamp.
#[derive(Component)]
pub struct YardView {
    site: u64,
    lamp: Option<u32>,
}

/// The gantry's moving parts: across the dock by their transforms, from
/// their rest along the beam.
#[derive(Component)]
pub struct Trolley {
    site: u64,
    rest_x: f32,
}

/// The hook's height on the gantry and the rope's length to it (design
/// 21): the hook's place over the basin's floor, under the girders.
#[derive(Component)]
pub struct HookDrop {
    site: u64,
    /// The rail's height over the basin's floor, and the hook's highest
    /// drawn place (its rest, under the trolley), on the gantry's y.
    rail_over_floor: f32,
    top_y: f32,
    /// The rope's drum on the gantry's y; the rope is one metre long.
    drum_y: Option<f32>,
}

/// The hook's y on the gantry for `hook_m` over the floor.
pub fn hook_y(hook_m: f32, rail_over_floor: f32, top_y: f32) -> f32 {
    (hook_m - rail_over_floor).min(top_y)
}

/// Load the shipyard's baked props once.
pub fn load_props(world: &mut World) {
    pbd_app::yard_props::YardProps::ensure(world);
}

use pbd_app::dock::cell_foot as foot;

/// Where a yard's gantry stands, planet-local: its foot's middle between
/// the rails, its rotation (the beam along its x from the near side to the
/// far, up its y), and the trolley's offset across the beam from the
/// middle, metres. Its feet are paired by their place along the dock
/// (`Yard::gantry_feet`), so it runs square across.
pub(super) fn gantry_pose(yard: &Yard, place: Place) -> Option<(Vec3, Quat, f32)> {
    let (f, n) = yard.gantry_feet(place)?;
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    let mid = (f + n) * 0.5;
    let up = mid.normalize();
    let beam = f - n;
    let x = (beam - up * beam.dot(up)).normalize_or_zero();
    let rotation = Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)));
    let rows = yard.preset.basin_rows as f32;
    let s = if travel.across_m > 0.0 {
        place.across_m / travel.across_m
    } else {
        0.5
    };
    // The basin's outer rows stand a row in from each rail.
    let world_s = (1.0 + s * (rows - 1.0)) / (rows + 1.0);
    let across = (world_s - 0.5) * n.distance(f);
    Some((mid, rotation, across))
}

/// Draw each near finished yard's gantry at its place and its coping
/// lamps, and move the trolleys across.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<pbd_app::yard_props::YardProps>>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    save: Option<Res<WorldSave>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut places: ResMut<GantryPlaces>,
    mut views: Query<(Entity, &YardView, &mut Transform), Without<Trolley>>,
    mut trolleys: Query<(&Trolley, Option<&HookDrop>, &mut Transform), Without<YardView>>,
    mut drops: Query<(&HookDrop, &mut Transform), (Without<YardView>, Without<Trolley>)>,
) {
    let (Some(looks), Some(save)) = (looks, save) else {
        return;
    };
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    let drawn = |p: Vec3| pbd_app::render_origin::drawn_of(frame.as_deref(), p);
    // What should stand: each near yard's gantry once built, and its lamps
    // once it works.
    let mut wanted: BTreeMap<(u64, Option<u32>), (Vec3, Quat, f32)> = BTreeMap::new();
    let mut hooks: BTreeMap<u64, f32> = BTreeMap::new();
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(&sites, &data.presets, id) else {
            continue;
        };
        let Some(origin) = foot(yard.site.body.chart.origin, 0) else {
            continue;
        };
        if origin.1.distance(eye) > SHOWN_M {
            continue;
        }
        if yard.built(&builds.pieces, Part::Gantry).is_some() {
            let travel = Travel::of(&yard.laid.layout, yard.preset);
            let place = *places.0.entry(id).or_insert_with(|| {
                dock_of(&save, id)
                    .gantry_cm
                    .map_or(Place::parked(travel), |cm| {
                        Place::from_cm(cm, dock_of(&save, id).gantry_hook_cm, travel)
                    })
            });
            hooks.insert(id, place.hook_m);
            if let Some((mid, rotation, across)) = gantry_pose(&yard, place) {
                wanted.insert((id, None), (mid, rotation, across));
            }
        }
        if yard.working(&builds.pieces) {
            for (cell, at, up) in yard.lamp_spots() {
                wanted.insert(
                    (id, Some(cell)),
                    (at, Quat::from_rotation_arc(Vec3::Y, up), 0.0),
                );
            }
        }
    }
    for (entity, view, mut transform) in &mut views {
        match wanted.remove(&(view.site, view.lamp)) {
            Some((at, rotation, across)) => {
                transform.translation = drawn(at);
                transform.rotation = rotation;
                if view.lamp.is_none() {
                    for (t, drop, mut tt) in &mut trolleys {
                        if t.site == view.site {
                            tt.translation.x = t.rest_x + across;
                            if let (Some(d), Some(&hook_m)) = (drop, hooks.get(&t.site)) {
                                tt.translation.y = hook_y(hook_m, d.rail_over_floor, d.top_y);
                            }
                        }
                    }
                }
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (drop, mut transform) in &mut drops {
        let Some(&hook_m) = hooks.get(&drop.site) else {
            continue;
        };
        if let Some(drum) = drop.drum_y {
            let y = hook_y(hook_m, drop.rail_over_floor, drop.top_y);
            transform.scale.y = (drum - y).max(0.05);
        }
    }
    for ((site, lamp), (at, rotation, across)) in wanted {
        let rail_over_floor = Yard::of(&sites, &data.presets, site).map_or(8.0, |y| {
            f32::from(y.preset.basin_layers + y.preset.coping_layers)
        });
        let mut root = commands.spawn((
            Transform::from_translation(drawn(at)).with_rotation(rotation),
            Visibility::default(),
            LitByField,
            LitLikeTerrain,
            // The lamps' glass burns at night (`vehicle-yards` 19).
            pbd_app::field_light::GlowsAtNight,
            YardView { site, lamp },
        ));
        root.with_children(|parent| {
            use pbd_core::building::cut::{COPING_LAMP, GANTRY_CRANE};
            if lamp.is_some() {
                looks.spawn_still(parent, COPING_LAMP);
                return;
            }
            looks.spawn_still(parent, GANTRY_CRANE);
            // The trolley, its rope under it, and the hook: their own
            // nodes, moved across by their transforms (the rope's length
            // is its scale: drum to hook).
            let mut trolley = looks.rest("gantry_trolley");
            trolley.translation.x += across;
            parent
                .spawn((
                    trolley,
                    Visibility::default(),
                    Trolley {
                        site,
                        rest_x: trolley.translation.x - across,
                    },
                ))
                .with_children(|t| {
                    for look in looks.under(GANTRY_CRANE, "gantry_trolley") {
                        t.spawn((
                            Mesh3d(look.mesh.clone()),
                            MeshMaterial3d(look.material.clone()),
                        ));
                    }
                    let top_y = looks.rest("gantry_hook").translation.y;
                    let drum_y = trolley.translation.y + 0.3;
                    t.spawn((
                        looks.rest("gantry_rope"),
                        Visibility::default(),
                        HookDrop {
                            site,
                            rail_over_floor,
                            top_y,
                            drum_y: Some(drum_y),
                        },
                    ))
                    .with_children(|r| {
                        for look in looks.under(GANTRY_CRANE, "gantry_rope") {
                            r.spawn((
                                Mesh3d(look.mesh.clone()),
                                MeshMaterial3d(look.material.clone()),
                            ));
                        }
                    });
                });
            let mut hook = looks.rest("gantry_hook");
            let hook_x = hook.translation.x;
            hook.translation.x += across;
            parent
                .spawn((
                    hook,
                    Visibility::default(),
                    Trolley {
                        site,
                        rest_x: hook_x,
                    },
                    HookDrop {
                        site,
                        rail_over_floor,
                        top_y: hook.translation.y,
                        drum_y: None,
                    },
                ))
                .with_children(|h| {
                    for look in looks.under(GANTRY_CRANE, "gantry_hook") {
                        h.spawn((
                            Mesh3d(look.mesh.clone()),
                            MeshMaterial3d(look.material.clone()),
                        ));
                    }
                });
        });
    }
}

/// The yard's systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<DockPanel>()
        .init_resource::<GantryPlaces>()
        .add_systems(Startup, load_props)
        .add_systems(PostStartup, spawn.after(super::slots::load_icons))
        .add_systems(
            Update,
            (
                open.in_set(pbd_app::interact::InteractSet::Offer),
                press,
                hand_at_pump,
                drive_gantry,
                paint,
                paint_pump,
                show,
            )
                .chain()
                .run_if(resource_exists::<PlannerData>)
                .run_if(resource_exists::<Sites>),
        );
}

#[cfg(test)]
mod tests {
    //! `vehicle-yards` 16.2: a hand at the pump is the pump house panel
    //! open with the use key or the Pump plaque held.
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(Screen::Playing)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<DockPanel>()
            .init_resource::<pbd_app::dock::DockDrives>()
            .add_systems(Update, hand_at_pump);
        app
    }

    fn hands(app: &App) -> Vec<u64> {
        app.world()
            .resource::<pbd_app::dock::DockDrives>()
            .hands
            .iter()
            .copied()
            .collect()
    }

    /// `vehicle-yards` 17: F held at the open pump house pushes the lever
    /// down and it stays down; let go, it rises. The pump's handle and the
    /// basin are drawn at the lever's and the water's frames.
    #[test]
    fn f_pushes_the_lever_down_and_letting_go_lets_it_rise() {
        let mut app = app();
        app.world_mut().resource_mut::<DockPanel>().site = Some(7);
        *app.world_mut().resource_mut::<Screen>() = Screen::Dock;
        let step = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(50));
            app.update();
        };
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        for _ in 0..40 {
            step(&mut app);
        }
        let lever = app.world().resource::<DockPanel>().lever;
        assert_eq!(lever.down, 1.0, "down and held there");
        assert!(!lever.armed, "no second stroke while held");
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyF);
        for _ in 0..10 {
            step(&mut app);
        }
        let lever = app.world().resource::<DockPanel>().lever;
        assert_eq!(lever.down, 0.0, "risen");
        assert!(lever.armed);
        // The handle's frame follows the lever, the basin's its water.
        assert_eq!(handle_frame(0.0), "pump-handle-up");
        assert_eq!(handle_frame(0.5), "pump-handle-mid");
        assert_eq!(handle_frame(1.0), "pump-handle-down");
        assert_eq!(tank_frame(0.0), "pump-tank-0");
        assert_eq!(tank_frame(6.0 / 7.0), "pump-tank-6");
        assert_eq!(tank_frame(1.0), "pump-tank-7");
        assert_eq!(tank_frame(2.0), "pump-tank-7");
    }

    /// Every picture the pump panel names is in `slices.json`, at the size
    /// the panel lays it at, and in the stone kit's list, so it loads (the
    /// first gauge named pieces the kit never loaded and the game panicked
    /// at startup).
    #[test]
    fn every_pump_picture_is_in_the_kit() {
        let slices = pbd_app::ui_kit::Slices::load();
        let all = std::iter::once(PUMP_BODY)
            .chain(PUMP_HANDLE)
            .chain(PUMP_TANK);
        for name in all {
            assert!(ui_kit::STONE.contains(&name), "{name} not in STONE");
            let p = slices.piece(&Set::Stone.key(name));
            let w = if name.starts_with("pump-tank") {
                TANK_W
            } else {
                PUMP_W
            };
            assert_eq!((p.w as f32, p.h as f32), (w, PUMP_H), "{name}");
        }
    }
    #[test]
    fn the_use_key_held_at_the_open_pump_house_works_the_pump() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()

            .press(KeyCode::KeyF);
        app.update();
        assert!(hands(&app).is_empty(), "no panel open");
        app.world_mut().resource_mut::<DockPanel>().site = Some(7);
        *app.world_mut().resource_mut::<Screen>() = Screen::Dock;
        app.update();
        assert_eq!(hands(&app), vec![7]);
        assert!(
            app.world()
                .resource::<pbd_app::dock::DockDrives>()
                .drive(7)
                .hand
        );
        // On the gantry's lever it is not the pump.
        app.world_mut().resource_mut::<DockPanel>().gantry = true;
        app.update();
        assert!(hands(&app).is_empty());
        app.world_mut().resource_mut::<DockPanel>().gantry = false;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyF);
        app.update();
        assert!(hands(&app).is_empty(), "let go");
        // The Pump plaque held does the same.
        app.world_mut()
            .spawn((Interaction::Pressed, DockButton::Pump));
        app.update();
        assert_eq!(hands(&app), vec![7]);
    }
}
