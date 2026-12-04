//! The ship builder at a finished shipyard's office (`vehicle-yards` 11.1,
//! task 5.6): F on the office opens it. A design from a preset or empty,
//! one layer of hex cells at a time (click to lay the chosen block, again
//! to clear it), the palette of blocks with the pack's count of each, the
//! core's checks in words, and Lay down, which takes the blocks and writes
//! the ship's record (`pbd_app::ships::lay_down`). The design in hand lives
//! while the game runs, by yard.

use super::farm::FarmNote;
use super::menu::{self, Panel, Screen};
use super::slots::ItemIcons;
use bevy::prelude::*;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::dock::{Reader as Cells, Yard};
use pbd_app::hotbar::Hotbar;
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetFine, PlanetRenderFrame};
use pbd_app::saves::WorldSave;
use pbd_app::ships::{HexShip, Ships};
use pbd_app::ui_kit::{self, KitText, Localized, Set, UiKit, tr, tr_with};
use pbd_core::building::shipyard::Part;
use pbd_core::inventory::Item;
use pbd_core::vehicle::hex_ship::checks::{Verdict, check};
use pbd_core::vehicle::hex_ship::hydro::solve;
use pbd_core::vehicle::hex_ship::lay::check_text;
use pbd_core::vehicle::hex_ship::{Block, ShipCell, ShipDesign};
use std::collections::BTreeMap;

/// How near the eye the office is worked from, metres.
const REACH_M: f32 = 5.0;
/// The grid's columns and rows: the presets' five offset rows of twelve.
const COLUMNS: i32 = 13;
const ROWS: i32 = 5;
/// The checks shown, failing first.
const CHECK_LINES: usize = 6;
/// A grid cell's and a palette well's size, pixels.
const CELL_PX: f32 = 26.0;

/// The design in hand at one yard: the preset it came from, if any, and
/// its cells.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub preset: Option<usize>,
    pub design: ShipDesign,
}

/// What the panel is open on, and every yard's draft.
#[derive(Resource, Default, Debug)]
pub struct BuilderPanel {
    pub site: Option<u64>,
    pub drafts: BTreeMap<u64, Draft>,
    pub layer: i32,
    pub block: Option<Block>,
    pub said: Option<Localized>,
}

