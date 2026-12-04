use super::*;
use crate::records::{Author, Proposal, Record, Records, YieldSet};

/// The shipped numbers with the power want open, as phase 5 plays it
/// (`early-power` design 16.4): the want's own rule is what these test.
fn t() -> Tunables {
    Tunables {
        power_want: true,
        ..Tunables::shipped()
    }
}

/// `early-power` design 16.4: while the build plays phase 4 a town at its
/// town stage has no power need and posts no power want; at phase 5 it has
/// both, with nothing else changed.
#[test]
fn the_power_want_waits_for_electricitys_phase() {
    let text = include_str!("../../../../assets/config/town_growth.ron");
    let phases = crate::phase::Phases::default();
    let four = Tunables::parse_at(text, &phases).unwrap();
    let five = Tunables::parse_at(text, &phases.at(5)).unwrap();
    assert!(!four.power_want && five.power_want);
    assert_eq!(
        Tunables::shipped().power_want,
        !crate::phase::Phases::shipped().want_later("power")
    );
    let (mut life, inputs) = town(24, 30);
    life.stage = Stage::Town;
    assert_eq!(needs(&life, &inputs, &four).power, None);
    assert_eq!(needs(&life, &inputs, &five).power, Some(0.0));
    assert!(!wants(&life, &inputs, &four).contains(&WantKind::Power));
    assert!(wants(&life, &inputs, &five).contains(&WantKind::Power));
}

/// A flat hex grid for the plot check: a key is axial (q, r).
struct Flat {
    streets: BTreeSet<u64>,
}

fn key(q: i64, r: i64) -> u64 {
    ((q + 1000) as u64) * 10_000 + (r + 1000) as u64
}

fn qr(k: u64) -> (i64, i64) {
    ((k / 10_000) as i64 - 1000, (k % 10_000) as i64 - 1000)
}

impl Grid for Flat {
    fn distance(&self, a: u64, b: u64) -> u32 {
        let ((aq, ar), (bq, br)) = (qr(a), qr(b));
        let (dq, dr) = (aq - bq, ar - br);
        ((dq.abs() + dr.abs() + (dq + dr).abs()) / 2) as u32
    }
    fn adjacent(&self, a: u64, b: u64) -> bool {
        self.distance(a, b) == 1
    }
    fn fronts_street(&self, cell: u64) -> bool {
        self.streets
            .iter()
            .any(|&s| s == cell || self.adjacent(s, cell))
    }
}

fn plan() -> TownPlan {
    TownPlan {
        centre: key(0, 0),
        radius: 8,
        plots: vec![Plot {
            cells: vec![key(1, 0)],
            kind: PlotKind::House,
            by: None,
        }],
        streets: vec![],
        growth_layout: GROWTH_LAYOUT,
    }
}

fn grid() -> Flat {
    Flat {
        streets: (-8..=8).map(|q| key(q, 2)).collect(),
    }
}

#[test]
fn the_shipped_tunables_validate_with_the_owners_stages() {
    let t = t();
    assert_eq!((t.village_at, t.town_at), (8, 24));
    assert_eq!(t.claim_cells, (8, 12, 16));
    let mut bad = t.clone();
    bad.town_at = 8;
    assert!(bad.validate().is_err());
    let mut bad = t.clone();
    bad.coins.remove(&WantKind::Wall);
    assert!(bad.validate().is_err());
}

/// Task 3.3: a plot is accepted, and refused for each reason.
#[test]
fn plot_check_refuses_each_case() {
    let (p, g, t) = (plan(), grid(), t());
    assert_eq!(plot_check(&[key(0, 1), key(1, 1)], &p, &g, &t), Ok(()));
    assert_eq!(plot_check(&[], &p, &g, &t), Err(PlotRefused::Empty));
    let big: Vec<u64> = (0..13).map(|q| key(q - 6, 1)).collect();
    assert_eq!(plot_check(&big, &p, &g, &t), Err(PlotRefused::TooBig));
    assert_eq!(
        plot_check(&[key(9, 1)], &p, &g, &t),
        Err(PlotRefused::OutsideClaim)
    );
    assert_eq!(
        plot_check(&[key(0, 1), key(3, 1)], &p, &g, &t),
        Err(PlotRefused::NotContiguous)
    );
    assert_eq!(
        plot_check(&[key(0, -3)], &p, &g, &t),
        Err(PlotRefused::NoStreet)
    );
    assert_eq!(
        plot_check(&[key(1, 0)], &p, &g, &t),
        Err(PlotRefused::Overlap)
    );
    // A street marked in the plan fronts it.
    let mut marked = p.clone();
    marked.streets.push(key(0, -4));
    assert_eq!(plot_check(&[key(0, -3)], &marked, &g, &t), Ok(()));
}

