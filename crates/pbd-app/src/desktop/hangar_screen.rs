//! A finished hangar's bench (`vehicle-yards` design 15, tasks 8.4 and
//! 8.5). F on the bench opens its parts panel: the generic station panel of
//! the `hangar-bench` station, its queue kept at the bench piece's cell.
//! Its Assemble plaque opens the assembly screen: the plane grid (13 by 11
//! cells of 1 m, nose to the right), a design from a preset or empty, the
//! palette of parts with the pack's count of each, the core's checks in
//! words, and Roll out, which takes the parts and writes the aircraft's
//! record (`pbd_app::hangar_bench::roll_out`). The design in hand lives
//! while the game runs, by hangar.

use super::farm::{FarmNote, StationAt};
use super::menu::{self, Panel, Screen};
use super::slots::ItemIcons;
use bevy::prelude::*;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::hangar_bench::{Bench, benches, roll_out};
use pbd_app::hotbar::Hotbar;
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::PlanetRenderFrame;
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitText, Localized, Set, UiKit, tr, tr_with};
use pbd_core::inventory::Item;
use pbd_core::vehicle::aircraft::plane::check;
use pbd_core::vehicle::aircraft::roll::check_text;
use pbd_core::vehicle::aircraft::{AircraftConfig, PlaneDesign, PlanePart, Verdict};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How near the eye the bench is worked from, metres.
const REACH_M: f32 = 5.0;
/// The checks shown, failing first.
const CHECK_LINES: usize = 6;
/// A grid cell's and a palette well's size, pixels.
const CELL_PX: f32 = 22.0;

/// The design in hand at one hangar: the preset it came from, if any.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub preset: Option<usize>,
    pub design: PlaneDesign,
}

/// The bench whose panels are open, every hangar's draft, the part chosen
/// and the last word said.
#[derive(Resource)]
pub struct HangarPanel {
    pub config: Arc<AircraftConfig>,
    pub bench: Option<Bench>,
    pub drafts: BTreeMap<u64, Draft>,
    pub part: Option<PlanePart>,
    pub said: Option<Localized>,
    /// F pressed on a finished bench this frame: the parts panel opens
    /// once the frame's other F readers are done ([`finish_open`]).
    pub opening: bool,
}

impl Default for HangarPanel {
    fn default() -> Self {
        Self {
            config: Arc::new(AircraftConfig::shipped().expect("aircraft.ron is valid")),
            bench: None,
            drafts: BTreeMap::new(),
            part: None,
            said: None,
            opening: false,
        }
    }
}

impl HangarPanel {
    fn draft(&mut self) -> Option<&mut Draft> {
        let site = self.bench.as_ref()?.site;
        Some(self.drafts.entry(site).or_default())
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum HangarButton {
    /// From the parts panel to the assembly screen, and back.
    Assemble,
    Parts,
    /// The previous or next design (-1, 1).
    Design(i8),
    /// A grid cell, by its column and row.
    Cell(i32, i32),
    Pick(PlanePart),
    Roll,
}

#[derive(Component)]
pub struct DesignName;
#[derive(Component)]
pub struct CellIcon(i32, i32);
#[derive(Component)]
pub struct PickCount(PlanePart);
#[derive(Component)]
pub struct CheckLine(usize);
#[derive(Component)]
pub struct HangarSaid;

fn button(parent: &mut ChildSpawnerCommands, kit: &UiKit, text: Localized, act: HangarButton) {
    parent
        .spawn((ui_kit::plaque(kit, Set::Stone, 60.0), act))
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(Set::Stone, text));
        });
}

/// The parts panel's Assemble plaque (`craft::spawn_station_bench`).
pub fn spawn_assemble_button(panel: &mut ChildSpawnerCommands, kit: &UiKit) {
    panel
        .spawn(Node {
            margin: UiRect::top(px(4)),
            ..default()
        })
        .with_children(|r| button(r, kit, tr("craft.assemble"), HangarButton::Assemble));
}

