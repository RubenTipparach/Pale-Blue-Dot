//! `early-automation`'s rules (tasks 1.1, 2.1 to 2.12).

use super::aqueduct::{
    self, AqueductPlan, Boats, Build, Loading, Part, Stake, Unloading, settle_boats,
};
use super::*;
use crate::farming::water::{HOUR_S, Source};
use crate::farming::{Crop, FarmSettings, Plot, Soil};
use crate::goods::Good;
use crate::power::{self, Node, NodeKind, PowerSettings};
use crate::station::RecipeFile;

fn s() -> AutomationSettings {
    AutomationSettings::default()
}

fn good(code: &str) -> Item {
    Item::Good(Good::by_code(code).unwrap())
}

fn store(n: usize) -> Hold {
    Hold::sized(n)
}

/// Cells on a line, each beside the next: a stand-in for the planet's
/// cells where only distance matters.
fn line_neighbours(c: u32) -> Vec<u32> {
    let mut n = vec![c + 1];
    if c > 0 {
        n.push(c - 1);
    }
    n
}

fn line_cells(a: u32, b: u32) -> Vec<u32> {
    if a <= b {
        (a..=b).collect()
    } else {
        (b..=a).rev().collect()
    }
}

/// Task 1.1: `automation.ron` loads, validates and equals the code's
/// defaults; a zero settle and a grade past the water rule's range are
/// refused.
#[test]
fn the_settings_load_and_a_bad_row_is_refused() {
    let file = AutomationSettings::shipped();
    assert_eq!(file, s());
    let bad = |edit: fn(&mut AutomationSettings)| {
        let mut v = s();
        edit(&mut v);
        v.validate()
    };
    assert!(bad(|v| v.settle_s = 0.0).is_err(), "a zero settle");
    assert!(bad(|v| v.settle_s = f32::NAN).is_err());
    assert!(
        bad(|v| v.aqueduct.grade_cells = crate::liquid::RANGE as u16 + 1).is_err(),
        "past the water rule's range"
    );
    assert!(bad(|v| v.aqueduct.grade_cells = 0).is_err());
    assert!(
        bad(|v| v.hired_hand.from_hour = 19.0).is_err(),
        "from before to"
    );
    assert!(bad(|v| v.hopper_slots = 0).is_err());
    assert!(bad(|v| v.belt.items_per_s = -1.0).is_err());
    assert!(bad(|v| v.aqueduct.wood.span_cells = 0).is_err());
}

/// Task 1.2: the recipes of design 12 resolve, the saw bench is a station,
/// every piece is a block with a name, and the aqueduct's bill is in
/// `building_costs.ron`.
#[test]
fn the_recipes_and_blocks_are_there() {
    let book = RecipeFile::default().resolve().unwrap();
    for code in [
        "hopper",
        "bin",
        "chute",
        "saw-bench",
        "sawn-planks",
        "noria",
        "flume",
        "feed-hopper",
        "fish-trap",
        "daylight-switch",
        "lever",
        "electric-fence",
        "belt",
        "belt-drive",
        "aqueduct-boat",
        "aqueduct-loader",
        "aqueduct-unloader",
        "aqueduct-gate",
    ] {
        assert!(book.get(code).is_some(), "{code}");
    }
    let saw = book.get("sawn-planks").unwrap();
    assert_eq!(saw.station.code, "saw-bench");
    assert_eq!(saw.outputs, vec![(Item::Good(Good::PLANKS), 6)]);
    assert!(
        book.get("electric-fence").unwrap().survival,
        "Survival only"
    );
    assert_eq!(
        crate::station::station_of(Material::SawBench).unwrap().code,
        "saw-bench"
    );
    for k in Kind::ALL {
        assert_eq!(kind_of(k.material()), Some(k));
        assert!(k.material().modelled(), "{k:?} is a baked model");
    }
    let costs = crate::building::costs::CostTable::shipped();
    costs.validate().unwrap();
    assert_eq!(
        costs.aqueducts,
        crate::building::costs::AqueductCosts::default()
    );
}

fn grinder() -> Recipe {
    RecipeFile::default()
        .resolve()
        .unwrap()
        .get("crushed-stone")
        .unwrap()
        .clone()
}

/// Task 2.1: a powered grinder (a motor's speed, 2) with a hopper of 10
/// stone and an empty bin makes 15 crushed stone in 10 s at share 1 and in
/// 20 s at share 0.5, and stops with "Bin full".
#[test]
fn a_standing_order_runs_at_its_share_and_stops_when_the_bin_is_full() {
    let r = grinder();
    let stone = Item::Good(Good::by_code("stone").unwrap());
    let crushed = good("crushed-stone");
    for (share, secs) in [(1.0, 10.0), (0.5, 20.0)] {
        let mut hopper = store(4);
        give(&mut hopper, stone, 10);
        let mut bin = store(8);
        let ran = run_order(&r, 2.0 * share * secs, 0.0, &mut hopper, &mut bin);
        assert_eq!(ran.jobs, 5, "share {share}");
        assert_eq!(count(&bin, crushed), 15);
        assert_eq!(count(&hopper, stone), 0);
        assert_eq!(ran.status, Status::HopperEmpty);
        // A second short of the time: four jobs.
        let mut hopper = store(4);
        give(&mut hopper, stone, 10);
        let mut bin = store(8);
        let ran = run_order(&r, 2.0 * share * (secs - 1.0), 0.0, &mut hopper, &mut bin);
        assert_eq!(ran.jobs, 4);
    }
    // A bin with room for one job.
    let mut hopper = store(4);
    give(&mut hopper, stone, 10);
    let mut bin = Hold::sized(1);
    give(&mut bin, crushed, 99 - 3);
    let ran = run_order(&r, 20.0, 0.0, &mut hopper, &mut bin);
    assert_eq!(ran.jobs, 1);
    assert_eq!(ran.status, Status::BinFull);
    assert_eq!(count(&hopper, stone), 8, "nothing lost: the rest waits");
    assert_eq!(ran.carry_s, 0.0, "a stopped station keeps no work");
}