/// Task 3.2: both records round-trip through the record line.
#[test]
fn the_records_round_trip() {
    let t = t();
    let houses = [House {
        id: 7,
        beds: 4,
        template: true,
    }];
    let life = first_life(SiteKind::Village, &houses, 3, 5, 99, &t);
    let line = Record::of(LIFE_KIND, 12, SCHEMA, &life).line(&Author::Creation);
    let (who, back) = Record::parse_line(&line).unwrap();
    assert_eq!(who, Author::Creation);
    assert_eq!(back.read::<TownLife>().unwrap(), life);
    let p = plan();
    let back: TownPlan = Record::of(PLAN_KIND, 12, SCHEMA, &p).read().unwrap();
    assert_eq!(back, p);
}

fn town(people: u32, beds: u32) -> (TownLife, Inputs) {
    let t = t();
    let houses = vec![House {
        id: 1,
        beds,
        template: true,
    }];
    let life = first_life(SiteKind::Village, &houses, people, 0, 3, &t);
    let inputs = Inputs {
        houses,
        well_water: 16,
        jobs: 20.0,
        market: true,
        ..Default::default()
    };
    (life, inputs)
}

/// Task 3.4: each need is its share; power shows at town stage only and
/// never gates it.
#[test]
fn needs_are_shares_and_power_never_gates() {
    let t = t();
    let (mut life, mut inputs) = town(4, 4);
    let n = needs(&life, &inputs, &t);
    assert_eq!((n.housing, n.water, n.work), (1.0, 1.0, 1.0));
    assert_eq!(n.food, 1.0);
    assert_eq!(n.power, None);
    inputs.well_water = 2;
    assert_eq!(needs(&life, &inputs, &t).water, 0.5);
    inputs.jobs = 1.0;
    assert_eq!(needs(&life, &inputs, &t).work, 0.5);
    life.store = 2.0;
    assert_eq!(needs(&life, &inputs, &t).food, 0.5);
    inputs.houses[0].beds = 2;
    assert_eq!(needs(&life, &inputs, &t).housing, 0.5);
    // At town stage power is a share, and with none the stage stays.
    life.stage = Stage::Town;
    assert_eq!(needs(&life, &inputs, &t).power, Some(0.0));
    let after = step(1, &life, &inputs, &t, 1).life;
    assert_eq!(after.stage, Stage::Town);
}

/// Task 3.5: a household moves in when beds are free and needs are met; a
/// handed-in house's family first; one a day.
#[test]
fn a_household_moves_in_a_waiting_family_first() {
    let t = t();
    let (mut life, mut inputs) = town(2, 2);
    inputs.houses.push(House {
        id: 2,
        beds: 6,
        template: false,
    });
    serve(&mut life, &[WantKind::House]);
    let family = life.waiting[0];
    let s = step(1, &life, &inputs, &t, 3);
    assert_eq!(s.moved_in, Some(family));
    assert!(s.life.waiting.is_empty());
    assert!(
        s.life
            .households
            .iter()
            .any(|h| h.id == family && h.house == 2)
    );
    assert_eq!(s.life.households.len(), life.households.len() + 1);
    // No free bed: nobody moves in, and the town wants a house.
    let (life, inputs) = town(2, 2);
    let s = step(1, &life, &inputs, &t, 3);
    assert_eq!(s.moved_in, None);
    assert_eq!(s.life.wants.first(), Some(&WantKind::House));
}