fn icon_well(
    parent: &mut ChildSpawnerCommands,
    kit: &UiKit,
    size: f32,
    act: HangarButton,
    icon: CellIcon,
    count: Option<PlanePart>,
) {
    parent
        .spawn((
            Button,
            kit.nine(Set::Stone, "slot-idle"),
            Node {
                width: px(size),
                height: px(size),
                padding: UiRect::all(px(2)),
                ..default()
            },
            act,
        ))
        .with_children(|c| {
            c.spawn((
                ImageNode::default(),
                Node {
                    width: percent(100.0),
                    height: percent(100.0),
                    ..default()
                },
                Visibility::Hidden,
                icon,
            ));
            if let Some(part) = count {
                c.spawn((
                    KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(1),
                        bottom: px(0),
                        ..default()
                    },
                    PickCount(part),
                ));
            }
        });
}

/// Build the assembly screen, hidden. `PostStartup`.
pub fn spawn(mut commands: Commands, kit: Res<UiKit>, panel: Res<HangarPanel>) {
    let kit = &*kit;
    let (cols, rows) = (panel.config.plane.cols, panel.config.plane.rows);
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::Hangar)))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    Node {
                        padding: UiRect::all(px(12)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(5),
                        max_width: px(560),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    menu::lintel(panel, kit, tr("aircraft.builder.title"));
                    let row = Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    };
                    panel.spawn(row.clone()).with_children(|r| {
                        button(r, kit, tr("aircraft.builder.parts"), HangarButton::Parts);
                        button(
                            r,
                            kit,
                            tr("aircraft.builder.prev"),
                            HangarButton::Design(-1),
                        );
                        r.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            DesignName,
                        ));
                        button(r, kit, tr("aircraft.builder.next"), HangarButton::Design(1));
                    });
                    // The grid, nose to the right.
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        })
                        .with_children(|grid| {
                            for y in 0..rows {
                                grid.spawn(Node {
                                    column_gap: px(1),
                                    ..default()
                                })
                                .with_children(|r| {
                                    for x in 0..cols {
                                        icon_well(
                                            r,
                                            kit,
                                            CELL_PX,
                                            HangarButton::Cell(x, y),
                                            CellIcon(x, y),
                                            None,
                                        );
                                    }
                                });
                            }
                        });
                    // The palette: every part, with the pack's count.
                    panel
                        .spawn(Node {
                            column_gap: px(2),
                            row_gap: px(2),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|p| {
                            for (i, part) in PlanePart::ALL.into_iter().enumerate() {
                                icon_well(
                                    p,
                                    kit,
                                    CELL_PX + 10.0,
                                    HangarButton::Pick(part),
                                    CellIcon(-1, i as i32),
                                    Some(part),
                                );
                            }
                        });
                    for i in 0..CHECK_LINES {
                        panel.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            CheckLine(i),
                        ));
                    }
                    panel.spawn(row).with_children(|r| {
                        button(r, kit, tr("aircraft.builder.roll"), HangarButton::Roll);
                        r.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            HangarSaid,
                        ));
                    });
                });
        });
}

/// The bench the eye is on, within reach.
fn aimed(benches: &[Bench], eye: Vec3, look: Vec3) -> Option<Bench> {
    let mut best: Option<(f32, &Bench)> = None;
    for bench in benches {
        let Some((up, foot)) = pbd_app::dock::cell_foot(bench.cell, bench.floor) else {
            continue;
        };
        let to = foot + up * 1.0 - eye;
        if to.length() > REACH_M || to.normalize_or_zero().dot(look) < 0.8 {
            continue;
        }
        if best.is_none_or(|(d, _)| to.length() < d) {
            best = Some((to.length(), bench));
        }
    }
    best.map(|(_, b)| b.clone())
}

