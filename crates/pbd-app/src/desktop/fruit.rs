//! Picking the trees' fruit (`flora-v2` design 12.5): F on a fruiting tree
//! takes what hangs on it. Which tree bears what, and how much the season
//! keeps, is the tree draw's own rule (`pbd_core::flora::hanging_fruit`);
//! what was taken is a `fruit` record by the tree's cell, written with the
//! hands in one line, and the draw leaves a picked tree's hanging fruit out
//! until it grows back (`trees_taken`).

use super::farm::FarmNote;
use super::menu::Screen;
use bevy::prelude::*;
use pbd_app::hotbar::{Gained, How};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetFine, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_core::daylight::DAY_S;
use pbd_core::flora::{
    FRUIT_GOODS, FRUIT_RECORD, FRUIT_REGROW_DAYS, FRUIT_SCHEMA, FruitPicked, hanging_fruit,
};
use pbd_core::gather::{TREE_KIND, TreeTaken};
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::locale::{Localized, tr, tr_with};
use pbd_core::records::Record;

/// The fruiting tree the eye is on, as it stands.
struct OnTree {
    cell: u32,
    /// Its fruit, an index of `FRUIT_GOODS`.
    kind: usize,
    /// How many hang on it this season.
    hanging: u32,
    felled: bool,
    /// Picked bare: the days until it bears again.
    bare_for: Option<f64>,
    day: f64,
}

impl OnTree {
    /// Whether F takes something from it.
    fn has_fruit(&self) -> bool {
        !self.felled && self.bare_for.is_none() && self.hanging > 0
    }
}

/// The fruiting tree whose hanging fruit the eye ray meets nearest within
/// reach, by its cell (`fruit-aim`): the trunk and the leaves are not the
/// fruit.
fn fruit_on_ray(
    fine: &PlanetFine,
    scatter: &pbd_app::config::ScatterSettings,
    year: f64,
    eye: Vec3,
    look: Vec3,
) -> Option<u32> {
    let reach = pbd_core::aim::REACH_M;
    let toward = eye.normalize_or(Vec3::Y);
    let near = ((reach + 8.0) / planet_radius()).cos();
    let table = &pbd_app::planet::terrain_config().trees;
    let mut best: Option<(f32, u32)> = None;
    let records = fine.set.finest_records();
    for record in fine
        .set
        .finest_near(toward, reach + 8.0)
        .into_iter()
        .map(|i| &records[i])
    {
        let Some(up) = Vec3::from_slice(&record.direction_height[..3]).try_normalize() else {
            continue;
        };
        if up.dot(toward) < near
            || !pbd_core::flora::grows_tree(table, record.spare[0], record.metadata[1])
        {
            continue;
        }
        let biome = pbd_core::flora::tree_biome(record.metadata[1]);
        let points = pbd_core::flora::hanging_fruit_points(
            record.spare[0],
            biome,
            up.to_array(),
            planet_radius(),
            record.direction_height[3],
            year,
            scatter.fruit_chance,
        );
        for (centre, r) in points {
            // The ray against the fruit's sphere: the nearest crossing ahead.
            let to = Vec3::from(centre) - eye;
            let along = to.dot(look);
            let miss = to.length_squared() - along * along;
            if along < 0.0 || miss > r * r {
                continue;
            }
            let t = along - (r * r - miss).sqrt();
            if t <= reach && best.is_none_or(|(bt, _)| t < bt) {
                best = Some((t, record.key()));
            }
        }
    }
    best.map(|(_, key)| key)
}

/// The planted fruit tree the eye ray meets (`more-crops` design 3): a
/// grown one, standing, by its cell.
fn planted_fruit_tree(
    fine: &PlanetFine,
    save: &WorldSave,
    regrow: &pbd_core::regrow::RegrowSettings,
    now_s: f64,
    axe_logs: u16,
    eye: Vec3,
    look: Vec3,
) -> Option<(u32, pbd_core::regrow::Planted)> {
    let fruit_tree = |cell: u32| {
        save.planted(cell).is_some_and(|p| {
            p.kind().is_some_and(|k| k.row().fruit.is_some())
                && p.standing_tree(regrow, now_s, axe_logs)
        })
    };
    let cell = super::digging::tree_or_snag_on_ray(
        fine,
        eye,
        look,
        pbd_core::aim::REACH_M,
        fruit_tree,
        |_| false,
        fruit_tree,
    )?;
    Some((cell, save.planted(cell)?))
}