/// The spec's "A grinder runs out of stone": 4 stone make two jobs, then
/// "Hopper empty".
#[test]
fn a_grinder_runs_out_of_stone() {
    let r = grinder();
    let stone = Item::Good(Good::by_code("stone").unwrap());
    let mut hopper = store(4);
    give(&mut hopper, stone, 4);
    let mut bin = store(8);
    let ran = run_order(&r, 100.0, 0.0, &mut hopper, &mut bin);
    assert_eq!(ran.jobs, 2);
    assert_eq!(ran.status, Status::HopperEmpty);
    assert_eq!(count(&bin, good("crushed-stone")), 6);
    // A part job carries to the next settle while it runs.
    let mut hopper = store(4);
    give(&mut hopper, stone, 40);
    let mut bin = store(8);
    let ran = run_order(&r, 5.0, 0.0, &mut hopper, &mut bin);
    assert_eq!((ran.jobs, ran.status), (1, Status::Running));
    assert!((ran.carry_s - 1.0).abs() < 1e-9);
}

/// Task 2.2: a chute is refused level, uphill or out of reach; a chain's
/// settle moves at most `items_per_s` times the time.
#[test]
fn a_chute_runs_only_downhill_and_at_its_rate() {
    let c = &s().chute;
    assert_eq!(chute_fits(c, 1, 0), Err(Refused::NotDownhill), "level");
    assert_eq!(chute_fits(c, 1, -1), Err(Refused::NotDownhill), "uphill");
    assert_eq!(chute_fits(c, 0, 0), Err(Refused::NotDownhill), "on itself");
    assert_eq!(chute_fits(c, 3, 9), Err(Refused::NoHopper), "too far");
    assert!(chute_fits(c, 1, 1).is_ok());
    assert!(chute_fits(c, 2, 1).is_ok(), "a layer for each 2 cells");
    assert!(chute_fits(c, 0, 1).is_ok(), "right under it");
    for (t, carry) in [(0.3, 0.0), (10.0, 0.0), (7.25, 0.5)] {
        let (n, left) = flow_items(c.items_per_s, t, carry);
        assert!(f64::from(n) <= f64::from(c.items_per_s) * t + carry);
        assert!((f64::from(n) + left - (f64::from(c.items_per_s) * t + carry)).abs() < 1e-9);
    }
    // The spec's "A chute placed level": the layout joins nothing.
    let pieces = vec![
        Placed::new(10, 5, Kind::Bin),
        Placed::new(11, 5, Kind::Chute),
        Placed::new(12, 5, Kind::Hopper),
    ];
    let l = layout(&s(), &pieces, &[], &line_neighbours);
    assert!(l.chutes.is_empty(), "level: no chute");
    let pieces = vec![
        Placed::new(10, 5, Kind::Bin),
        Placed::new(11, 5, Kind::Chute),
        Placed::new(12, 4, Kind::Hopper),
    ];
    let l = layout(&s(), &pieces, &[], &line_neighbours);
    assert_eq!(l.chutes.len(), 1);
    assert_eq!(l.chutes[0].from, record_id(10, 5));
    assert_eq!(l.chutes[0].to, record_id(12, 4));
    assert_eq!(l.chains().len(), 1, "one chain");
}

fn station(cell: u32, layer: u16, m: Material) -> StationAt {
    StationAt {
        id: record_id(cell, layer),
        cell,
        layer,
        material: m,
    }
}

