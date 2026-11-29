//! The field guide: every species of the body's roster, its thumbnail, what
//! it is, the numbers the simulation fishes it by, and what this world has
//! caught of it.
//!
//! J opens it, on the fish in the selected hotbar slot when there is one and
//! on the page last read otherwise, and J or Escape closes it. It is a
//! `menu::Screen`, so it holds the pointer and the keyboard exactly as the
//! pause menu does and every input reader already stands down for it.
//!
//! Nothing on an entry is written twice: the text is the species record's
//! guide, the numbers are `fish::guide_facts` off the same record the schools
//! and the hook read, and the catches are the save's.
//!
//! It reads as a wiki (`climate-and-fish-maps` design F3): the list and the
//! entry each scroll under the wheel, with a stone groove and an oak grip
//! while they overflow, and each entry has its species' "now" map
//! (`fish_map`) and a "Show on map" plaque that puts it on the map.
//!
//! A Plants tab beside the Fish one (`plant-guide`) lists the crops the same
//! way: what each grows in, how long it takes, what it gives, where its
//! seeds come from, and where on the planet it grows (`plant_map`).

use super::fish_map::FishMaps;
use super::map_screen::{MapChoice, MapOverlay, MapRaster, MapView};
use super::menu::{self, MenuAction, Panel, Screen};
use super::plant_map::PlantMaps;
use super::slots::ItemIcons;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use pbd_app::config::{FarmConfig, FaunaConfig};
use pbd_app::fish::{Body, guide_facts};
use pbd_app::hotbar::Hotbar;
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitPiece, KitText, Plaque, Set, UiKit, plaque, plaque_label};
use pbd_core::farming::{Climate, Crop, FarmSettings, sprouts_seed};
use pbd_core::fauna::Origin;
use pbd_core::inventory::Item;
use pbd_core::locale::{Localized, sentence, tr, tr_with};
use pbd_core::planet_gen::Biome;
use pbd_core::regrow::{Plant, RegrowSettings};
use pbd_core::terrain::Material;

/// The guide's two books, one tab each (`plant-guide` design P1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Book {
    #[default]
    Fish,
    Plants,
}

/// Which entry the guide is on.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct GuidePage {
    pub species: u16,
    /// The open tab.
    pub book: Book,
    /// The plant entry, by its row in `farming::CROPS`.
    pub crop: u8,
}

/// A tab plaque, for its book.
#[derive(Component)]
pub struct GuideTab(pub Book);

/// A book's list, shown while its tab is open.
#[derive(Component)]
pub struct GuideList(pub Book);

/// A plant list row, by crop index.
#[derive(Component)]
pub struct GuidePlant(pub u8);

/// A plant entry's "Show on map" plaque, for its crop.
#[derive(Component)]
pub struct GuidePlantOnMap(pub u8);

/// The part of the page rebuilt when the entry changes.
#[derive(Component)]
pub struct GuideEntry;

/// A list row's catch count, by roster index.
#[derive(Component)]
pub struct GuideCount(pub u16);

/// The guide's two scrolling panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    List,
    Entry,
}

/// A pane's scroll area.
#[derive(Component)]
pub struct GuideScroll(pub Pane);

/// A pane's groove, shown while it overflows.
#[derive(Component)]
pub struct GuideTrack(pub Pane);

/// The oak grip in a pane's groove.
#[derive(Component)]
pub struct GuideKnob(pub Pane);

/// The entry's range thumbnail: the base under it, and the mask over it.
#[derive(Component)]
pub struct GuideThumbBase;
#[derive(Component)]
pub struct GuideThumbMask;

/// The entry's "Show on map" plaque, for its species.
#[derive(Component)]
pub struct GuideShowOnMap(pub u16);

/// How tall the panes stand before they scroll, native px.
const PANE_HEIGHT: f32 = 250.0;
/// The grip's height, native px (`oak/slider-knob`, 9 x 13).
const KNOB_HEIGHT: f32 = 13.0;
/// The range thumbnail, native px: twice as wide as tall, as the map is.
const THUMB_W: f32 = 240.0;
const THUMB_H: f32 = 120.0;

/// A pane's groove and grip beside it, hidden until it overflows.
fn groove(parent: &mut ChildSpawnerCommands, kit: &UiKit, pane: Pane) {
    parent
        .spawn((
            kit.nine(Set::Stone, "slider-track"),
            KitPiece("slider-track".into()),
            Node {
                width: px(8),
                flex_shrink: 0.0,
                display: Display::None,
                ..default()
            },
            Button,
            RelativeCursorPosition::default(),
            GuideTrack(pane),
        ))
        .with_children(|groove| {
            groove.spawn((
                kit.whole(Set::Oak, "slider-knob"),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-1),
                    top: px(0),
                    width: px(9),
                    height: px(KNOB_HEIGHT),
                    ..default()
                },
                GuideKnob(pane),
            ));
        });
}

const DIM: Color = ui_kit::TEXT_DIM;
const AMBER: Color = ui_kit::TITLE;
const INK: Color = ui_kit::TEXT;