/// Task 3.5: a household leaves after three days short of food, newest
/// first; one a day.
#[test]
fn a_household_leaves_when_food_fails() {
    let t = t();
    let (mut life, inputs) = town(6, 6);
    life.store = 0.0;
    let newest = life.households.last().unwrap().id;
    let mut left = Vec::new();
    for day in 1..=3 {
        let s = step(day, &life, &inputs, &t, 3);
        left.push(s.left);
        life = s.life;
    }
    assert_eq!(left, vec![None, None, Some(newest)]);
    assert!(life.wants.contains(&WantKind::Food));
}

/// Task 3.5: stages at 8 and 24 with their buildings, never lost.
#[test]
fn stages_are_reached_and_kept() {
    let t = t();
    let (mut life, mut inputs) = town(8, 8);
    life.stage = Stage::Hamlet;
    let s = step(1, &life, &inputs, &t, 3);
    assert_eq!(s.reached, Some(Stage::Village));
    let (mut life, _) = town(24, 24);
    inputs.houses[0].beds = 24;
    inputs.well_water = 32;
    life.stage = Stage::Village;
    assert_eq!(step(1, &life, &inputs, &t, 3).reached, None);
    inputs.workshop = true;
    inputs.inn = true;
    inputs.road = true;
    let s = step(1, &life, &inputs, &t, 3);
    assert_eq!(s.reached, Some(Stage::Town));
    // Everyone leaves: the stage stays.
    let mut gone = s.life.clone();
    gone.households.clear();
    assert_eq!(step(2, &gone, &inputs, &t, 3).life.stage, Stage::Town);
}

/// Task 3.6: the wants become at most `open_wants` board jobs, each counted
/// by `raise <site>:<preset>`; a handed-in one is served and not posted
/// again.
#[test]
fn wants_become_missions_and_a_handed_in_one_is_served() {
    let t = t();
    let (mut life, _) = town(2, 2);
    life.wants = vec![
        WantKind::House,
        WantKind::Food,
        WantKind::Well,
        WantKind::Work,
    ];
    let food = vec!["wheat".to_string(), "egg".to_string()];
    let jobs = wants_to_missions(40, &life, &t, &food);
    assert_eq!(jobs.len(), t.open_wants as usize);
    let house = &jobs[0];
    assert_eq!(house.kind, JobKind::Build);
    assert!(
        house.objectives[0]
            .what
            .split('|')
            .any(|w| w == "40:cottage")
    );
    assert_eq!(house.reward, t.coins[&WantKind::House]);
    assert_eq!(jobs[1].kind, JobKind::Gather);
    assert!(jobs[1].objectives[0].what.contains("40:wheat"));
    // Same inputs, same board.
    assert_eq!(wants_to_missions(40, &life, &t, &food), jobs);
    // Handed in: served, a family waits, and a new id is posted.
    let handed: BTreeSet<u64> = [house.id].into();
    let served = handed_in(40, &life, &handed);
    assert_eq!(served, vec![WantKind::House]);
    serve(&mut life, &served);
    assert_eq!(life.waiting.len(), 1);
    assert!(handed_in(40, &life, &handed).is_empty());
    assert_ne!(wants_to_missions(40, &life, &t, &food)[0].id, house.id);
}

/// Task 3.7 (G21): the growth process proposes no site, piece or paved
/// cell, ever: its only writes are its own `town_life`, which a player's
/// line never touched, so the yield set takes it.
#[test]
fn growth_proposes_no_cell_site_or_piece() {
    let t = t();
    let (mut life, inputs) = town(3, 4);
    let mut records = Records::new();
    for day in 1..=60 {
        let s = step(day, &life, &inputs, &t, 9);
        life = s.life;
        let proposal = Proposal {
            edits: Vec::new(),
            records: vec![Record::of(LIFE_KIND, 5, SCHEMA, &life)],
        };
        assert!(proposal.edits.is_empty());
        assert!(
            proposal
                .records
                .iter()
                .all(|r| r.kind == LIFE_KIND || r.kind == PLAN_KIND)
        );
        assert_eq!(YieldSet::new().check(&proposal, &records), Ok(()));
        records.put(proposal.records[0].clone());
    }
}

