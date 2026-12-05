use super::*;
use crate::terrain::Material;

fn line() -> LineSettings {
    PowerSettings::default().line
}

/// Cells on a straight line: cell n's neighbours are n - 1 and n + 1, so
/// the hex distance between two cells is their difference.
fn on_a_line(c: u32) -> Vec<u32> {
    let mut out = vec![c + 1];
    if c > 0 {
        out.push(c - 1);
    }
    out
}

fn node(cell: u32, kind: NodeKind) -> Node {
    Node::new(cell, 100, kind)
}

/// design 9: the shipped file is the code's defaults, and is valid.
#[test]
fn the_shipped_file_is_the_defaults_and_valid() {
    let shipped: PowerSettings = ron::from_str(POWER_RON).unwrap();
    assert_eq!(shipped, PowerSettings::default());
    shipped.validate().unwrap();
    assert_eq!(PowerSettings::shipped().network.share_steps, 20);
}

/// design 9: a bad row is refused at load, and says which.
#[test]
fn a_bad_row_is_refused() {
    let bad = |edit: &dyn Fn(&mut PowerSettings)| {
        let mut s = PowerSettings::default();
        edit(&mut s);
        s.validate().unwrap_err()
    };
    assert!(bad(&|s| s.windmill.full_m_s = 2.0).contains("ascend"));
    assert!(bad(&|s| s.windmill.furl_m_s = 8.0).contains("ascend"));
    assert!(bad(&|s| s.appliances[0].draw_kw = 0.0).contains("electric-lamp.draw_kw"));
    assert!(bad(&|s| s.appliances[0].draw_kw = f32::NAN).contains("finite"));
    assert!(bad(&|s| s.appliances[1].time_scale = Some(1.5)).contains("time_scale"));
    assert!(bad(&|s| s.appliances[1].time_scale = Some(0.0)).contains("time_scale"));
    assert!(bad(&|s| s.network.tick_s = 0.0).contains("tick_s"));
    assert!(bad(&|s| s.network.share_steps = 0).contains("share_steps"));
    assert!(bad(&|s| s.water_mill.flow_mean_s = -1.0).contains("flow_mean_s"));
    assert!(bad(&|s| s.line.capacity_kw = 0.0).contains("capacity_kw"));
    assert!(bad(&|s| s.appliances.retain(|a| a.code != BOILER)).contains("boiler"));
    assert!(
        bad(&|s| {
            let again = s.appliances[0].clone();
            s.appliances.push(again);
        })
        .contains("twice")
    );
    // design 15.7: the facing and the shaft rows.
    assert!(bad(&|s| s.windmill.facing_steps = 7).contains("facing_steps"));
    assert!(bad(&|s| s.windmill.facing_steps = 2).contains("facing_steps"));
    assert!(bad(&|s| s.windmill.facing_exponent = 0.0).contains("facing_exponent"));
    assert!(bad(&|s| s.windmill.turn_s = 0.0).contains("turn_s"));
    assert!(bad(&|s| s.shaft.loss_per_cell = 1.0).contains("loss_per_cell"));
    assert!(bad(&|s| s.shaft.loss_per_gearbox = -0.1).contains("loss_per_gearbox"));
    assert!(bad(&|s| s.shaft.cap_kw = 0.0).contains("cap_kw"));
    assert!(bad(&|s| s.shaft.span_cells = 0).contains("span_cells"));
    assert!(bad(&|s| s.appliances.retain(|a| a.code != DOCK_PUMP)).contains("dock-pump"));
    // Zero is a valid loss.
    let mut free = PowerSettings::default();
    free.shaft.loss_per_cell = 0.0;
    free.shaft.loss_per_gearbox = 0.0;
    free.validate().unwrap();
    // A row in RON that names a field the file does not have.
    let text = POWER_RON.replace("rated_kw: 6.0,", "rated_kw: 6.0, rated_mw: 1.0,");
    assert!(ron::from_str::<PowerSettings>(&text).is_err());
}

/// design 4, task 2.1: the wind share at 2, 5, 9 and 22 m/s.
#[test]
fn the_windmill_turns_with_the_wind() {
    let w = PowerSettings::default().windmill;
    assert_eq!(wind_share(&w, 2.0), 0.0, "the sails stand in a calm");
    assert!((wind_share(&w, 5.0) - 0.4).abs() < 1e-6, "(5 - 3) / 5");
    assert_eq!(wind_share(&w, 9.0), 1.0, "full speed");
    assert_eq!(wind_share(&w, 22.0), 0.0, "furled in a gale");
    assert_eq!(wind_steps(&PowerSettings::default(), 5.0), 8);
}

