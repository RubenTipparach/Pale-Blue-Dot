use super::*;
use crate::missions::infrastructure::tests::{infra_chain, shipped_book};
use crate::missions::{Objective, Progress};

fn none(_: &Objective) -> u32 {
    0
}

/// Whether `h` moves `id` on, with every other mission done: the mission
/// done, or its counts up.
fn advances(id: &str, h: &Happened) -> bool {
    let chain = infra_chain();
    let m = chain.get(id).unwrap_or_else(|| panic!("{id}"));
    assert!(m.pending.is_none(), "{id} is live: {:?}", m.pending);
    let mut p = Progress::default();
    for other in &chain.missions {
        if other.id != id {
            p.done.insert(other.id.clone());
        }
    }
    p.record(&chain, h, &none);
    p.is_done(id) || p.counts.get(id).is_some_and(|c| c.iter().any(|n| *n > 0))
}

/// A strip of cells 0..n, each beside the next.
fn strip(c: u32) -> Vec<u32> {
    let mut v = vec![c + 1];
    if c > 0 {
        v.push(c - 1);
    }
    v
}

/// 3.1: paving the cell that joins a road from town 1's footprint (cell 0)
/// to town 2's (cell 10) counts "Town to town" once; paving on it does not.
#[test]
fn a_road_joining_two_towns_counts_town_to_town() {
    let town_of = |c: u32| match c {
        0 => Some(1),
        10 => Some(2),
        _ => None,
    };
    let no_door = |_: u32| false;
    let road = |c: u32| (1..=9).contains(&c);
    let got = paved(5, &road, &strip, &town_of, &no_door);
    assert_eq!(got, [Happened::new(Kind::Pave, "towns", 1)]);
    assert!(advances("two-towns", &got[0]));
    // Half the road: one town only.
    let half = |c: u32| (1..=5).contains(&c);
    assert!(paved(5, &half, &strip, &town_of, &no_door).is_empty());
}

/// 3.1: a street from a building's door (cell 20) to a town (cell 26's
/// footprint) counts its cells when it joins, then one a cell.
#[test]
fn a_street_from_a_door_to_a_town_counts_its_cells() {
    let town_of = |c: u32| (c == 26).then_some(4);
    let door = |c: u32| c == 20;
    let road = |c: u32| (20..=25).contains(&c);
    let got = paved(23, &road, &strip, &town_of, &door);
    assert_eq!(got, [Happened::new(Kind::Pave, "street", 6)]);
    assert!(advances("street", &got[0]));
    let mut p = Progress::default();
    let chain = infra_chain();
    for m in &chain.missions {
        if m.id != "street" {
            p.done.insert(m.id.clone());
        }
    }
    p.record(&chain, &got[0], &none);
    assert!(p.is_done("street"), "six cells pave the street");
    // One more cell on a street already joined counts one.
    let longer = |c: u32| (20..=26).contains(&c) && c != 26 || c == 19;
    assert_eq!(
        paved(19, &longer, &strip, &town_of, &door),
        [Happened::new(Kind::Pave, "street", 1)]
    );
}

fn ring_around(centre: glam::Vec3, r: f32) -> Vec<glam::Vec3> {
    let (u, v) = centre.any_orthonormal_pair();
    (0..6)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            (centre + (u * a.cos() + v * a.sin()) * r).normalize()
        })
        .collect()
}

/// 3.3: a wall raised with a gate counts "A gate in the wall"; closed round
/// a town's anchor it counts "Wall a town"; round nothing, or open, not.
#[test]
fn a_closed_wall_with_a_gate_round_a_town_walls_it() {
    use crate::building::wall::WallPlan;
    let town = glam::Vec3::new(0.3, 0.8, 0.2).normalize();
    let ring = ring_around(town, 0.001);
    let mut plan = WallPlan::new("palisade");
    plan.closed = true;
    plan.gate = Some(1);
    let got = wall_raised(&plan, &ring, &[town]);
    assert_eq!(
        got,
        [
            Happened::new(Kind::Build, "wall-gate", 1),
            Happened::new(Kind::Build, "walled", 1)
        ]
    );
    assert!(advances("wall-gate", &got[0]));
    assert!(advances("walled", &got[1]));
    let elsewhere = ring_around(glam::Vec3::X, 0.001);
    assert_eq!(wall_raised(&plan, &elsewhere, &[town]).len(), 1);
    plan.closed = false;
    assert_eq!(wall_raised(&plan, &ring, &[town]).len(), 1);
    plan.gate = None;
    assert!(wall_raised(&plan, &ring, &[town]).is_empty());
}