/// The fruiting tree on the eye ray, if one bears anything.
#[allow(clippy::too_many_arguments)]
fn on_tree(
    fine: &PlanetFine,
    save: &WorldSave,
    scatter: &pbd_app::config::ScatterSettings,
    gather: &pbd_app::config::GatherConfig,
    sun: Option<&pbd_app::sky::Sun>,
    eye: Vec3,
    look: Vec3,
) -> Option<OnTree> {
    let year = sun.map_or(0.0, |s| s.clock.year_fraction());
    let cell = fruit_on_ray(fine, scatter, year, eye, look)?;
    let record = &fine.set.finest_records()[fine.set.finest_index_of(cell)?];
    let day = sun.map_or(0.0, |s| s.clock.seconds / f64::from(DAY_S));
    let axis = Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y);
    let biome = pbd_core::flora::tree_biome(record.metadata[1]);
    let (kind, hanging) = hanging_fruit(
        record.spare[0],
        biome,
        axis.to_array(),
        planet_radius(),
        year,
        scatter.fruit_chance,
    )?;
    let felled = save
        .records
        .get(TREE_KIND, u64::from(cell))
        .and_then(|r| r.read::<TreeTaken>())
        .is_some_and(|t| t.logs >= gather.0.axe_logs);
    let bare_for = save
        .records
        .get(FRUIT_RECORD, u64::from(cell))
        .and_then(|r| r.read::<FruitPicked>())
        .filter(|p| p.bare_at(day))
        .map(|p| (p.day + FRUIT_REGROW_DAYS - day).max(0.0));
    Some(OnTree {
        cell,
        kind,
        hanging,
        felled,
        bare_for,
        day,
    })
}

/// A fruit's name as the prompt says it, many: "apples", "cherries"
/// (`item.<code>.many` in the locale file).
pub fn many(good: Good) -> Localized {
    tr(&format!("item.{}.many", good.code()))
}

