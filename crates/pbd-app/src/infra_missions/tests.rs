use super::*;
use crate::economy::{EconomyConfig, EconomyPlugin, purse_of};
use crate::missions::{Did, MissionsPlugin};
use crate::saves::{create, list};
use crate::town_missions::TownMissions;
use pbd_core::economy::coins::Purse;
use pbd_core::missions::Kind;
use pbd_core::missions::town::{TOWN_MISSIONS_ID, TOWN_MISSIONS_KIND, TOWN_MISSIONS_SCHEMA};

fn config() -> EconomyConfig {
    EconomyConfig::parse(
        include_str!("../../../../assets/config/values.ron"),
        include_str!("../../../../assets/config/trade.ron"),
        include_str!("../../../../assets/config/jobs.ron"),
    )
    .unwrap()
}

fn temporary(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pbd-infra-missions-{name}-{}-{}",
        std::process::id(),
        crate::saves::now_unix_s()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The game's three trees and the town jobs over `save`, without a window.
fn app(save: WorldSave) -> App {
    let (recipes, _) = crate::config::recipe_book();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(recipes)
        .insert_resource(FaunaConfig(
            ron::from_str(include_str!("../../../../assets/config/fauna.ron")).unwrap(),
        ))
        .insert_resource(HusbandryConfig(Default::default()))
        .insert_resource(save)
        .insert_resource(Hotbar::default())
        .insert_resource(config())
        .add_plugins((MissionsPlugin, EconomyPlugin));
    app.update();
    app
}

fn infra(app: &App) -> &InfraMissions {
    app.world().resource::<InfraMissions>()
}

fn did(app: &mut App, kind: Kind, what: &str, count: u32) {
    app.world_mut().write_message(Did::new(kind, what, count));
    app.update();
}

/// A town record with `done` done, `counts` open and `focus`.
fn town_record(done: &[&str], counts: &[(&str, u32)], focus: Option<&str>) -> TownRecord {
    let mut progress = Progress::default();
    for id in done {
        progress.done.insert(id.to_string());
    }
    for (id, n) in counts {
        progress.counts.insert(id.to_string(), vec![*n]);
    }
    progress.focus = focus.map(str::to_string);
    TownRecord {
        opened: 3,
        progress,
    }
}

/// Task 2.2: no record before the town tree's first job; the tree opens
/// with it, and the town record is not changed by the opening.
#[test]
fn the_tree_opens_with_the_first_job() {
    let mut app = app(WorldSave::memory_only());
    assert!(!infra(&app).is_open());
    did(&mut app, Kind::Reach, "town", 1);
    assert!(app.world().resource::<TownMissions>().is_open());
    assert!(!infra(&app).is_open(), "not before the first job");
    assert!(record_of(app.world().resource::<WorldSave>()).is_none());
    // The first job handed in (as the town tree records it).
    {
        let mut town = app.world_mut().resource_mut::<TownMissions>();
        let p = town.progress_mut().unwrap();
        for id in ["meet", "first-trade", "first-job"] {
            p.done.insert(id.into());
        }
    }
    did(&mut app, Kind::Talk, "4:0", 1);
    assert!(infra(&app).is_open());
    assert!(infra(&app).opened_toast);
    let save = app.world().resource::<WorldSave>();
    let record = record_of(save).expect("the record is written");
    let chain = &app.world().resource::<InfraChain>().0;
    assert_eq!(
        record.progress.current(chain).map(|m| m.id.as_str()),
        Some("grinder")
    );
}

/// Task 2.3: a world whose town record has "Pave it" done and "Join a town"
/// open opens with both as they were, pays nothing, and keeps its town
/// record as it was. A world reopened reads its own record.
#[test]
fn a_world_with_roads_done_keeps_them_and_pays_nothing() {
    let root = temporary("migrate");
    let slot = create(&root, "Roads", 5).unwrap();
    let town = town_record(
        &[
            "meet",
            "first-trade",
            "first-job",
            "grinder",
            "crush",
            "mixer",
            "gravel",
            "mark",
            "pave",
        ],
        &[("join", 0)],
        Some("join"),
    );
    {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let mut purse = Purse::new(140);
        for id in ["grinder", "crush", "mixer", "gravel", "mark", "pave"] {
            purse.paid.insert(format!("{TOWN_MISSIONS_KIND}:{id}"));
        }
        let lines = vec![
            StoredRecord::of(PURSE_KIND, PURSE_ID, PURSE_SCHEMA, &purse),
            StoredRecord::of(
                TOWN_MISSIONS_KIND,
                TOWN_MISSIONS_ID,
                TOWN_MISSIONS_SCHEMA,
                &town,
            ),
        ];
        save.store(&Author::Player(0), lines).unwrap();
        save.note_record_kinds(&[
            (PURSE_KIND, PURSE_SCHEMA),
            (TOWN_MISSIONS_KIND, TOWN_MISSIONS_SCHEMA),
        ]);
        save.drain();
    }
    let old = WorldSave::open(root.clone(), list(&root)[0].clone());
    let town_done = town.progress.done.clone();
    let mut app = app(old);
    {
        let save = app.world().resource::<WorldSave>();
        let record = record_of(save).expect("migrated on open");
        for id in ["grinder", "crush", "mixer", "gravel", "mark", "pave"] {
            assert!(record.progress.is_done(id), "{id}");
        }
        assert!(!record.progress.is_done("join"));
        assert_eq!(record.progress.focus.as_deref(), Some("join"));
        assert_eq!(purse_of(save).coins, 140, "nothing paid twice");
        // The town record keeps every mission it had done, the moved ones
        // too, unread (a rollback build reads them); the town tree's own
        // count drops the open counts of ids it no longer has.
        let kept = crate::town_missions::record_of(save).unwrap();
        assert_eq!(
            kept.progress.done, town_done,
            "the town record keeps its done"
        );
    }
    // Joining a town finishes "Join a town" and pays it, once.
    did(&mut app, Kind::Pave, "joined", 1);
    assert!(infra(&app).progress().unwrap().is_done("join"));
    assert_eq!(app.world().resource::<Economy>().purse.coins, 200);
    app.world_mut().resource_mut::<WorldSave>().drain();
    drop(app);
    let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
    let record = record_of(&reopened).unwrap();
    assert!(record.progress.is_done("join"));
    assert_eq!(purse_of(&reopened).coins, 200);
    let _ = std::fs::remove_dir_all(&root);
}

/// Task 3.2 in the game: a site set out and finished, raised by the
/// planner, count Lay a plot and Raise a building.
#[test]
fn a_site_counts_lay_a_plot_and_raise_a_building() {
    let mut save = WorldSave::memory_only();
    let town = town_record(&["meet", "first-trade", "first-job", "grinder"], &[], None);
    save.store(
        &Author::Player(0),
        vec![StoredRecord::of(
            TOWN_MISSIONS_KIND,
            TOWN_MISSIONS_ID,
            TOWN_MISSIONS_SCHEMA,
            &town,
        )],
    )
    .unwrap();
    let mut app = app(save);
    assert!(infra(&app).is_open());
    did(&mut app, Kind::Site, "cottage", 1);
    assert!(infra(&app).progress().unwrap().is_done("plot"));
    did(&mut app, Kind::Raise, "cottage", 1);
    assert!(infra(&app).progress().unwrap().is_done("raise"));
}