/// design 4: on a rise, clear of trees.
#[test]
fn a_windmill_needs_a_rise_and_no_trees() {
    let w = PowerSettings::default().windmill;
    let hill = [(1, 8), (2, 7), (3, 6), (4, 30)];
    assert_eq!(
        windmill_site(&w, 10, hill, []),
        Ok(()),
        "a cell 4 out is ignored"
    );
    assert_eq!(
        windmill_site(&w, 9, hill, []),
        Err(Refused::LowGround),
        "one layer above the nearest"
    );
    assert_eq!(windmill_site(&w, 10, hill, [2]), Err(Refused::Trees));
    assert_eq!(windmill_site(&w, 10, hill, [3]), Ok(()));
}

/// G14, task 2.1: a windmill beside a pole joins no network.
#[test]
fn a_windmill_joins_no_network() {
    let nodes = [
        node(10, NodeKind::Mill),
        node(11, NodeKind::Pole),
        node(12, NodeKind::Windmill),
        Node::new(11, 101, NodeKind::Windmill),
    ];
    let nets = networks(&nodes, &line(), on_a_line);
    assert_eq!(nets.network(nodes[2].id), None);
    assert_eq!(nets.network(nodes[3].id), None);
    assert_eq!(nets.ids().len(), 1);
    // And it gives the line nothing, whatever the caller says.
    let supply = BTreeMap::from([(nodes[2].id, 3.0)]);
    let loads = BTreeMap::from([(nodes[1].id, 0.0)]);
    let state = tick(&nets, &supply, &loads, &PowerSettings::default());
    assert_eq!(state[&nodes[0].id].supply_kw, 0.0);
}

/// design 5, task 2.2: the water mill's kW from the flow; the sluice.
#[test]
fn the_water_mill_makes_power_from_the_flow() {
    let m = PowerSettings::default().water_mill;
    assert_eq!(mill_kw(&m, 1.2, true, false), 6.0);
    assert_eq!(mill_kw(&m, 2.4, true, false), 6.0, "no more past full flow");
    assert!((mill_kw(&m, 0.6, true, false) - 3.0).abs() < 1e-6);
    assert_eq!(mill_kw(&m, 1.2, false, false), 0.0, "the sluice shut");
    assert_eq!(mill_kw(&m, 1.2, true, true), 0.0, "a frozen river");
    assert_eq!(water_mill_site(&m, Some(0.4)), Ok(()));
    assert_eq!(water_mill_site(&m, Some(0.1)), Err(Refused::StillWater));
    assert_eq!(water_mill_site(&m, None), Err(Refused::StillWater));
}

/// design 13.4: the sluice is a record; none is open.
#[test]
fn the_sluice_is_the_mills_one_record() {
    let mut records = crate::records::Records::new();
    let id = crate::station::record_id(7, 120);
    assert!(sluice_open(&records, id));
    let shut = set_sluice(Material::WaterMill, 7, 120, false, MillRecord::default()).unwrap();
    assert_eq!(shut.id, id);
    records.put(shut);
    assert!(!sluice_open(&records, id));
    assert_eq!(
        set_sluice(Material::Stone, 7, 120, false, MillRecord::default()),
        Err(Refused::NoMill)
    );
}

/// A run of five poles from a mill to a lamp, poles 4 apart.
fn run() -> Vec<Node> {
    vec![
        node(0, NodeKind::Mill),
        node(1, NodeKind::Pole),
        node(5, NodeKind::Pole),
        node(9, NodeKind::Pole),
        node(13, NodeKind::Pole),
        node(17, NodeKind::Pole),
        node(18, NodeKind::Appliance),
    ]
}

/// design 13.2, task 2.3: poles in reach join; a node out of reach of a
/// pole is on its own.
#[test]
fn poles_in_reach_make_one_network() {
    let nodes = run();
    let nets = networks(&nodes, &line(), on_a_line);
    assert_eq!(nets.ids().len(), 1);
    let id = nets.network(nodes[6].id).unwrap();
    assert_eq!(
        id,
        nodes.iter().map(|n| n.id).min().unwrap(),
        "the smallest id"
    );
    // An appliance two cells from the last pole joins nothing.
    let mut far = nodes.clone();
    far[6] = node(19, NodeKind::Appliance);
    let nets = networks(&far, &line(), on_a_line);
    assert_ne!(nets.network(far[6].id), nets.network(far[0].id));
    // A pole five cells on is out of reach.
    let mut gap = nodes.clone();
    gap[2] = node(6, NodeKind::Pole);
    let nets = networks(&gap, &line(), on_a_line);
    assert_ne!(nets.network(gap[1].id), nets.network(gap[2].id));
}