/// Offer the fruit on the tree aimed at to the interact key.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn offer(
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    fine: Option<Res<PlanetFine>>,
    save: Option<Res<WorldSave>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    scatter: Option<Res<pbd_app::config::ScatterSettings>>,
    gather: Option<Res<pbd_app::config::GatherConfig>>,
    time: Res<Time>,
    mut interact: ResMut<Interact>,
    mut last: Local<(pbd_app::interact::Recheck, Option<Offer>)>,
    regrow: Option<Res<pbd_app::config::RegrowConfig>>,
) {
    let (Some(fine), Some(save), Some(scatter), Some(gather)) = (fine, save, scatter, gather)
    else {
        return;
    };
    if !walking.is_some_and(|w| w.active) {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let (eye, look) = (
        pbd_app::render_origin::local_of(frame.as_deref(), transform.translation()),
        transform.forward().as_vec3(),
    );
    let (recheck, offered) = &mut *last;
    if recheck.due(eye, look, fine.version, time.delta_secs()) {
        *offered = on_tree(&fine, &save, &scatter, &gather, sun.as_deref(), eye, look)
            .filter(OnTree::has_fruit)
            .and_then(|tree| Good::by_code(FRUIT_GOODS[tree.kind]))
            .map(|good| Offer::new(Act::PickFruit, many(good)))
            .or_else(|| {
                let settings = regrow.as_deref().map_or_else(Default::default, |r| r.0);
                let now_s = sun.as_deref().map_or(0.0, |s| s.clock.seconds);
                let (_, planted) = planted_fruit_tree(
                    &fine,
                    &save,
                    &settings,
                    now_s,
                    gather.0.axe_logs,
                    eye,
                    look,
                )?;
                let (good, _) = planted.fruit(&settings, now_s, gather.0.axe_logs)?;
                Some(Offer::new(Act::PickFruit, many(good)))
            });
    }
    if let Some(offer) = offered.clone() {
        interact.offer(offer);
    }
}

/// F on a tree: pick its fruit. After the husbandry hands, which take an F
/// they used, and before the farm's, so an F used here is not a crop's.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn pick(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    fine: Option<Res<PlanetFine>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    scatter: Option<Res<pbd_app::config::ScatterSettings>>,
    gather: Option<Res<pbd_app::config::GatherConfig>>,
    time: Res<Time>,
    (mut save, slots, note, mut gained, interact): (
        Option<ResMut<WorldSave>>,
        Option<ResMut<super::slots::Hotbar>>,
        Option<ResMut<FarmNote>>,
        MessageWriter<Gained>,
        Option<Res<Interact>>,
    ),
    regrow: Option<Res<pbd_app::config::RegrowConfig>>,
) {
    // A still capture has no walker, hands or gathering: nothing to pick.
    let (Some(scatter), Some(gather), Some(mut slots), Some(mut note)) =
        (scatter, gather, slots, note)
    else {
        return;
    };
    if !keys.just_pressed(KeyCode::KeyF) || *screen != Screen::Playing {
        return;
    }
    if !walking.is_some_and(|w| w.active && w.captured) {
        return;
    }
    if !pbd_app::interact::may(interact.as_deref(), Reader::Fruit) {
        return;
    }
    let (Some(fine), Some(save)) = (fine, save.as_deref_mut()) else {
        return;
    };
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let (eye, look) = (
        pbd_app::render_origin::local_of(frame.as_deref(), transform.translation()),
        transform.forward().as_vec3(),
    );
    let Some(tree) = on_tree(&fine, save, &scatter, &gather, sun.as_deref(), eye, look) else {
        // A planted fruit tree (`more-crops` design 3), or else the F is
        // someone else's.
        let settings = regrow.as_deref().map_or_else(Default::default, |r| r.0);
        let now_s = sun.as_deref().map_or(0.0, |s| s.clock.seconds);
        let Some((cell, planted)) =
            planted_fruit_tree(&fine, save, &settings, now_s, gather.0.axe_logs, eye, look)
        else {
            return;
        };
        keys.clear_just_pressed(KeyCode::KeyF);
        let wall_s = time.elapsed_secs();
        if let Some(left) = planted.bare_days(&settings, now_s) {
            note.say(
                wall_s,
                tr_with("fruit.grows_back", &[("days", &format!("{left:.0}"))]),
            );
            return;
        }
        let Some((good, count)) = planted.fruit(&settings, now_s, gather.0.axe_logs) else {
            return;
        };
        let item = Item::Good(good);
        let mut moved = slots.0.clone();
        let took = count - moved.give(item, count);
        if took == 0 {
            note.say(wall_s, tr("fruit.no_room"));
            return;
        }
        let body = pbd_core::regrow::Planted {
            picked_s: Some(now_s),
            ..planted
        };
        let line = Record::of(
            pbd_core::regrow::PLANT_KIND,
            u64::from(cell),
            pbd_core::regrow::PLANT_SCHEMA,
            &body,
        );
        if !save.store_with_hands(line, pbd_core::regrow::PLANT_SCHEMA, &moved) {
            error!("fruit BLOCKED: the save did not accept it");
            return;
        }
        slots.0 = moved;
        gained.write(Gained {
            item,
            count: took,
            how: How::Picked,
        });
        info!(
            "picked {took} {} from the planted tree at cell {cell}",
            good.code()
        );
        return;
    };
    keys.clear_just_pressed(KeyCode::KeyF);
    if tree.felled {
        return;
    }
    let wall_s = time.elapsed_secs();
    let (cell, kind, hanging, day) = (tree.cell, tree.kind, tree.hanging, tree.day);
    if let Some(left) = tree.bare_for {
        note.say(
            wall_s,
            tr_with("fruit.grows_back", &[("days", &format!("{left:.0}"))]),
        );
        return;
    }
    let Some(good) = Good::by_code(FRUIT_GOODS[kind]) else {
        return;
    };
    if hanging == 0 {
        note.say(wall_s, tr("fruit.no_ripe"));
        return;
    }
    let item = Item::Good(good);
    let mut moved = slots.0.clone();
    let left = moved.give(item, hanging as u16);
    let took = hanging as u16 - left;
    if took == 0 {
        note.say(wall_s, tr("fruit.no_room"));
        return;
    }
    let body = FruitPicked { day, took };
    let line = Record::of(FRUIT_RECORD, u64::from(cell), FRUIT_SCHEMA, &body);
    if !save.store_with_hands(line, FRUIT_SCHEMA, &moved) {
        error!("fruit BLOCKED: the save did not accept it");
        return;
    }
    slots.0 = moved;
    gained.write(Gained {
        item,
        count: took,
        how: How::Picked,
    });
    info!(
        "picked {took} {} from the tree at cell {cell} on day {day:.2}",
        FRUIT_GOODS[kind]
    );
}

