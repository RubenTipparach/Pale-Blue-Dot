//! `land-transport` task 3.25: cars built only at a finished rail yard,
//! onto its own track, the pack paid in the same line; the spur laid once
//! and never taken up; a car good from before the yards kept and usable.

use super::*;
use crate::construction::{SiteShown, chart_site};
use crate::missions::RecipeLocks;
use pbd_core::building::presets::Presets;
use pbd_core::building::site::{SiteBody, SiteChart, Size};
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Slots, Stack};
use pbd_core::locale::tr;
use pbd_core::rail::train::{self, CarKind};
use std::collections::BTreeMap;

fn world() -> World {
    let mut world = World::new();
    world.insert_resource(WorldSave::memory_only());
    let mut fleet = crate::vehicles::Fleet::new(Default::default());
    fleet.spawned = true;
    world.insert_resource(fleet);
    world.insert_resource(Rails {
        loaded: Some(0),
        ..Rails::default()
    });
    world.insert_resource(crate::planet::PlanetRenderFrame::default());
    world.insert_resource(Hotbar(Slots::new()));
    world.insert_resource(Messages::<crate::missions::Did>::default());
    world.insert_resource(crate::config::recipe_book().0);
    world.insert_resource(RecipeLocks::default());
    world.insert_resource(Sites::default());
    world.insert_resource(Builds::default());
    world.init_resource::<YardOrder>();
    world
}