/// design 13.3, task 2.3: a shut sluice stops every appliance the same
/// tick.
#[test]
fn a_shut_sluice_stops_the_line_on_the_tick() {
    let s = PowerSettings::default();
    let nodes = run();
    let nets = networks(&nodes, &s.line, on_a_line);
    let loads = BTreeMap::from([(nodes[6].id, 0.1)]);
    let open = BTreeMap::from([(nodes[0].id, mill_kw(&s.water_mill, 1.2, true, false))]);
    let shut = BTreeMap::from([(nodes[0].id, mill_kw(&s.water_mill, 1.2, false, false))]);
    let lit = tick(&nets, &open, &loads, &s);
    let dark = tick(&nets, &shut, &loads, &s);
    let net = nets.network(nodes[6].id).unwrap();
    assert_eq!(lit[&net].share, 20);
    assert_eq!(dark[&net].share, 0);
    assert_eq!(lamp_level(13, dark[&net].share, 20), 0, "the lamp is dark");
}

/// design 13.2, task 2.4: breaking the middle pole gives two networks on
/// the next tick, the one without a mill at share 0.
#[test]
fn breaking_the_middle_pole_splits_the_line() {
    let s = PowerSettings::default();
    let mut nodes = run();
    let middle = nodes.remove(3);
    assert_eq!(middle.cell, 9);
    let nets = networks(&nodes, &s.line, on_a_line);
    assert_eq!(nets.ids().len(), 2);
    let supply = BTreeMap::from([(nodes[0].id, 6.0)]);
    let loads = BTreeMap::from([(nodes[5].id, 0.1)]);
    let state = tick(&nets, &supply, &loads, &s);
    let lamp_net = nets.network(nodes[5].id).unwrap();
    let mill_net = nets.network(nodes[0].id).unwrap();
    assert_eq!(state[&lamp_net].supply_kw, 0.0);
    assert_eq!(state[&lamp_net].share, 0);
    assert_eq!(state[&mill_net].share, 20, "nothing draws: whole");
    // Set again, it joins back.
    nodes.push(middle);
    assert_eq!(networks(&nodes, &s.line, on_a_line).ids().len(), 1);
}

/// design 13.2, task 2.4: the same ids whatever order the records came in.
#[test]
fn the_networks_do_not_hang_on_the_order() {
    let mut nodes = run();
    nodes.push(node(40, NodeKind::Pole));
    nodes.push(node(41, NodeKind::Appliance));
    let first = networks(&nodes, &line(), on_a_line);
    for turn in 1..nodes.len() {
        let mut other = nodes.clone();
        other.rotate_left(turn);
        let n = other.len();
        other.swap(0, turn % n);
        assert_eq!(networks(&other, &line(), on_a_line), first);
    }
    nodes.reverse();
    assert_eq!(networks(&nodes, &line(), on_a_line), first);
}

/// Two nodes in one cell join, a mill beside a lamp with no pole does not.
#[test]
fn a_shared_cell_joins_and_a_neighbour_does_not() {
    let nodes = [node(3, NodeKind::Mill), node(4, NodeKind::Appliance)];
    let nets = networks(&nodes, &line(), on_a_line);
    assert_ne!(nets.network(nodes[0].id), nets.network(nodes[1].id));
    let nodes = [
        Node::new(3, 100, NodeKind::Mill),
        Node::new(3, 101, NodeKind::Appliance),
    ];
    let nets = networks(&nodes, &line(), on_a_line);
    assert_eq!(nets.network(nodes[0].id), nets.network(nodes[1].id));
}

/// design 13.5, task 2.5: 6.0 kW for 7.0 kW is 0.85, one share for
/// everything (G12).
#[test]
fn the_worked_example_is_seventeen_twentieths() {
    let s = PowerSettings::default();
    let mut nodes = vec![node(0, NodeKind::Mill), node(1, NodeKind::Pole)];
    let draws = [2.0, 1.5, 2.5];
    for (k, _) in draws.iter().enumerate() {
        nodes.push(Node::new(1, 101 + k as u16, NodeKind::Appliance));
    }
    for k in 0..10u16 {
        nodes.push(Node::new(2, 100 + k, NodeKind::Appliance));
    }
    let nets = networks(&nodes, &s.line, on_a_line);
    let mut loads = BTreeMap::new();
    for (k, d) in draws.iter().enumerate() {
        loads.insert(nodes[2 + k].id, *d);
    }
    for n in &nodes[5..] {
        loads.insert(n.id, s.appliance(LAMP).unwrap().draw_kw);
    }
    let supply = BTreeMap::from([(nodes[0].id, 6.0)]);
    let state = tick(&nets, &supply, &loads, &s);
    let net = nets.network(nodes[0].id).unwrap();
    assert!((state[&net].demand_kw - 7.0).abs() < 1e-4);
    assert_eq!(state[&net].share, 17);
    assert!((s.fraction(17) - 0.85).abs() < 1e-6);
    let shares: Shares = state.iter().map(|(k, v)| (*k, v.share)).collect();
    for n in &nodes[2..] {
        assert_eq!(node_share(&nets, &shares, n.id), 17, "one share for all");
    }
    // The grinder's 4 s job at half time on 0.85: 2.35 s.
    let grinder = s.appliance("motor-grinder").unwrap();
    let secs = 4.0 / (grinder.speed() * f64::from(s.fraction(17)));
    assert!((secs - 2.35).abs() < 0.01, "{secs}");
    // The mixer off: whole. Nothing on: whole.
    loads.remove(&nodes[4].id);
    assert_eq!(tick(&nets, &supply, &loads, &s)[&net].share, 20);
    assert_eq!(share_of(6.0, 0.0, 20.0, 20), 20);
    assert_eq!(share_of(6.0, 6.0, 20.0, 20), 20, "exactly enough is whole");
    // The line carries 20 kW: three mills for 30 kW of load is 0.65.
    assert_eq!(share_of(18.0, 30.0, 20.0, 20), 12);
    assert_eq!(share_of(30.0, 30.0, 20.0, 20), 13);
}

