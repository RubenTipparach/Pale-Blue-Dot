//! The ship builder at a finished shipyard's office (`vehicle-yards` 11.1,
//! task 5.6): F on the office opens it. A design from a preset or empty,
//! one layer of hex cells at a time (click to lay the chosen block, again
//! to clear it), the palette of blocks with the pack's count of each, the
//! core's checks in words, and Lay down, which takes the blocks and writes
//! the ship's record (`pbd_app::ships::lay_down`). The design in hand lives
//! while the game runs, by yard.

use super::farm::FarmNote;
use super::menu::{self, Panel, Screen};
use super::ship_preview::{PREVIEW_PX, PreviewView, ShipPreview};
use super::slots::ItemIcons;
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
    Pick(Block),
    Lay,
}

#[derive(Component)]
pub struct DesignName;
#[derive(Component)]
pub struct LayerName;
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
                        padding: UiRect::all(px(12)),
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
                    panel
                        .spawn(Node {
                            column_gap: px(16),
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(row.clone()).with_children(|r| {
                                button(r, kit, tr("ship.builder.prev"), BuilderButton::Design(-1));
                                r.spawn((
                                    KitText::new(Localized::empty(), ui_kit::TEXT)
                                        .shadow(ui_kit::INK),
                                    DesignName,
                                ));
                                button(r, kit, tr("ship.builder.next"), BuilderButton::Design(1));
                            });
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
                    Button,
                    kit.whole(Set::Stone, "slot-idle"),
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
#[allow(clippy::too_many_arguments)]
pub fn press(
    screen: Res<Screen>,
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
    let presets = ships.config.presets.len();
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
    mut cells: Query<(&CellIcon, &mut ImageNode, &mut Visibility), Without<HexWell>>,
    mut wells: Query<(&BuilderButton, &mut BackgroundColor)>,
    mut hexes: Query<(&HexWell, &mut ImageNode), Without<CellIcon>>,
    grid: Query<&RelativeCursorPosition, With<HexGrid>>,
    kit: Res<UiKit>,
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
}
