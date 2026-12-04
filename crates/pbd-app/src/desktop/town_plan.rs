//! A town's plan (`town-growth` 4.1, M15's Plan tab): the 2D plan of the
//! town's claim, its plots and streets, painted with brushes through the
//! one checked edit rule (`town_growth::edit_plan`, written as the player),
//! beside the town's stage and people, its needs as bars and its open want
//! missions. Opened with PLAN on the town's board or on the map.
//!
//! The plan is painted on the CPU into one image ([`paint_plan`]) when the
//! plan, the stroke or the hover changes, and a click is mapped back
//! through the same fit ([`Fit`]).

use super::map_screen::{MapButton, MapView};
use super::menu::{self, Panel, Screen};
use super::talk::{TalkAction, Talking};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use pbd_app::construction::Sites;
use pbd_app::saves::WorldSave;
use pbd_app::town_growth::{self as tg, Brush, PlanCell};
use pbd_app::towns::Towns;
use pbd_app::ui_kit::{self, KitText, Localized, Plaque, Set, UiKit, tr};
use pbd_core::town_growth::layout::PlanEdit;
use pbd_core::town_growth::{PlotKind, TownLife, TownPlan};
use std::collections::BTreeSet;

/// The plan view's size on the panel, native UI pixels; the image is
/// painted at twice that, so it stays sharp at a UI scale of 2.
pub const VIEW_W: f32 = 300.0;
pub const VIEW_H: f32 = 300.0;
const IMG_SCALE: u32 = 2;

/// What the plan screen holds.
#[derive(Resource, Default)]
pub struct TownPlanView {
    /// The town shown, by site.
    pub site: Option<u32>,
    /// Where BACK goes: the board (with the talk it was opened from) or
    /// the map.
    pub from: Option<(Screen, Option<Talking>)>,
    /// Into [`Brush::ALL`].
    pub brush: usize,
    /// The plot being painted while the button is held.
    pub stroke: Vec<u64>,
    pub hover: Option<u64>,
    /// What the last edit said.
    pub note: Localized,
    /// Bumped by every change the panel shows.
    pub revision: u64,
    pub image: Handle<Image>,
    /// The claim's cells, for the town and radius they were laid for.
    cells: Option<(u32, u32, Vec<PlanCell>)>,
}

impl TownPlanView {
    /// Show `site`'s plan, coming from `from`.
    pub fn open(&mut self, site: u32, from: Screen, talk: Option<Talking>) {
        self.site = Some(site);
        self.from = Some((from, talk));
        self.stroke.clear();
        self.hover = None;
        self.note = Localized::empty();
        self.revision += 1;
    }

    pub fn brush(&self) -> Brush {
        Brush::ALL[self.brush.min(Brush::ALL.len() - 1)]
    }

    /// The claim's cells of the town shown, laid once per town and radius.
    pub fn cells(&mut self, towns: &Towns, plan: &TownPlan) -> &[PlanCell] {
        let Some(site) = self.site else {
            return &[];
        };
        let fresh = self
            .cells
            .as_ref()
            .is_some_and(|(s, r, _)| *s == site && *r == plan.radius);
        if !fresh {
            let cells = towns
                .held
                .iter()
                .find(|h| h.site.id == site)
                .map(|h| tg::claim_cells(h, plan.radius))
                .unwrap_or_default();
            self.cells = Some((site, plan.radius, cells));
        }
        self.cells.as_ref().map_or(&[], |(_, _, c)| c.as_slice())
    }
}

/// The plan image's node.
#[derive(Component)]
pub struct PlanImage;
/// The column beside the plan, rebuilt when the town's records change.
#[derive(Component)]
pub struct PlanSide;
/// A button of the panel.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanButton {
    Brush(usize),
    Back,
}

/// The fit of a claim into the image: pixels per cell, the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f32,
    pub size: Vec2,
}

impl Fit {
    pub fn of(cells: &[PlanCell], size: Vec2) -> Fit {
        let reach = cells
            .iter()
            .fold(Vec2::splat(1.0), |m, c| m.max(c.at.abs()));
        let scale = (size.x / (2.0 * reach.x + 1.2)).min(size.y / (2.0 * reach.y + 1.2));
        Fit { scale, size }
    }

    /// An image pixel as cells east and north.
    pub fn to_plan(self, px: Vec2) -> Vec2 {
        let d = (px - self.size * 0.5) / self.scale;
        Vec2::new(d.x, -d.y)
    }