/// The spec's supper on a low river: 3 kW for two stoves and a boiler.
#[test]
fn supper_on_a_low_river() {
    let s = PowerSettings::default();
    let stove = s.appliance(STOVE).unwrap();
    let boiler = s.appliance(BOILER).unwrap();
    let demand = 2.0 * draw_kw(stove, true) + draw_kw(boiler, true);
    assert_eq!(share_of(3.0, demand, s.line.capacity_kw, 20), 17);
}

/// Only changes are sent.
#[test]
fn only_a_changed_share_is_published() {
    let before = Shares::from([(1, 20), (2, 17)]);
    let after = Shares::from([(1, 20), (2, 12), (3, 20)]);
    assert_eq!(changed(&before, &after), vec![(2, 12), (3, 20)]);
    assert!(changed(&after, &after).is_empty());
}

/// design 13.6, task 2.6: a job's progress across three share changes is
/// the integral, and a lost checkpoint is recomputed the same.
#[test]
fn a_work_clock_is_the_integral_of_its_share() {
    let steps = 20;
    let speed = 1.0;
    let mut clock = WorkClock::default();
    assert_eq!(clock.at(50.0, steps, speed), 0.0, "no checkpoint: no work");
    // Share 1 from 0 to 10, 0.5 to 30, 0.85 to 50.
    let share_at = |t: f64| {
        if t < 10.0 {
            20
        } else if t < 30.0 {
            10
        } else {
            17
        }
    };
    assert!(clock.reshare(0.0, 20, steps, speed));
    assert!(!clock.reshare(5.0, 20, steps, speed), "unchanged: no line");
    assert!(clock.reshare(10.0, 10, steps, speed));
    assert!(clock.reshare(30.0, 17, steps, speed));
    let integral = 10.0 * 1.0 + 20.0 * 0.5 + 20.0 * 0.85;
    let done = clock.at(50.0, steps, speed);
    assert!((done - integral).abs() < 1e-5, "{done}");
    let again = WorkClock::recompute(0.0, 0.0, 50.0, 1.0, steps, speed, share_at);
    assert!((again - done).abs() < 1e-5, "{again}");
    // A record round trip keeps it.
    let rec = clock_record(9, &clock);
    let mut records = crate::records::Records::new();
    records.put(rec);
    assert_eq!(work_clock(&records, 9), clock);
    assert_eq!(work_clock(&records, 10), WorkClock::default());
}

/// design 13.5, 14.1, task 2.8: the stove cooks a campfire dish in 0.6 of
/// its time on power, at shares 1, 0.5 and 0, and stops losing nothing.
#[test]
fn the_stove_and_the_boiler_run_at_the_share() {
    use crate::station::{RecipeBook, StationState, station_by_code};
    let s = PowerSettings::default();
    let stove = s.appliance(STOVE).unwrap();
    let campfire = station_by_code("campfire").unwrap();
    let row = station_by_code(STOVE).unwrap();
    assert_eq!(row.material, Some(Material::ElectricStove));
    assert_eq!(row.recipes_of, Some("campfire"));
    let dish = crate::station::Recipe {
        code: "test-dish".into(),
        station: campfire,
        secs: 30.0,
        inputs: vec![(crate::inventory::Item::Good(crate::goods::Good::WHEAT), 1)],
        outputs: vec![(crate::inventory::Item::Good(crate::goods::Good::WHEAT), 1)],
        tools: vec![],
        survival: false,
    };
    let book = RecipeBook {
        recipes: vec![dish.clone()],
        survival: false,
    };
    for (share, done_at) in [(20u8, Some(18.0)), (10, Some(36.0)), (0, None)] {
        let mut clock = WorkClock::default();
        clock.reshare(0.0, share, 20, stove.speed());
        let mut state = StationState::new(row);
        let mut slots = crate::inventory::Slots::default();
        slots.give(crate::inventory::Item::Good(crate::goods::Good::WHEAT), 1);
        state
            .queue(&mut slots, &dish, clock.at(0.0, 20, stove.speed()))
            .unwrap();
        // Its job is in hand whatever the share, so it draws, and the share
        // it waits on is the one that would run it.
        assert!(state.working(&book, clock.at(1.0, 20, stove.speed())));
        match done_at {
            Some(t) => {
                let before = clock.at(t - 0.01, 20, stove.speed());
                let after = clock.at(t + 0.01, 20, stove.speed());
                assert!(state.clone().collect(&mut slots, &book, before) == 0);
                assert_eq!(state.collect(&mut slots, &book, after), 1, "share {share}");
            }
            None => {
                let later = clock.at(1.0e6, 20, stove.speed());
                assert_eq!(state.collect(&mut slots, &book, later), 0);
                assert!(state.busy(), "it waits, losing nothing");
                // The sluice opens: it finishes.
                clock.reshare(1.0e6, 20, 20, stove.speed());
                let done = clock.at(1.0e6 + 18.01, 20, stove.speed());
                assert_eq!(state.collect(&mut slots, &book, done), 1);
            }
        }
    }
    // It draws only while it works.
    assert_eq!(draw_kw(stove, true), 1.0);
    assert_eq!(draw_kw(stove, false), 0.0);
    let boiler = s.appliance(BOILER).unwrap();
    assert_eq!(draw_kw(boiler, true), 1.5);
    assert_eq!(boiler.speed(), 1.0);
}