/// F on a finished hangar's bench opens its parts panel; on an unfinished
/// one, says why not.
#[allow(clippy::too_many_arguments)]
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    (mut interact, mut panel, mut note): (ResMut<Interact>, ResMut<HangarPanel>, ResMut<FarmNote>),
) {
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    if !on_foot {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let all = benches(&sites, &data.presets, &builds.pieces);
    let Some(bench) = aimed(&all, eye, look) else {
        return;
    };
    interact.offer(Offer::new(Act::Work, tr("build.piece.hangar-bench")));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Yard) {
        return;
    }
    if !bench.working {
        note.say(
            time.elapsed_secs(),
            pbd_app::construction::unfinished_note(&sites, bench.site, &builds.pieces),
        );
        return;
    }
    info!("HANGAR bench open at site {}", bench.site);
    panel.bench = Some(bench);
    panel.said = None;
    panel.opening = true;
}

/// The parts panel opened, after the station panels' own F (which shuts
/// an open one) has read the frame.
pub fn finish_open(
    mut screen: ResMut<Screen>,
    mut panel: ResMut<HangarPanel>,
    mut station_at: ResMut<StationAt>,
) {
    if !std::mem::take(&mut panel.opening) {
        return;
    }
    let Some(bench) = panel.bench.as_ref() else {
        return;
    };
    station_at.0 = Some(bench.station());
    *screen = Screen::Forge;
}

/// A button pressed: between the panels, the design changed, or rolled out.
pub fn press(
    mut screen: ResMut<Screen>,
    buttons: Query<(&Interaction, &HangarButton), Changed<Interaction>>,
    mut panel: ResMut<HangarPanel>,
    mut save: Option<ResMut<WorldSave>>,
    mut hotbar: ResMut<Hotbar>,
) {
    if !matches!(*screen, Screen::Hangar | Screen::Forge) {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let Some(bench) = panel.bench.clone() else {
            continue;
        };
        panel.said = None;
        let config = panel.config.clone();
        match *button {
            HangarButton::Assemble => *screen = Screen::Hangar,
            HangarButton::Parts => *screen = Screen::Forge,
            HangarButton::Design(step) => {
                let presets = config.plane.presets.len() as i32;
                let at = panel.draft().map_or(0, |d| d.preset.map_or(0, |p| p + 1));
                let next = (at as i32 + i32::from(step)).rem_euclid(presets + 1) as usize;
                let preset = next.checked_sub(1);
                let design = preset
                    .and_then(|p| config.plane_preset(&config.plane.presets[p].id))
                    .unwrap_or_default();
                if let Some(d) = panel.draft() {
                    *d = Draft { preset, design };
                }
            }
            HangarButton::Pick(part) => {
                panel.part = (panel.part != Some(part)).then_some(part);
            }
            HangarButton::Cell(x, y) => {
                let part = panel.part;
                if let Some(d) = panel.draft() {
                    d.preset = None;
                    match (d.design.at(x, y), part) {
                        (Some(was), Some(p)) if was != p => {
                            d.design.cells.insert((x, y), p);
                        }
                        (Some(_), _) => {
                            d.design.cells.remove(&(x, y));
                        }
                        (None, Some(p)) => {
                            d.design.cells.insert((x, y), p);
                        }
                        (None, None) => {}
                    }
                }
            }
            HangarButton::Roll => {
                let Some(save) = save.as_deref_mut() else {
                    continue;
                };
                let (design, livery) = match panel.draft() {
                    Some(d) => (
                        d.design.clone(),
                        d.preset
                            .map(|p| config.plane_livery(&config.plane.presets[p].id))
                            .unwrap_or_default(),
                    ),
                    None => continue,
                };
                match roll_out(save, &config, &bench, &design, livery, &hotbar.0) {
                    Ok(out) => {
                        info!(
                            "AIRCRAFT {} rolled out at site {}",
                            out.record.id, bench.site
                        );
                        hotbar.0 = out.carried;
                        panel.said = Some(tr("aircraft.builder.rolled"));
                    }
                    Err(why) => panel.said = Some(why.text()),
                }
            }
        }
    }
}