impl BuilderPanel {
    fn draft(&mut self) -> Option<&mut Draft> {
        let site = self.site?;
        Some(self.drafts.entry(site).or_default())
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuilderButton {
    /// The previous or next design (-1, 1).
    Design(i8),
    /// The layer down or up (-1, 1).
    Layer(i8),
    /// A cell of the shown layer, by its column and row.
    Cell(i32, i32),
    Pick(Block),
    Lay,
}

#[derive(Component)]
pub struct DesignName;
#[derive(Component)]
pub struct LayerName;
#[derive(Component)]
pub struct CellIcon(i32, i32);
#[derive(Component)]
pub struct PickCount(Block);
#[derive(Component)]
pub struct CheckLine(usize);
#[derive(Component)]
pub struct BuilderSaid;

/// The cell a grid button stands for on `layer`: row 2 is axial row 0, and
/// an odd row sits half a cell toward the bow, as the presets' rows do.
pub fn cell_at(col: i32, row: i32, layer: i32) -> ShipCell {
    let rr = row - 2;
    ShipCell::new(col - (rr - (rr & 1)) / 2, rr, layer)
}

/// Build the panel, hidden. `PostStartup`.
pub fn spawn(mut commands: Commands, kit: Res<UiKit>) {
    let kit = &*kit;
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::ShipBuilder)))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    Node {
                        padding: UiRect::all(px(12)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        max_width: px(560),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    menu::lintel(panel, kit, tr("ship.builder.title"));
                    let row = Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    };
                    panel.spawn(row.clone()).with_children(|r| {
                        button(r, kit, tr("ship.builder.prev"), BuilderButton::Design(-1));
                        r.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            DesignName,
                        ));
                        button(r, kit, tr("ship.builder.next"), BuilderButton::Design(1));
                    });
                    panel.spawn(row.clone()).with_children(|r| {
                        button(r, kit, tr("ship.builder.down"), BuilderButton::Layer(-1));
                        r.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            LayerName,
                        ));
                        button(r, kit, tr("ship.builder.up"), BuilderButton::Layer(1));
                    });
                    // The grid, its odd rows half a cell along.
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        })
                        .with_children(|grid| {
                            for row in 0..ROWS {
                                grid.spawn(Node {
                                    column_gap: px(1),
                                    margin: UiRect::left(px(if row % 2 == 1 {
                                        CELL_PX * 0.5
                                    } else {
                                        0.0
                                    })),
                                    ..default()
                                })
                                .with_children(|r| {
                                    for col in 0..COLUMNS {
                                        r.spawn((
                                            Button,
                                            kit.nine(Set::Stone, "slot-idle"),
                                            Node {
                                                width: px(CELL_PX),
                                                height: px(CELL_PX),
                                                padding: UiRect::all(px(3)),
                                                ..default()
                                            },
                                            BuilderButton::Cell(col, row),
                                        ))
                                        .with_children(
                                            |c| {
                                                c.spawn((
                                                    ImageNode::default(),
                                                    Node {
                                                        width: percent(100.0),
                                                        height: percent(100.0),
                                                        ..default()
                                                    },
                                                    Visibility::Hidden,
                                                    CellIcon(col, row),
                                                ));
                                            },
                                        );
                                    }
                                });
                            }
                        });
                    // The palette: every block, with the pack's count.
                    panel
                        .spawn(Node {
                            column_gap: px(2),
                            row_gap: px(2),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|p| {
                            for block in Block::ALL {
                                p.spawn((
                                    Button,
                                    kit.nine(Set::Stone, "slot-idle"),
                                    Node {
                                        width: px(CELL_PX + 8.0),
                                        height: px(CELL_PX + 8.0),
                                        padding: UiRect::all(px(3)),
                                        ..default()
                                    },
                                    BuilderButton::Pick(block),
                                ))
                                .with_children(|c| {
                                    c.spawn((
                                        ImageNode::default(),
                                        Node {
                                            width: percent(100.0),
                                            height: percent(100.0),
                                            ..default()
                                        },
                                        CellIcon(-1, block as i32),
                                    ));
                                    c.spawn((
                                        KitText::new(Localized::empty(), ui_kit::TEXT)
                                            .shadow(ui_kit::INK),
                                        Node {
                                            position_type: PositionType::Absolute,
                                            right: px(1),
                                            bottom: px(0),
                                            ..default()
                                        },
                                        PickCount(block),
                                    ));
                                });
                            }
                        });
                    for i in 0..CHECK_LINES {
                        panel.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            CheckLine(i),
                        ));
                    }
                    panel.spawn(row).with_children(|r| {
                        button(r, kit, tr("ship.builder.lay"), BuilderButton::Lay);
                        r.spawn((
                            KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
                            BuilderSaid,
                        ));
                    });
                });
        });
}

fn button(parent: &mut ChildSpawnerCommands, kit: &UiKit, text: Localized, act: BuilderButton) {
    parent
        .spawn((ui_kit::plaque(kit, Set::Stone, 60.0), act))
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(Set::Stone, text));
        });
}

/// The built office of a shipyard the eye is on, within reach: its site,
/// and whether the yard works.
fn aimed(
    sites: &Sites,
    data: &PlannerData,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    eye: Vec3,
    look: Vec3,
) -> Option<(u64, bool)> {
    let mut best: Option<(f32, (u64, bool))> = None;
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(sites, &data.presets, id) else {
            continue;
        };
        let Some(piece) = yard.built(built, Part::Office) else {
            continue;
        };
        let Some(at) = super::build_mode::reference(&piece) else {
            continue;
        };
        let to = at - eye;
        if to.length() > REACH_M || to.normalize_or_zero().dot(look) < 0.8 {
            continue;
        }
        if best.as_ref().is_none_or(|(s, _)| to.length() < *s) {
            best = Some((to.length(), (id, yard.working(built))));
        }
    }
    best.map(|(_, a)| a)
}