/// Lamps are the meter: they dim with the share.
#[test]
fn a_lamp_dims_with_the_share() {
    assert_eq!(lamp_level(13, 20, 20), 13);
    assert_eq!(lamp_level(13, 17, 20), 11);
    assert_eq!(lamp_level(13, 0, 20), 0);
}

/// A mean over its window.
#[test]
fn a_mean_forgets_what_is_older_than_its_window() {
    let mut m = Mean::default();
    assert_eq!(m.push(0.0, 1.0, 60.0), 1.0);
    m.push(30.0, 0.0, 60.0);
    assert_eq!(m.value(), 0.5);
    m.push(90.0, 0.0, 60.0);
    assert_eq!(m.value(), 0.0, "the first sample is past the window");
    assert_eq!(m.push(10.0, 4.0, 60.0), 4.0, "the clock went back");
}

/// Every power block is a node of the kind it is, and only those are.
#[test]
fn the_blocks_are_the_nodes() {
    assert_eq!(node_kind(Material::WaterMill), Some(NodeKind::Mill));
    assert_eq!(node_kind(Material::PowerPole), Some(NodeKind::Pole));
    assert_eq!(node_kind(Material::Windmill), Some(NodeKind::Windmill));
    for m in [
        Material::ElectricLamp,
        Material::ElectricStove,
        Material::Boiler,
    ] {
        assert_eq!(node_kind(m), Some(NodeKind::Appliance));
        let row = PowerSettings::default();
        assert!(row.appliance(appliance_code(m).unwrap()).is_some());
    }
    assert_eq!(node_kind(Material::Grinder), None);
}

/// The planet's own cells: a pole joins one four cells off.
#[test]
fn networks_on_the_planets_cells() {
    let a = crate::cell_key::key(crate::cell_key::Address {
        face: 0,
        level: crate::roads::LEVEL,
        i: 100,
        j: 100,
    });
    let Some(a) = a else {
        return;
    };
    let ring4 = within(a, 4, &crate::roads::neighbours);
    let four = *ring4.iter().find(|(_, d)| **d == 4).unwrap().0;
    let five = *within(a, 5, &crate::roads::neighbours)
        .iter()
        .find(|(_, d)| **d == 5)
        .unwrap()
        .0;
    let s = PowerSettings::default();
    let joined = networks_on_planet(
        &[node(a, NodeKind::Pole), node(four, NodeKind::Pole)],
        &s.line,
    );
    assert_eq!(joined.ids().len(), 1);
    let apart = networks_on_planet(
        &[node(a, NodeKind::Pole), node(five, NodeKind::Pole)],
        &s.line,
    );
    assert_eq!(apart.ids().len(), 2);
}

/// The record kinds a world author can name: a station's clock is written
/// by the power process and must read back.
#[test]
fn the_power_records_read_back_under_their_authors() {
    use crate::records::{Author, Record};
    for kind in [MILL_KIND, CLOCK_KIND] {
        let author = Author::World {
            process: "power".into(),
            kind: kind.into(),
            id: 9,
        };
        let line = Record::of(kind, 9, 1, &WorkClock::default()).line(&author);
        let (back, record) = Record::parse_line(&line).expect(kind);
        assert_eq!(back, author);
        assert_eq!(record.kind, kind);
    }
}

// ---- Fittings and the windmill's floor (design, "Fittings") ---------------

