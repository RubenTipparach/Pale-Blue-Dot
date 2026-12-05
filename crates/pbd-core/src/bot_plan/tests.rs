//! `bot-pathfinding` tasks 1.00, 1.0, 1.0a: the shipyard planned up front on
//! a fixture world, the same every run, buildable by the game's own rules,
//! and the stuck detectors' diagnoses.

use super::stuck::{Detector, Observed, Watch};
use super::*;
use crate::building::plan::flat_patch;
use crate::building::presets::Presets;
use crate::building::shipyard::{ShipyardPlan, lay, plan_cells, site_body, site_pieces};
use crate::building::yard::may_build;

const SEA: u16 = 200;

fn shipyard_pieces() -> Vec<Piece> {
    let patch = flat_patch(14);
    let p = Presets::shipped().yard("shipyard").unwrap().clone();
    let cells = plan_cells(&patch, &p, patch.keys[0], 0).unwrap();
    let laid = lay(&p, &cells).unwrap();
    let ground = laid
        .layout
        .footprint()
        .into_iter()
        .map(|c| {
            let g = if laid.layout.long.contains(&c) {
                SEA + 2
            } else {
                SEA + 1
            };
            (laid.keys[&c], g)
        })
        .collect();
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea: SEA,
        ground,
    };
    let body = site_body(&p, plan, patch.keys[0], 0);
    site_pieces(&body, &Presets::shipped(), &patch).expect("it charts")
}

fn plan_with(allowance: Option<&Allowance>) -> Plan {
    let pieces = shipyard_pieces();
    let costs = CostTable::shipped();
    let empty = BTreeMap::new();
    let tools = BTreeSet::new();
    plan_site(&SiteJob {
        goal: "Build(shipyard)",
        pieces: &pieces,
        built: &BTreeMap::new(),
        costs: &costs,
        scale: 1.0,
        crate_goods: &empty,
        pack_goods: &empty,
        tools_held: &tools,
        allowance,
    })
    .expect("plans")
}

fn yard_allowance() -> Allowance {
    let mut goods: Vec<&str> = vec![
        "stone", "planks", "gravel", "logs", "rope", "iron", "cement",
    ];
    // Whatever else the shipped bill names is basic too for this test.
    let bill = plan_with(None);
    let names: Vec<String> = bill.needs.keys().cloned().collect();
    goods.extend(names.iter().map(String::as_str));
    Allowance::new(&goods, &["pickaxe", "axe", "shovel", "hammer", "mallet"])
}

#[test]
fn the_same_world_and_goal_give_the_same_plan() {
    let a = yard_allowance();
    assert_eq!(plan_with(Some(&a)).lines(), plan_with(Some(&a)).lines());
    assert_eq!(plan_with(None).lines(), plan_with(None).lines());
}

#[test]
fn the_shipyard_plan_replayed_through_the_game_rules_draws_no_refusal() {
    let pieces = shipyard_pieces();
    let plan = plan_with(Some(&yard_allowance()));
    let mut built = BTreeMap::new();
    let by_id: BTreeMap<u64, &Piece> = pieces.iter().map(|p| (p.id(), p)).collect();
    let mut struck = 0;
    for s in &plan.steps {
        if let Act::Dig { piece, .. } | Act::Build { piece, .. } = s.act {
            let p = by_id[&piece];
            assert_eq!(may_build(pieces.iter(), &built, p), Ok(()), "step {}", s.n);
            built.insert(piece, p.clone());
            struck += 1;
        }
    }
    assert_eq!(struck, pieces.len(), "every piece is in the plan once");
    // The gate before any of the seaward bank.
    let at = |want: Part| {
        plan.steps
            .iter()
            .position(|s| matches!(s.act, Act::Build { part, .. } if part == want))
    };
    let first_cut = plan.steps.iter().position(
        |s| matches!(s.act, Act::Dig { piece, .. } if part_of(by_id[&piece]) == Some(Part::SeaCut)),
    );
    if let (Some(g), Some(c)) = (at(Part::Gate), first_cut) {
        assert!(g < c);
    }
}

#[test]
fn a_test_allowance_requests_the_shortfall_and_a_demo_requests_nothing() {
    let with = plan_with(Some(&yard_allowance()));
    let requests: Vec<_> = with
        .steps
        .iter()
        .filter(|s| matches!(s.act, Act::Request { .. }))
        .collect();
    assert!(!requests.is_empty());
    for (good, (need, have)) in &with.needs {
        if need > have {
            assert!(with.lines().iter().any(|l| l.contains(&format!(
                "REQUEST {} {good} into the crate (test allowance)",
                need - have
            ))));
        }
    }
    let demo = plan_with(None);
    assert!(
        demo.steps
            .iter()
            .all(|s| !matches!(s.act, Act::Request { .. }))
    );
    assert!(
        demo.steps
            .iter()
            .any(|s| matches!(s.act, Act::Gather { .. }))
    );
}

fn first_build(plan: &Plan) -> &Step {
    plan.steps
        .iter()
        .find(|s| matches!(s.act, Act::Build { .. }))
        .unwrap()
}

#[test]
fn a_seeded_gate_first_refusal_is_diagnosed_as_a_missing_prerequisite() {
    let plan = plan_with(Some(&yard_allowance()));
    let step = first_build(&plan);
    let mut w = Watch::new(step, 0.0, 0.0);
    let obs = Observed {
        refusal: Some("shipyard.refused.gate_first".into()),
        ..Default::default()
    };
    let d = w.check(step, &obs).expect("fires");
    assert_eq!(d.detector, Detector::UnpredictedRefusal);
    assert_eq!(d.step, step.n);
    assert!(
        d.cause
            .contains("prerequisite missing from the plan's rules")
    );
    assert!(d.line().starts_with("BOT_STUCK step="));
}

#[test]
fn a_walk_that_stops_closing_names_the_blocked_cell() {
    let plan = plan_with(Some(&yard_allowance()));
    let step = plan
        .steps
        .iter()
        .find(|s| matches!(s.act, Act::Reach { .. }))
        .unwrap();
    let mut w = Watch::new(step, 0.0, 10.0);
    let mut obs = Observed {
        to_target_m: 10.0,
        ..Default::default()
    };
    obs.now_s = 2.0;
    assert_eq!(w.check(step, &obs), None);
    obs.now_s = 4.0;
    obs.blocked = Some((77, "stone".into()));
    let d = w.check(step, &obs).expect("fires");
    assert_eq!(d.detector, Detector::NoProgress);
    assert_eq!(
        d.cause,
        "route cell 77 blocked by stone not in the world snapshot"
    );
}

#[test]
fn a_prompt_other_than_the_predicted_one_is_a_mismatch() {
    let mut step = first_build(&plan_with(None)).clone();
    step.expect.prompt = Some("interact.act.build".into());
    let mut w = Watch::new(&step, 0.0, 0.0);
    let obs = Observed {
        prompt: Some("interact.act.open".into()),
        ..Default::default()
    };
    assert_eq!(
        w.check(&step, &obs).unwrap().detector,
        Detector::PromptMismatch
    );
}

#[test]
fn every_built_piece_predicts_the_build_prompt_and_a_dig_none() {
    for s in &plan_with(None).steps {
        match s.act {
            Act::Build { .. } => assert_eq!(s.expect.prompt.as_deref(), Some(BUILD_PROMPT)),
            Act::Dig { .. } => assert_eq!(s.expect.prompt, None),
            _ => {}
        }
    }
}