/// Task 2.3: a settle moves goods from what the slots hold now: the flour a
/// player took 4 s after a settle is not put back by the next, which adds
/// only what was made since; a chain's settle is one result for one chain.
#[test]
fn the_player_wins_between_settles() {
    let flour = RecipeFile::default()
        .resolve()
        .unwrap()
        .get("flour")
        .unwrap()
        .clone();
    let mill = station(20, 7, Material::Windmill);
    let pieces = vec![
        Placed::new(20, 8, Kind::Hopper),
        Placed::new(21, 7, Kind::Bin),
    ];
    let l = layout(&s(), &pieces, &[mill], &line_neighbours);
    assert_eq!(l.hopper_of.get(&mill.id), Some(&record_id(20, 8)));
    assert_eq!(l.bin_of.get(&mill.id), Some(&record_id(21, 7)));
    assert_eq!(l.chains().len(), 1, "the mill stack is one chain");
    let (h, b) = (record_id(20, 8), record_id(21, 7));
    let mut hopper = store(4);
    give(&mut hopper, good("wheat"), 90);
    let mut state = ChainState {
        stores: BTreeMap::from([(h, hopper), (b, store(8))]),
        stations: vec![StationRun {
            id: mill.id,
            hopper: h,
            bin: b,
            recipe: Some(flour),
            rate: 1.0,
            carry_s: 0.0,
            stopped: None,
        }],
        flows: Vec::new(),
    };
    let first = settle(&mut state, 12.0);
    assert_eq!(first.stations[&mill.id], (Status::Running, 2));
    assert_eq!(count(&state.stores[&b], good("flour")), 4);
    assert_eq!(first.changed, BTreeSet::from([h, b]));
    // The player takes every flour 4 s on.
    take(state.stores.get_mut(&b).unwrap(), good("flour"), 4);
    let second = settle(&mut state, 6.0);
    assert_eq!(second.stations[&mill.id].1, 1);
    assert_eq!(
        count(&state.stores[&b], good("flour")),
        2,
        "only what was made since"
    );
    // No wind: it stands and says so.
    state.stations[0].stopped = Some(Status::NoWind);
    let third = settle(&mut state, 60.0);
    assert_eq!(third.stations[&mill.id], (Status::NoWind, 0));
    assert!(third.changed.is_empty());
}

/// A chain of two stations and a chute: the grinder's crushed stone falls
/// to the mixer's hopper in the same settle, held by the chute's rate.
#[test]
fn a_chute_carries_a_grinders_bin_down_to_a_mixers_hopper() {
    let pieces = vec![
        Placed::new(30, 9, Kind::Hopper),
        Placed::new(31, 8, Kind::Bin),
        Placed::new(32, 8, Kind::Chute),
        Placed::new(33, 7, Kind::Hopper),
        Placed::new(34, 6, Kind::Bin),
    ];
    let stations = [
        station(30, 8, Material::Grinder),
        station(33, 6, Material::Mixer),
    ];
    let l = layout(&s(), &pieces, &stations, &line_neighbours);
    assert_eq!(l.chutes.len(), 1);
    assert_eq!(l.chains().len(), 1, "joined by the chute");
    let mut bin = store(8);
    give(&mut bin, good("crushed-stone"), 30);
    let mut state = ChainState {
        stores: BTreeMap::from([(record_id(31, 8), bin), (record_id(33, 7), store(4))]),
        stations: Vec::new(),
        flows: vec![FlowRun {
            link: l.chutes[0].clone(),
            items_per_s: s().chute.items_per_s,
            carry: 0.0,
        }],
    };
    let done = settle(&mut state, 10.0);
    assert_eq!(done.moved[&record_id(32, 8)], 20, "2 a second");
    assert_eq!(
        count(&state.stores[&record_id(33, 7)], good("crushed-stone")),
        20
    );
}

/// Task 2.4: the noria's flume cells are handed to `crop-water` as
/// irrigated; an irrigated cell never dries below 0.65, while the one
/// outside the flume's reach dries and needs water (the spec's "A field
/// half in the flume's reach").
#[test]
fn a_flume_irrigates_by_the_crop_water_rule() {
    let n = &s().noria;
    let noria = Placed::new(40, 5, Kind::Noria);
    let pieces = vec![
        noria,
        Placed::new(41, 5, Kind::Flume),
        Placed::new(42, 5, Kind::Flume),
        Placed::new(43, 5, Kind::Flume),
        Placed::new(44, 5, Kind::Flume),
    ];
    let flume = flume_of(n, &noria, &pieces, &line_neighbours);
    assert_eq!(flume.len(), 3, "at most flume_cells");
    let end = flume.last().unwrap().cell;
    assert_eq!(end, 43);
    let tilled = |c: u32| (40..=52).contains(&c);
    let cells = watered_cells(
        end,
        n.water_radius_cells,
        n.max_cells,
        &tilled,
        &line_neighbours,
    );
    assert_eq!(cells, vec![43, 42, 44, 41, 45]);
    let farm = FarmSettings::default();
    let soil = |_| Soil {
        climate: Some(crate::farming::Climate::Temperate),
        since_s: Some(0.0),
    };
    let plots: BTreeMap<u32, Plot> = [44u32, 50]
        .into_iter()
        .map(|c| (c, Plot::sown(5, Crop::WHEAT, 0.0)))
        .collect();
    let set: BTreeSet<u32> = cells.iter().copied().collect();
    let changed = irrigate(&plots, &farm, &soil, &set, Some(Source::Fresh), 0.0);
    assert_eq!(changed.len(), 1, "only the cell in reach");
    let mut plots = plots;
    for (c, p) in changed {
        plots.insert(c, p);
    }
    let days = 3.0 * f64::from(crate::daylight::DAY_S);
    let wet = plots[&44].growth(&farm, soil(44), days).unwrap();
    let dry = plots[&50].growth(&farm, soil(50), days).unwrap();
    assert!(
        wet.moisture >= farm.water.irrigated - 1e-6,
        "{}",
        wet.moisture
    );
    assert!((farm.water.irrigated - 0.65).abs() < 1e-6);
    assert!(dry.moisture < 0.01, "the rest dries: {}", dry.moisture);
    assert!(wet.progress > dry.progress);
    // Salt water waters nothing; the water stopping lets it dry again.
    assert!(
        irrigate(&plots, &farm, &soil, &set, Some(Source::Salt), days)
            .iter()
            .all(|(c, p)| *c == 44 && !p.irrigated)
    );
    let stopped = irrigate(&plots, &farm, &soil, &set, None, days);
    assert_eq!(stopped.len(), 1);
    assert!(!stopped[0].1.irrigated);
    let _ = HOUR_S;
}

