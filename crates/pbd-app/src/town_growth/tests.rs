use super::*;
use pbd_core::settlement::record::{Building, Town};
use pbd_core::sites::{Site, SiteKind};

fn house(name: &str) -> Building {
    ron::from_str(&format!(
        "(name: \"{name}\", kit: \"timber\", cells: [], floor: 0, storeys: 1, tall: 3, \
         doors: [], windows: [], roof: \"gable\", pitch: 0.5, chimney: None, stair_cells: [])"
    ))
    .unwrap()
}

fn towns(site: u32, kind: SiteKind, houses: usize) -> Towns {
    let town = Town {
        site,
        template: "village".into(),
        layout: 1,
        terrace: 0,
        anchor: (0, 0),
        cells: Vec::new(),
        levels: Vec::new(),
        buildings: (0..houses)
            .map(|i| house(&format!("Timber house {i}")))
            .chain([house("The smithy")])
            .collect(),
        over_sea: Vec::new(),
    };
    let site = Site {
        id: site,
        kind,
        direction: Vec3::Y,
        name: "Holbrook".into(),
        capital: false,
        home: false,
        pinned: false,
        river: false,
    };
    Towns::holding(vec![Held { site, town }], vec![])
}

/// Task 3.8 and the migration: an old world's town, met for the first
/// time, gets both records from the world's creation at its stage with its
/// people; nothing is stepped on that day, and a reload reads them back.
#[test]
fn an_old_worlds_town_starts_where_it_is() {
    let t = tunables();
    let mut save = WorldSave::memory_only();
    let towns = towns(70, SiteKind::Village, 4);
    let raised = step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 3);
    assert!(raised.is_empty());
    let life = life_of(&save, 70).expect("a town_life record");
    assert_eq!(life.stage, Stage::Village);
    assert_eq!(life.people(), 4 * t.template_beds * 2 / 3);
    assert_eq!(life.evaluated_through, 3);
    let plan = plan_of(&save, 70).expect("a town_plan record");
    assert_eq!(plan.radius, t.claim(Stage::Village));
    assert_eq!(plan.growth_layout, growth::GROWTH_LAYOUT);
    // Met again the same day: nothing new is written.
    let before = save.records.len();
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 3);
    assert_eq!(save.records.len(), before);
}

/// Task 3.5 in the game: each world day steps the town once through the
/// steward, as the world; days missed while played are all stepped, and a
/// food want goes on the board.
#[test]
fn the_steward_steps_each_day_once_and_posts_wants() {
    let t = tunables();
    let mut save = WorldSave::memory_only();
    let towns = towns(71, SiteKind::Village, 3);
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 0);
    // Ten days on with nothing sold: the week's store runs low.
    step_towns(
        &mut save,
        &towns,
        &Sites::default(),
        &BTreeMap::new(),
        t,
        10,
    );
    let life = life_of(&save, 71).unwrap();
    assert_eq!(life.evaluated_through, 10);
    assert!(life.wants.contains(&growth::WantKind::Food));
    assert_eq!(
        Steward::of(&save.records).evaluated_through[growth::PROCESS],
        10
    );
    let cfg = crate::economy::EconomyConfig::load();
    let jobs = want_jobs(&save, 71, t, &cfg.values);
    assert!(!jobs.is_empty());
    assert!(jobs.len() <= t.open_wants as usize);
    // The town's record is the world's, not the player's: a player's line
    // never touched it, so the next day's proposal is taken.
    assert!(!save.yields.has_record(LIFE_KIND, 71));
}

/// Task 3.8 in the game: a town met for the first time gets its first
/// plots by the layout rule on its own footprint, never on a lane or a
/// building, and they are kept as laid.
#[test]
fn a_town_met_first_gets_its_first_plots() {
    use pbd_core::settlement::record::{Top, TownCell};
    let t = tunables();
    let mut save = WorldSave::memory_only();
    let mut towns = towns(72, SiteKind::Village, 2);
    let town = &mut towns.held[0].town;
    for r in -5..=5 {
        for c in -5..=5 {
            let key = (100_000 + (c + 50) * 1000 + (r + 50)) as u32;
            let top = (r == 0).then_some(Top::Dirt);
            town.cells.push(TownCell(c, r, key, 0, top));
        }
    }
    town.buildings[0].cells = vec![[1, 1], [2, 1]];
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 1);
    let plan = plan_of(&save, 72).unwrap();
    assert!(!plan.plots.is_empty());
    let lane: BTreeSet<u64> = (-5..=5)
        .map(|c| u64::from((100_000 + (c + 50) * 1000 + 50) as u32))
        .collect();
    for p in &plan.plots {
        assert!(p.by.is_none());
        assert!(p.cells.iter().all(|c| !lane.contains(c)));
    }
    // The next day leaves them where they are.
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 2);
    assert_eq!(plan_of(&save, 72).unwrap().plots, plan.plots);
}

/// The power want's mission: a town newly lined raises once; the towns
/// lined when the world opened raise nothing.
#[test]
fn a_line_into_town_is_raised_once_when_new() {
    let mut seen = None;
    assert!(lines_new(&mut seen, 1, &BTreeSet::from([3])).is_empty());
    assert_eq!(lines_new(&mut seen, 1, &BTreeSet::from([3, 5])), vec![5]);
    assert!(lines_new(&mut seen, 1, &BTreeSet::from([3, 5])).is_empty());
    // A new opening starts again.
    assert!(lines_new(&mut seen, 2, &BTreeSet::from([3, 5, 7])).is_empty());
}

/// The street want's mission: a paved cell counts for the towns whose plan
/// marked it, and a player's plan edit does not stop the day's step.
#[test]
fn a_marked_street_paved_counts_for_its_town() {
    let t = tunables();
    let mut save = WorldSave::memory_only();
    let towns = towns(73, SiteKind::Village, 2);
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 1);
    let mut plan = plan_of(&save, 73).unwrap();
    plan.streets = vec![4242];
    let record = Record::of(PLAN_KIND, 73, SCHEMA, &plan);
    save.store(&Author::Player(0), vec![record]).unwrap();
    let anchors = [(73, Vec3::Y), (74, Vec3::X)];
    assert_eq!(streets_paved(&save, &anchors, 4242), vec![73]);
    assert!(streets_paved(&save, &anchors, 4243).is_empty());
    // Unpaved, it is wanted.
    assert_eq!(unpaved_streets(&save, &plan), 1);
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 2);
    let life = life_of(&save, 73).unwrap();
    assert_eq!(life.evaluated_through, 2);
    assert!(life.wants.contains(&growth::WantKind::Street));
}
