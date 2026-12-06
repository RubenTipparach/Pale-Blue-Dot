//! The ship builder at a finished shipyard's office (`vehicle-yards` 11.1,
//! task 5.6): F on the office opens it. A design from a preset or empty,
//! one layer of hex cells at a time (click to lay the chosen block, again
//! to clear it), the palette of blocks with the pack's count of each, the
//! core's checks in words, the design picked from a drop-down of the
//! presets (`debug-mode` design 7), and Lay down, which sets the design out in
//! the dock as a ship to hammer together layer by layer
//! (`pbd_app::ships::set_out`). The design in hand lives
//! while the game runs, by yard.

use super::farm::FarmNote;
use super::menu::{self, Panel, Screen};
use super::ship_preview::{PREVIEW_PX, PreviewView, ShipPreview};
use super::slots::ItemIcons;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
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
/// A hex well's size, native pixels (`slot-hex-*`, drawn at its own size),
/// and the grid's spacing: 24 across, 21 down, odd rows 12 along, so the
/// wells tessellate as the cells do.
const HEX_W: f32 = 24.0;
const HEX_H: f32 = 28.0;
const HEX_DOWN: f32 = 21.0;
/// Where a block's 16 px icon sits in a hex well.
const HEX_ICON: (f32, f32) = (4.0, 6.0);
/// The grid's size, native pixels.
const GRID_W: f32 = COLUMNS as f32 * HEX_W + HEX_W * 0.5;
const GRID_H: f32 = (ROWS - 1) as f32 * HEX_DOWN + HEX_H;
/// A palette well (`slot-*`, drawn at its own size) and how many to a row.
const SLOT_PX: f32 = 24.0;
const PALETTE_ROW: usize = 12;
/// The site a draft opened without a yard is kept under (`--menu
/// ship-builder`, for a still): Lay finds no yard there and does nothing.
const NO_YARD: u64 = u64::MAX;
/// The design drop-down: its plaques' width, the rows shown before it
/// scrolls, and a row's pitch (a 22 px plaque and a 2 px gap).
const DROP_W: f32 = 120.0;
const DROP_ROWS: usize = 6;
const DROP_PITCH: f32 = 24.0;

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
    /// The grid cell under the cursor, by column and row.
    pub hover: Option<(i32, i32)>,
    /// The design drop-down.
    pub drop: ui_kit::DropList,
}