/// The screen's words and icons from the draft and the pack.
#[allow(clippy::type_complexity)]
pub fn paint(
    screen: Res<Screen>,
    mut panel: ResMut<HangarPanel>,
    hotbar: Res<Hotbar>,
    icons: Option<Res<ItemIcons>>,
    mut texts: ParamSet<(
        Query<&mut KitText, With<DesignName>>,
        Query<(&mut KitText, &CheckLine)>,
        Query<&mut KitText, With<HangarSaid>>,
        Query<(&mut KitText, &PickCount)>,
    )>,
    mut cells: Query<(&CellIcon, &mut ImageNode, &mut Visibility)>,
    mut wells: Query<(&HangarButton, &mut BackgroundColor)>,
) {
    if *screen != Screen::Hangar {
        if *screen == Screen::Playing {
            panel.bench = None;
        }
        return;
    }
    let Some(icons) = icons else {
        return;
    };
    let config = panel.config.clone();
    let picked = panel.part;
    let said = panel.said.clone();
    let Some(draft) = panel.draft().cloned() else {
        return;
    };
    let set = |text: &mut KitText, to: Localized| {
        if text.text != to {
            text.text = to;
        }
    };
    let name = match draft.preset {
        Some(p) => tr(&format!("aircraft.preset.{}", config.plane.presets[p].id)),
        None => tr("aircraft.builder.blank"),
    };
    for mut t in &mut texts.p0() {
        set(&mut t, name.clone());
    }
    let lines: Vec<Localized> = if draft.design.is_empty() {
        Vec::new()
    } else {
        let mut results = check(&config, &draft.design).results;
        results.sort_by_key(|(v, _)| match v {
            Verdict::No => 0,
            Verdict::Warn => 1,
            Verdict::Ok => 2,
        });
        results.iter().map(|(_, c)| check_text(c)).collect()
    };
    for (mut t, line) in &mut texts.p1() {
        set(
            &mut t,
            lines.get(line.0).cloned().unwrap_or_else(Localized::empty),
        );
    }
    for mut t in &mut texts.p2() {
        set(&mut t, said.clone().unwrap_or_else(Localized::empty));
    }
    for (mut t, pick) in &mut texts.p3() {
        let n = hotbar.0.count(Item::Good(pick.0.good()));
        set(&mut t, tr_with("aircraft.builder.have", &[("count", &n)]));
    }
    let icon = |p: PlanePart| {
        icons
            .goods
            .get(p.good().index())
            .cloned()
            .unwrap_or_default()
    };
    for (at, mut image, mut shown) in &mut cells {
        let part = if at.0 < 0 {
            PlanePart::ALL.get(at.1 as usize).copied()
        } else {
            draft.design.at(at.0, at.1)
        };
        match part {
            Some(p) => {
                if image.image != icon(p) {
                    image.image = icon(p);
                }
                *shown = Visibility::Inherited;
            }
            None => *shown = Visibility::Hidden,
        }
    }
    for (button, mut colour) in &mut wells {
        if let HangarButton::Pick(p) = button {
            let want = if picked == Some(*p) {
                Color::srgba(1.0, 0.85, 0.4, 0.35)
            } else {
                Color::NONE
            };
            if colour.0 != want {
                colour.0 = want;
            }
        }
    }
}

/// The bench's systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<HangarPanel>()
        .add_systems(PostStartup, spawn.after(super::slots::load_icons))
        .add_systems(
            Update,
            (
                open.in_set(pbd_app::interact::InteractSet::Offer),
                finish_open.after(super::farm::use_key),
                press,
                paint,
            )
                .chain()
                .run_if(resource_exists::<PlannerData>)
                .run_if(resource_exists::<Sites>),
        );
}

#[cfg(test)]
mod tests;