/// A motor fits a grinder and a mixer, bellows a forge, and nothing else;
/// a fitted station refuses a second, a busy one any; the record reads back.
#[test]
fn fittings_fit_where_the_rule_says() {
    use crate::records::Records;
    let mut records = Records::new();
    assert_eq!(
        fit_code(Material::Grinder, Fitting::Motor),
        Some("motor-grinder")
    );
    assert_eq!(
        fit_code(Material::Mixer, Fitting::Motor),
        Some("motor-mixer")
    );
    assert_eq!(fit_code(Material::Forge, Fitting::Bellows), Some("bellows"));
    assert_eq!(fit_code(Material::Forge, Fitting::Motor), None);
    assert_eq!(fit_code(Material::Grinder, Fitting::Bellows), None);
    assert_eq!(
        fit(&records, Material::Workbench, 5, 100, Fitting::Motor, false),
        Err(FitRefused::NoFit)
    );
    assert_eq!(
        fit(&records, Material::Grinder, 5, 100, Fitting::Motor, true),
        Err(FitRefused::Busy)
    );
    let r = fit(&records, Material::Grinder, 5, 100, Fitting::Motor, false).unwrap();
    assert_eq!(r.kind, FIT_KIND);
    records.put(r);
    let id = crate::station::record_id(5, 100);
    assert_eq!(fitted(&records, id), Some(Fitting::Motor));
    assert_eq!(
        fitted_on(&records, id, Material::Grinder),
        Some(Fitting::Motor)
    );
    // A forge set in its cell later is not driven by the grinder's motor.
    assert_eq!(fitted_on(&records, id, Material::Forge), None);
    assert_eq!(
        fit(&records, Material::Grinder, 5, 100, Fitting::Motor, false),
        Err(FitRefused::Fitted)
    );
    for s in [Fitting::Motor, Fitting::Bellows] {
        assert_eq!(Fitting::of_good(s.good()), Some(s));
    }
    assert_eq!(
        appliance_code_fitted(Material::Grinder, Some(Fitting::Motor)),
        Some("motor-grinder")
    );
    assert_eq!(appliance_code_fitted(Material::Grinder, None), None);
    assert_eq!(drive_name(Material::Forge), Some("bellows"));
    for code in ["motor-grinder", "motor-mixer", "bellows"] {
        assert!(PowerSettings::default().appliance(code).is_some(), "{code}");
    }
}

/// A fitted station is an appliance node beside the power blocks; an
/// unfitted one is none.
#[test]
fn a_fitted_station_is_an_appliance_node() {
    let mut edits = crate::edits::Edits::new();
    for (cell, material) in [
        (1, Material::Grinder),
        (2, Material::Mixer),
        (3, Material::PowerPole),
    ] {
        edits.set(crate::edits::Edit {
            cell,
            layer: 100,
            material,
        });
    }
    let mut records = crate::records::Records::new();
    assert_eq!(nodes_of_fitted(&edits, &records), nodes_of(&edits));
    records.put(fit(&records, Material::Grinder, 1, 100, Fitting::Motor, false).unwrap());
    let nodes = nodes_of_fitted(&edits, &records);
    assert_eq!(
        nodes,
        vec![
            Node::new(1, 100, NodeKind::Appliance),
            Node::new(3, 100, NodeKind::Pole)
        ]
    );
}

/// A grinder beside a windmill on its layer is on its floor; of two, the
/// lower record id; one on another layer or further off is not.
#[test]
fn one_grinder_stands_on_a_windmills_floor() {
    let windmills = [node(10, NodeKind::Windmill)];
    let grinders = [(9, 100), (11, 100), (13, 100)];
    let w = windmills[0].id;
    assert_eq!(on_floor(9, 100, &windmills, &grinders, &on_a_line), Some(w));
    assert_eq!(on_floor(11, 100, &windmills, &grinders, &on_a_line), None);
    assert_eq!(on_floor(13, 100, &windmills, &grinders, &on_a_line), None);
    assert_eq!(
        on_floor(11, 101, &windmills, &[(11, 101)], &on_a_line),
        None
    );
    assert_eq!(
        on_floor(11, 100, &windmills, &[(11, 100)], &on_a_line),
        Some(w)
    );
}