/// A rail-yard site set out on a cell clear of the pentagons; `built`
/// stands every piece of it.
fn yard_site(world: &mut World, built: bool) -> u64 {
    let preset = Presets::shipped();
    let plan = preset.get(yard::PRESET).unwrap().plan(Size::Small);
    let origin = pbd_core::roads::nearest_key(bevy::math::Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let body = SiteBody {
        name: "blueprint.preset.rail-yard".into(),
        preset: Some((yard::PRESET.into(), Size::Small)),
        plan,
        chart: SiteChart {
            origin,
            turn: 0,
            base: 10,
        },
        marked: BTreeMap::new(),
        scaffold: Default::default(),
        cleared: false,
        wall: None,
        bill: pbd_core::building::site::BILL_CEMENT,
        well: None,
        aqueduct: None,
        yard: None,
        shipyard: None,
        hangar: None,
    };
    let (patch, charted) = chart_site(&body).expect("the yard charts");
    if built {
        let mut builds = world.resource_mut::<Builds>();
        for (_, p) in &charted {
            builds.pieces.insert(p.id(), p.clone());
        }
    }
    world.resource_mut::<Sites>().by_id.insert(
        1,
        SiteShown {
            body,
            patch,
            charted,
        },
    );
    1
}

fn give(world: &mut World, code: &str) {
    let recipe = world
        .resource::<crate::config::Recipes>()
        .0
        .get(code)
        .unwrap()
        .clone();
    let mut bar = world.resource_mut::<Hotbar>();
    for (item, n) in recipe.inputs {
        assert_eq!(bar.0.give(item, n), 0);
    }
}

fn count(world: &World, item: Item) -> u32 {
    world.resource::<Hotbar>().0.count(item)
}

/// An unfinished yard builds nothing and takes nothing; finished, it lays
/// its spur out of its door once, and a wagon built there stands on that
/// track by the door with the pack paid in the same stored line.
#[test]
fn a_car_is_built_only_at_a_finished_yard_onto_its_own_track() {
    let mut w = world();
    let site = yard_site(&mut w, false);
    give(&mut w, "wagon");
    let planks = Item::Good(Good::PLANKS);
    let before = count(&w, planks);
    let y = yards_of(&w).pop().unwrap();
    assert!(!y.working);
    assert_eq!(lay_spur(&mut w, &y), None, "no spur before it is finished");
    assert_eq!(
        build_car(&mut w, site, "wagon"),
        Err(yard::Refused::Unfinished.text())
    );
    assert_eq!(count(&w, planks), before, "nothing taken");
    // Finished: the spur, once.
    let site = yard_site(&mut w, true);
    let y = yards_of(&w).pop().unwrap();
    assert!(y.working);
    let spur = lay_spur(&mut w, &y).expect("the yard lays its track");
    assert_eq!(lay_spur(&mut w, &y), None, "laid once");
    {
        let rails = w.resource::<Rails>();
        let t = &rails.tracks[&spur].track;
        assert_eq!(t.cells[0], y.outside, "from the door");
        assert!(t.len() >= 2);
        assert_eq!(t.cells[..], y.spur()[..t.len()]);
        let saved = track::tracks(&w.resource::<WorldSave>().records);
        assert_eq!(saved.len(), 1, "written on the durable path");
    }
    // Locked: refused, nothing taken.
    w.resource_mut::<RecipeLocks>()
        .0
        .insert("wagon".into(), "A freight car".into());
    assert!(build_car(&mut w, site, "wagon").is_err());
    assert_eq!(count(&w, planks), before);
    w.resource_mut::<RecipeLocks>().0.clear();
    let car = build_car(&mut w, site, "wagon").expect("built");
    assert_eq!(count(&w, planks), before - 12, "paid");
    assert_eq!(
        count(&w, Item::Good(Good::by_code("wagon").unwrap())),
        0,
        "the car is on the track, not in the pack"
    );
    let save = w.resource::<WorldSave>();
    let trains = train::trains(&save.records);
    assert_eq!(trains.len(), 1);
    assert_eq!(trains[0].track, spur);
    assert_eq!(trains[0].cars[0].id, car);
    assert_eq!(trains[0].cars[0].kind, CarKind::Wagon);
    assert_eq!(
        save.carried.as_ref().map(|s| s.count(planks)),
        Some(before - 12),
        "the pack in the same line"
    );
    // A car's good is never made at the workbench.
    let recipes = &w.resource::<crate::config::Recipes>().0;
    assert!(recipes.at("workbench").all(|r| yard::car_of(r).is_none()));
    assert_eq!(recipes.at(pbd_core::station::RAIL_YARD).count(), 3);
}

/// The spur's cells cannot be taken up; with no track at the door a car
/// is refused.
#[test]
fn the_spur_stays_and_no_track_means_no_car() {
    let mut w = world();
    let site = yard_site(&mut w, true);
    let y = yards_of(&w).pop().unwrap();
    give(&mut w, "wagon");
    assert_eq!(
        build_car(&mut w, site, "wagon"),
        Err(yard::Refused::NoTrack.text())
    );
    let spur = lay_spur(&mut w, &y).unwrap();
    w.resource_mut::<Hotbar>()
        .0
        .set(0, Some(Stack::new(Item::Good(Good::RAIL_TRACK), 1)));
    assert_eq!(
        super::super::take_up_cell(&mut w, spur, true),
        Err(tr("rail.yard.spur"))
    );
    assert_eq!(
        super::super::take_up_cell(&mut w, spur, false),
        Err(tr("rail.yard.spur"))
    );
    assert_eq!(count(&w, Item::Good(Good::RAIL_TRACK)), 1, "nothing given");
}

/// A save holding a tank engine made at the workbench before rail yards
/// keeps it, and it is still set down on any track by hand.
#[test]
fn a_car_made_before_rail_yards_is_kept_and_set_down() {
    let mut w = world();
    let site = yard_site(&mut w, true);
    let y = yards_of(&w).pop().unwrap();
    let spur = lay_spur(&mut w, &y).unwrap();
    let engine = Good::by_code("tank-engine").unwrap();
    {
        let mut bar = w.resource_mut::<Hotbar>();
        bar.0.set(0, Some(Stack::new(Item::Good(engine), 1)));
        bar.0.select(0);
    }
    let line = w.resource::<Rails>().tracks[&spur].line.clone();
    let (on, tangent) = line.at(line.length() * 0.5);
    super::super::set_down(&mut w, CarKind::TankEngine, on, tangent).expect("set down by hand");
    assert_eq!(count(&w, Item::Good(engine)), 0);
    let _ = site;
}
