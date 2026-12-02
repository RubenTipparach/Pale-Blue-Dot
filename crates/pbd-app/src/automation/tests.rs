//! `early-automation` in the world: the host's settle, saves, the switches
//! on the line.

use super::*;
use crate::saves::WorldSave;
use pbd_core::edits::Edit;
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Slots};
use pbd_core::station::record_id;

fn clock_at(seconds: f64) -> crate::sky::Sun {
    let mut clock = pbd_core::daylight::Clock::at_hour(12.0);
    clock.seconds = seconds;
    crate::sky::Sun {
        clock,
        running: false,
    }
}

/// Run the power tick and the settle at each world second given.
fn ticked(save: WorldSave, seconds: &[f64]) -> (WorldSave, AutomationNow, PowerNow) {
    let mut app = App::new();
    app.insert_resource(save)
        .insert_resource(clock_at(seconds[0]))
        .insert_resource(crate::config::Recipes(
            pbd_core::station::RecipeFile::default().resolve().unwrap(),
        ))
        .init_resource::<PowerNow>()
        .init_resource::<AutomationNow>()
        .add_systems(Update, (crate::power::tick, settle).chain());
    for &s in seconds {
        app.world_mut()
            .resource_mut::<crate::sky::Sun>()
            .clock
            .seconds = s;
        app.update();
    }
    let now = app.world_mut().remove_resource::<AutomationNow>().unwrap();
    let power = app.world_mut().remove_resource::<PowerNow>().unwrap();
    let save = app.world_mut().remove_resource::<WorldSave>().unwrap();
    (save, now, power)
}

