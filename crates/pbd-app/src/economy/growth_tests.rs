//! The growth tree at the board (`town-growth` design 14): the shop's
//! requests, the trade and hand-in hooks, and old saves.

use super::tests::{app, harbour, shop};
use super::*;
use crate::town_growth::tree::{Ask, Done, GrowthWhy, Row, board_rows, stored};
use pbd_core::town_growth::tree::{Refused, TREE_KIND};

fn give(app: &mut App, code: &str, n: u16) {
    let item = pbd_core::station::item_named(code).unwrap();
    app.world_mut()
        .resource_mut::<crate::hotbar::Hotbar>()
        .0
        .give(item, n);
}

fn count(app: &App, code: &str) -> u32 {
    let item = pbd_core::station::item_named(code).unwrap();
    app.world()
        .resource::<crate::hotbar::Hotbar>()
        .0
        .count(item)
}

/// Design 14.11: a save with no `town_growth` record opens unchanged; its
/// town reads as a fresh tree at its own people, and reading the board
/// writes nothing.
#[test]
fn an_old_save_opens_unchanged_and_picks_the_tree_up() {
    let mut app = app();
    let town = harbour(31);
    let save = app.world().resource::<WorldSave>();
    let before = save.records.len();
    assert!(!save.records.get(TREE_KIND, 31).is_some());
    let rows = board_rows(save, town.site, town.kind, 4);
    assert!(matches!(rows[0], Row::Heading(_)));
    // The two roots are open, ready to assemble.
    let takes: Vec<_> = rows
        .iter()
        .filter_map(|r| match r {
            Row::Button(_, Ask::Take(id), _) => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(takes, vec!["weaver".to_string(), "well".to_string()]);
    assert_eq!(app.world().resource::<WorldSave>().records.len(), before);
    assert_eq!(
        stored(app.world().resource::<WorldSave>(), 31),
        Default::default()
    );
    // The first request writes the record.
    shop(&mut app, |s| s.growth(&town, &Ask::Take("well".into()))).unwrap();
    assert!(
        app.world()
            .resource::<WorldSave>()
            .records
            .get(TREE_KIND, 31)
            .is_some()
    );
    let _ = &mut app;
}

/// Design 14.5 and 14.6 at the board: a piece is paid from the pack when
/// the stash is empty, a piece waits for what you bring, the bought rope
/// lets it finish, and the last piece pays coins and goodwill.
#[test]
fn an_assemble_job_is_built_at_the_board_and_pays() {
    let mut app = app();
    let town = harbour(32);
    give(&mut app, "stone", 12);
    shop(&mut app, |s| s.growth(&town, &Ask::Take("well".into()))).unwrap();
    for _ in 0..3 {
        assert_eq!(
            shop(&mut app, |s| s.growth(&town, &Ask::Place("well".into()))),
            Ok(Done::Ok)
        );
    }
    assert_eq!(count(&app, "stone"), 3);
    assert_eq!(
        shop(&mut app, |s| s.growth(&town, &Ask::Place("well".into()))),
        Err(Why::Growth(GrowthWhy::of(&Refused::NeedsBrought(
            "rope".into(),
            2
        ))))
    );
    // No coins for the rope yet.
    assert_eq!(
        shop(&mut app, |s| s.growth(&town, &Ask::BuyBring("well".into()))),
        Err(Why::Growth(GrowthWhy::of(&Refused::Coins(16))))
    );
    app.world_mut().resource_mut::<Economy>().purse.coins = 100;
    shop(&mut app, |s| s.growth(&town, &Ask::BuyBring("well".into()))).unwrap();
    assert_eq!(app.world().resource::<Economy>().purse.coins, 84);
    let done = shop(&mut app, |s| s.growth(&town, &Ask::Place("well".into()))).unwrap();
    assert!(matches!(done, Done::Built(ref r) if r.node == "well" && r.coins == 20));
    assert_eq!(app.world().resource::<Economy>().purse.coins, 104);
    let save = app.world().resource::<WorldSave>();
    assert!(stored(save, 32).built.contains("well"));
    assert!(goodwill_of(save, 32).points > 0);
}

/// Design 14.7: every good sold to the trader counts as trade, and a
/// building good's share goes to the stash.
#[test]
fn selling_counts_as_trade_and_building_goods_fill_the_stash() {
    let mut app = app();
    let town = harbour(33);
    app.world_mut()
        .resource_mut::<crate::hotbar::Hotbar>()
        .0
        .give(Item::Fish(2), 2);
    for _ in 0..2 {
        shop(&mut app, |s| s.sell(&town, "fish:perch")).unwrap();
    }
    let save = app.world().resource::<WorldSave>();
    let g = stored(save, 33);
    assert_eq!(g.traded, 2);
    assert!(g.stash.is_empty());
    // A basket of eight planks sold: two to the stash.
    let line = crate::town_growth::tree::traded_line(save, 33, &[("planks".into(), 8)]).unwrap();
    let g: pbd_core::town_growth::tree::Growth = line.read().unwrap();
    assert_eq!((g.traded, g.stash.get("planks")), (10, Some(&2)));
}

/// Design 14.8: growth gates nothing. No mission of any tree and no
/// research names a growth node or the growth record.
#[test]
fn growth_gates_no_mission_or_tech_node() {
    let dir = crate::config::config_dir();
    let tree = crate::town_growth::tree::tree();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !(name.contains("mission") || name.contains("tech") || name.contains("research")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(TREE_KIND), "{name} names the growth tree");
        for node in &tree.nodes {
            let key = format!("growth:{}", node.id);
            assert!(!text.contains(&key), "{name} waits on {key}");
        }
    }
}