fn text(value: impl Into<String>, size: f32, colour: Color) -> impl Bundle {
    (
        Text::new(value.into()),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(colour),
    )
}

/// Build the guide's panel, hidden. `PostStartup`, after the icons.
pub fn spawn(
    mut commands: Commands,
    kit: Res<UiKit>,
    icons: Res<ItemIcons>,
    fauna: Res<FaunaConfig>,
    body: Res<Body>,
) {
    let roster = fauna.0.roster(&body.0);
    commands
        .spawn((menu::layer(), GlobalZIndex(10), Panel(Screen::Guide)))
        .with_children(|layer| {
            layer
                // In play, so stone: the dressed-stone moulding, which
                // stretches with nothing to repeat (no rock is baked at the
                // guide's size).
                .spawn(menu::framed(&kit, Set::Stone, 420.0))
                .with_children(|panel| {
                    menu::lintel(panel, &kit, tr("guide.title"));
                    panel
                        .spawn(Node {
                            column_gap: px(4),
                            margin: UiRect::bottom(px(4)),
                            ..default()
                        })
                        .with_children(|tabs| {
                            for (book, words) in [
                                (Book::Fish, tr("guide.tab.fish")),
                                (Book::Plants, tr("guide.tab.plants")),
                            ] {
                                tabs.spawn((plaque(&kit, Set::Stone, 50.0), GuideTab(book)))
                                    .with_children(|b| {
                                        b.spawn(plaque_label(Set::Stone, words));
                                    });
                            }
                        });
                    panel
                        .spawn(Node {
                            column_gap: px(9),
                            ..default()
                        })
                        .with_children(|columns| {
                            columns
                                .spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(1),
                                        width: px(120),
                                        max_height: px(PANE_HEIGHT),
                                        overflow: Overflow::scroll_y(),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                    ScrollPosition::default(),
                                    RelativeCursorPosition::default(),
                                    GuideScroll(Pane::List),
                                ))
                                .with_children(|list| {
                                    list.spawn(list_column(Book::Fish)).with_children(|list| {
                                        if roster.is_empty() {
                                            list.spawn(text(tr("guide.nothing_lives"), 10.0, DIM));
                                        }
                                        for (index, species) in roster.iter().enumerate() {
                                            row(list, &kit, index as u16, &species.name(), &icons);
                                        }
                                    });
                                    list.spawn(list_column(Book::Plants)).with_children(|list| {
                                        for crop in Crop::all() {
                                            plant_row(list, &kit, crop, &icons);
                                        }
                                        for plant in Plant::all() {
                                            wild_row(list, &kit, plant, &icons);
                                        }
                                    });
                                });
                            groove(columns, &kit, Pane::List);
                            columns.spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(4),
                                    flex_grow: 1.0,
                                    max_height: px(PANE_HEIGHT),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                                ScrollPosition::default(),
                                RelativeCursorPosition::default(),
                                GuideScroll(Pane::Entry),
                                GuideEntry,
                            ));
                            groove(columns, &kit, Pane::Entry);
                        });
                });
        });
}

/// A book's column in the list pane, shown while its tab is open.
fn list_column(book: Book) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(1),
            display: if book == Book::Fish {
                Display::Flex
            } else {
                Display::None
            },
            ..default()
        },
        GuideList(book),
    )
}

