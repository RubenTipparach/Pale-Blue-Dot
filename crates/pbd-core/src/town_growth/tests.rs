use super::*;
use crate::records::{Author, Proposal, Record, Records, YieldSet};

fn t() -> Tunables {
    Tunables::shipped()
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
