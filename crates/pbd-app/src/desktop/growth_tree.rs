//! The town's growth tree drawn as cards (`town-growth` design 14.4, M15's
//! Growth jobs scene): a card per building with its state (Done, Now, Open,
//! Locked) and, while locked, its first unmet need ("Needs 12 people (8
//! now)"), joined to its parents by lines, panned by dragging. The card
//! clicked shows its assemble card: its pieces, its stash bill, what you
//! bring, and the coin options as buttons, every request through
//! [`pbd_app::town_growth::tree`]'s one path (`Shop::growth`).
//!
//! Opened with TREE on the town's plan screen; drawn in the stone kit as
//! the mission tree is.

use super::menu::{self, Screen};
use super::slots::Hotbar;
use super::town_plan::TownPlanView;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use pbd_app::economy::{Economy, EconomyConfig, Shop, TownInfo};
use pbd_app::saves::WorldSave;
use pbd_app::town_growth::tree::{self as gt, Ask, CardView};
use pbd_app::towns::Towns;
use pbd_app::ui_kit::{self, KitText, Localized, Plaque, Set, UiKit, tr, tr_with};
use pbd_core::town_growth::tree::State;

/// A card's size and the gaps between cards, native UI pixels.
pub const CARD_W: f32 = 120.0;
pub const CARD_H: f32 = 44.0;
pub const GAP_X: f32 = 34.0;
pub const GAP_Y: f32 = 10.0;
const VIEW_W: f32 = 520.0;
const VIEW_H: f32 = 300.0;

/// What the tree shows.
#[derive(Resource, Default)]
pub struct GrowthTreeView {
    pub open: bool,
    /// The selected node, by id.
    pub selected: Option<String>,
    pub pan: Vec2,
    pub note: Localized,
    /// What was drawn last: the town, the record's text, the selection.
    drawn: Option<(u32, String, Option<String>, u64)>,
    pub revision: u64,
}

#[derive(Component)]
pub struct GrowthLayer;
#[derive(Component)]
pub struct GrowthViewport;
#[derive(Component)]
pub struct GrowthWorld;
#[derive(Component)]
pub struct GrowthSide;
/// A card, by node id.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct GrowthCard(pub String);
/// A button of the side card.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub enum GrowthButton {
    Ask(Ask),
    Close,
}
/// TREE on the plan screen.
#[derive(Component)]
pub struct OpenTree;

/// A card's top-left in the tree's world, native pixels.
pub fn card_at((col, row): (usize, usize)) -> Vec2 {
    Vec2::new(
        8.0 + col as f32 * (CARD_W + GAP_X),
        8.0 + row as f32 * (CARD_H + GAP_Y),
    )
}

/// The rectangles of the elbow from a parent's card to a child's: out of
/// the parent's right edge, down or up to the child's row, into its left.
pub fn elbow(parent: Vec2, child: Vec2) -> [Rect; 3] {
    let a = parent + Vec2::new(CARD_W, CARD_H * 0.5);
    let b = child + Vec2::new(0.0, CARD_H * 0.5);
    let mid = a.x + (b.x - a.x) * 0.5;
    let t = 2.0;
    [
        Rect::new(a.x, a.y - t * 0.5, mid + t * 0.5, a.y + t * 0.5),
        Rect::new(
            mid - t * 0.5,
            a.y.min(b.y) - t * 0.5,
            mid + t * 0.5,
            a.y.max(b.y) + t * 0.5,
        ),
        Rect::new(mid - t * 0.5, b.y - t * 0.5, b.x, b.y + t * 0.5),
    ]
}

/// The badge of a state and its colour, the mission tree's.
pub fn badge(state: State) -> (Localized, Color) {
    match state {
        State::Done => (tr("mission_tree.done"), ui_kit::RUNE),
        State::Now => (tr("mission_tree.now"), ui_kit::TITLE),
        State::Open => (tr("mission_tree.open"), ui_kit::TEXT),
        State::Locked => (tr("town_growth.card.locked"), ui_kit::LABEL_DIM),
    }
}

pub fn spawn(mut commands: Commands, kit: Res<UiKit>) {
    let kit = &*kit;
    commands
        .spawn((
            menu::layer(),
            GlobalZIndex(11),
            Visibility::Hidden,
            GrowthLayer,
        ))
        .with_children(|layer| {
            layer
                .spawn((
                    kit.nine(Set::Stone, "frame"),
                    ui_kit::KitPiece("frame".into()),
                    Node {
                        padding: kit.panel_padding(Set::Stone),
                        flex_direction: FlexDirection::Column,
                        max_width: percent(100),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    // The tree's own X shuts the tree, back to the plan
                    // (`ui-cleanup` design 1.1: no CLOSE plaque on the card).
                    panel.spawn((
                        ui_kit::close_button(
                            kit,
                            Set::Stone,
                            ui_kit::close_corner(kit, Set::Stone),
                        ),
                        GrowthButton::Close,
                    ));
                    menu::title_board(
                        panel,
                        kit,
                        pbd_app::ui_kit::Set::Stone,
                        tr("town_growth.tree.title"),
                    );
                    panel
                        .spawn(Node {
                            column_gap: px(8),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                kit.nine(Set::Stone, "map-frame"),
                                Node {
                                    width: px(VIEW_W),
                                    max_width: vw(90),
                                    height: px(VIEW_H),
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                Interaction::default(),
                                GrowthViewport,
                            ))
                            .with_children(|vp| {
                                vp.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        ..default()
                                    },
                                    GrowthWorld,
                                ));
                            });
                            row.spawn((
                                Node {
                                    width: px(220),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(3),
                                    ..default()
                                },
                                GrowthSide,
                            ));
                        });
                });
        });
}