/// `advanced-smelting` task 2.1b, the spec's "A mill with no power" and "A
/// powered mill": the rolling mill and the advanced blast furnace are
/// appliances on the line. A rolling mill alone, with no water mill on its
/// network, runs at a share of 0 and rolls nothing however long it waits;
/// joined by a pole to a running water mill it runs at the full share, and 2
/// steel ingots queued for plate give 1 steel plate when the job finishes.
#[test]
fn a_rolling_mill_rolls_only_on_power() {
    use crate::goods::Good;
    use crate::inventory::{Item, Slots};
    use crate::station::{RecipeFile, StationState, station_of};
    let s = PowerSettings::default();
    let book = RecipeFile::default().resolve().unwrap();
    for m in [Material::RollingMill, Material::AdvancedBlastFurnace] {
        assert_eq!(node_kind(m), Some(NodeKind::Appliance), "{m:?}");
        let code = appliance_code(m).unwrap();
        assert!(s.appliance(code).is_some(), "{code} has its row");
        assert_eq!(station_of(m).map(|r| r.code), Some(code));
    }
    // The blast furnace of rung 1 and the other new stations need no power.
    for m in [
        Material::CokeOven,
        Material::BlastFurnace,
        Material::GlassKiln,
        Material::Loom,
        Material::TarKiln,
    ] {
        assert_eq!(node_kind(m), None, "{m:?}");
        assert_eq!(appliance_code(m), None, "{m:?}");
    }
    let row = s.appliance(ROLLING_MILL).unwrap();
    let mill_row = station_of(Material::RollingMill).unwrap();
    let plate = book.get("steel-plate").unwrap();
    assert_eq!(plate.station.code, "rolling-mill");
    let mill_at = node(3, NodeKind::Appliance);
    let steps = s.full();
    // What one network gives the rolling mill, with or without a water
    // mill joined to it.
    let share_for = |nodes: &[Node]| {
        let nets = networks(nodes, &s.line, on_a_line);
        let supply: BTreeMap<u64, f32> = nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Mill)
            .map(|n| (n.id, mill_kw(&s.water_mill, 1.2, true, false)))
            .collect();
        let loads = BTreeMap::from([(mill_at.id, draw_kw(row, true))]);
        let states = tick(&nets, &supply, &loads, &s);
        let shares: Shares = states.iter().map(|(k, v)| (*k, v.share)).collect();
        node_share(&nets, &shares, mill_at.id)
    };
    let alone = share_for(&[mill_at]);
    let powered = share_for(&[
        node(0, NodeKind::Mill),
        node(1, NodeKind::Pole),
        node(2, NodeKind::Pole),
        mill_at,
    ]);
    assert_eq!(alone, 0, "no water mill: no power");
    assert_eq!(powered, steps, "one water mill carries the rolling mill");
    let queued = || {
        let mut slots = Slots::default();
        slots.give(Item::Good(Good::STEEL_INGOT), 2);
        let mut state = StationState::new(mill_row);
        state.queue(&mut slots, plate, 0.0).unwrap();
        assert_eq!(slots.count(Item::Good(Good::STEEL_INGOT)), 0, "taken");
        (state, slots)
    };
    // No power: the clock stands and nothing is rolled.
    let mut clock = WorkClock::default();
    clock.reshare(0.0, alone, steps, row.speed());
    let (mut state, mut slots) = queued();
    let later = clock.at(1.0e6, steps, row.speed());
    assert_eq!(later, 0.0);
    assert_eq!(state.collect(&mut slots, &book, later), 0);
    assert_eq!(slots.count(Item::Good(Good::STEEL_PLATE)), 0);
    assert!(state.busy(), "it waits, losing nothing");
    // Power: the plate comes out when the job's time has passed.
    let mut clock = WorkClock::default();
    clock.reshare(0.0, powered, steps, row.speed());
    let (mut state, mut slots) = queued();
    let secs = f64::from(plate.secs);
    let before = clock.at(secs - 0.01, steps, row.speed());
    assert_eq!(state.collect(&mut slots, &book, before), 0);
    let after = clock.at(secs + 0.01, steps, row.speed());
    assert_eq!(state.collect(&mut slots, &book, after), 1);
    assert_eq!(slots.count(Item::Good(Good::STEEL_PLATE)), 1);
    assert!(!state.busy());
}

// ---- The facing (design 15.1, 15.2) ----------------------------------------

/// design 15.2: head on 1, 60 degrees off 0.5, side on and from behind 0.
#[test]
fn the_facing_share_is_the_cosine_off_the_wind() {
    let s = PowerSettings::default().windmill;
    let face = glam::Vec3::X;
    // The wind blows toward -x: it comes from +x, the way the sails face.
    let from = |deg: f32| {
        let a = deg.to_radians();
        -glam::Vec3::new(a.cos(), 0.0, a.sin()) * 9.0
    };
    assert!((facing_share(&s, face, from(0.0)) - 1.0).abs() < 1e-5);
    assert!((facing_share(&s, face, from(60.0)) - 0.5).abs() < 1e-5);
    assert!((facing_share(&s, face, from(30.0)) - 0.866).abs() < 1e-3);
    assert!(facing_share(&s, face, from(90.0)) < 1e-5, "side on");
    assert_eq!(facing_share(&s, face, from(180.0)), 0.0, "from behind");
    assert_eq!(facing_share(&s, face, glam::Vec3::ZERO), 0.0, "calm");
    // The exponent sharpens it.
    let sharp = WindmillSettings {
        facing_exponent: 2.0,
        ..s.clone()
    };
    assert!((facing_share(&sharp, face, from(60.0)) - 0.25).abs() < 1e-5);
}