/// F on a finished yard's office opens the builder; on an unfinished one,
/// says why not.
#[allow(clippy::too_many_arguments)]
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut screen: ResMut<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    mut interact: ResMut<Interact>,
    mut panel: ResMut<BuilderPanel>,
    mut note: ResMut<FarmNote>,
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
    let Some((site, working)) = aimed(&sites, &data, &builds.pieces, eye, look) else {
        return;
    };
    interact.offer(Offer::new(Act::Work, tr("build.piece.yard-office")));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Yard) {
        return;
    }
    if !working {
        note.say(
            time.elapsed_secs(),
            pbd_app::construction::unfinished_note(&sites, site, &builds.pieces),
        );
        return;
    }
    panel.site = Some(site);
    panel.said = None;
    let layer = panel
        .draft()
        .and_then(|d| d.design.layers())
        .map_or(0, |l| l.0);
    panel.layer = layer;
    *screen = Screen::ShipBuilder;
    info!("SHIP builder open on site {site}");
}

/// A button pressed: the design changed, or laid down.
#[allow(clippy::too_many_arguments)]
pub fn press(
    screen: Res<Screen>,
    buttons: Query<(&Interaction, &BuilderButton), Changed<Interaction>>,
    mut panel: ResMut<BuilderPanel>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    fine: Option<Res<PlanetFine>>,
    mut save: Option<ResMut<WorldSave>>,
    mut hotbar: ResMut<Hotbar>,
    mut ships: ResMut<Ships>,
    afloat: Query<&HexShip>,
) {
    if *screen != Screen::ShipBuilder {
        return;
    }
    let Some(site) = panel.site else {
        return;
    };
    let presets = ships.config.presets.len();
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        panel.said = None;
        match *button {
            BuilderButton::Design(step) => {
                // Empty, then each preset, round again.
                let at = panel.draft().map_or(0, |d| d.preset.map_or(0, |p| p + 1));
                let next = (at as i32 + i32::from(step)).rem_euclid(presets as i32 + 1) as usize;
                let preset = next.checked_sub(1);
                let design = preset
                    .and_then(|p| ships.config.preset(&ships.config.presets[p].id))
                    .unwrap_or_default();
                let layer = design.layers().map_or(0, |l| l.0);
                if let Some(d) = panel.draft() {
                    *d = Draft { preset, design };
                }
                panel.layer = layer;
            }
            BuilderButton::Layer(step) => {
                panel.layer = (panel.layer + i32::from(step)).clamp(-1, 24);
            }
            BuilderButton::Pick(block) => {
                panel.block = (panel.block != Some(block)).then_some(block);
            }
            BuilderButton::Cell(col, row) => {
                let cell = cell_at(col, row, panel.layer);
                let block = panel.block;
                if let Some(d) = panel.draft() {
                    match (d.design.at(cell), block) {
                        (Some(was), Some(b)) if was != b => {
                            d.design.cells.insert(cell, b);
                        }
                        (Some(_), _) => {
                            d.design.cells.remove(&cell);
                        }
                        (None, Some(b)) => {
                            d.design.cells.insert(cell, b);
                        }
                        (None, None) => {}
                    }
                }
            }
            BuilderButton::Lay => {
                let (Some(fine), Some(save)) = (fine.as_deref(), save.as_deref_mut()) else {
                    continue;
                };
                let Some(yard) = Yard::of(&sites, &data.presets, site) else {
                    continue;
                };
                let dry = {
                    let basin = yard.basin();
                    let cells = Cells::new(fine, save, basin.iter().map(|&(c, _)| c));
                    pbd_app::dock::state_of(&yard, save, &|c, l| cells.material(c, l))
                        == pbd_core::building::dock::State::Dry
                };
                let design = panel.draft().map(|d| d.design.clone()).unwrap_or_default();
                let existing: Vec<_> = afloat.iter().map(|s| s.record(&ships.config)).collect();
                match pbd_app::ships::lay_down(
                    save,
                    &mut ships,
                    &existing,
                    &yard,
                    &builds.pieces,
                    dry,
                    &design,
                    &hotbar.0,
                ) {
                    Ok(laid) => {
                        info!("SHIP {} laid down at site {site}", laid.id);
                        hotbar.0 = laid.carried;
                        ships.laid.push(laid.record);
                        panel.said = Some(tr("ship.builder.laid"));
                    }
                    Err(why) => panel.said = Some(why.text()),
                }
            }
        }
    }
}