/// One row of the species list: a pressable thumbnail, name and count.
fn row(list: &mut ChildSpawnerCommands, kit: &UiKit, index: u16, name: &str, icons: &ItemIcons) {
    list.spawn((plaque(kit, Set::Stone, 48.0), MenuAction::Species(index)))
        .insert(Node {
            align_items: AlignItems::Center,
            column_gap: px(4),
            height: px(22),
            padding: UiRect::axes(px(6), px(3)),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|row| {
            if let Some(icon) = icons.fish.get(index as usize) {
                row.spawn((
                    ImageNode::new(icon.clone()),
                    Node {
                        width: px(16),
                        height: px(16),
                        ..default()
                    },
                ));
            }
            row.spawn((
                text(name, 10.0, ui_kit::LABEL),
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
            ));
            row.spawn((text("", 9.0, ui_kit::TAB_DIM), GuideCount(index)));
        });
}

/// One row of the plant list: a pressable icon and name.
fn plant_row(list: &mut ChildSpawnerCommands, kit: &UiKit, crop: Crop, icons: &ItemIcons) {
    let row = crop.row();
    list.spawn((
        plaque(kit, Set::Stone, 48.0),
        GuidePlant(crop.index() as u8),
    ))
    .insert(Node {
        align_items: AlignItems::Center,
        column_gap: px(4),
        height: px(22),
        padding: UiRect::axes(px(6), px(3)),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|line| {
        if let Some(icon) = icons.goods.get(row.produce.index()) {
            line.spawn((
                ImageNode::new(icon.clone()),
                Node {
                    width: px(16),
                    height: px(16),
                    ..default()
                },
            ));
        }
        line.spawn((
            text(sentence(&row.name()), 10.0, ui_kit::LABEL),
            Node {
                flex_grow: 1.0,
                ..default()
            },
        ));
    });
}

/// The guide's index of a regrown plant: after the crops.
pub fn wild_index(plant: Plant) -> u8 {
    (pbd_core::farming::CROPS.len() + plant.index()) as u8
}

/// The regrown plant an index past the crops names.
pub fn wild_of(index: u8) -> Option<Plant> {
    Plant::all().nth((index as usize).checked_sub(pbd_core::farming::CROPS.len())?)
}

/// One row of the plant list for a regrown plant (`regrow-everything` 10).
fn wild_row(list: &mut ChildSpawnerCommands, kit: &UiKit, plant: Plant, icons: &ItemIcons) {
    let row = plant.row();
    list.spawn((plaque(kit, Set::Stone, 48.0), GuidePlant(wild_index(plant))))
        .insert(Node {
            align_items: AlignItems::Center,
            column_gap: px(4),
            height: px(22),
            padding: UiRect::axes(px(6), px(3)),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|line| {
            if let Some(icon) = icons.goods.get(row.good.index()) {
                line.spawn((
                    ImageNode::new(icon.clone()),
                    Node {
                        width: px(16),
                        height: px(16),
                        ..default()
                    },
                ));
            }
            line.spawn((
                text(sentence(&row.name()), 10.0, ui_kit::LABEL),
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
            ));
        });
}

/// A regrown plant's facts: its climates, its ground, how long it takes
/// and where its propagule comes from, read off its row and `regrow.ron`.
pub fn wild_facts(plant: Plant, regrow: &RegrowSettings) -> Vec<(Localized, Localized)> {
    use pbd_core::regrow::{Ground, Grows};
    let row = plant.row();
    let climates = row
        .climates
        .iter()
        .map(|c| c.name().into_string())
        .collect::<Vec<_>>()
        .join(", ");
    let ground = tr(match row.ground {
        Ground::Earth => "guide.plant.ground.earth",
        Ground::Sand => "guide.plant.ground.sand",
        Ground::EarthOrSand => "guide.plant.ground.earth_or_sand",
        Ground::EarthOrSnow => "guide.plant.ground.earth_or_snow",
        Ground::Bare => "guide.plant.ground.bare",
    });
    let days = format!("{}", regrow.days(plant));
    let from = tr(match row.grows {
        Grows::Tree(_) => "guide.plant.from_felling",
        Grows::Fern => "guide.plant.from_digging_ferns",
        Grows::Grass => "guide.plant.from_digging_grass",
    });
    vec![
        (tr("guide.plant.grows_in"), Localized::verbatim(climates)),
        (tr("guide.plant.planted_on"), ground),
        (
            tr("guide.plant.grown_in"),
            tr_with("guide.plant.days", &[("count", &days)]),
        ),
        (tr("guide.plant.seeds_from"), from),
    ]
}

/// A regrown plant's entry: icon and name, where it grows, its facts.
fn wild_entry(
    entry: &mut ChildSpawnerCommands,
    kit: &UiKit,
    icons: &ItemIcons,
    regrow: &RegrowSettings,
    plant: Plant,
) {
    let row = plant.row();
    entry
        .spawn(Node {
            column_gap: px(7),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|head| {
            if let Some(icon) = icons.goods.get(row.good.index()) {
                head.spawn((
                    ImageNode::new(icon.clone()),
                    Node {
                        width: px(48),
                        height: px(48),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
            head.spawn(
                KitText::new(tr(&format!("plant.{}.caps", row.code)), ui_kit::TITLE)
                    .shadow(ui_kit::INK)
                    .size(2),
            );
        });
    entry.spawn(text(tr("guide.grows_here"), 9.0, DIM));
    thumbnail(entry);
    entry
        .spawn(Node {
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|line| {
            line.spawn((
                plaque(kit, Set::Stone, 30.0),
                GuidePlantOnMap(wild_index(plant)),
            ))
            .with_children(|b| {
                b.spawn(plaque_label(Set::Stone, tr("guide.show_on_map")));
            });
        });
    entry.spawn((
        text(tr(&format!("plant.{}.entry", row.code)), 10.0, INK),
        Node {
            max_width: px(260),
            ..default()
        },
    ));
    entry
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: vec![GridTrack::px(60.0), GridTrack::flex(1.0)],
            row_gap: px(1),
            column_gap: px(5),
            ..default()
        })
        .with_children(|grid| {
            for (key, value) in wild_facts(plant, regrow) {
                grid.spawn(text(key, 9.0, DIM));
                grid.spawn((
                    text(value, 10.0, INK),
                    Node {
                        max_width: px(190),
                        ..default()
                    },
                ));
            }
        });
}

/// The crop a held good is the seed or the produce of.
pub fn crop_of_good(good: pbd_core::goods::Good) -> Option<Crop> {
    Crop::of_seed(good).or_else(|| Crop::all().find(|c| c.row().produce == good))
}

/// J opens the guide from the world and closes it again. `PreUpdate` after
/// `menu::toggle`, before the world's readers, like every key a menu owns.
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut page: ResMut<GuidePage>,
    hotbar: Option<Res<Hotbar>>,
) {
    if !keys.just_pressed(KeyCode::KeyJ) {
        return;
    }
    match *screen {
        Screen::Playing => {
            match hotbar.and_then(|h| h.held()).map(|s| s.item) {
                Some(Item::Fish(species)) => {
                    page.species = species;
                    page.book = Book::Fish;
                }
                Some(Item::Good(good)) => {
                    if let Some(crop) = crop_of_good(good) {
                        page.crop = crop.index() as u8;
                        page.book = Book::Plants;
                    } else if let Some(plant) = Plant::of_good(good) {
                        page.crop = wild_index(plant);
                        page.book = Book::Plants;
                    }
                }
                _ => {}
            }
            *screen = Screen::Guide;
        }
        Screen::Guide => *screen = Screen::Playing,
        // The other pages hold the keyboard for themselves (the name field
        // types a J), so J means nothing there.
        _ => {}
    }
}

/// A species or plant row pressed: turn to its entry.
pub fn press(
    rows: Query<(&Interaction, &MenuAction), Changed<Interaction>>,
    plants: Query<(&Interaction, &GuidePlant), Changed<Interaction>>,
    mut page: ResMut<GuidePage>,
) {
    for (interaction, action) in &rows {
        if let (Interaction::Pressed, MenuAction::Species(index)) = (interaction, action) {
            page.species = *index;
        }
    }
    for (interaction, plant) in &plants {
        if *interaction == Interaction::Pressed {
            page.crop = plant.0;
        }
    }
}

/// A tab pressed: open its book.
pub fn tab(
    tabs: Query<(&Interaction, &GuideTab), Changed<Interaction>>,
    mut page: ResMut<GuidePage>,
) {
    for (interaction, tab) in &tabs {
        if *interaction == Interaction::Pressed && page.book != tab.0 {
            page.book = tab.0;
        }
    }
}

/// A crop's facts as the entry lists them, read off the crop's row and its
/// tuning, never written twice (`plant-guide` design P2).
pub fn plant_facts(crop: Crop, farm: &FarmSettings) -> Vec<(Localized, Localized)> {
    let row = crop.row();
    let tuning = farm.of(crop);
    let climates = row
        .climates
        .iter()
        .map(|c| c.name().into_string())
        .collect::<Vec<_>>()
        .join(", ");
    let days = format!("{}", tuning.days);
    vec![
        (tr("guide.plant.grows_in"), Localized::verbatim(climates)),
        (
            tr("guide.plant.ripe_in"),
            tr_with("guide.plant.days", &[("count", &days)]),
        ),
        (
            tr("guide.plant.gives"),
            tr_with(
                "guide.plant.yield",
                &[
                    ("item", &sentence(&row.produce.name())),
                    ("count", &tuning.produce),
                ],
            ),
        ),
        (
            tr("guide.plant.seeds_back"),
            tr_with(
                "guide.plant.yield",
                &[
                    ("item", &sentence(&row.seed.name())),
                    ("count", &tuning.seeds),
                ],
            ),
        ),
        (tr("guide.plant.seeds_from"), seeds_from(crop)),
        // `crop-water` design 5: where it grows best, and how long it lasts
        // dry; the exact curve is the wiki's.
        (tr("guide.plant.water"), water_best(farm)),
        (
            tr("guide.plant.dry"),
            tr_with(
                "guide.plant.withers_in",
                &[("count", &format!("{}", farm.water.dry_hours))],
            ),
        ),
    ]
}

/// The moisture band a crop grows best in, as whole percents.
pub fn water_best(farm: &FarmSettings) -> Localized {
    let (low, high) = farm.water.best_band();
    let pct = |m: f32| format!("{:.0}", m * 100.0);
    tr_with(
        "guide.plant.water_best",
        &[("low", &pct(low)), ("high", &pct(high))],
    )
}

/// Where a crop's seeds turn up: tilled grass where it grows, and the
/// desert's sand too when the desert's climate is one of its own (the rule
/// `sprouts_seed` digs by), or a wild plant picked.
pub fn seeds_from(crop: Crop) -> Localized {
    let sand = sprouts_seed(Material::DesertSand) && crop.grows_in(Climate::of(Biome::Desert));
    tr(if sand {
        "guide.plant.from_grass_or_sand"
    } else {
        "guide.plant.from_grass"
    })
}

/// Fill the open page: the counts down the list and the entry beside it.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    mut commands: Commands,
    screen: Res<Screen>,
    page: Res<GuidePage>,
    fauna: Res<FaunaConfig>,
    body: Res<Body>,
    icons: Res<ItemIcons>,
    save: Option<Res<WorldSave>>,
    mut entry: Query<(Entity, &mut ScrollPosition), With<GuideEntry>>,
    mut counts: Query<(&GuideCount, &mut Text)>,
    kit: Res<UiKit>,
    (farm, regrow): (Res<FarmConfig>, Option<Res<pbd_app::config::RegrowConfig>>),
    mut tabs: Query<(&GuideTab, &mut Plaque)>,
    mut lists: Query<(&GuideList, &mut Node)>,
    mut seen: Local<Option<std::collections::BTreeMap<u16, pbd_app::saves::CatchRecord>>>,
) {
    if *screen != Screen::Guide {
        return;
    }
    // The save changes nearly every frame in play; rebuild only on a new
    // catch, or the kit text never lives long enough to be laid out.
    let now = save.as_ref().map(|s| s.catches.clone());
    let saved = *seen != now;
    if saved {
        *seen = now;
    }
    if !screen.is_changed() && !page.is_changed() && !saved {
        return;
    }
    let catches = save.as_ref().map(|s| &s.catches);
    for (count, mut label) in &mut counts {
        let n = catches
            .and_then(|c| c.get(&count.0))
            .map_or(0, |record| record.count);
        label.0 = if n == 0 { "-".into() } else { format!("x{n}") };
    }
    for (tab, mut plaque) in &mut tabs {
        let on = tab.0 == page.book;
        if plaque.latched != on {
            plaque.latched = on;
        }
    }
    for (list, mut node) in &mut lists {
        let display = if list.0 == page.book {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    if page.book == Book::Plants {
        let Ok((entry, mut scrolled)) = entry.single_mut() else {
            return;
        };
        if page.is_changed() || screen.is_changed() {
            scrolled.0 = Vec2::ZERO;
        }
        if let Some(crop) = Crop::all().nth(page.crop as usize) {
            commands.entity(entry).despawn_children();
            commands.entity(entry).with_children(|entry| {
                plant_entry(entry, &kit, &icons, &farm.0, crop);
            });
        } else if let Some(plant) = wild_of(page.crop) {
            let regrow = regrow.as_deref().map_or_else(Default::default, |r| r.0);
            commands.entity(entry).despawn_children();
            commands.entity(entry).with_children(|entry| {
                wild_entry(entry, &kit, &icons, &regrow, plant);
            });
        }
        return;
    }
    let roster = fauna.0.roster(&body.0);
    let Some(species) = roster.get(page.species as usize) else {
        return;
    };
    let Ok((entry, mut scrolled)) = entry.single_mut() else {
        return;
    };
    // A new entry is read from its top.
    if page.is_changed() || screen.is_changed() {
        scrolled.0 = Vec2::ZERO;
    }
    let record = catches.and_then(|c| c.get(&page.species)).copied();
    let facts = guide_facts(species, &fauna.0.fishing);
    commands.entity(entry).despawn_children();
    commands.entity(entry).with_children(|entry| {
        entry
            .spawn(Node {
                column_gap: px(7),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|head| {
                if let Some(icon) = icons.fish.get(page.species as usize) {
                    head.spawn((
                        ImageNode::new(icon.clone()),
                        Node {
                            width: px(48),
                            height: px(48),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                }
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                })
                .with_children(|words| {
                    words.spawn(
                        KitText::new(species.caps_name(), ui_kit::TITLE)
                            .shadow(ui_kit::INK)
                            .size(2),
                    );
                    let from = match &species.from {
                        Origin::Tenebris(kind) => tr_with("guide.from_tenebris", &[("kind", kind)]),
                        Origin::New => tr("guide.new"),
                    };
                    words.spawn(text(from, 9.0, AMBER));
                    let caught = match record {
                        Some(r) if r.count > 0 => {
                            tr_with("guide.caught", &[("count", &r.count), ("best", &r.best_cm)])
                        }
                        _ => tr("guide.not_caught"),
                    };
                    words.spawn(text(caught, 10.0, INK));
                });
            });
        // Where it spawns now (design F3): the base, dimmed, with the mask
        // over it, compass north up as the map draws it.
        entry.spawn(text(tr("guide.spawns_now"), 9.0, DIM));
        thumbnail(entry);
        entry
            .spawn(Node {
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|row| {
                row.spawn((plaque(&kit, Set::Stone, 30.0), GuideShowOnMap(page.species)))
                    .with_children(|b| {
                        b.spawn(plaque_label(Set::Stone, tr("guide.show_on_map")));
                    });
            });
        entry.spawn((
            text(species.entry(), 10.0, INK),
            Node {
                max_width: px(260),
                ..default()
            },
        ));
        entry
            .spawn(Node {
                display: Display::Grid,
                grid_template_columns: vec![GridTrack::px(60.0), GridTrack::flex(1.0)],
                row_gap: px(1),
                column_gap: px(5),
                ..default()
            })
            .with_children(|grid| {
                for (key, value) in facts {
                    grid.spawn(text(key, 9.0, DIM));
                    grid.spawn(text(value, 10.0, INK));
                }
            });
        entry.spawn((
            text(
                tr_with("guide.tip", &[("tip", &species.tip())]),
                10.0,
                AMBER,
            ),
            Node {
                max_width: px(260),
                ..default()
            },
        ));
    });
}

/// The range thumbnail: the dimmed base with a mask over it, compass north
/// up as the map draws it.
fn thumbnail(entry: &mut ChildSpawnerCommands) {
    entry
        .spawn((
            Node {
                width: px(THUMB_W),
                height: px(THUMB_H),
                flex_shrink: 0.0,
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(ui_kit::WELL),
            BackgroundColor(Color::srgb(0.03, 0.07, 0.13)),
        ))
        .with_children(|thumb| {
            let full = || Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100.0),
                height: percent(100.0),
                ..default()
            };
            thumb.spawn((
                ImageNode {
                    color: ui_kit::MAP_DIM,
                    flip_y: true,
                    ..default()
                },
                full(),
                GuideThumbBase,
            ));
            thumb.spawn((
                ImageNode {
                    flip_y: true,
                    ..default()
                },
                full(),
                GuideThumbMask,
            ));
        });
}

/// A crop's entry: its icon and name, where it grows on the planet, and its
/// facts (`plant-guide` design P2).
fn plant_entry(
    entry: &mut ChildSpawnerCommands,
    kit: &UiKit,
    icons: &ItemIcons,
    farm: &FarmSettings,
    crop: Crop,
) {
    let row = crop.row();
    entry
        .spawn(Node {
            column_gap: px(7),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|head| {
            if let Some(icon) = icons.goods.get(row.produce.index()) {
                head.spawn((
                    ImageNode::new(icon.clone()),
                    Node {
                        width: px(48),
                        height: px(48),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
            head.spawn(
                KitText::new(tr(&format!("crop.{}.caps", row.code)), ui_kit::TITLE)
                    .shadow(ui_kit::INK)
                    .size(2),
            );
        });
    entry.spawn(text(tr("guide.grows_here"), 9.0, DIM));
    thumbnail(entry);
    entry
        .spawn(Node {
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|line| {
            line.spawn((
                plaque(kit, Set::Stone, 30.0),
                GuidePlantOnMap(crop.index() as u8),
            ))
            .with_children(|b| {
                b.spawn(plaque_label(Set::Stone, tr("guide.show_on_map")));
            });
        });
    entry.spawn((
        text(tr(&format!("crop.{}.entry", row.code)), 10.0, INK),
        Node {
            max_width: px(260),
            ..default()
        },
    ));
    entry
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: vec![GridTrack::px(60.0), GridTrack::flex(1.0)],
            row_gap: px(1),
            column_gap: px(5),
            ..default()
        })
        .with_children(|grid| {
            for (key, value) in plant_facts(crop, farm) {
                grid.spawn(text(key, 9.0, DIM));
                grid.spawn((
                    text(value, 10.0, INK),
                    Node {
                        max_width: px(190),
                        ..default()
                    },
                ));
            }
        });
}

/// Put the built pictures in the open entry's thumbnail: the base once the
/// map has it, and the species' mask once `fish_map` has built it.
pub fn thumbs(
    screen: Res<Screen>,
    page: Res<GuidePage>,
    raster: Option<Res<MapRaster>>,
    fish: Option<Res<FishMaps>>,
    plants: Option<Res<PlantMaps>>,
    mut bases: Query<&mut ImageNode, (With<GuideThumbBase>, Without<GuideThumbMask>)>,
    mut masks: Query<&mut ImageNode, (With<GuideThumbMask>, Without<GuideThumbBase>)>,
) {
    if *screen != Screen::Guide {
        return;
    }
    let base = raster.and_then(|r| r.base.clone()).unwrap_or_default();
    let mask = match page.book {
        Book::Fish => fish.and_then(|f| f.mask(page.species)),
        Book::Plants => plants.and_then(|p| p.mask(page.crop)),
    }
    .unwrap_or_default();
    for mut node in &mut bases {
        if node.image != base {
            node.image = base.clone();
        }
    }
    for mut node in &mut masks {
        if node.image != mask {
            node.image = mask.clone();
        }
    }
}

/// "Show on map": the map, zoomed out to the whole planet, with this
/// species' fish overlay (design F4).
pub fn show_on_map(
    buttons: Query<(&Interaction, &GuideShowOnMap), Changed<Interaction>>,
    mut screen: ResMut<Screen>,
    mut choice: ResMut<MapChoice>,
    mut view: ResMut<MapView>,
) {
    for (interaction, button) in &buttons {
        if *interaction == Interaction::Pressed && *screen == Screen::Guide {
            choice.overlay = MapOverlay::Fish(button.0);
            // The widest view: `MapView::clamped` takes it to the planet.
            view.px_per_turn = 1.0;
            *screen = Screen::Map;
        }
    }
}

/// A plant's "Show on map": the whole planet with where that crop grows
/// (`plant-guide` design P4).
pub fn show_plant_on_map(
    buttons: Query<(&Interaction, &GuidePlantOnMap), Changed<Interaction>>,
    mut screen: ResMut<Screen>,
    mut choice: ResMut<MapChoice>,
    mut view: ResMut<MapView>,
) {
    for (interaction, button) in &buttons {
        if *interaction == Interaction::Pressed && *screen == Screen::Guide {
            choice.overlay = MapOverlay::Plant(button.0);
            view.px_per_turn = 1.0;
            *screen = Screen::Map;
        }
    }
}

/// How far a scroll area can scroll, logical px, by last frame's layout.
fn scroll_room(node: &ComputedNode) -> f32 {
    (node.content_size.y - node.size.y + node.scrollbar_size.y).max(0.0) * node.inverse_scale_factor
}

/// The wheel scrolls the pane under the pointer, and a press or drag on a
/// pane's groove scrolls it to the cursor. Each groove shows only while its
/// pane overflows, its grip as far down as the pane is scrolled.
#[allow(clippy::type_complexity)]
pub fn scroll(
    screen: Res<Screen>,
    mut wheel: MessageReader<MouseWheel>,
    mut panes: Query<(
        &GuideScroll,
        &mut ScrollPosition,
        &ComputedNode,
        &RelativeCursorPosition,
    )>,
    mut tracks: Query<
        (
            &GuideTrack,
            &Interaction,
            &RelativeCursorPosition,
            &ComputedNode,
            &mut Node,
        ),
        Without<GuideKnob>,
    >,
    mut knobs: Query<(&GuideKnob, &mut Node), Without<GuideTrack>>,
) {
    if *screen != Screen::Guide {
        wheel.clear();
        return;
    }
    let dy: f32 = wheel
        .read()
        .map(|w| match w.unit {
            MouseScrollUnit::Line => w.y * 24.0,
            MouseScrollUnit::Pixel => w.y,
        })
        .sum();
    for (pane, mut at, computed, cursor) in &mut panes {
        let room = scroll_room(computed);
        if dy != 0.0 && cursor.cursor_over {
            at.0.y = (at.0.y - dy).clamp(0.0, room);
        }
        for (track, interaction, pointer, groove, mut node) in &mut tracks {
            if track.0 != pane.0 {
                continue;
            }
            let display = if room > 0.0 {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            let tall = groove.size.y * groove.inverse_scale_factor;
            let run = (tall - KNOB_HEIGHT).max(1.0);
            if room > 0.0
                && *interaction == Interaction::Pressed
                && let Some(c) = pointer.normalized
            {
                // Normalised is centred on the node: -0.5 at the top.
                let y = c.y + 0.5;
                at.0.y = ((y * tall - KNOB_HEIGHT / 2.0) / run).clamp(0.0, 1.0) * room;
            }
            let share = if room > 0.0 {
                (at.0.y / room).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let top = px(share * (tall - KNOB_HEIGHT).max(0.0));
            for (knob, mut node) in &mut knobs {
                if knob.0 == pane.0 && node.top != top {
                    node.top = top;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::inventory::SLOTS;

    /// J from the world opens the guide on the fish in the selected slot, and
    /// J again closes it.
    #[test]
    fn j_opens_the_guide_on_the_fish_in_hand() {
        let mut hotbar = Hotbar::default();
        assert_eq!(hotbar.give(Item::Fish(3), 1), 0);
        let slot = (0..SLOTS)
            .find(|i| hotbar.get(*i).is_some_and(|s| s.item == Item::Fish(3)))
            .expect("the fish went in");
        hotbar.select(slot);
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Screen::Playing)
            .init_resource::<GuidePage>()
            .insert_resource(hotbar)
            .add_systems(Update, open);
        let tap_j = |app: &mut App| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.release(KeyCode::KeyJ);
            keys.clear();
            keys.press(KeyCode::KeyJ);
            app.update();
        };
        tap_j(&mut app);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Guide);
        assert_eq!(app.world().resource::<GuidePage>().species, 3);
        tap_j(&mut app);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
    }

    /// "Show on map" opens the map on that species' fish overlay
    /// (`climate-and-fish-maps` 0.4).
    #[test]
    fn show_on_map_opens_the_map_on_the_species_fish_layer() {
        let mut app = App::new();
        app.insert_resource(Screen::Guide)
            .init_resource::<MapChoice>()
            .init_resource::<MapView>()
            .add_systems(Update, show_on_map);
        app.world_mut()
            .spawn((Interaction::Pressed, GuideShowOnMap(5)));
        app.update();
        assert_eq!(*app.world().resource::<Screen>(), Screen::Map);
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Fish(5)
        );
    }

    /// "Show on map" on a plant opens the map on its plant overlay, and
    /// leaving the map clears it (`plant-guide` 2.2).
    #[test]
    fn show_plant_on_map_opens_and_leaving_clears() {
        let mut app = App::new();
        app.insert_resource(Screen::Guide)
            .init_resource::<MapChoice>()
            .init_resource::<MapView>()
            .add_systems(Update, show_plant_on_map);
        app.world_mut()
            .spawn((Interaction::Pressed, GuidePlantOnMap(3)));
        app.update();
        assert_eq!(*app.world().resource::<Screen>(), Screen::Map);
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Plant(3)
        );
        app.insert_resource(Screen::Playing)
            .add_systems(Update, super::super::map_screen::clear_fish);
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::None
        );
    }

    /// A tab press opens its book (`plant-guide` 1.1).
    #[test]
    fn a_tab_press_switches_the_book() {
        let mut app = App::new();
        app.init_resource::<GuidePage>().add_systems(Update, tab);
        app.world_mut()
            .spawn((Interaction::Pressed, GuideTab(Book::Plants)));
        app.update();
        assert_eq!(app.world().resource::<GuidePage>().book, Book::Plants);
    }

    /// J with a seed in hand opens the Plants tab on its crop (1.3).
    #[test]
    fn j_opens_the_plants_tab_on_the_seed_in_hand() {
        let mut hotbar = Hotbar::default();
        let seed = pbd_core::goods::Good::CHILI_SEED;
        assert_eq!(hotbar.give(Item::Good(seed), 1), 0);
        let slot = (0..SLOTS)
            .find(|i| hotbar.get(*i).is_some_and(|s| s.item == Item::Good(seed)))
            .expect("the seed went in");
        hotbar.select(slot);
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Screen::Playing)
            .init_resource::<GuidePage>()
            .insert_resource(hotbar)
            .add_systems(Update, open);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyJ);
        app.update();
        let page = *app.world().resource::<GuidePage>();
        assert_eq!(*app.world().resource::<Screen>(), Screen::Guide);
        assert_eq!(page.book, Book::Plants);
        assert_eq!(page.crop as usize, pbd_core::farming::Crop::CHILI.index());
    }

    /// The facts come from the crop's tuning, and only a crop of the
    /// desert's climate names desert sand (1.2).
    #[test]
    fn plant_facts_read_the_tuning_and_only_hot_crops_name_sand() {
        let farm = FarmSettings::default();
        for crop in Crop::all() {
            let facts = plant_facts(crop, &farm);
            assert_eq!(facts.len(), 7);
            assert_eq!(facts[5].1.clone().into_string(), "Best at 55 to 75%");
            assert_eq!(facts[6].1.clone().into_string(), "Withers in 24 hours");
            let ripe = facts[1].1.clone().into_string();
            assert!(ripe.contains(&format!("{}", farm.of(crop).days)), "{ripe}");
            let sand = seeds_from(crop) == tr("guide.plant.from_grass_or_sand");
            assert_eq!(
                sand,
                crop.grows_in(Climate::of(Biome::Desert)),
                "{}",
                crop.row().code
            );
        }
    }

    /// A pane taller than its window scrolls under the wheel only while the
    /// pointer is over it, no further than its content, and its groove shows
    /// with the grip moved down (`climate-and-fish-maps` 0.3).
    #[test]
    fn the_wheel_scrolls_the_pane_under_the_pointer() {
        use bevy::input::mouse::MouseWheel;
        let mut app = App::new();
        app.insert_resource(Screen::Guide)
            .add_message::<MouseWheel>()
            .add_systems(Update, scroll);
        let computed = ComputedNode {
            size: Vec2::new(120.0, 250.0),
            content_size: Vec2::new(120.0, 650.0),
            inverse_scale_factor: 1.0,
            ..default()
        };
        let over = |on: bool| RelativeCursorPosition {
            cursor_over: on,
            ..default()
        };
        let list = app
            .world_mut()
            .spawn((
                GuideScroll(Pane::List),
                ScrollPosition::default(),
                computed,
                over(true),
            ))
            .id();
        let entry = app
            .world_mut()
            .spawn((
                GuideScroll(Pane::Entry),
                ScrollPosition::default(),
                computed,
                over(false),
            ))
            .id();
        let track = app
            .world_mut()
            .spawn((
                GuideTrack(Pane::List),
                Interaction::None,
                RelativeCursorPosition::default(),
                ComputedNode {
                    size: Vec2::new(8.0, 250.0),
                    inverse_scale_factor: 1.0,
                    ..default()
                },
                Node {
                    display: Display::None,
                    ..default()
                },
            ))
            .id();
        let knob = app
            .world_mut()
            .spawn((GuideKnob(Pane::List), Node::default()))
            .id();
        let turn = |app: &mut App, y: f32| {
            app.world_mut().write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y,
                window: Entity::PLACEHOLDER,
            });
            app.update();
        };
        turn(&mut app, -3.0);
        let at = |app: &App, e| app.world().get::<ScrollPosition>(e).unwrap().0.y;
        assert_eq!(at(&app, list), 72.0, "three lines down");
        assert_eq!(at(&app, entry), 0.0, "the pane not under the pointer");
        assert_eq!(
            app.world().get::<Node>(track).unwrap().display,
            Display::Flex,
            "the groove shows while the list overflows"
        );
        assert_ne!(app.world().get::<Node>(knob).unwrap().top, px(0));
        turn(&mut app, -100.0);
        assert_eq!(at(&app, list), 400.0, "no further than the content");
        turn(&mut app, 100.0);
        assert_eq!(at(&app, list), 0.0);
    }
}