/// design 15.1, 15.2: the windmill's share is wind times facing; one with
/// no facing in its record keeps 1; one turning its cap gives nothing.
#[test]
fn a_windmills_share_is_wind_times_facing() {
    let s = PowerSettings::default().windmill;
    let up = glam::Vec3::Y;
    let side0 = glam::Vec3::X;
    let dir = |f: u8| facing_direction(&s, up, side0, f);
    // Twelve ways, a twelfth of a turn apart; the worst is 15 degrees off.
    assert!((dir(0) - glam::Vec3::X).length() < 1e-5);
    assert!((dir(3).dot(glam::Vec3::X)).abs() < 1e-5);
    assert!((dir(1).dot(dir(0)) - (30f32).to_radians().cos()).abs() < 1e-5);
    let wind = -glam::Vec3::X * 10.0; // from +x, 10 m/s: wind share 1
    let old = MillRecord::default();
    assert_eq!(windmill_share(&s, &old, 10.0, wind, dir, 0.0), 1.0);
    // An old windmill keeps 1 whatever the wind's direction.
    assert_eq!(
        windmill_share(&s, &old, 10.0, glam::Vec3::Z * 10.0, dir, 0.0),
        1.0
    );
    let faced = |f: u8| MillRecord {
        facing: Some(f),
        turned_s: Some(0.0),
        ..MillRecord::default()
    };
    let at = |f: u8, v: f32| windmill_share(&s, &faced(f), v, wind, dir, 100.0);
    assert!((at(0, 10.0) - 1.0).abs() < 1e-5, "head on");
    assert!((at(2, 10.0) - 0.5).abs() < 1e-5, "60 degrees off");
    assert!((at(1, 10.0) - 0.866).abs() < 1e-3, "30 degrees off");
    assert!(at(3, 10.0) < 1e-5, "side on");
    assert_eq!(at(6, 10.0), 0.0, "from behind");
    // Wind 6 m/s (share 0.6), 60 degrees off (0.5): 0.3.
    assert!((at(2, 6.0) - 0.3).abs() < 1e-5);
    // Turning: nothing for turn_s after the turn.
    assert_eq!(windmill_share(&s, &faced(0), 10.0, wind, dir, 1.0), 0.0);
    assert!((windmill_share(&s, &faced(0), 10.0, wind, dir, 2.0) - 1.0).abs() < 1e-5);
    // The ghost snaps to the nearest twelfth of the view.
    assert_eq!(facing_toward(&s, up, side0, dir(5) + up * 0.4), 5);
    assert_eq!(facing_toward(&s, up, side0, glam::Vec3::X), 0);
    assert_eq!(facing_stepped(&s, 0, -1), 11);
    assert_eq!(facing_stepped(&s, 11, 1), 0);
}

/// design 15.1, 15.8: a turn and a clutch are lines in the mill's record
/// that keep its other settings; a record from before reads as before.
#[test]
fn a_turn_and_a_clutch_keep_the_mills_other_settings() {
    let s = PowerSettings::default().windmill;
    let old: MillRecord = ron::from_str("(sluice_open:false)").unwrap();
    assert_eq!(
        old,
        MillRecord {
            sluice_open: false,
            ..MillRecord::default()
        }
    );
    assert_eq!(old.clutch, None, "an old mill is on the line");
    let line = set_clutch(Material::WaterMill, 7, 120, Clutch::Shaft, old).unwrap();
    let got: MillRecord = line.read().unwrap();
    assert_eq!((got.sluice_open, got.clutch), (false, Some(Clutch::Shaft)));
    // The sluice opened keeps the clutch.
    let line = set_sluice(Material::WaterMill, 7, 120, true, got).unwrap();
    let got: MillRecord = line.read().unwrap();
    assert_eq!((got.sluice_open, got.clutch), (true, Some(Clutch::Shaft)));
    assert_eq!(
        set_clutch(Material::Windmill, 7, 120, Clutch::Shaft, old),
        Err(Refused::NoMill)
    );
    // A windmill turned: its facing and when; refused while it turns, off
    // a windmill, and past its steps.
    let none = MillRecord::default();
    let line = set_facing(&s, Material::Windmill, 7, 120, 4, 50.0, none).unwrap();
    let got: MillRecord = line.read().unwrap();
    assert_eq!((got.facing, got.turned_s), (Some(4), Some(50.0)));
    assert_eq!(
        set_facing(&s, Material::Windmill, 7, 120, 5, 51.0, got),
        Err(Refused::Turning)
    );
    assert!(set_facing(&s, Material::Windmill, 7, 120, 5, 52.0, got).is_ok());
    assert_eq!(
        set_facing(&s, Material::WaterMill, 7, 120, 5, 60.0, none),
        Err(Refused::NoMill)
    );
    assert_eq!(
        set_facing(&s, Material::Windmill, 7, 120, 12, 60.0, none),
        Err(Refused::NoMill)
    );
    // A record with only the sluice is written as it always was.
    let plain = set_sluice(Material::WaterMill, 7, 120, false, none).unwrap();
    assert_eq!(plain.body, "(sluice_open:false)");
}