/// The panel's words and icons from the draft and the pack.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint(
    screen: Res<Screen>,
    mut panel: ResMut<BuilderPanel>,
    hotbar: Res<Hotbar>,
    ships: Res<Ships>,
    icons: Option<Res<ItemIcons>>,
    mut texts: ParamSet<(
        Query<&mut KitText, With<DesignName>>,
        Query<&mut KitText, With<LayerName>>,
        Query<(&mut KitText, &CheckLine)>,
        Query<&mut KitText, With<BuilderSaid>>,
        Query<(&mut KitText, &PickCount)>,
    )>,
    mut cells: Query<(&CellIcon, &mut ImageNode, &mut Visibility)>,
    mut wells: Query<(&BuilderButton, &mut BackgroundColor)>,
) {
    if *screen != Screen::ShipBuilder {
        if *screen == Screen::Playing {
            panel.site = None;
        }
        return;
    }
    let Some(icons) = icons else {
        return;
    };
    let layer = panel.layer;
    let picked = panel.block;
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
        Some(p) => tr(&format!("ship.preset.{}", ships.config.presets[p].id)),
        None => tr("ship.builder.blank"),
    };
    for mut t in &mut texts.p0() {
        set(&mut t, name.clone());
    }
    for mut t in &mut texts.p1() {
        set(&mut t, tr_with("ship.builder.layer", &[("layer", &layer)]));
    }
    // The checks, failing first, then the warnings, then the rest.
    let lines: Vec<Localized> = if draft.design.is_empty() {
        Vec::new()
    } else {
        let mut results = check(
            &ships.config,
            &draft.design,
            &solve(&ships.config, &draft.design),
        )
        .results;
        results.sort_by_key(|(v, _)| match v {
            Verdict::No => 0,
            Verdict::Warn => 1,
            Verdict::Ok => 2,
        });
        results.iter().map(|(_, c)| check_text(c)).collect()
    };
    for (mut t, line) in &mut texts.p2() {
        set(
            &mut t,
            lines.get(line.0).cloned().unwrap_or_else(Localized::empty),
        );
    }
    for mut t in &mut texts.p3() {
        set(&mut t, said.clone().unwrap_or_else(Localized::empty));
    }
    for (mut t, pick) in &mut texts.p4() {
        let n = hotbar.0.count(Item::Good(pick.0.good()));
        set(&mut t, tr_with("ship.builder.have", &[("count", &n)]));
    }
    let icon = |b: Block| {
        icons
            .goods
            .get(b.good().index())
            .cloned()
            .unwrap_or_default()
    };
    for (at, mut image, mut shown) in &mut cells {
        let block = if at.0 < 0 {
            Block::ALL.get(at.1 as usize).copied()
        } else {
            draft.design.at(cell_at(at.0, at.1, layer))
        };
        match block {
            Some(b) => {
                if image.image != icon(b) {
                    image.image = icon(b);
                }
                *shown = Visibility::Inherited;
            }
            None => *shown = Visibility::Hidden,
        }
    }
    for (button, mut colour) in &mut wells {
        if let BuilderButton::Pick(b) = button {
            let lit = picked == Some(*b);
            let want = if lit {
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

/// The builder's systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<BuilderPanel>()
        .add_systems(PostStartup, spawn.after(super::slots::load_icons))
        .add_systems(
            Update,
            (
                open.in_set(pbd_app::interact::InteractSet::Offer),
                press,
                paint,
            )
                .chain()
                .run_if(resource_exists::<PlannerData>)
                .run_if(resource_exists::<Sites>),
        );
}