    pub fn to_image(self, at: Vec2) -> Vec2 {
        self.size * 0.5 + Vec2::new(at.x, -at.y) * self.scale
    }
}

/// A plot kind's colour on the plan (M15's brushes).
pub fn plot_colour(kind: PlotKind) -> [u8; 3] {
    match kind {
        PlotKind::House => [0xb0, 0x5a, 0x40],
        PlotKind::Field => [0xc9, 0xa9, 0x40],
        PlotKind::Pasture => [0x6f, 0x8f, 0x48],
        PlotKind::Market => [0x4f, 0x7a, 0x9a],
        PlotKind::Workshop => [0x8a, 0x82, 0x7a],
        PlotKind::Civic => [0xe0, 0xd8, 0xc0],
    }
}
const STREET: [u8; 3] = [0xa8, 0x9a, 0x78];
const LANE: [u8; 3] = [0x7a, 0x6c, 0x52];
const BUILT: [u8; 3] = [0x3a, 0x2c, 0x24];
const GROUND: [u8; 3] = [0x2c, 0x46, 0x3a];
const BACKDROP: [u8; 4] = [17, 41, 58, 255];

/// What a cell of the plan is drawn as.
fn cell_colour(
    key: u64,
    plan: &TownPlan,
    town: &(BTreeSet<u64>, BTreeSet<u64>),
    stroke: &[u64],
    kind: Option<PlotKind>,
) -> [u8; 3] {
    if stroke.contains(&key) {
        return kind
            .map_or(STREET, plot_colour)
            .map(|c| c.saturating_add(40));
    }
    if let Some(p) = plan.plots.iter().find(|p| p.cells.contains(&key)) {
        let c = plot_colour(p.kind);
        // The world's plots a shade darker than the player's own.
        return if p.by.is_some() {
            c
        } else {
            c.map(|v| (u16::from(v) * 3 / 4) as u8)
        };
    }
    if plan.streets.contains(&key) {
        return STREET;
    }
    if town.1.contains(&key) {
        return BUILT;
    }
    if town.0.contains(&key) {
        return LANE;
    }
    GROUND
}

/// Paint the plan into RGBA bytes of `w` by `h`: each claim cell a hex.
#[allow(clippy::too_many_arguments)]
pub fn paint_plan(
    cells: &[PlanCell],
    plan: &TownPlan,
    town: &(BTreeSet<u64>, BTreeSet<u64>),
    stroke: &[u64],
    kind: Option<PlotKind>,
    hover: Option<u64>,
    (w, h): (usize, usize),
) -> Vec<u8> {
    let mut bytes = BACKDROP.repeat(w * h);
    let fit = Fit::of(cells, Vec2::new(w as f32, h as f32));
    let r = fit.scale * 0.5;
    for c in cells {
        let mid = fit.to_image(c.at);
        let mut rgb = cell_colour(c.key, plan, town, stroke, kind);
        if hover == Some(c.key) {
            rgb = rgb.map(|v| v.saturating_add(30));
        }
        let (x0, x1) = ((mid.x - r).floor() as i32, (mid.x + r).ceil() as i32);
        let (y0, y1) = ((mid.y - r).floor() as i32, (mid.y + r).ceil() as i32);
        for y in y0.max(0)..y1.min(h as i32) {
            for x in x0.max(0)..x1.min(w as i32) {
                let d = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - mid).abs();
                // A hex, a pixel's gap left at its rim.
                let edge = (d.x * 0.866 + d.y * 0.5).max(d.y);
                if edge > r * 0.9 {
                    continue;
                }
                let i = (y as usize * w + x as usize) * 4;
                bytes[i..i + 3].copy_from_slice(&rgb);
            }
        }
    }
    bytes
}

/// The town's own lanes and built cells, by key.
fn town_cells(towns: &Towns, site: u32) -> (BTreeSet<u64>, BTreeSet<u64>) {
    use pbd_core::settlement::record::Top;
    let Some(h) = towns.held.iter().find(|h| h.site.id == site) else {
        return Default::default();
    };
    let built: BTreeSet<(i32, i32)> = h
        .town
        .buildings
        .iter()
        .flat_map(|b| b.cells.iter().map(|[c, r]| (*c, *r)))
        .collect();
    let mut lanes = BTreeSet::new();
    let mut walls = BTreeSet::new();
    for tc in &h.town.cells {
        if built.contains(&(tc.0, tc.1)) {
            walls.insert(u64::from(tc.2));
        } else if tc.4 == Some(Top::Dirt) {
            lanes.insert(u64::from(tc.2));
        }
    }
    (lanes, walls)
}