/// `--pick-fruit FRAME` (`flora-v2` 9.6): a pick played with the player's
/// own inputs. Once the fine set has records under the walker, the nearest
/// hanging fruit within 40 m is chosen; the look turns onto it every frame
/// (the aim a player makes with the mouse) and W walks toward it until it is
/// within reach; then, on the FRAME-th frame after arriving, F is pressed,
/// and released on the next, and [`pick`] does the rest as it does for a
/// player: the record, the slots, the item's toast. Nothing is stored by
/// the script.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn pick_script(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    fine: Option<Res<PlanetFine>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    scatter: Option<Res<pbd_app::config::ScatterSettings>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut state: ResMut<pbd_app::walking::WalkingState>,
    mut count: Local<u32>,
    mut target: Local<Option<Vec3>>,
    mut arrived: Local<bool>,
) {
    let Some(press_at) = launch.pick_fruit else {
        return;
    };
    if !state.active {
        return;
    }
    state.scripted = true;
    state.captured = true;
    let (Some(fine), Some(scatter)) = (fine, scatter) else {
        return;
    };
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    if target.is_none() {
        // The fine set must stand round the walker, as for `scripted`.
        let under = fine
            .set
            .finest_records()
            .iter()
            .map(|r| {
                let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(Vec3::Y);
                d.angle_between(eye.normalize_or(Vec3::Y)) * planet_radius()
            })
            .fold(f32::MAX, f32::min);
        if under > 4.0 {
            return;
        }
        *count += 1;
        if *count < 30 {
            return;
        }
        let year = sun.as_deref().map_or(0.0, |s| s.clock.year_fraction());
        let table = &pbd_app::planet::terrain_config().trees;
        let mut best: Option<(f32, Vec3)> = None;
        for record in fine.set.finest_records() {
            if !pbd_core::flora::grows_tree(table, record.spare[0], record.metadata[1]) {
                continue;
            }
            let up = Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y);
            let points = pbd_core::flora::hanging_fruit_points(
                record.spare[0],
                pbd_core::flora::tree_biome(record.metadata[1]),
                up.to_array(),
                planet_radius(),
                record.direction_height[3],
                year,
                scatter.fruit_chance,
            );
            for (centre, _) in points {
                let centre = Vec3::from(centre);
                let d = (centre - eye).length();
                if d < 40.0 && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, centre));
                }
            }
        }
        let Some((d, centre)) = best else {
            if *count == 30 {
                warn!("PICK_SCRIPT no hanging fruit within 40 m");
            }
            return;
        };
        info!("PICK_SCRIPT going to a fruit {d:.2} m from the eye");
        *target = Some(centre);
        *count = 0;
    }
    let Some(centre) = *target else {
        return;
    };
    state.look_toward(centre - eye);
    let d = (centre - eye).length();
    if !*arrived {
        *count += 1;
        if d > pbd_core::aim::REACH_M - 1.0 && *count < 600 {
            keys.press(KeyCode::KeyW);
            return;
        }
        keys.release(KeyCode::KeyW);
        *arrived = true;
        *count = 0;
        info!("PICK_SCRIPT in reach, the fruit {d:.2} m from the eye");
    }
    *count += 1;
    if *count == press_at {
        keys.press(KeyCode::KeyF);
        info!("PICK_SCRIPT pressed F on frame {press_at} in reach");
    } else if *count == press_at + 1 {
        keys.release(KeyCode::KeyF);
    }
}