impl BuilderPanel {
    fn draft(&mut self) -> Option<&mut Draft> {
        let site = self.site?;
        Some(self.drafts.entry(site).or_default())
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuilderButton {
    /// The design drop-down's button.
    Drop,
    /// An entry of the design list, by `designs` index.
    Entry(usize),
    /// The layer down or up (-1, 1).
    Layer(i8),
    Pick(Block),
    Lay,
}

#[derive(Component)]
pub struct DesignName;
#[derive(Component)]
pub struct LayerName;
/// The design list under the drop-down's button, and how many entries it
/// was built with.
#[derive(Component)]
pub struct DropBox(usize);
#[derive(Component)]
pub struct CellIcon(i32, i32);
/// A hex well of the grid, by column and row.
#[derive(Component)]
pub struct HexWell(i32, i32);
/// The hex grid: clicks and the cursor map through hex coordinates.
#[derive(Component)]
pub struct HexGrid;
#[derive(Component)]
pub struct PickCount(Block);
#[derive(Component)]
pub struct CheckLine(usize);
#[derive(Component)]
pub struct BuilderSaid;

/// How many designs the drop-down lists: Empty, then every preset (the
/// order Back and Next cycled through).
fn designs(ships: &Ships) -> usize {
    ships.config.presets.len() + 1
}

/// A draft's place in the design list.
fn listed(draft: &Draft) -> usize {
    draft.preset.map_or(0, |p| p + 1)
}

/// The preset a design list entry stands for (none for Empty, or past the
/// presets).
fn entry_preset(index: usize, presets: usize) -> Option<usize> {
    index.checked_sub(1).filter(|&p| p < presets)
}

/// A design list entry's name.
fn design_name(ships: &Ships, index: usize) -> Localized {
    match entry_preset(index, ships.config.presets.len()) {
        Some(p) => tr(&format!("ship.preset.{}", ships.config.presets[p].id)),
        None => tr("ship.builder.blank"),
    }
}

/// Take design `index` in hand, on its lowest layer.
fn take_design(panel: &mut BuilderPanel, ships: &Ships, index: usize) {
    let preset = entry_preset(index, ships.config.presets.len());
    let design = preset
        .and_then(|p| ships.config.preset(&ships.config.presets[p].id))
        .unwrap_or_default();
    let layer = design.layers().map_or(0, |l| l.0);
    if let Some(d) = panel.draft() {
        *d = Draft { preset, design };
    }
    panel.layer = layer;
}

/// The cell a grid button stands for on `layer`: row 2 is axial row 0, and
/// an odd row sits half a cell toward the bow, as the presets' rows do.
pub fn cell_at(col: i32, row: i32, layer: i32) -> ShipCell {
    let rr = row - 2;
    ShipCell::new(col - (rr - (rr & 1)) / 2, rr, layer)
}

/// A hex well's top left in the grid, native pixels.
fn well_at(col: i32, row: i32) -> Vec2 {
    Vec2::new(
        col as f32 * HEX_W + if row & 1 == 1 { HEX_W * 0.5 } else { 0.0 },
        row as f32 * HEX_DOWN,
    )
}

/// The grid cell (column, row) under a point of the grid, native pixels
/// from its top left: the point taken to fractional axial coordinates (a
/// well's centre at x = 24 (q + r / 2), y = 21 r) and rounded as a cube,
/// so the nearest hex centre wins, never a square's corner.
pub fn hex_at(p: Vec2) -> Option<(i32, i32)> {
    let x = p.x - HEX_W * 0.5;
    let y = p.y - HEX_H * 0.5;
    let r = y / HEX_DOWN;
    let q = x / HEX_W - r * 0.5;
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    let row = rr as i32;
    // Back from axial: an odd row's wells sit half a well along, so its
    // column is q + floor(r / 2).
    let col = rq as i32 + row.div_euclid(2);
    ((0..ROWS).contains(&row) && (0..COLUMNS).contains(&col)).then_some((col, row))
}

/// The grid cell under a cursor read off the grid node (centred, -0.5 to
/// 0.5 across).
fn grid_hex(normalized: Vec2) -> Option<(i32, i32)> {
    hex_at((normalized + Vec2::splat(0.5)) * Vec2::new(GRID_W, GRID_H))
}

/// Build the panel, hidden. `PostStartup`.
pub fn spawn(mut commands: Commands, kit: Res<UiKit>, preview: Res<ShipPreview>) {
    let kit = &*kit;
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::ShipBuilder)))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    Node {
                        padding: kit.panel_padding(Set::Stone),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    menu::lintel(panel, kit, tr("ship.builder.title"));
                    let row = Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    };
                    // The top row draws over the rows after it, so the
                    // design list hanging from it lies over the grid and
                    // the preview, inside the panel's own layer.
                    panel
                        .spawn((
                            Node {
                                column_gap: px(16),
                                ..default()
                            },
                            ZIndex(1),
                        ))
                        .with_children(|r| {
                            design_drop(r, kit);
                            r.spawn(row.clone()).with_children(|r| {
                                button(r, kit, tr("ship.builder.down"), BuilderButton::Layer(-1));
                                r.spawn((
                                    KitText::new(Localized::empty(), ui_kit::TEXT)
                                        .shadow(ui_kit::INK),
                                    LayerName,
                                ));
                                button(r, kit, tr("ship.builder.up"), BuilderButton::Layer(1));
                            });
                        });
                    panel
                        .spawn(Node {
                            column_gap: px(12),
                            align_items: AlignItems::FlexStart,
                            ..default()
                        })
                        .with_children(|body| {
                            body.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(8),
                                ..default()
                            })
                            .with_children(|left| {
                                hex_grid(left, kit);
                                palette(left, kit);
                            });
                            // The 3D preview of the design, turned by dragging.
                            body.spawn((
                                Button,
                                PreviewView,
                                RelativeCursorPosition::default(),
                                // The slot well's own floor: nothing stretched.
                                BackgroundColor(Color::srgb_u8(0x0f, 0x15, 0x1e)),
                                Node {
                                    padding: UiRect::all(px(4)),
                                    ..default()
                                },
                            ))
                            .with_children(|v| {
                                let side = PREVIEW_PX as f32;
                                v.spawn((
                                    ImageNode::new(preview.image.clone()),
                                    Node {
                                        width: px(side),
                                        height: px(side),
                                        ..default()
                                    },
                                ));
                            });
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