/// Task 3.9: an empty template house weathers after its days; a player's
/// never does.
#[test]
fn only_template_houses_weather() {
    let t = t();
    let (mut life, mut inputs) = town(0, 2);
    inputs.houses.push(House {
        id: 2,
        beds: 2,
        template: false,
    });
    // Nobody can move in: no work.
    inputs.jobs = 0.0;
    for day in 1..=t.weathered_days as u64 {
        life = step(day, &life, &inputs, &t, 3).life;
    }
    assert!(life.weathered.contains(&1));
    assert!(!life.weathered.contains(&2));
}

/// Design 10: an old world's town starts at its stage with its people as
/// households, and a week of food.
#[test]
fn a_world_town_starts_full_at_its_stage() {
    let t = t();
    let houses: Vec<House> = (0..5)
        .map(|i| House {
            id: i,
            beds: 3,
            template: true,
        })
        .collect();
    let life = first_life(SiteKind::Walled, &houses, 11, 4, 77, &t);
    assert_eq!(life.stage, Stage::Town);
    assert_eq!(life.people(), 11);
    assert!(life.households.iter().all(|h| (1..=4).contains(&h.people)));
    assert_eq!(life.store, 11.0 * 7.0);
    assert_eq!(
        first_life(SiteKind::Desert, &houses, 2, 4, 77, &t).stage,
        Stage::Village
    );
}

/// Task 3.9: a weathered template house posts a mending (planks brought to
/// the town's market); handed in, the flag clears and the house's empty
/// days start again. A player's house is never weathered, so never mended.
#[test]
fn mending_a_weathered_house_clears_it() {
    let t = t();
    let (mut life, mut inputs) = town(0, 2);
    inputs.houses.push(House {
        id: 2,
        beds: 2,
        template: false,
    });
    inputs.jobs = 0.0;
    for day in 1..=t.weathered_days as u64 {
        life = step(day, &life, &inputs, &t, 3).life;
    }
    assert_eq!(life.weathered, BTreeSet::from([1]));
    assert!(life.wants.contains(&WantKind::Mend));
    let jobs = wants_to_missions(40, &life, &t, &[]);
    let mend = jobs
        .iter()
        .find(|j| j.thing == "planks")
        .expect("a mending on the board");
    assert_eq!(mend.objectives[0].kind, Kind::Sell);
    assert_eq!(mend.objectives[0].what, "40:planks");
    assert_eq!(mend.objectives[0].count, t.mend_planks);
    let served = handed_in(40, &life, &BTreeSet::from([mend.id]));
    assert_eq!(served, vec![WantKind::Mend]);
    serve(&mut life, &served);
    assert!(life.weathered.is_empty());
    assert!(!life.empty_days.contains_key(&1));
    let next = step(t.weathered_days as u64 + 1, &life, &inputs, &t, 3).life;
    assert!(!next.wants.contains(&WantKind::Mend));
    // The player's house stood empty as long and is not weathered.
    assert!(!next.weathered.contains(&2));
}

/// Street and power wants are posted as jobs: paving the plan's marked
/// cells (`pave <site>:street`) and a line into the claim (`line
/// <site>:line`), once; a town already lined posts no line.
#[test]
fn street_and_power_wants_are_posted_as_jobs() {
    let mut t = t();
    t.open_wants = 9;
    let (life, mut inputs) = town(4, 8);
    inputs.unpaved_streets = 5;
    let mut life = step(1, &life, &inputs, &t, 3).life;
    assert!(life.wants.contains(&WantKind::Street));
    let jobs = wants_to_missions(40, &life, &t, &[]);
    let street = jobs.iter().find(|j| j.thing == "street").unwrap();
    assert_eq!(street.objectives[0].kind, Kind::Pave);
    assert_eq!(street.objectives[0].what, "40:street");
    assert_eq!(street.objectives[0].count, 5);
    assert_eq!(street.reward, t.coins[&WantKind::Street] * 5);
    // At town stage with no stoves: power is wanted, a line is posted.
    life.stage = Stage::Town;
    life.wants = wants(&life, &inputs, &t);
    assert!(life.wants.contains(&WantKind::Power));
    let jobs = wants_to_missions(40, &life, &t, &[]);
    let line = jobs.iter().find(|j| j.thing == "line").unwrap();
    assert_eq!(line.objectives[0].kind, Kind::Line);
    assert_eq!(line.objectives[0].what, "40:line");
    // Handed in once: never posted again.
    let served = handed_in(40, &life, &BTreeSet::from([line.id]));
    serve(&mut life, &served);
    assert!(
        !wants_to_missions(40, &life, &t, &[])
            .iter()
            .any(|j| j.thing == "line")
    );
    // Already lined: power still wanted (stoves), no line posted.
    let (mut lined, _) = town(4, 8);
    lined.stage = Stage::Town;
    inputs.lined = true;
    lined = step(1, &lined, &inputs, &t, 3).life;
    assert!(lined.wants.contains(&WantKind::Power));
    assert!(
        !wants_to_missions(40, &lined, &t, &[])
            .iter()
            .any(|j| j.thing == "line")
    );
}