fn line_neighbours(c: u32) -> Vec<u32> {
    strip(c)
}

/// 3.5: a windmill and a water mill set count when set, never at the first
/// look; poles joined to the mill count once each, a pole 12 cells off
/// strings the line, and a sluice shut at night counts.
#[test]
fn the_power_branch_counts_from_the_power_tick() {
    let mill = Node::new(0, 150, NodeKind::Mill);
    let windmill = Node::new(100, 150, NodeKind::Windmill);
    let near = Node::new(4, 150, NodeKind::Pole);
    let far = Node::new(12, 150, NodeKind::Pole);
    let mut watch = PowerWatch::default();
    let mut open = true;
    let mut nets = Networks::default();
    let look_driven = |watch: &mut PowerWatch,
                       nodes: &[Node],
                       nets: &Networks,
                       open: bool,
                       driven: &[(u64, &'static str)]| {
        let sluice = move |_: u64| open;
        let night = |_: u32| true;
        power_seen(
            watch,
            &PowerLook {
                serial: 1,
                nodes,
                networks: nets,
                sluice_open: &sluice,
                night: &night,
                neighbours: &line_neighbours,
                driven,
            },
        )
    };
    let look = |watch: &mut PowerWatch, nodes: &[Node], nets: &Networks, open: bool| {
        look_driven(watch, nodes, nets, open, &[])
    };
    assert!(
        look(&mut watch, &[], &nets, open).is_empty(),
        "the first look"
    );
    let got = look(&mut watch, &[mill, windmill], &nets, open);
    assert_eq!(
        got,
        [
            Happened::new(Kind::Flow, "water-mill", 1),
            Happened::new(Kind::Rise, "windmill", 1)
        ]
    );
    assert!(advances("water-mill", &got[0]));
    assert!(advances("windmill", &got[1]));
    nets.of.insert(mill.id, 7);
    nets.of.insert(near.id, 7);
    let got = look(&mut watch, &[mill, windmill, near], &nets, open);
    assert_eq!(got, [Happened::new(Kind::Pole, "pole", 1)]);
    assert!(advances("poles", &got[0]));
    nets.of.insert(far.id, 7);
    let got = look(&mut watch, &[mill, windmill, near, far], &nets, open);
    assert_eq!(
        got,
        [
            Happened::new(Kind::Pole, "pole", 1),
            Happened::new(Kind::Line, "line", 1)
        ]
    );
    assert!(advances("line", &got[1]));
    assert!(look(&mut watch, &[mill, windmill, near, far], &nets, open).is_empty());
    open = false;
    let got = look(&mut watch, &[mill, windmill, near, far], &nets, open);
    assert_eq!(got, [Happened::new(Kind::Sluice, "sluice", 1)]);
    assert!(advances("sluice", &got[0]));
    // A station first seen driven counts its drive once (`early-power`
    // "Fittings"): the floor's grinder, a fitted mixer, the forge's bellows.
    let all = [mill, windmill, near, far];
    let driven = [(1u64 << 16, "grinder"), (2u64 << 16, "bellows")];
    let got = look_driven(&mut watch, &all, &nets, open, &driven);
    assert_eq!(
        got,
        [
            Happened::new(Kind::Drive, "grinder", 1),
            Happened::new(Kind::Drive, "bellows", 1)
        ]
    );
    assert!(advances("wind-grinder", &got[0]));
    assert!(advances("bellows", &got[1]));
    assert!(look_driven(&mut watch, &all, &nets, open, &driven).is_empty());
    let got = look_driven(&mut watch, &all, &nets, open, &[(3u64 << 16, "mixer")]);
    assert_eq!(got, [Happened::new(Kind::Drive, "mixer", 1)]);
    assert!(advances("motor-mixer", &got[0]));
    // `early-power` design 16.5: a water wheel set counts its flow, and the
    // shaft missions count what the shafts first drive.
    let wheel = Node::new(900, 100, NodeKind::Wheel);
    let with_wheel = [mill, windmill, near, far, wheel];
    let got = look_driven(&mut watch, &with_wheel, &nets, open, &[]);
    assert_eq!(got, [Happened::new(Kind::Flow, "water-wheel", 1)]);
    assert!(advances("water-wheel", &got[0]));
    for (id, name, mission) in [
        (4u64 << 16, "facing", "face-wind"),
        (5u64 << 16, "shaft", "shafts"),
        (6u64 << 16, "pump", "shaft-work"),
        (7u64 << 16, "saw", "shaft-work"),
        (8u64 << 16, "shaft-grinder", "shaft-work"),
        (9u64 << 16, "shaft-mixer", "shaft-work"),
    ] {
        let got = look_driven(&mut watch, &with_wheel, &nets, open, &[(id, name)]);
        assert_eq!(got, [Happened::new(Kind::Drive, name, 1)]);
        assert!(advances(mission, &got[0]), "{name} advances {mission}");
    }
}

/// 3.5: what the water mills make counts in whole kWh.
#[test]
fn power_made_counts_whole_kwh() {
    let mut watch = PowerWatch::default();
    assert_eq!(power_made(&mut watch, 6.0, 300.0), None, "half a kWh");
    let got = power_made(&mut watch, 6.0, 300.0).unwrap();
    assert_eq!(got, Happened::new(Kind::Power, "kwh", 1));
    assert!(advances("turn", &got));
}

/// 3.5 and 3.6: the windmill grinding wheat counts `grind wheat`; on its own
/// it counts `auto ground` too, and a mixer on its own `auto gravel`.
#[test]
fn stations_count_what_they_ground_and_made_on_their_own() {
    let book = shipped_book();
    let flour = book.get("flour").unwrap();
    let got = station_made(flour, 2, false);
    assert_eq!(
        got,
        [
            Happened::new(Kind::Grind, "wheat", 6),
            Happened::new(Kind::Grind, "flour", 4)
        ]
    );
    assert!(advances("grind", &got[0]));
    let got = station_made(flour, 2, true);
    assert_eq!(got[2], Happened::new(Kind::Auto, "ground", 4));
    assert!(advances("hopper", &got[2]));
    // Feed mash counts by what came out ("Mash for the herd").
    let mash = book.get("feed-mash").unwrap();
    let got = station_made(mash, 3, false);
    assert_eq!(got[2], Happened::new(Kind::Grind, "feed-mash", 6));
    assert!(advances("mash", &got[2]));
    let gravel = book.get("mixed-gravel").unwrap();
    let got = station_made(gravel, 1, true);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].kind, Kind::Auto);
    assert_eq!(got[0].what, "gravel");
    assert!(advances("chute", &got[0]));
    assert!(station_made(gravel, 1, false).is_empty());
}

/// 3.6: boats, belts, watered cells, an aqueduct's cells, dusk and a fed
/// day each move their mission.
#[test]
fn the_automation_branch_counts_from_the_settle() {
    for (id, what) in [
        ("boats", "boat"),
        ("belt", "belt"),
        ("noria", "watered"),
        ("aqueduct", "aqueduct"),
    ] {
        let h = auto(what, 3).unwrap();
        assert!(advances(id, &h), "{id}");
    }
    assert_eq!(auto("belt", 0), None);
    let was = BTreeMap::from([(1, false), (2, true)]);
    let now = BTreeMap::from([(1, true), (2, true), (3, true)]);
    let got = dusk(&was, &now).unwrap();
    assert_eq!(got, Happened::new(Kind::Auto, "dusk", 1));
    assert!(advances("daylight", &got));
    let mut watch = AutoWatch::default();
    assert_eq!(
        fed(&mut watch, 4, true),
        None,
        "the first look marks its day"
    );
    assert_eq!(fed(&mut watch, 4, true), None);
    let got = fed(&mut watch, 5, true).unwrap();
    assert!(advances("feeder", &got));
    assert_eq!(fed(&mut watch, 6, false), None);
}