/// The design drop-down: a plaque with the design's name and the kit's
/// arrow turned down, and the list under it, hidden until it opens. The
/// list's entries are made when it opens (`paint`), from the presets.
fn design_drop(parent: &mut ChildSpawnerCommands, kit: &UiKit) {
    parent.spawn(Node::default()).with_children(|w| {
        w.spawn((ui_kit::plaque(kit, Set::Stone, DROP_W), BuilderButton::Drop))
            .with_children(|b| {
                b.spawn((
                    ui_kit::plaque_label(Set::Stone, Localized::empty()),
                    DesignName,
                ));
                // Drawn pointing right; turned to point down.
                b.spawn((
                    kit.whole(Set::Stone, "arrow"),
                    Node {
                        width: px(12),
                        height: px(12),
                        margin: UiRect {
                            left: px(6),
                            top: px(-3),
                            ..default()
                        },
                        ..default()
                    },
                    UiTransform {
                        rotation: Rot2::radians(std::f32::consts::FRAC_PI_2),
                        ..default()
                    },
                ));
            });
        let pad = kit.inset(Set::Stone) + ui_kit::S1;
        w.spawn((
            kit.nine(Set::Stone, "frame"),
            Node {
                position_type: PositionType::Absolute,
                top: px(24),
                left: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(DROP_PITCH - 22.0),
                padding: kit.panel_padding(Set::Stone),
                max_height: px(DROP_ROWS as f32 * DROP_PITCH + 2.0 * pad),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ScrollPosition::default(),
            Visibility::Hidden,
            DropBox(0),
        ));
    });
}

/// The hex grid: wells placed at the hex spacing, each at its own size, and
/// the cursor read off the whole grid.
fn hex_grid(parent: &mut ChildSpawnerCommands, kit: &UiKit) {
    parent
        .spawn((
            Button,
            HexGrid,
            RelativeCursorPosition::default(),
            Node {
                width: px(GRID_W),
                height: px(GRID_H),
                ..default()
            },
        ))
        .with_children(|grid| {
            for row in 0..ROWS {
                for col in 0..COLUMNS {
                    let at = well_at(col, row);
                    grid.spawn((
                        kit.whole(Set::Stone, "slot-hex-idle"),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(at.x),
                            top: px(at.y),
                            width: px(HEX_W),
                            height: px(HEX_H),
                            ..default()
                        },
                        HexWell(col, row),
                    ))
                    .with_children(|c| {
                        c.spawn((
                            ImageNode::default(),
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(HEX_ICON.0),
                                top: px(HEX_ICON.1),
                                width: px(16),
                                height: px(16),
                                ..default()
                            },
                            Visibility::Hidden,
                            CellIcon(col, row),
                        ));
                    });
                }
            }
        });
}