/// A small town on a layout grid: a lane along row 0 and column 0, a
/// building on four cells, every cell to radius 6 in its footprint.
fn layout_town() -> Vec<layout::LayoutCell> {
    let mut out = Vec::new();
    for r in -6..=6 {
        for c in -6..=6 {
            out.push(layout::LayoutCell {
                at: (c, r),
                key: (((c + 100) * 1000) + (r + 100)) as u64,
                street: r == 0 || c == 0,
                built: (1..=2).contains(&c) && (1..=2).contains(&r),
                touched: (c, r) == (-1, 1),
            });
        }
    }
    out
}

/// Task 3.8: the growth layout rule, version 1. Its first plots for a fixed
/// town and seed are pinned by a digest: a change to the rule that moves a
/// plot is a new `GROWTH_LAYOUT`, never an edit of this one.
#[test]
fn the_first_plots_are_pinned_by_their_digest() {
    let cells = layout_town();
    let plots = layout::first_plots(&cells, (0, 0), layout::Has::default(), 7);
    assert_eq!(GROWTH_LAYOUT, 1);
    assert_eq!(layout::digest(&plots), 8379855181113546348, "{plots:?}");
}

/// Task 3.8: the rule's plots are each of one kind, contiguous, 1 to
/// `plot_cells_max` cells, fronting a lane, over no lane, building, touched
/// cell or other plot; houses nearest the middle, fields farthest out.
#[test]
fn the_first_plots_keep_to_the_rules() {
    let t = t();
    let cells = layout_town();
    let has = layout::Has {
        market: true,
        civic: false,
    };
    let plots = layout::first_plots(&cells, (0, 0), has, 7);
    let count = |k: PlotKind| plots.iter().filter(|p| p.kind == k).count();
    assert_eq!(count(PlotKind::House), layout::HOUSE_PLOTS);
    assert_eq!(count(PlotKind::Market), 0, "it has a market");
    assert_eq!(count(PlotKind::Civic), 1);
    assert_eq!(count(PlotKind::Field), layout::FIELD_PLOTS);
    let by_key: BTreeMap<u64, &layout::LayoutCell> = cells.iter().map(|c| (c.key, c)).collect();
    let mut seen = BTreeSet::new();
    for p in &plots {
        assert!(!p.cells.is_empty() && p.cells.len() as u32 <= t.plot_cells_max);
        assert!(p.by.is_none());
        for k in &p.cells {
            let c = by_key[k];
            assert!(!c.street && !c.built && !c.touched, "{c:?}");
            assert!(seen.insert(*k), "no cell in two plots");
        }
    }
    let dist = |p: &Plot| {
        p.cells
            .iter()
            .map(|k| {
                let (q, r) = crate::settlement::axial(by_key[k].at.0, by_key[k].at.1);
                (q.abs() + r.abs() + (q + r).abs()) / 2
            })
            .min()
            .unwrap()
    };
    let house = plots
        .iter()
        .filter(|p| p.kind == PlotKind::House)
        .map(dist)
        .max();
    let field = plots
        .iter()
        .filter(|p| p.kind == PlotKind::Field)
        .map(dist)
        .min();
    assert!(house < field, "houses near the middle, fields out");
    // Same town, same seed: same plots.
    assert_eq!(layout::first_plots(&cells, (0, 0), has, 7), plots);
}