/// Task 2.5: a fish trap's catch is rolled from the cell and the world
/// time: the same for the same cell and time, one every `secs_per_fish`,
/// never more than the trap has room for.
#[test]
fn a_fish_trap_catches_the_same_fish_for_the_same_cell_and_time() {
    let t = &s().fish_trap;
    let small = [3u16, 7, 11];
    let a = trap_catch(t, 900, 0.0, 6000.0, &small, 99);
    assert_eq!(a.len(), 10);
    assert_eq!(a, trap_catch(t, 900, 0.0, 6000.0, &small, 99));
    assert!(a.iter().all(|f| small.contains(f)));
    // Settled in two halves, the same fish.
    let mut halves = trap_catch(t, 900, 0.0, 3100.0, &small, 99);
    halves.extend(trap_catch(t, 900, 3100.0, 6000.0, &small, 99));
    assert_eq!(halves, a);
    assert_ne!(
        a,
        trap_catch(t, 901, 0.0, 6000.0, &small, 99),
        "another cell"
    );
    assert_eq!(trap_catch(t, 900, 0.0, 6000.0, &small, 4).len(), 4, "full");
    assert!(
        trap_catch(t, 900, 0.0, 6000.0, &[], 9).is_empty(),
        "no fish here"
    );
}

/// Task 2.6: the worked example of design 3. One water mill (6 kW) runs a
/// grinder's motor (2.0), a mixer's (2.5) and ten lamps (1.0) on a daylight
/// switch: 4.5 of 6 by day, 5.5 at night, all at full speed. The saw bench
/// (2.0) at night asks 7.5 and the share falls to 0.80; its lever cut, the
/// share is whole again.
#[test]
fn the_daylight_switch_and_the_lever_split_and_join_the_line() {
    let ps = PowerSettings::default();
    // Cells on a line: the mill at 20 with poles at 21 and 25; past the
    // daylight switch at 29, a pole at 33 and ten lamps in cell 34; the
    // other way, past the lever at 17, a pole at 13 and the saw bench at 12.
    let mill = Node::new(20, 1, NodeKind::Mill);
    let poles = [21u32, 25, 33, 13].map(|c| Node::new(c, 1, NodeKind::Pole));
    let grinder = Node::new(22, 1, NodeKind::Appliance);
    let mixer = Node::new(24, 1, NodeKind::Appliance);
    let switch = Node::new(29, 1, NodeKind::Switch);
    let lamps: Vec<Node> = (1..=10)
        .map(|l| Node::new(34, l, NodeKind::Appliance))
        .collect();
    let lever = Node::new(17, 1, NodeKind::Switch);
    let saw = Node::new(12, 1, NodeKind::Appliance);
    let mut nodes = vec![mill, grinder, mixer, switch, lever, saw];
    nodes.extend(poles);
    nodes.extend(lamps.iter().copied());
    let share_at = |open: &BTreeSet<u64>, saw_on: bool| {
        let nets = power::networks_with(&nodes, &ps.line, line_neighbours, open);
        let supply = BTreeMap::from([(mill.id, 6.0f32)]);
        let mut loads = BTreeMap::from([(grinder.id, 2.0f32), (mixer.id, 2.5)]);
        for l in &lamps {
            loads.insert(l.id, 0.1);
        }
        if saw_on {
            loads.insert(saw.id, 2.0);
        }
        let states = power::tick(&nets, &supply, &loads, &ps);
        let shares: power::Shares = states.iter().map(|(k, v)| (*k, v.share)).collect();
        let on_mill = states[&nets.network(mill.id).unwrap()];
        (
            on_mill.demand_kw,
            power::node_share(&nets, &shares, grinder.id),
            power::node_share(&nets, &shares, lamps[0].id),
            power::node_share(&nets, &shares, saw.id),
        )
    };
    let lever_shut = BTreeSet::from([lever.id]);
    // By day: the switch open, the lamps off the line.
    let day = BTreeSet::from([switch.id, lever.id]);
    let (demand, grind, lamp, _) = share_at(&day, false);
    assert!((demand - 4.5).abs() < 1e-5, "{demand}");
    assert_eq!((grind, lamp), (20, 0), "lamps dark by day");
    // At night: 5.5 of 6, everything at full.
    let (demand, grind, lamp, _) = share_at(&lever_shut, false);
    assert!((demand - 5.5).abs() < 1e-5, "{demand}");
    assert_eq!((grind, lamp), (20, 20));
    // The saw bench at night: 7.5 asked, 0.80 for all.
    let (demand, grind, lamp, saw_share) = share_at(&BTreeSet::new(), true);
    assert!((demand - 7.5).abs() < 1e-5, "{demand}");
    assert_eq!((grind, lamp, saw_share), (16, 16, 16), "0.80 for all");
    // Its lever cut: whole again, the saw bench without power.
    let (demand, grind, _, saw_share) = share_at(&lever_shut, true);
    assert!((demand - 5.5).abs() < 1e-5);
    assert_eq!((grind, saw_share), (20, 0));
    // The lever and the gate are the player's: a lever record, refused on
    // anything else.
    let rec = set_switch(Material::Lever, 26, 1, false).unwrap();
    let mut records = Records::new();
    assert!(switch_on(&records, rec.id), "on with none");
    records.put(rec.clone());
    assert!(!switch_on(&records, rec.id));
    assert_eq!(
        set_switch(Material::PowerPole, 26, 1, false).err(),
        Some(Refused::NoSwitch)
    );
}