/// The palette under the grid: every block with the pack's count, in rows
/// of twelve wells at their own size.
fn palette(parent: &mut ChildSpawnerCommands, kit: &UiKit) {
    parent
        .spawn(Node {
            width: px(PALETTE_ROW as f32 * (SLOT_PX + 2.0) - 2.0),
            column_gap: px(2),
            row_gap: px(2),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|p| {
            for block in Block::ALL {
                p.spawn((
                    ui_kit::slot_button(kit),
                    Node {
                        width: px(SLOT_PX),
                        height: px(SLOT_PX),
                        padding: UiRect::all(px(4)),
                        ..default()
                    },
                    BuilderButton::Pick(block),
                ))
                .with_children(|c| {
                    c.spawn((
                        ImageNode::default(),
                        Node {
                            width: px(16),
                            height: px(16),
                            ..default()
                        },
                        CellIcon(-1, block as i32),
                    ));
                    c.spawn((
                        KitText::new(Localized::empty(), ui_kit::TEXT).shadow(ui_kit::INK),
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
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn press(
    screen: Res<Screen>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Interaction, &BuilderButton), Changed<Interaction>>,
    grid: Query<(&Interaction, &RelativeCursorPosition), (With<HexGrid>, Changed<Interaction>)>,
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
    let len = designs(&ships);
    // The drop-down first: while its list is open, a click anywhere else
    // only shuts it.
    let was_open = panel.drop.open;
    let mut on_drop = false;
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *button {
            BuilderButton::Drop => {
                on_drop = true;
                let chosen = panel.draft().map_or(0, |d| listed(d));
                panel.drop.toggle(chosen);
            }
            BuilderButton::Entry(i) => {
                on_drop = true;
                if let Some(i) = panel.drop.pick(i, len) {
                    panel.said = None;
                    take_design(&mut panel, &ships, i);
                }
            }
            _ => {}
        }
    }
    if was_open {
        if !on_drop && mouse.just_pressed(MouseButton::Left) {
            panel.drop.close();
        }
        return;
    }
    // A click on the grid, mapped to the hex it falls in.
    for (interaction, cursor) in &grid {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let Some((col, row)) = cursor.normalized.and_then(grid_hex) else {
            continue;
        };
        panel.said = None;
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
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        panel.said = None;
        match *button {
            BuilderButton::Drop | BuilderButton::Entry(_) => {}
            BuilderButton::Layer(step) => {
                panel.layer = (panel.layer + i32::from(step)).clamp(-1, 24);
            }
            BuilderButton::Pick(block) => {
                panel.block = (panel.block != Some(block)).then_some(block);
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
                // Set out as a site, its layers hammered together in the
                // dock (`vehicle-yards` design 18).
                match pbd_app::ships::set_out(
                    save,
                    &mut ships,
                    &existing,
                    &yard,
                    &builds.pieces,
                    dry,
                    &design,
                    &hotbar.0,
                ) {
                    Ok((carried, laid)) => {
                        info!(
                            "SHIP site set out at site {site}: {} layers, {} built",
                            laid.layers().len(),
                            laid.built
                        );
                        hotbar.0 = carried;
                        panel.said = Some(tr("ship.site.set_out"));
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
    mut cells: Query<(&CellIcon, &mut ImageNode, &mut Visibility), Without<HexWell>>,
    mut wells: Query<(&BuilderButton, &mut ui_kit::SlotState)>,
    mut hexes: Query<(&HexWell, &mut ImageNode), Without<CellIcon>>,
    grid: Query<&RelativeCursorPosition, With<HexGrid>>,
    kit: Res<UiKit>,
    mut commands: Commands,
    launch: Option<Res<super::Launch>>,
    mut drop_box: Query<
        (Entity, &mut DropBox, &mut Visibility, &mut ScrollPosition),
        Without<CellIcon>,
    >,
    mut entries: Query<(&BuilderButton, &mut ui_kit::Plaque)>,
) {
    if *screen != Screen::ShipBuilder {
        if *screen == Screen::Playing {
            panel.site = None;
        }
        return;
    }
    if panel.site.is_none() {
        // Opened with no yard (`--menu ship-builder`, a still): the first
        // preset in hand, and Lay finds no yard.
        panel.site = Some(NO_YARD);
        let design = ships
            .config
            .presets
            .first()
            .and_then(|p| ships.config.preset(&p.id));
        if let (Some(design), Some(d)) = (design, panel.draft()) {
            *d = Draft {
                preset: Some(0),
                design,
            };
        }
        panel.layer = panel
            .draft()
            .and_then(|d| d.design.layers())
            .map_or(0, |l| l.0);
        // `--menu ship-builder-list`: the design list open, for a still.
        if launch.is_some_and(|l| l.menu.as_deref() == Some("ship-builder-list")) {
            panel.drop.toggle(0);
        }
    }
    panel.hover = grid
        .iter()
        .filter(|c| c.cursor_over)
        .find_map(|c| c.normalized)
        .and_then(grid_hex);
    let hover = panel.hover;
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
    let name = design_name(&ships, listed(&draft));
    // The design list: shown while open, its entries made on first open
    // (and again if the presets change), the current one held down and
    // the highlight in focus, scrolled to keep the highlight in view.
    let len = designs(&ships);
    let drop = panel.drop;
    for (entity, mut built, mut shown, mut scroll) in &mut drop_box {
        let want = if drop.open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
        if drop.open && built.0 != len {
            built.0 = len;
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .with_children(|list| {
                    for i in 0..len {
                        list.spawn((
                            ui_kit::plaque(&kit, Set::Stone, DROP_W),
                            BuilderButton::Entry(i),
                        ))
                        .with_children(|b| {
                            b.spawn(ui_kit::plaque_label(Set::Stone, design_name(&ships, i)));
                        });
                    }
                });
        }
        if drop.open {
            let top = drop.highlight as f32 * DROP_PITCH;
            let room = DROP_ROWS as f32 * DROP_PITCH;
            let y = scroll.0.y.min(top).max(top + DROP_PITCH - room);
            if scroll.0.y != y {
                scroll.0.y = y;
            }
        }
    }
    let chosen = listed(&draft);
    for (button, mut plaque) in &mut entries {
        if let BuilderButton::Entry(i) = *button {
            let (latched, focus) = (i == chosen, drop.open && i == drop.highlight);
            if plaque.latched != latched || plaque.focus != focus {
                plaque.latched = latched;
                plaque.focus = focus;
            }
        }
    }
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
        // Debug mode (`debug-mode`) shows its free stock.
        let n = pbd_app::debug_mode::shown(hotbar.0.count(Item::Good(pick.0.good())));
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
    for (well, mut image) in &mut hexes {
        let filled = draft.design.at(cell_at(well.0, well.1, layer)).is_some();
        let piece = if hover == Some((well.0, well.1)) {
            "slot-hex-hover"
        } else if filled {
            "slot-hex-filled"
        } else {
            "slot-hex-idle"
        };
        let want = kit.image(&Set::Stone.key(piece));
        if image.image != want {
            image.image = want;
        }
    }
    for (button, mut state) in &mut wells {
        if let BuilderButton::Pick(b) = button {
            let lit = picked == Some(*b);
            if state.selected != lit {
                state.selected = lit;
            }
        }
    }
}

/// The design list's keys while it is open: Up and Down move the
/// highlight (the wheel too), Enter picks, Escape shuts it. `PreUpdate`,
/// before the menu's own Escape, so Escape shuts the list, not the builder.
pub fn list_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    screen: Res<Screen>,
    panel: Option<ResMut<BuilderPanel>>,
    ships: Option<Res<Ships>>,
) {
    let turned: f32 = wheel.read().map(|w| w.y).sum();
    let (Some(mut panel), Some(ships)) = (panel, ships) else {
        return;
    };
    if *screen != Screen::ShipBuilder || !panel.drop.open {
        return;
    }
    let len = designs(&ships);
    if keys.just_pressed(KeyCode::Escape) {
        keys.clear_just_pressed(KeyCode::Escape);
        panel.drop.close();
        return;
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        panel.drop.step(1, len);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        panel.drop.step(-1, len);
    }
    if turned != 0.0 {
        panel.drop.step(-(turned.signum() as i32), len);
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        keys.clear_just_pressed(KeyCode::Enter);
        keys.clear_just_pressed(KeyCode::NumpadEnter);
        let at = panel.drop.highlight;
        if let Some(i) = panel.drop.pick(at, len) {
            panel.said = None;
            take_design(&mut panel, &ships, i);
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
                .run_if(resource_exists::<Sites>)
                .run_if(resource_exists::<Ships>),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every well's centre maps back to its own cell, a point just inside a
    /// pointed tip goes to the hex it is in (not the square round it), and
    /// a point off the grid to none.
    #[test]
    fn the_cursor_maps_through_hex_coordinates() {
        for row in 0..ROWS {
            for col in 0..COLUMNS {
                let centre = well_at(col, row) + Vec2::new(HEX_W, HEX_H) * 0.5;
                assert_eq!(hex_at(centre), Some((col, row)), "{col},{row}");
            }
        }
        // Row 1's well 0 has its top tip at x 24; the top-left corner of
        // its square (x 13, y 22) lies in row 0's well 0.
        assert_eq!(hex_at(Vec2::new(13.0, 22.0)), Some((0, 0)));
        assert_eq!(hex_at(Vec2::new(24.0, 22.0)), Some((0, 1)));
        assert_eq!(hex_at(Vec2::new(-30.0, 5.0)), None);
        assert_eq!(hex_at(Vec2::new(5.0, GRID_H + 30.0)), None);
    }

    /// The design list is Empty then every preset, in the order Back and
    /// Next cycled through, and an entry maps back to the draft's place.
    #[test]
    fn the_design_list_is_empty_then_the_presets() {
        assert_eq!(entry_preset(0, 5), None);
        assert_eq!(entry_preset(1, 5), Some(0));
        assert_eq!(entry_preset(5, 5), Some(4));
        assert_eq!(entry_preset(6, 5), None);
        for i in 0..6 {
            let draft = Draft {
                preset: entry_preset(i, 5),
                design: ShipDesign::default(),
            };
            assert_eq!(listed(&draft), i);
        }
    }
}
