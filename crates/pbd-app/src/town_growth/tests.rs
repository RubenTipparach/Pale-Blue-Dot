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

/// Task 4.4: a weathered template house is drawn weathered and dark; one
/// empty `dark_days` is dark; a lived-in one as laid.
#[test]
fn empty_houses_go_dark_and_weathered_ones_swap_textures() {
    let t = tunables();
    let houses: Vec<growth::House> = (0..3)
        .map(|id| growth::House {
            id,
            beds: t.template_beds,
            template: true,
        })
        .collect();
    let mut life = growth::first_life(SiteKind::Village, &houses[..1], 2, 0, 7, t);
    life.weathered.insert(1);
    life.empty_days.insert(2, t.dark_days);
    let looks = house_looks(&life, &houses, t);
    assert_eq!(looks.get(&0), None, "lived in");
    assert!(looks[&1].weathered && looks[&1].dark);
    assert!(!looks[&2].weathered && looks[&2].dark);
    life.empty_days.insert(2, t.dark_days - 1);
    assert_eq!(house_looks(&life, &houses, t).get(&2), None, "not dark yet");
}

/// Task 4.2: a house mission's line names the family it is for, from the
/// locale file's list.
#[test]
fn a_house_missions_line_names_its_family() {
    let t = tunables();
    let mut save = WorldSave::memory_only();
    let towns = towns(76, SiteKind::Village, 2);
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 1);
    let mut life = life_of(&save, 76).unwrap();
    life.wants = vec![growth::WantKind::House];
    let record = Record::of(LIFE_KIND, 76, SCHEMA, &life);
    save.store(&Author::Creation, vec![record]).unwrap();
    let values = crate::economy::EconomyConfig::load().values;
    let job = want_jobs(&save, 76, t, &values)
        .into_iter()
        .find(|j| j.thing.starts_with("house"))
        .unwrap();
    let (_, family) = growth::split_family(&job.thing);
    let name = crate::economy::family_name(family.unwrap()).to_string();
    assert!(!name.is_empty() && !name.contains("town_growth"), "{name}");
    let line = crate::economy::job_line(&job, &[], &towns).to_string();
    assert!(line.contains(&name), "{line}");
    for n in 0..growth::FAMILY_NAMES as u32 {
        let name = crate::economy::family_name(n).to_string();
        assert!(!name.contains('.'), "town_growth.family.{n} is in the file");
    }
}

/// Task 4.4: boundary stones stand round the claim's edge, on the ground,
/// the baked stone, none where there is no plan.
#[test]
fn boundary_stones_ring_the_claim() {
    let t = tunables();
    let config = crate::planet::terrain_config();
    let mut save = WorldSave::memory_only();
    let towns = towns(77, SiteKind::Village, 2);
    assert!(boundary_stones(&save, &towns.held[0], config).is_empty());
    step_towns(&mut save, &towns, &Sites::default(), &BTreeMap::new(), t, 1);
    let plan = plan_of(&save, 77).unwrap();
    let stones = boundary_stones(&save, &towns.held[0], config);
    assert!(stones.len() <= growth::BOUNDARY_STONES);
    let edge = (plan.radius as f32 + 0.5) * growth::CELL_M;
    for s in &stones {
        assert_eq!(s.model, growth::BOUNDARY_STONE);
        let along = s.up.angle_between(Vec3::Y) * config.radius_m;
        assert!(
            (along - edge).abs() < 0.05,
            "{along} m out, the edge at {edge}"
        );
        assert!(s.at.length() >= config.radius_m + config.sea_level_m);
    }
    let baked = crate::builds::committed_props().unwrap();
    let (mesh, row) = &baked[growth::BOUNDARY_STONE];
    assert_eq!(row.texture, "stone");
    assert_eq!(mesh.uvs.len(), mesh.positions.len());
}

/// Design 14.5: a taken node's site is set out on a plot of the town's
/// plan, once, and a node built before sites (the board's stopgap) gets
/// its site with every piece standing. A record without sites reads.
#[test]
fn a_taken_node_is_set_out_on_its_plot_and_a_built_one_stands() {
    use crate::builds::{Builds, patch_round};
    use pbd_core::town_growth::tree::{Growth, TREE_KIND, TREE_SCHEMA};
    use pbd_core::town_growth::{GROWTH_LAYOUT, PLAN_KIND, Plot, PlotKind, SCHEMA};
    let direction = Vec3::new(0.3, 0.5, 0.8).normalize();
    let patch = patch_round(direction, 40.0);
    let k = |d: Vec3| u64::from(patch.keys[patch.nearest(d.normalize()).unwrap()]);
    let house_cell = k(direction);
    let civic_cell = k(direction + Vec3::new(0.0, 0.0, 0.003));
    assert_ne!(house_cell, civic_cell);
    let mut save = WorldSave::memory_only();
    let towns = towns(74, SiteKind::Village, 2);
    let plan = TownPlan {
        centre: 74,
        radius: 8,
        plots: vec![
            Plot {
                cells: vec![house_cell],
                kind: PlotKind::House,
                by: None,
            },
            Plot {
                cells: vec![civic_cell],
                kind: PlotKind::Civic,
                by: None,
            },
        ],
        streets: Vec::new(),
        growth_layout: GROWTH_LAYOUT,
    };
    let mut g = Growth {
        now: Some("weaver".into()),
        ..Default::default()
    };
    g.built.insert("well".into());
    save.store(
        &Author::Creation,
        vec![
            Record::of(PLAN_KIND, 74, SCHEMA, &plan),
            Record::of(TREE_KIND, 74, TREE_SCHEMA, &g),
        ],
    )
    .unwrap();
    let mut builds = Builds::default();
    let presets = crate::construction::load().presets;
    let set = sites::set_out_sites(&mut save, &towns, &mut builds, &presets, |_| Some(170));
    assert_eq!(set.len(), 2, "the weaver's house and the well");
    let g = tree::stored(&save, 74);
    assert_eq!(
        g.sites["weaver"].cell as u64, house_cell,
        "a house on a house plot"
    );
    assert_eq!(
        g.sites["well"].cell as u64, civic_cell,
        "the well on the civic plot"
    );
    assert_eq!(
        sites::owner_of(&save, g.sites["weaver"].site),
        Some((74, "weaver".into()))
    );
    // The built well stands whole; the weaver's house waits for the hammer.
    assert!(!builds.pieces.is_empty(), "the well's pieces stand");
    // Once only.
    assert!(
        sites::set_out_sites(&mut save, &towns, &mut builds, &presets, |_| Some(170)).is_empty()
    );
}