/// Task 2.7: a hired hand works by day while paid, says "Wages due" when
/// the paid days run out and leaves after a day unpaid.
#[test]
fn a_hired_hand_works_by_day_for_wages() {
    let h = &s().hired_hand;
    let (hand, wage) = HiredHand::hire(h, 77, 10, 2);
    assert_eq!(wage, 6);
    assert!(hand.at_work(h, 10, 9.0));
    assert!(!hand.at_work(h, 10, 20.0), "not at night");
    assert!(hand.at_work(h, 11, 17.9));
    assert!(!hand.at_work(h, 12, 9.0), "unpaid");
    assert!(!hand.wages_due(11));
    assert!(hand.wages_due(12));
    assert!(!hand.gone(12));
    assert!(hand.gone(13), "a whole day unpaid");
    let (paid, w) = hand.pay(h, 1, 12);
    assert_eq!((paid.paid_to_day, w), (13, 3));
    // Its work in closed form: twelve hours a paid day.
    let day = f64::from(crate::daylight::DAY_S);
    let worked = hand_work_s(h, &hand, 10.0 * day, 14.0 * day);
    assert!((worked - day).abs() < 1e-6, "two half days: {worked}");
}

/// Task 3.5: a hand is hired at a board for a grinder or a mixer only,
/// paid ahead from today, and the same hire again pays more days; a hand
/// gone is hired anew.
#[test]
fn a_hand_is_hired_at_the_board_for_a_hand_station() {
    let h = &s().hired_hand;
    assert!(hire_at_board(h, Material::Windmill, None, 1, 5).is_none());
    let (hand, wage) = hire_at_board(h, Material::Grinder, None, 1, 5).unwrap();
    assert_eq!((hand.paid_to_day, wage), (5 + HIRE_DAYS, 3 * HIRE_DAYS));
    let (more, _) = hire_at_board(h, Material::Grinder, Some(&hand), 2, 6).unwrap();
    assert_eq!((more.person, more.paid_to_day), (1, 5 + 2 * HIRE_DAYS));
    let late = 5 + HIRE_DAYS + 2;
    let (anew, _) = hire_at_board(h, Material::Mixer, Some(&hand), 2, late).unwrap();
    assert_eq!((anew.person, anew.paid_to_day), (2, late + HIRE_DAYS));
}

/// Task 2.8: the fence turns a predator in a Survival world only, draws
/// only while one is near, and cannot be set in an Explorer world.
#[test]
fn the_electric_fence_is_survivals_only() {
    let f = &s().fence;
    assert!(fence_turns(true, true, 1));
    assert!(!fence_turns(true, true, 2));
    assert!(!fence_turns(true, false, 0), "no power");
    assert!(!fence_turns(false, true, 0), "an Explorer world");
    assert_eq!(fence_draw_kw(f, true, 10, None), 0.0);
    assert!((fence_draw_kw(f, true, 10, Some(3)) - 0.5).abs() < 1e-6);
    assert_eq!(fence_draw_kw(f, true, 10, Some(9)), 0.0);
    assert_eq!(fence_draw_kw(f, false, 10, Some(0)), 0.0);
    assert_eq!(may_place_fence(false), Err(Refused::SurvivalOnly));
    assert!(may_place_fence(true).is_ok());
}