fn text(parent: &mut ChildSpawnerCommands, words: Localized, colour: Color) {
    parent.spawn(KitText::new(words, colour).shadow(ui_kit::INK));
}

fn button(parent: &mut ChildSpawnerCommands, kit: &UiKit, words: Localized, act: GrowthButton) {
    parent
        .spawn((ui_kit::plaque(kit, Set::Stone, 90.0), act))
        .insert(Plaque::new(Set::Stone))
        .with_children(|b| {
            b.spawn(ui_kit::plaque_label(Set::Stone, words));
        });
}

fn spawn_card(world: &mut ChildSpawnerCommands, kit: &UiKit, at: Vec2, card: &CardView, on: bool) {
    let (badge_words, colour) = badge(card.state);
    world
        .spawn((
            kit.nine(Set::Stone, "tooltip"),
            Node {
                position_type: PositionType::Absolute,
                left: px(at.x),
                top: px(at.y),
                width: px(CARD_W),
                height: px(CARD_H),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            Outline::new(px(2), px(1), if on { ui_kit::TITLE } else { Color::NONE }),
            Interaction::default(),
            GrowthCard(card.id.clone()),
        ))
        .with_children(|c| {
            text(c, card.name.clone(), ui_kit::TEXT);
            let sub = match card.state {
                State::Locked => card.need.clone().unwrap_or(badge_words),
                State::Now => tr_with(
                    "town_growth.card.placed",
                    &[("placed", &card.placed.0), ("pieces", &card.placed.1)],
                ),
                State::Done => card.gives.clone(),
                State::Open => badge_words,
            };
            text(c, sub, colour);
        });
}

/// The side card of the selected node.
fn spawn_side(
    side: &mut ChildSpawnerCommands,
    kit: &UiKit,
    save: &WorldSave,
    town: (u32, pbd_core::sites::SiteKind),
    day: u64,
    card: &CardView,
    note: &Localized,
) {
    let (badge_words, colour) = badge(card.state);
    text(side, card.name.clone(), ui_kit::TITLE);
    text(side, badge_words, colour);
    if let Some(need) = &card.need {
        text(side, need.clone(), ui_kit::TEXT_DIM);
    }
    text(
        side,
        tr_with("town_growth.card.gives", &[("gives", &card.gives)]),
        ui_kit::TEXT,
    );
    for row in gt::node_rows(save, town.0, town.1, day, &card.id) {
        match row {
            gt::Row::Heading(t) | gt::Row::Line(t) => text(side, t, ui_kit::TEXT),
            gt::Row::Button(t, ask, label) => {
                text(side, t, ui_kit::TEXT);
                button(side, kit, label, GrowthButton::Ask(ask));
            }
        }
    }
    if !note.is_empty() {
        text(side, note.clone(), ui_kit::TITLE);
    }
}

/// TREE pressed: the tree opens over the plan.
pub fn open(
    buttons: Query<&Interaction, (Changed<Interaction>, With<OpenTree>)>,
    mut view: ResMut<GrowthTreeView>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        view.open = true;
        view.revision += 1;
    }
}