/// `--take-trees`: a capture's instrument (`flora-v2` 12.5). Once the fine set
/// stands round the camera, the three nearest fruiting trees in front of it
/// are marked picked today and the next twelve trees felled, as `fruit` and
/// `tree` records stored as the player's (the records a player's hands
/// write; the instrument's liberty is not walking to each). The draw then
/// leaves their fruit and the felled trees out. `--pick-trees` picks and
/// fells nothing.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn scripted(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    fine: Option<Res<PlanetFine>>,
    mut save: Option<ResMut<WorldSave>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    scatter: Option<Res<pbd_app::config::ScatterSettings>>,
    gather: Option<Res<pbd_app::config::GatherConfig>>,
    mut done: Local<u32>,
) {
    if !launch.take_trees || *done >= 30 {
        return;
    }
    let (Some(scatter), Some(gather)) = (scatter, gather) else {
        return;
    };
    let (Some(fine), Some(save)) = (fine, save.as_deref_mut()) else {
        return;
    };
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let (eye, look) = (
        pbd_app::render_origin::local_of(frame.as_deref(), transform.translation()),
        transform.forward().as_vec3(),
    );
    // The frames count once the fine set has records under the camera. A
    // set laid before the walker came to rest has none there: the trees
    // chosen from it were the nearest at its edge, 26 m and more away.
    let under = fine
        .set
        .finest_records()
        .iter()
        .map(|r| {
            let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(Vec3::Y);
            d.angle_between(eye.normalize_or(Vec3::Y)) * planet_radius()
        })
        .fold(f32::MAX, f32::min);
    if under > 4.0 {
        return;
    }
    *done += 1;
    if *done < 30 {
        // A few frames for the fine set to land round the camera.
        return;
    }
    let table = pbd_app::planet::terrain_config().trees;
    let day = sun
        .as_ref()
        .map_or(0.0, |s| s.clock.seconds / f64::from(DAY_S));
    let year = sun.as_ref().map_or(0.0, |s| s.clock.year_fraction());
    let mut trees: Vec<(f32, u32, bool)> = fine
        .set
        .finest_records()
        .iter()
        .filter(|r| pbd_core::flora::grows_tree(&table, r.spare[0], r.metadata[1]))
        .filter_map(|r| {
            let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(Vec3::Y);
            let at = d * (planet_radius() + r.direction_height[3]);
            let to = at - eye;
            let ahead = to.normalize_or(Vec3::ZERO).dot(look);
            let fruiting = hanging_fruit(
                r.spare[0],
                pbd_core::flora::tree_biome(r.metadata[1]),
                d.to_array(),
                planet_radius(),
                year,
                scatter.fruit_chance,
            )
            .is_some_and(|(_, n)| n > 0);
            (ahead > 0.5 && to.length() < 40.0).then_some((to.length(), r.key(), fruiting))
        })
        .collect();
    trees.sort_by(|a, b| a.0.total_cmp(&b.0));
    let picked: Vec<u32> = trees.iter().filter(|t| t.2).take(3).map(|t| t.1).collect();
    let felled_at: Vec<(f32, u32)> = trees
        .iter()
        .filter(|t| !picked.contains(&t.1))
        .take(if launch.pick_only { 0 } else { 12 })
        .map(|t| (t.0, t.1))
        .collect();
    let felled: Vec<u32> = felled_at.iter().map(|t| t.1).collect();
    info!(
        "TAKE_TREES felled at {:?} m, picked at {:?} m; eye {:.1} m from the centre, \
         the nearest finest record {:.1} m off; under the eye (along the ground, \
         height over it) {:?}; the set's anchor {:.1} m off, its finest ring {:?} m",
        felled_at.iter().map(|t| t.0.round()).collect::<Vec<_>>(),
        trees
            .iter()
            .filter(|t| picked.contains(&t.1))
            .map(|t| t.0.round())
            .collect::<Vec<_>>(),
        eye.length(),
        fine.set
            .finest_records()
            .iter()
            .map(|r| {
                let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(Vec3::Y);
                (d * (planet_radius() + r.direction_height[3]) - eye).length()
            })
            .fold(f32::MAX, f32::min),
        fine.set
            .finest_records()
            .iter()
            .map(|r| {
                let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(Vec3::Y);
                let along = d.angle_between(eye.normalize_or(Vec3::Y)) * planet_radius();
                (
                    along,
                    eye.length() - planet_radius() - r.direction_height[3],
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0)),
        fine.set.metres_from_anchor(eye),
        fine.set.rings()[3],
    );
    let mut records = Vec::new();
    for cell in &picked {
        let body = FruitPicked { day, took: 4 };
        records.push(Record::of(
            FRUIT_RECORD,
            u64::from(*cell),
            FRUIT_SCHEMA,
            &body,
        ));
    }
    for cell in &felled {
        let body = TreeTaken {
            logs: gather.0.axe_logs,
        };
        records.push(Record::of(
            TREE_KIND,
            u64::from(*cell),
            pbd_core::gather::TREE_SCHEMA,
            &body,
        ));
    }
    save.note_record_kinds(&[
        (FRUIT_RECORD, FRUIT_SCHEMA),
        (TREE_KIND, pbd_core::gather::TREE_SCHEMA),
    ]);
    save.store(&pbd_core::records::Author::Player(0), records);
    info!(
        "TAKE_TREES picked {picked:?} felled {felled:?} of {} trees in view",
        trees.len()
    );
}