/// Task 2.9: a belt is refused past its length or rising faster than a
/// layer in two cells; it moves at its share, holds at 0 ("No power"), and
/// draws only while it carries.
#[test]
fn a_belt_moves_at_its_share_and_holds_at_none() {
    let b = &s().belt;
    assert!(belt_fits(b, &[5; 12]).is_ok());
    assert_eq!(belt_fits(b, &[5; 13]), Err(Refused::TooLong));
    assert!(belt_fits(b, &[5, 5, 6, 6, 7, 7]).is_ok());
    assert!(belt_fits(b, &[5, 6]).is_ok(), "a layer in 2 cells");
    assert_eq!(belt_fits(b, &[5, 6, 7]), Err(Refused::TooSteep));
    assert_eq!(belt_fits(b, &[5, 7]), Err(Refused::TooSteep));
    assert!(belt_fits(b, &[7, 6, 5]).is_ok(), "down is fine");
    // Laid between a bin and a hopper, with a drive.
    let pieces = vec![
        Placed::new(60, 5, Kind::Bin),
        Placed::new(61, 5, Kind::Belt),
        Placed::new(62, 5, Kind::Belt),
        Placed::new(63, 6, Kind::Belt),
        Placed::new(64, 6, Kind::Hopper),
        Placed::new(62, 6, Kind::BeltDrive),
    ];
    let l = layout(&s(), &pieces, &[], &line_neighbours);
    assert_eq!(l.belts.len(), 1);
    let run = &l.belts[0];
    assert_eq!(run.cells.len(), 3);
    assert_eq!(run.drive, Some(record_id(62, 6)));
    let link = run.link.clone().expect("joined");
    assert_eq!((link.from, link.to), (record_id(60, 5), record_id(64, 6)));
    for (share, want) in [(1.0f32, 20u32), (0.5, 10), (0.0, 0)] {
        let mut bin = store(8);
        give(&mut bin, good("gravel"), 40);
        let mut state = ChainState {
            stores: BTreeMap::from([(link.from, bin), (link.to, store(4))]),
            stations: Vec::new(),
            flows: vec![FlowRun {
                link: link.clone(),
                items_per_s: b.items_per_s * share,
                carry: 0.0,
            }],
        };
        let done = settle(&mut state, 10.0);
        assert_eq!(done.moved[&link.via], want, "share {share}");
        assert_eq!(count(&state.stores[&link.from], good("gravel")), 40 - want);
    }
    assert!((belt_draw_kw(b, 12, true) - 1.2).abs() < 1e-6);
    assert_eq!(belt_draw_kw(b, 12, false), 0.0);
}

fn plan(build: Build, stakes: &[(u32, u16)]) -> AqueductPlan {
    AqueductPlan {
        build,
        stakes: stakes
            .iter()
            .map(|&(cell, layer)| Stake { cell, layer })
            .collect(),
        ground: BTreeMap::new(),
    }
}

/// Task 2.10: the trace by its line, the grade (refused uphill, and past
/// `grade_cells` on one level), the span and the height per build, the
/// source and its water, the gate, and the outlet's cells.
#[test]
fn an_aqueduct_runs_downhill_on_the_water_rules_grade() {
    let a = &s().aqueduct;
    let flat = |_| Some(10u16);
    // Downhill from 14 to 10 over 9 cells: on the ground at the outlet.
    let p = plan(Build::Stone, &[(0, 14), (8, 10)]);
    let line = aqueduct::trace_with(&p, &line_cells);
    assert_eq!(line, (0..=8).collect::<Vec<u32>>());
    let cuts = aqueduct::check(&p, a, &line, &flat).unwrap();
    assert_eq!(cuts[0].bed, 14);
    assert_eq!(cuts[8].bed, 10);
    assert!(cuts.windows(2).all(|w| w[1].bed <= w[0].bed), "never rises");
    // The spec's "A trace uphill": red at the cell, "Runs uphill".
    let up = plan(Build::Wood, &[(0, 12), (3, 11), (4, 12)]);
    let line = aqueduct::trace_with(&up, &line_cells);
    let err = aqueduct::check(&up, a, &line, &flat).unwrap_err();
    assert_eq!(err, (Refused::RunsUphill, vec![4]));
    // On one level for longer than the water runs: "Too flat" where it
    // would stop.
    let level = plan(Build::Stone, &[(0, 11), (9, 11)]);
    let line = aqueduct::trace_with(&level, &line_cells);
    let err = aqueduct::check(&level, a, &line, &flat).unwrap_err();
    assert_eq!(err, (Refused::TooFlat, vec![8]));
    // The spec's "Wood against stone": 6 layers above the ground at a
    // support.
    let high = |b| plan(b, &[(0, 16), (5, 16), (6, 15)]);
    let line = aqueduct::trace_with(&high(Build::Wood), &line_cells);
    let err = aqueduct::check(&high(Build::Wood), a, &line, &flat).unwrap_err();
    assert_eq!(err.0, Refused::TooHigh);
    let cuts = aqueduct::check(&high(Build::Stone), a, &line, &flat).unwrap();
    let supports: Vec<usize> = (0..cuts.len()).filter(|&i| cuts[i].support).collect();
    assert_eq!(
        supports,
        vec![0, 3, 6],
        "a pier every 3 cells and at each end"
    );
    let wood_low = plan(Build::Wood, &[(0, 13), (6, 12)]);
    let line = aqueduct::trace_with(&wood_low, &line_cells);
    let cuts = aqueduct::check(&wood_low, a, &line, &flat).unwrap();
    let supports: Vec<usize> = (0..cuts.len()).filter(|&i| cuts[i].support).collect();
    assert_eq!(supports, vec![0, 2, 4, 6], "a trestle every 2 cells");
    // A gap no support can stand in (a river under it) wider than the
    // build spans.
    let river = |c: u32| if (2..=5).contains(&c) { None } else { Some(10) };
    let wide = plan(Build::Wood, &[(0, 13), (7, 12)]);
    let line = aqueduct::trace_with(&wide, &line_cells);
    assert_eq!(
        aqueduct::check(&wide, a, &line, &river).unwrap_err().0,
        Refused::TooWide
    );
    let stone = plan(Build::Stone, &[(0, 13), (5, 12)]);
    let line = aqueduct::trace_with(&stone, &line_cells);
    let narrow = |c: u32| if (2..=3).contains(&c) { None } else { Some(10) };
    assert!(
        aqueduct::check(&stone, a, &line, &narrow).is_ok(),
        "stone spans 3"
    );
    // Too long for its build.
    let long = plan(Build::Wood, &[(0, 40), (60, 10)]);
    let line = aqueduct::trace_with(&long, &line_cells);
    assert_eq!(
        aqueduct::check(&long, a, &line, &flat).unwrap_err().0,
        Refused::TooLong
    );
    // Its pieces: a pier at each support, an arch between, a run in every
    // cell, wood with no arches.
    let p = high(Build::Stone);
    let line = aqueduct::trace_with(&p, &line_cells);
    let cuts = aqueduct::check(&p, a, &line, &flat).unwrap();
    let pieces = aqueduct::pieces(Build::Stone, &cuts);
    let parts = |part: Part| {
        pieces
            .iter()
            .filter(|p| matches!(p.shape, crate::building::Shape::Aqueduct { part: q, .. } if q == part))
            .count()
    };
    assert_eq!(
        (parts(Part::Run), parts(Part::Pier), parts(Part::Arch)),
        (7, 3, 4)
    );
    assert!(pieces.iter().all(|p| p.kit == aqueduct::STONE_KIT));
    let costs = crate::building::costs::CostTable::shipped();
    let tools: BTreeSet<_> = pieces
        .iter()
        .map(|p| costs.tool_of(p).unwrap().unwrap())
        .collect();
    assert_eq!(
        tools,
        BTreeSet::from([crate::building::hammer::SiteTool::Mallet]),
        "stone is struck with the mallet"
    );
    let wood = aqueduct::pieces(
        Build::Wood,
        &aqueduct::check(
            &wood_low,
            a,
            &aqueduct::trace_with(&wood_low, &line_cells),
            &flat,
        )
        .unwrap(),
    );
    assert!(
        wood.iter()
            .all(|p| costs.tool_of(p).unwrap() == Some(crate::building::hammer::SiteTool::Hammer)),
        "wood with a hammer"
    );
    assert!(
        costs
            .cost_of(&wood[0], 1.0)
            .unwrap()
            .iter()
            .any(|(g, _)| g == "log"),
        "a trestle"
    );
    // The source: fresh from a noria, a river, a lake or a well; salt from
    // the sea.
    assert_eq!(aqueduct::source_of(true, false, None), Some(Source::Fresh));
    assert_eq!(aqueduct::source_of(false, true, None), Some(Source::Fresh));
    assert_eq!(
        aqueduct::source_of(false, false, Some(false)),
        Some(Source::Fresh)
    );
    assert_eq!(
        aqueduct::source_of(false, false, Some(true)),
        Some(Source::Salt)
    );
    assert_eq!(aqueduct::source_of(false, false, None), None);
    // The gate: shut, the run past it is dry.
    let standing = vec![true; 9];
    let mut shut = vec![false; 9];
    assert_eq!(aqueduct::wet_to(Some(Source::Fresh), &standing, &shut), 9);
    shut[3] = true;
    assert_eq!(aqueduct::wet_to(Some(Source::Fresh), &standing, &shut), 4);
    assert_eq!(aqueduct::wet_to(None, &standing, &shut), 0, "no source");
    // The outlet's cells.
    let tilled = |c: u32| c >= 8;
    let cells = watered_cells(
        8,
        a.outlet_radius_cells,
        a.outlet_max_cells,
        &tilled,
        &line_neighbours,
    );
    assert_eq!(cells, vec![8, 9, 10]);
}