/// Build the panel, hidden. `PostStartup`.
pub fn spawn(
    mut commands: Commands,
    kit: Res<UiKit>,
    mut view: ResMut<TownPlanView>,
    mut images: ResMut<Assets<Image>>,
) {
    let kit = &*kit;
    let (w, h) = (VIEW_W as u32 * IMG_SCALE, VIEW_H as u32 * IMG_SCALE);
    let mut image = Image::new_fill(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &BACKDROP,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = bevy::image::ImageSampler::nearest();
    view.image = images.add(image);
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::TownPlan)))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    Node {
                        padding: kit.panel_padding(Set::Stone),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    menu::lintel(panel, kit, tr("town_plan.title"));
                    panel
                        .spawn(Node {
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                ImageNode::new(view.image.clone()),
                                Node {
                                    width: px(VIEW_W),
                                    height: px(VIEW_H),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                Interaction::default(),
                                RelativeCursorPosition::default(),
                                PlanImage,
                            ));
                            row.spawn((
                                Node {
                                    width: px(220),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(3),
                                    ..default()
                                },
                                PlanSide,
                            ));
                        });
                });
        });
}

fn label(parent: &mut ChildSpawnerCommands, text: Localized, colour: Color) {
    parent.spawn(KitText::new(text, colour).shadow(ui_kit::INK));
}

fn button(
    parent: &mut ChildSpawnerCommands,
    kit: &UiKit,
    text: Localized,
    act: PlanButton,
    on: bool,
) {
    let mut plaque = Plaque::new(Set::Stone);
    plaque.latched = on;
    parent
        .spawn((ui_kit::plaque(kit, Set::Stone, 70.0), act))
        .insert(plaque)
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(Set::Stone, text));
        });
}

/// PLAN on the town's board: its plan, BACK to the board.
pub fn open_from_board(
    buttons: Query<(&Interaction, &TalkAction), Changed<Interaction>>,
    talking: Res<Talking>,
    mut screen: ResMut<Screen>,
    mut view: ResMut<TownPlanView>,
) {
    for (interaction, action) in &buttons {
        if *interaction != Interaction::Pressed || *action != TalkAction::Plan {
            continue;
        }
        let Some(with) = talking.with.as_ref() else {
            continue;
        };
        view.open(with.town.site, *screen, Some(talking.clone()));
        *screen = Screen::TownPlan;
    }
}

/// PLAN on the map: the plan of the town nearest the map's middle, BACK
/// to the map.
pub fn open_from_map(
    buttons: Query<(&Interaction, &MapButton), Changed<Interaction>>,
    map: Res<MapView>,
    towns: Option<Res<Towns>>,
    save: Option<Res<WorldSave>>,
    mut screen: ResMut<Screen>,
    mut view: ResMut<TownPlanView>,
) {
    let (Some(towns), Some(save)) = (towns, save) else {
        return;
    };
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed || *button != MapButton::TownPlan {
            continue;
        }
        let at = pbd_core::geo::unproject(map.centre);
        let Some(site) = tg::nearest_town(&towns, at).filter(|&s| tg::plan_of(&save, s).is_some())
        else {
            continue;
        };
        view.open(site, Screen::Map, None);
        *screen = Screen::TownPlan;
    }
}

/// A button pressed.
pub fn press(
    buttons: Query<(&Interaction, &PlanButton), Changed<Interaction>>,
    mut view: ResMut<TownPlanView>,
    mut screen: ResMut<Screen>,
    mut talking: ResMut<Talking>,
) {
    if *screen != Screen::TownPlan {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *button {
            PlanButton::Brush(i) => {
                view.brush = i;
                view.stroke.clear();
                view.revision += 1;
            }
            PlanButton::Back => {
                let (to, talk) = view.from.take().unwrap_or((Screen::Playing, None));
                if let Some(talk) = talk {
                    *talking = talk;
                }
                *screen = to;
            }
        }
    }
}