/// Task 4.1's rule: the player's plan edits. A plot is painted only where
/// `plot_check` allows; taken off only by its painter; a street marked
/// inside the claim and off any plot.
#[test]
fn plan_edits_are_checked_and_the_painters() {
    use layout::{EditRefused, PlanEdit, edit_plan};
    let t = t();
    let g = grid();
    let p = plan();
    let painted = edit_plan(
        &p,
        &PlanEdit::Paint {
            cells: vec![key(2, 1), key(3, 1)],
            kind: PlotKind::Field,
        },
        7,
        &g,
        &t,
    )
    .unwrap();
    assert_eq!(painted.plots.last().unwrap().by, Some(7));
    assert_eq!(
        edit_plan(
            &p,
            &PlanEdit::Paint {
                cells: vec![key(2, -4)],
                kind: PlotKind::House
            },
            7,
            &g,
            &t
        ),
        Err(EditRefused::Plot(PlotRefused::NoStreet))
    );
    let erase = PlanEdit::Erase { cell: key(3, 1) };
    assert_eq!(
        edit_plan(&painted, &erase, 8, &g, &t),
        Err(EditRefused::NotYours)
    );
    // The layout's plot is the town's: nobody takes it off.
    assert_eq!(
        edit_plan(&p, &PlanEdit::Erase { cell: key(1, 0) }, 7, &g, &t),
        Err(EditRefused::NotYours)
    );
    assert_eq!(edit_plan(&painted, &erase, 7, &g, &t).unwrap(), p);
    let street = edit_plan(&p, &PlanEdit::Street { cell: key(0, -3) }, 7, &g, &t).unwrap();
    assert_eq!(street.streets, vec![key(0, -3)]);
    assert_eq!(
        edit_plan(&p, &PlanEdit::Street { cell: key(0, -30) }, 7, &g, &t),
        Err(EditRefused::OutsideClaim)
    );
    assert_eq!(
        edit_plan(&street, &PlanEdit::Unstreet { cell: key(0, -3) }, 7, &g, &t).unwrap(),
        p
    );
}

/// Households in the player's houses are the ones drawn at their doors;
/// every weathered texture swaps a settlement texture for another.
#[test]
fn residents_and_weathered_textures() {
    let t = t();
    let (mut life, _) = town(2, 2);
    life.households.push(Household {
        id: 9,
        house: player_house(41),
        people: 2,
        since: 3,
        seed: 5,
    });
    let drawn = in_player_houses(&life);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].0, 41);
    assert_eq!(drawn[0].1.id, 9);
    let _ = t;
    for (from, to) in WEATHERED {
        assert_eq!(weathered_texture(from), *to);
        assert!(to.starts_with(from) && to.ends_with("_weathered"));
    }
    assert_eq!(weathered_texture("stone"), "stone");
}

/// Task 4.2: a house mission names a family from the locale list, and the
/// family that moves in once it is handed in carries that name.
#[test]
fn a_house_mission_names_the_family_that_moves_in() {
    let t = t();
    let (mut life, mut inputs) = town(2, 2);
    inputs.houses.push(House {
        id: 2,
        beds: 6,
        template: false,
    });
    life.wants = vec![WantKind::House];
    let jobs = wants_to_missions(31, &life, &t, &[]);
    let job = jobs.iter().find(|j| j.thing.starts_with("house")).unwrap();
    let (thing, family) = split_family(&job.thing);
    assert_eq!(thing, "house");
    let family = family.expect("a family named");
    assert!(u64::from(family) < FAMILY_NAMES);
    assert_eq!(family, family_index(family_seed(job.id)));
    serve_at(Some(31), &mut life, &[WantKind::House]);
    let waiting = life.waiting[0];
    let s = step(1, &life, &inputs, &t, 3);
    assert_eq!(s.moved_in, Some(waiting));
    let moved = s.life.households.iter().find(|h| h.id == waiting).unwrap();
    assert_eq!(family_index(moved.seed), family);
    assert!(s.life.family_seeds.is_empty());
    // Other jobs keep their thing as it was.
    assert_eq!(split_family("well"), ("well", None));
}