/// Task 2.11: boats settled in closed form. The spec's "Flour down the
/// valley": a loader at the head of a 20-cell aqueduct launches flour,
/// which reaches the bin under the unloader 40 s after each launch, the
/// boats waiting in the unloader. A full bin holds the boats; no boats, no
/// launch.
#[test]
fn flour_floats_down_the_valley() {
    let a = &s().aqueduct;
    let boat = aqueduct::boat_item();
    let flour = good("flour");
    let mut loader = store(4);
    give(&mut loader, boat, 2);
    give(&mut loader, flour, 32);
    let (mut bin, mut dock) = (store(8), store(8));
    let mut boats = Boats::default();
    let mut arrived_at = Vec::new();
    let mut launched_at = Vec::new();
    let mut t = 0.0;
    while t < 100.0 {
        let done = settle_boats(
            a,
            &mut boats,
            Some(Loading {
                store: &mut loader,
                at: 0,
            }),
            Some(Unloading {
                bin: &mut bin,
                boats: &mut dock,
            }),
            20,
            20,
            t,
            t + 1.0,
        );
        for _ in 0..done.launched {
            launched_at.push(t);
        }
        for _ in 0..done.arrived {
            arrived_at.push(t + 1.0);
        }
        t += 1.0;
    }
    assert_eq!(launched_at, vec![0.0, 4.0], "one every 4 s, two boats");
    assert_eq!(arrived_at, vec![40.0, 44.0], "40 s down a 20-cell run");
    assert_eq!(count(&bin, flour), 32);
    assert_eq!(count(&dock, boat), 2, "the boats wait in the unloader");
    assert_eq!(count(&loader, boat), 0);
    // No boats: no launch.
    give(&mut loader, flour, 16);
    let done = settle_boats(
        a,
        &mut boats,
        Some(Loading {
            store: &mut loader,
            at: 0,
        }),
        None,
        20,
        20,
        100.0,
        110.0,
    );
    assert_eq!(done.launched, 0);
    // A full bin holds the boat in the channel, and loses nothing.
    give(&mut loader, boat, 1);
    let mut full = Hold::sized(1);
    give(&mut full, good("wheat"), 99);
    let mut dock2 = store(4);
    for k in 0..12 {
        let t0 = 110.0 + f64::from(k) * 10.0;
        settle_boats(
            a,
            &mut boats,
            Some(Loading {
                store: &mut loader,
                at: 0,
            }),
            Some(Unloading {
                bin: &mut full,
                boats: &mut dock2,
            }),
            20,
            20,
            t0,
            t0 + 10.0,
        );
    }
    assert_eq!(boats.boats.len(), 1, "held in the channel");
    assert_eq!(boats.boats[0].cargo.map(|c| c.count), Some(16));
    // No water: nothing floats.
    let before = boats.clone();
    settle_boats(a, &mut boats, None, None, 20, 0, 300.0, 400.0);
    assert_eq!(boats.boats, before.boats);
}