/// Carry a brush's stroke to the plan: a plot painted as one edit on
/// release, a street marked (or unmarked where pressed on a mark) cell by
/// cell, a plot erased where pressed. Each through the one checked rule,
/// written as the player; a refusal is said under the plan.
pub fn apply(
    save: &mut WorldSave,
    towns: &Towns,
    view: &mut TownPlanView,
    edit: &PlanEdit,
) -> bool {
    let Some(held) = view
        .site
        .and_then(|s| towns.held.iter().find(|h| h.site.id == s))
    else {
        return false;
    };
    match tg::edit_plan(save, held, edit, tg::tunables()) {
        Ok(()) => {
            view.note = match edit {
                PlanEdit::Paint { .. } => tr("town_plan.painted"),
                _ => Localized::empty(),
            };
            view.revision += 1;
            true
        }
        Err(why) => {
            view.note = tg::refused_line(why);
            view.revision += 1;
            false
        }
    }
}

/// The plan's pointer: hover, and the brush's stroke.
pub fn input(
    mut view: ResMut<TownPlanView>,
    screen: Res<Screen>,
    node: Query<&RelativeCursorPosition, With<PlanImage>>,
    buttons: Res<ButtonInput<MouseButton>>,
    towns: Option<Res<Towns>>,
    save: Option<ResMut<WorldSave>>,
) {
    if *screen != Screen::TownPlan {
        return;
    }
    let (Some(towns), Some(mut save)) = (towns, save) else {
        return;
    };
    let Some(plan) = view.site.and_then(|s| tg::plan_of(&save, s)) else {
        return;
    };
    let released = buttons.just_released(MouseButton::Left);
    let under = node
        .single()
        .ok()
        .and_then(|c| c.normalized.filter(|_| c.cursor_over))
        .and_then(|n| {
            let size = Vec2::new(VIEW_W, VIEW_H) * IMG_SCALE as f32;
            let cells = view.cells(&towns, &plan);
            let fit = Fit::of(cells, size);
            tg::cell_near(cells, fit.to_plan((n + Vec2::splat(0.5)) * size))
        });
    if view.hover != under {
        view.hover = under;
        view.revision += 1;
    }
    let brush = view.brush();
    if let Some(cell) = under {
        let press = buttons.just_pressed(MouseButton::Left);
        let held = buttons.pressed(MouseButton::Left);
        match brush {
            Brush::Plot(_) if held && (press || !view.stroke.is_empty()) => {
                if !view.stroke.contains(&cell) {
                    view.stroke.push(cell);
                    view.revision += 1;
                }
            }
            Brush::Street if press && plan.streets.contains(&cell) => {
                apply(&mut save, &towns, &mut view, &PlanEdit::Unstreet { cell });
            }
            Brush::Street if held && !plan.streets.contains(&cell) => {
                apply(&mut save, &towns, &mut view, &PlanEdit::Street { cell });
            }
            Brush::Erase if press => {
                apply(&mut save, &towns, &mut view, &PlanEdit::Erase { cell });
            }
            _ => {}
        }
    }
    if released && !view.stroke.is_empty() {
        let cells = std::mem::take(&mut view.stroke);
        if let Brush::Plot(kind) = brush {
            apply(
                &mut save,
                &towns,
                &mut view,
                &PlanEdit::Paint { cells, kind },
            );
        }
        view.revision += 1;
    }
}