/// A cell and the cells about it, on the planet's own grid.
fn cells() -> (u32, u32, u32) {
    let here = pbd_core::roads::nearest_key(Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
    let n = pbd_core::roads::neighbours(here);
    (here, n[0], n[1])
}

/// CLAUDE.md, "Saved games survive every change" (design 8, 16.6): a
/// world from before automation opens and plays with every byte of its
/// journal and identity as they were, and writes nothing; a grinder with a
/// hopper, a bin, a standing order and a hired hand runs on its own, and
/// what it made, its order and a lever come back after a restart.
#[test]
fn an_old_save_opens_unchanged_and_keeps_a_hopper_a_bin_and_a_lever() {
    let root = std::env::temp_dir().join(format!("pbd-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Automated", 32).unwrap();
    let identity_path = root.join(&slot.id).join(crate::saves::IDENTITY);
    let mut identity = crate::saves::format::Identity::legacy(32, 1);
    identity.tools = 1;
    std::fs::write(&identity_path, identity.to_ron()).unwrap();
    // An old build's chest and forge queue, byte for byte.
    let line = Record {
        kind: STATION_KIND.into(),
        id: record_id(5, 150),
        schema: pbd_core::station::STATION_SCHEMA,
        body: r#"(station:"forge",jobs:[])"#.into(),
    }
    .line(&Author::Player(0));
    let log_path = root.join(&slot.id).join("edits.v1.log");
    std::fs::write(&log_path, format!("77 200 0\n{line}")).unwrap();
    let (log_before, identity_before) = (
        std::fs::read(&log_path).unwrap(),
        std::fs::read(&identity_path).unwrap(),
    );
    let save = WorldSave::open(root.clone(), slot.clone());
    let base = pbd_core::daylight::Clock::at_hour(10.0).seconds;
    let (save, now, _) = ticked(save, &[base, base + 11.0, base + 22.0]);
    assert!(now.pieces.is_empty());
    save.drain();
    drop(save);
    assert_eq!(std::fs::read(&log_path).unwrap(), log_before, "the journal");
    assert_eq!(
        std::fs::read(&identity_path).unwrap(),
        identity_before,
        "the identity"
    );
    // A grinder at work: its hopper over it, its bin beside it, a hired
    // hand by day, a standing order for crushed stone; and a lever.
    let (grinder, bin, lever) = cells();
    let mut save = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
    for (cell, layer, material) in [
        (grinder, 151, Material::Grinder),
        (grinder, 152, Material::Hopper),
        (bin, 151, Material::Bin),
        (lever, 151, Material::Lever),
    ] {
        assert!(save.accept(
            Edit {
                cell,
                layer,
                material,
            },
            None,
            &Slots::default(),
        ));
    }
    let id = record_id(grinder, 151);
    let book = pbd_core::station::RecipeFile::default().resolve().unwrap();
    let order =
        auto::set_order(Material::Grinder, grinder, 151, book.get("crushed-stone")).unwrap();
    let day = (base / f64::from(pbd_core::daylight::DAY_S)) as u64;
    let hand = auto::hand_record(
        id,
        &auto::HiredHand {
            person: 9,
            paid_to_day: day + 1,
        },
    );
    let mut hopper = Hold::sized(settings().hopper_slots.into());
    auto::give(&mut hopper, Item::Good(Good::by_code("stone").unwrap()), 10);
    let filled = crate::chests::record(grinder, 152, &hopper);
    let off = auto::set_switch(Material::Lever, lever, 151, false).unwrap();
    save.store(&Author::Player(0), vec![order, hand, filled, off])
        .unwrap();
    let (save, now, power) = ticked(save, &[base, base + 10.0, base + 20.0]);
    assert_eq!(
        now.layout.hopper_of.get(&id),
        Some(&record_id(grinder, 152))
    );
    assert_eq!(
        now.status.get(&id),
        Some(&Status::HopperEmpty),
        "it ran dry"
    );
    let crushed = Item::Good(Good::CRUSHED_STONE);
    let made = auto::count(&read_store(&save, record_id(bin, 151)), crushed);
    assert_eq!(made, 15, "five jobs of 4 s by hand in 20 s");
    assert!(
        power.open.contains(&record_id(lever, 151)),
        "the lever cuts"
    );
    // The settle's lines name the chain.
    save.drain();
    drop(save);
    let text = String::from_utf8(std::fs::read(&log_path).unwrap()).unwrap();
    assert!(text.contains("@wauto:chain/"), "{text}");
    let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
    assert_eq!(
        auto::count(&read_store(&reopened, record_id(bin, 151)), crushed),
        15
    );
    assert_eq!(
        auto::order_of(&reopened.records, id).as_deref(),
        Some("crushed-stone")
    );
    assert!(!auto::switch_on(&reopened.records, record_id(lever, 151)));
    assert_eq!(
        reopened
            .records
            .get(STATION_KIND, record_id(5, 150))
            .unwrap()
            .body,
        r#"(station:"forge",jobs:[])"#,
        "the old record as it was"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A store's size is its piece's; a chest keeps its twenty.
#[test]
fn a_hopper_is_a_small_chest() {
    let mut save = WorldSave::memory_only();
    let (a, b, _) = cells();
    for (cell, material) in [(a, Material::Hopper), (b, Material::Chest)] {
        assert!(save.accept(
            Edit {
                cell,
                layer: 160,
                material,
            },
            None,
            &Slots::default(),
        ));
    }
    assert_eq!(crate::chests::read(&save, a, 160).slots.len(), 4);
    assert_eq!(crate::chests::read(&save, b, 160).slots.len(), 20);
    assert!(is_store(Material::Bin));
    assert!(!is_store(Material::Chute));
}

/// A chute placed level is refused with its words and nothing is placed;
/// one a layer down is taken. A fence is refused in an Explorer world.
#[test]
fn a_level_chute_and_an_explorer_fence_are_refused() {
    let mut save = WorldSave::memory_only();
    let (bin, chute, hopper) = cells();
    for (cell, layer, material) in [(bin, 160, Material::Bin), (hopper, 160, Material::Hopper)] {
        assert!(save.accept(
            Edit {
                cell,
                layer,
                material,
            },
            None,
            &Slots::default(),
        ));
    }
    // `hopper` beside `bin`? Use whatever lies within the chute's reach.
    let near = pbd_core::power::within(bin, 2, &pbd_core::roads::neighbours);
    assert!(near.contains_key(&hopper));
    let refused = may_place(&save, None, Material::Chute, chute, 160);
    assert!(refused.is_err(), "level");
    let mut low = WorldSave::memory_only();
    for (cell, layer, material) in [(bin, 161, Material::Bin), (hopper, 160, Material::Hopper)] {
        assert!(low.accept(
            Edit {
                cell,
                layer,
                material,
            },
            None,
            &Slots::default(),
        ));
    }
    assert!(may_place(&low, None, Material::Chute, chute, 161).is_ok());
    assert!(may_place(&save, None, Material::ElectricFence, chute, 160).is_err());
}

/// `infrastructure-missions` 3.5: a windmill and a water mill set after the
/// world opened are raised as the missions' `rise` and `flow` by the power
/// tick and [`raise_events`]; what stood at the opening is not.
#[test]
fn a_windmill_and_a_water_mill_set_are_mission_events() {
    use crate::missions::Did;
    use pbd_core::missions::Kind as M;
    let (here, a, b) = cells();
    let mut save = WorldSave::memory_only();
    assert!(save.accept(
        Edit {
            cell: b,
            layer: 151,
            material: Material::Windmill,
        },
        None,
        &Slots::default(),
    ));
    let base = pbd_core::daylight::Clock::at_hour(10.0).seconds;
    let mut app = App::new();
    app.insert_resource(save)
        .insert_resource(clock_at(base))
        .insert_resource(crate::config::Recipes(
            pbd_core::station::RecipeFile::default().resolve().unwrap(),
        ))
        .init_resource::<PowerNow>()
        .add_message::<Did>()
        .add_systems(
            Update,
            crate::power::tick.run_if(resource_exists::<WorldSave>),
        )
        .add_plugins(plugin);
    app.update();
    for (cell, material) in [(here, Material::Windmill), (a, Material::WaterMill)] {
        assert!(app.world_mut().resource_mut::<WorldSave>().accept(
            Edit {
                cell,
                layer: 151,
                material,
            },
            None,
            &Slots::default(),
        ));
    }
    app.world_mut()
        .resource_mut::<crate::sky::Sun>()
        .clock
        .seconds = base + 2.0;
    app.update();
    let messages = app.world().resource::<Messages<Did>>();
    let got: Vec<_> = messages
        .iter_current_update_messages()
        .map(|d| (d.0.kind, d.0.what.clone()))
        .collect();
    assert!(got.contains(&(M::Rise, "windmill".into())), "{got:?}");
    assert!(got.contains(&(M::Flow, "water-mill".into())), "{got:?}");
    assert_eq!(
        got.iter().filter(|(k, _)| *k == M::Rise).count(),
        1,
        "the windmill at the opening is not counted"
    );
}