/// Show or hide the layer, and redraw it when the town's growth changed.
#[allow(clippy::too_many_arguments)]
pub fn refresh(
    mut commands: Commands,
    kit: Res<UiKit>,
    screen: Res<Screen>,
    plan: Res<TownPlanView>,
    mut view: ResMut<GrowthTreeView>,
    save: Option<Res<WorldSave>>,
    towns: Option<Res<Towns>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    mut layer: Query<&mut Visibility, With<GrowthLayer>>,
    world: Query<Entity, With<GrowthWorld>>,
    side: Query<Entity, With<GrowthSide>>,
) {
    let show = *screen == Screen::TownPlan && view.open;
    for mut v in &mut layer {
        *v = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if *screen != Screen::TownPlan {
        view.open = false;
    }
    let (Some(save), Some(towns), Some(site)) = (save, towns, plan.site) else {
        return;
    };
    if !show {
        return;
    }
    let Some(kind) = towns
        .held
        .iter()
        .find(|h| h.site.id == site)
        .map(|h| h.site.kind)
    else {
        return;
    };
    let day = sun.map_or(0, |s| s.clock.day());
    let body = save
        .records
        .get(pbd_core::town_growth::tree::TREE_KIND, u64::from(site))
        .map(|r| r.body.clone())
        .unwrap_or_default();
    let stamp = Some((site, body, view.selected.clone(), view.revision));
    if view.drawn == stamp {
        return;
    }
    view.drawn = stamp;
    let cards = gt::cards(&save, site, kind, day);
    let layout = gt::tree_layout(gt::tree());
    let kit = &*kit;
    if let Ok(world) = world.single() {
        commands.entity(world).despawn_related::<Children>();
        commands.entity(world).with_children(|w| {
            // The lines first, under the cards.
            for (i, node) in gt::tree().nodes.iter().enumerate() {
                if cards[i].is_none() {
                    continue;
                }
                for p in &node.parents {
                    let Some(j) = gt::tree().nodes.iter().position(|n| &n.id == p) else {
                        continue;
                    };
                    for r in elbow(card_at(layout[j]), card_at(layout[i])) {
                        w.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(r.min.x),
                                top: px(r.min.y),
                                width: px(r.width()),
                                height: px(r.height()),
                                ..default()
                            },
                            BackgroundColor(ui_kit::STONE_MID),
                        ));
                    }
                }
            }
            for (i, card) in cards.iter().enumerate() {
                if let Some(card) = card {
                    let on = view.selected.as_deref() == Some(card.id.as_str());
                    spawn_card(w, kit, card_at(layout[i]), card, on);
                }
            }
        });
    }
    if let Ok(side) = side.single() {
        commands.entity(side).despawn_related::<Children>();
        let selected = view
            .selected
            .as_ref()
            .and_then(|id| cards.iter().flatten().find(|c| &c.id == id));
        commands.entity(side).with_children(|s| match selected {
            Some(card) => spawn_side(s, kit, &save, (site, kind), day, card, &view.note),
            None => text(s, tr("town_growth.card.pick"), ui_kit::TEXT_DIM),
        });
    }
}

/// Drag to pan; the world follows.
pub fn pan(
    mut view: ResMut<GrowthTreeView>,
    viewport: Query<&Interaction, With<GrowthViewport>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut world: Query<&mut Node, With<GrowthWorld>>,
) {
    if !view.open {
        return;
    }
    let held = mouse.pressed(MouseButton::Left) && viewport.iter().any(|i| *i != Interaction::None);
    if held && motion.delta != Vec2::ZERO {
        view.pan += motion.delta;
        view.pan = view.pan.clamp(Vec2::new(-900.0, -600.0), Vec2::ZERO);
    }
    for mut node in &mut world {
        node.left = px(view.pan.x);
        node.top = px(view.pan.y);
    }
}

/// A card or a side button pressed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn press(
    cards: Query<(&Interaction, &GrowthCard), Changed<Interaction>>,
    buttons: Query<(&Interaction, &GrowthButton), Changed<Interaction>>,
    mut view: ResMut<GrowthTreeView>,
    plan: Res<TownPlanView>,
    mut save: Option<ResMut<WorldSave>>,
    towns: Option<Res<Towns>>,
    (mut eco, cfg, sun): (
        Option<ResMut<Economy>>,
        Option<Res<EconomyConfig>>,
        Option<Res<pbd_app::sky::Sun>>,
    ),
    mut hotbar: ResMut<Hotbar>,
) {
    for (i, card) in &cards {
        if *i == Interaction::Pressed {
            view.selected = Some(card.0.clone());
            view.note = Localized::empty();
        }
    }
    for (i, button) in &buttons {
        if *i != Interaction::Pressed {
            continue;
        }
        let ask = match button {
            GrowthButton::Close => {
                view.open = false;
                continue;
            }
            GrowthButton::Ask(ask) => ask.clone(),
        };
        let (Some(save), Some(towns), Some(eco), Some(cfg), Some(sun), Some(site)) = (
            save.as_deref_mut(),
            towns.as_deref(),
            eco.as_deref_mut(),
            cfg.as_deref(),
            sun.as_deref(),
            plan.site,
        ) else {
            continue;
        };
        let kind = towns
            .held
            .iter()
            .find(|h| h.site.id == site)
            .map_or(pbd_core::sites::SiteKind::Village, |h| h.site.kind);
        let town = TownInfo {
            site,
            kind,
            name: String::new(),
            neighbours: Vec::new(),
            roads_to: Vec::new(),
        };
        let mut shop = Shop {
            save,
            slots: &mut hotbar.0,
            eco,
            cfg,
            fish_ids: &[],
            now_s: sun.clock.seconds,
        };
        view.note = match shop.growth(&town, &ask) {
            Ok(gt::Done::Ok) => tr("town_growth.said.done"),
            Ok(gt::Done::Built(r)) => tr_with(
                "town_growth.said.built",
                &[("name", &gt::node_name(&r.node)), ("coins", &r.coins)],
            ),
            Err(why) => why.words(),
        };
        view.revision += 1;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<GrowthTreeView>()
        .add_systems(PostStartup, spawn)
        .add_systems(
            Update,
            (open, press, refresh, pan)
                .chain()
                .after(super::town_plan::refresh),
        );
}