/// Task 2.12: a wooden aqueduct burns and the run stops at the gap; a
/// stone one does not burn.
#[test]
fn a_wooden_aqueduct_burns_and_the_run_stops_at_the_gap() {
    let a = &s().aqueduct;
    assert!(a.wood.burns);
    assert!(!a.stone.burns);
    let mut standing = vec![true; 10];
    standing[6] = false; // a plank burnt out
    assert_eq!(aqueduct::wet_to(Some(Source::Fresh), &standing, &[]), 6);
    // Boats float only to the gap.
    let mut boats = Boats {
        boats: vec![aqueduct::Boat {
            at: 2.0,
            cargo: None,
        }],
        next_launch_s: 0.0,
    };
    settle_boats(a, &mut boats, None, None, 10, 6, 0.0, 100.0);
    assert_eq!(boats.boats[0].at, 6.0);
}

/// Stores: give onto its own stacks first, take from the last, pour as far
/// as it fits.
#[test]
fn stores_give_take_and_pour() {
    let mut a = store(2);
    assert_eq!(give(&mut a, good("wheat"), 150), 0);
    assert_eq!(give(&mut a, good("wheat"), 60), 12, "two stacks of 99");
    assert_eq!(room(&a, good("wheat")), 0);
    assert_eq!(take(&mut a, good("wheat"), 100), 100);
    let mut b = store(1);
    give(&mut b, good("flour"), 1);
    assert_eq!(pour(&mut a, &mut b, 50), 0, "no room for wheat");
    let mut c = store(1);
    assert_eq!(pour(&mut a, &mut c, 50), 50);
    assert_eq!(count(&a, good("wheat")), 48);
    assert_eq!(slots_of(&s(), Material::Hopper), Some(4));
    assert_eq!(slots_of(&s(), Material::Bin), Some(8));
    assert_eq!(slots_of(&s(), Material::FishTrap), Some(6));
    assert_eq!(slots_of(&s(), Material::Chute), None);
    let _ = (Stack::new(good("wheat"), 1), Crop::WHEAT);
}

/// A standing order is the player's: refused on a station that cannot run
/// on its own or for a recipe made elsewhere.
#[test]
fn a_standing_order_is_set_only_where_it_can_run() {
    let book = RecipeFile::default().resolve().unwrap();
    let flour = book.get("flour").unwrap();
    let planks = book.get("sawn-planks").unwrap();
    assert!(set_order(Material::Windmill, 1, 2, Some(flour)).is_ok());
    assert_eq!(
        set_order(Material::Windmill, 1, 2, Some(planks)).err(),
        Some(OrderRefused::NotHere)
    );
    assert_eq!(
        set_order(Material::Workbench, 1, 2, None).err(),
        Some(OrderRefused::NotPowered)
    );
    let rec = set_order(Material::SawBench, 3, 4, Some(planks)).unwrap();
    let mut records = Records::new();
    records.put(rec);
    assert_eq!(
        order_of(&records, record_id(3, 4)).as_deref(),
        Some("sawn-planks")
    );
}

/// Every state and refusal a piece says has its line in the locale file
/// (the lint counts these keys by their prefix).
#[test]
fn every_state_and_refusal_has_its_words() {
    let en = crate::locale::Locale::english();
    for st in [
        Status::Running,
        Status::HopperEmpty,
        Status::BinFull,
        Status::NoPower,
        Status::NoWind,
        Status::NoWater,
        Status::SaltWater,
        Status::NoBoats,
        Status::GateShut,
        Status::TrapFull,
        Status::WagesDue,
        Status::Watered,
        Status::Idle,
    ] {
        assert!(en.get(st.key()).is_some(), "{}", st.key());
    }
    for r in [
        Refused::NoBin,
        Refused::NoHopper,
        Refused::NotDownhill,
        Refused::TooLong,
        Refused::TooSteep,
        Refused::RunsUphill,
        Refused::TooFlat,
        Refused::TooHigh,
        Refused::TooWide,
        Refused::Short,
        Refused::NoSwitch,
        Refused::SurvivalOnly,
    ] {
        assert!(en.get(r.key()).is_some(), "{}", r.key());
    }
}