/// Rebuild the side column and repaint the plan when anything it shows
/// changed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh(
    mut commands: Commands,
    kit: Res<UiKit>,
    mut view: ResMut<TownPlanView>,
    screen: Res<Screen>,
    (towns, save, sites, builds): (
        Option<Res<Towns>>,
        Option<Res<WorldSave>>,
        Option<Res<Sites>>,
        Option<Res<pbd_app::builds::Builds>>,
    ),
    cfg: Option<Res<pbd_app::economy::EconomyConfig>>,
    side: Query<(Entity, Option<&Children>), With<PlanSide>>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Local<Option<(u64, Option<TownPlan>, Option<TownLife>)>>,
) {
    if *screen != Screen::TownPlan {
        *shown = None;
        return;
    }
    let (Some(towns), Some(save), Some(site)) = (towns, save, view.site) else {
        return;
    };
    let (plan, life) = (tg::plan_of(&save, site), tg::life_of(&save, site));
    let stamp = (view.revision, plan.clone(), life.clone());
    if shown.as_ref() == Some(&stamp) {
        return;
    }
    *shown = Some(stamp);
    let Some(plan) = plan else {
        return;
    };
    let town = town_cells(&towns, site);
    let kind = match view.brush() {
        Brush::Plot(k) => Some(k),
        _ => None,
    };
    let (stroke, hover) = (view.stroke.clone(), view.hover);
    let size = (
        (VIEW_W as u32 * IMG_SCALE) as usize,
        (VIEW_H as u32 * IMG_SCALE) as usize,
    );
    let bytes = paint_plan(
        view.cells(&towns, &plan),
        &plan,
        &town,
        &stroke,
        kind,
        hover,
        size,
    );
    if let Some(image) = images.get_mut(&view.image) {
        image.data = Some(bytes);
    }
    let Ok((entity, children)) = side.single() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }
    let held = towns.held.iter().find(|h| h.site.id == site);
    let empty_sites = Sites::default();
    let empty_pieces = std::collections::BTreeMap::new();
    let needs = held.and_then(|h| {
        tg::needs_now(
            &save,
            h,
            sites.as_deref().unwrap_or(&empty_sites),
            builds.as_deref().map_or(&empty_pieces, |b| &b.pieces),
            tg::tunables(),
        )
    });
    let wants = cfg
        .as_deref()
        .map(|c| tg::want_jobs(&save, site, tg::tunables(), &c.values))
        .unwrap_or_default();
    let kit = &*kit;
    let bar = kit.nine(Set::Stone, "bar");
    let fill = kit.whole(Set::Stone, "fill-progress");
    let brush = view.brush;
    let note = view.note.clone();
    commands.entity(entity).with_children(|col| {
        if let Some(h) = held {
            label(col, Localized::verbatim(&h.site.name), ui_kit::TITLE);
        }
        if let Some(line) = tg::standing_line(&save, site) {
            label(col, line, ui_kit::TEXT);
        }
        col.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(2),
            row_gap: px(2),
            ..default()
        })
        .with_children(|row| {
            for (i, b) in Brush::ALL.iter().enumerate() {
                button(row, kit, b.name(), PlanButton::Brush(i), i == brush);
            }
        });
        if let Some(n) = needs {
            let rows = [
                (tr("town_plan.need.housing"), Some(n.housing)),
                (tr("town_plan.need.food"), Some(n.food)),
                (tr("town_plan.need.water"), Some(n.water)),
                (tr("town_plan.need.work"), Some(n.work)),
                (tr("town_plan.need.power"), n.power),
            ];
            for (name, share) in rows {
                let Some(share) = share else {
                    continue;
                };
                col.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(4),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        KitText::new(name, ui_kit::TEXT_DIM).shadow(ui_kit::INK),
                        Node {
                            width: px(60),
                            ..default()
                        },
                    ));
                    row.spawn((
                        bar.clone(),
                        Node {
                            width: px(150),
                            height: px(10),
                            padding: UiRect::new(px(5), px(5), px(3), px(4)),
                            ..default()
                        },
                    ))
                    .with_children(|b| {
                        b.spawn((
                            fill.clone(),
                            Node {
                                width: percent(share.clamp(0.0, 1.0) * 100.0),
                                height: percent(100),
                                ..default()
                            },
                        ));
                    });
                });
            }
        }
        if !wants.is_empty() {
            label(col, tr("town_plan.wants"), ui_kit::TITLE);
            for job in &wants {
                label(
                    col,
                    pbd_app::economy::job_line(job, &[], &towns),
                    ui_kit::TEXT,
                );
            }
        }
        label(col, note, ui_kit::TEXT_DIM);
        // The growth tree as cards (`town-growth` design 14.4).
        col.spawn((
            ui_kit::plaque(kit, Set::Stone, 70.0),
            super::growth_tree::OpenTree,
        ))
        .insert(Plaque::new(Set::Stone))
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(
                Set::Stone,
                tr("town_growth.card.open"),
            ));
        });
        button(col, kit, tr("talk.back"), PlanButton::Back, false);
    });
}

/// The plan screen's resources and systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<TownPlanView>()
        .add_systems(PostStartup, spawn.after(super::slots::load_icons))
        .add_systems(
            Update,
            (open_from_board, open_from_map, press, input, refresh).chain(),
        );
}

#[cfg(test)]
mod tests;
