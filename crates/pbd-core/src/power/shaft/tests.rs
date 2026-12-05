use super::*;
use crate::power::PowerSettings;

/// A flat hex grid in axial coordinates packed into a cell number: side k
/// of every cell points the same way, so axis 0 runs along q.
const DIRS: [(i32, i32); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
const PENTAGON: u32 = 9_999_999;

fn cell(q: i32, r: i32) -> u32 {
    ((q + 500) as u32) * 1000 + (r + 500) as u32
}

fn ring(c: u32) -> Vec<u32> {
    if c == PENTAGON {
        return vec![
            cell(40, 0),
            cell(41, 0),
            cell(42, 0),
            cell(43, 0),
            cell(44, 0),
        ];
    }
    let (q, r) = ((c / 1000) as i32 - 500, (c % 1000) as i32 - 500);
    DIRS.iter().map(|(dq, dr)| cell(q + dq, r + dr)).collect()
}

const L: u16 = 100;

fn shaft(q: i32, r: i32, axis: u8) -> Piece {
    Piece::new(cell(q, r), L, PieceKind::Shaft(axis))
}

fn gearbox(q: i32, r: i32) -> Piece {
    Piece::new(cell(q, r), L, PieceKind::Gearbox)
}

fn settings() -> ShaftSettings {
    PowerSettings::default().shaft
}

/// Everything rests on the ground.
fn ground(_: u32, _: u16) -> bool {
    true
}

fn nets(pieces: &[Piece]) -> ShaftNets {
    networks(pieces, &settings(), ring, ground)
}

/// design 15.3: a straight run joins; a run that turns with no gearbox
/// does not; a gearbox at the corner joins the two.
#[test]
fn a_turn_without_a_gearbox_does_not_join() {
    let run = [shaft(0, 0, 0), shaft(1, 0, 0), shaft(2, 0, 0)];
    let n = nets(&run);
    assert_eq!(n.ids().len(), 1, "one run, one network");
    assert_eq!(n.shafts[&n.network(run[0].id).unwrap()], 3);
    // A shaft along axis 1 beside the run's end: no join.
    let mut bent = run.to_vec();
    bent.push(shaft(3, 0, 1));
    let n = nets(&bent);
    assert_eq!(n.ids().len(), 2);
    assert_ne!(n.network(bent[2].id), n.network(bent[3].id));
    // A gearbox at the corner, the second run leaving along axis 1.
    let turned = [
        shaft(0, 0, 0),
        shaft(1, 0, 0),
        gearbox(2, 0),
        shaft(2, 1, 1),
        shaft(2, 2, 1),
    ];
    let n = nets(&turned);
    assert_eq!(n.ids().len(), 1);
    let id = n.network(turned[0].id).unwrap();
    assert_eq!((n.shafts[&id], n.gearboxes[&id]), (4, 1));
    // The gearbox has a pinion on each side a shaft meets, and no other.
    assert_eq!(n.sides[&turned[2].id], BTreeSet::from([3u8, 1u8]));
    // Shafts at different layers do not join.
    let mut split = run.to_vec();
    split[1].layer = L + 1;
    split[1].lo = L + 1;
    split[1].hi = L + 1;
    split[1].id = crate::station::record_id(split[1].cell, L + 1);
    assert_eq!(nets(&split).ids().len(), 3);
}

/// design 15.5: the union-find gives the same networks and ids whatever
/// order the pieces were added in; an id is the smallest shaft or gearbox
/// id, never a source's or a consumer's.
#[test]
fn the_order_of_adding_does_not_change_the_ids() {
    let source = Piece::new(cell(-1, 0), L, PieceKind::Source);
    let sink = Piece::new(cell(4, 0), L, PieceKind::Consumer);
    let far = [shaft(20, 0, 0), shaft(21, 0, 0)];
    let mut pieces = vec![
        source,
        shaft(0, 0, 0),
        shaft(1, 0, 0),
        gearbox(2, 0),
        shaft(3, 0, 0),
        sink,
        far[0],
        far[1],
    ];
    let a = nets(&pieces);
    pieces.reverse();
    let b = nets(&pieces);
    pieces.swap(1, 5);
    pieces.swap(0, 3);
    let c = nets(&pieces);
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert_eq!(a.ids().len(), 2);
    let id = a.network(source.id).unwrap();
    assert_eq!(a.network(sink.id), Some(id));
    assert_eq!(id, shaft(0, 0, 0).id, "the smallest shaft's id");
    assert!(source.id < id, "not the source's, though it is smaller");
    // Two sockets side by side, no shaft between: no network.
    let lone = [
        Piece::new(cell(0, 0), L, PieceKind::Source),
        Piece::new(cell(1, 0), L, PieceKind::Consumer),
    ];
    assert!(nets(&lone).of.is_empty());
}

/// design 15.3, 16.3: sockets. A windmill takes its shaft one layer above
/// its foot, the pump house 1 to 3 layers over its foot.
#[test]
fn sources_and_consumers_join_at_their_sockets() {
    use crate::terrain::Material as M;
    let mill = Piece::of_block(M::Windmill, cell(0, 0), L).unwrap();
    let low = Piece::new(cell(1, 0), L, PieceKind::Gearbox);
    let high = Piece::new(cell(1, 0), L + 1, PieceKind::Gearbox);
    assert!(
        nets(&[mill, low]).network(mill.id).is_none(),
        "at its foot: no"
    );
    assert!(nets(&[mill, high]).network(mill.id).is_some());
    let wheel = Piece::of_block(M::WaterWheel, cell(0, 0), L).unwrap();
    assert!(nets(&[wheel, low]).network(wheel.id).is_some());
    let pump = Piece::pump_house(cell(0, 0), L);
    for (layer, joins) in [(L, false), (L + 1, true), (L + 3, true), (L + 4, false)] {
        let g = Piece::new(cell(1, 0), layer, PieceKind::Gearbox);
        assert_eq!(
            nets(&[pump, g]).network(pump.id).is_some(),
            joins,
            "{layer}"
        );
    }
    // A shaft must point at the socket to join it.
    let along = Piece::new(cell(1, 0), L, PieceKind::Shaft(0));
    let across = Piece::new(cell(1, 0), L, PieceKind::Shaft(1));
    assert!(nets(&[wheel, along]).network(wheel.id).is_some());
    assert!(nets(&[wheel, across]).network(wheel.id).is_none());
    for m in [M::Grinder, M::Mixer, M::SawBench, M::BeltDrive] {
        let p = Piece::of_block(m, cell(2, 0), L).unwrap();
        assert_eq!(p.kind, PieceKind::Consumer);
        assert!(nets(&[along, p]).network(p.id).is_some());
    }
    assert!(
        Piece::of_block(M::ShaftTrestle, 1, L).is_none(),
        "a trestle carries nothing"
    );
    assert!(Piece::of_block(M::PowerPole, 1, L).is_none());
}

/// design 15.3: the drop. Two gearboxes stacked in one cell, two layers
/// apart or more, join by the upper one's upright axle, the layers between
/// counted as shaft cells; an upright shaft joins what is over and under.
#[test]
fn stacked_gearboxes_and_upright_shafts_carry_it_between_layers() {
    let top = Piece::new(cell(0, 0), L + 3, PieceKind::Gearbox);
    let bottom = Piece::new(cell(0, 0), L, PieceKind::Gearbox);
    let n = nets(&[top, bottom]);
    let id = n.network(top.id).unwrap();
    assert_eq!(n.network(bottom.id), Some(id));
    assert_eq!(
        (n.shafts[&id], n.gearboxes[&id]),
        (2, 2),
        "two layers between"
    );
    assert!(n.sides[&bottom.id].contains(&SIDE_UP));
    assert!(n.sides[&top.id].contains(&SIDE_DOWN));
    // One layer apart: too close for the axle.
    let near = Piece::new(cell(0, 0), L + 1, PieceKind::Gearbox);
    assert_eq!(nets(&[near, bottom]).ids().len(), 2);
    // Upright shafts in a column between two gearboxes.
    let up = |layer| Piece::new(cell(5, 0), layer, PieceKind::Upright);
    let column = [
        Piece::new(cell(5, 0), L, PieceKind::Gearbox),
        up(L + 1),
        up(L + 2),
        Piece::new(cell(5, 0), L + 3, PieceKind::Gearbox),
    ];
    let n = nets(&column);
    assert_eq!(n.ids().len(), 1);
    let id = n.network(column[0].id).unwrap();
    assert_eq!((n.shafts[&id], n.gearboxes[&id]), (2, 2));
}

/// design 15.3: a level shaft cannot lie in a pentagon, nor across the end
/// of another; a gearbox can stand in a pentagon and joins its five sides.
#[test]
fn the_pentagon_and_the_turn_are_refused() {
    let s = settings();
    let in_pent = Piece::new(PENTAGON, L, PieceKind::Shaft(0));
    assert_eq!(
        may_set(&[], &in_pent, &s, ring, ground),
        Err(Refused::NeedsGearbox)
    );
    let box_in_pent = Piece::new(PENTAGON, L, PieceKind::Gearbox);
    assert_eq!(may_set(&[], &box_in_pent, &s, ring, ground), Ok(()));
    // A run along axis 0 ends pointing at (2, 0): a shaft there along
    // another axis is a turn.
    let run = [shaft(0, 0, 0), shaft(1, 0, 0)];
    assert_eq!(
        may_set(&run, &shaft(2, 0, 1), &s, ring, ground),
        Err(Refused::NeedsGearbox)
    );
    assert_eq!(may_set(&run, &shaft(2, 0, 0), &s, ring, ground), Ok(()));
    assert_eq!(may_set(&run, &gearbox(2, 0), &s, ring, ground), Ok(()));
    // Beside the run, not at its end: its own run, no turn.
    assert_eq!(may_set(&run, &shaft(1, 1, 1), &s, ring, ground), Ok(()));
}

/// design 15.3: "Needs a support". A shaft rests on a block under it, or
/// on a supported shaft, a gearbox, a source or a consumer within two
/// cells along its run; past that it is refused until a trestle stands.
#[test]
fn a_shaft_past_its_span_needs_a_support() {
    let s = settings();
    // Solid ground only under q = 0 (a cliff's edge) and under a trestle.
    let solid = |trestles: &'static [i32]| {
        move |c: u32, layer: u16| {
            layer + 1 == L && (c == cell(0, 0) || trestles.iter().any(|&q| c == cell(q, 0)))
        }
    };
    let mut run = vec![shaft(0, 0, 0)];
    for q in 1..=2 {
        assert_eq!(
            may_set(&run, &shaft(q, 0, 0), &s, ring, solid(&[])),
            Ok(()),
            "{q} cells out"
        );
        run.push(shaft(q, 0, 0));
    }
    assert_eq!(
        may_set(&run, &shaft(3, 0, 0), &s, ring, solid(&[])),
        Err(Refused::NeedsSupport)
    );
    // A trestle under it (a solid block one layer down) holds it.
    assert_eq!(
        may_set(&run, &shaft(3, 0, 0), &s, ring, solid(&[3])),
        Ok(())
    );
    // A gearbox two cells on holds it from the far side.
    let mut with_box = run.clone();
    with_box.push(gearbox(5, 0));
    with_box.push(shaft(4, 0, 0));
    assert_eq!(
        may_set(&with_box, &shaft(3, 0, 0), &s, ring, solid(&[])),
        Ok(())
    );
    // An upright shaft stands on a block, a shaft or a gearbox.
    let up = Piece::new(cell(9, 0), L, PieceKind::Upright);
    assert_eq!(
        may_set(&[], &up, &s, ring, |_, _| false),
        Err(Refused::NeedsSupport)
    );
    assert_eq!(may_set(&[], &up, &s, ring, ground), Ok(()));
    let under = Piece::new(cell(9, 0), L - 1, PieceKind::Gearbox);
    assert_eq!(may_set(&[under], &up, &s, ring, |_, _| false), Ok(()));
    // A support broken later: the shaft left hanging joins nothing, and
    // the run splits there.
    run.push(shaft(3, 0, 0));
    run.push(shaft(4, 0, 0));
    let held = networks(&run, &s, ring, solid(&[3]));
    assert!(held.unsupported.is_empty());
    assert_eq!(held.ids().len(), 1);
    let broken = networks(&run, &s, ring, solid(&[]));
    assert_eq!(
        broken.unsupported,
        BTreeSet::from([shaft(3, 0, 0).id, shaft(4, 0, 0).id])
    );
    assert_eq!(broken.network(shaft(3, 0, 0).id), None);
    assert_eq!(broken.ids().len(), 1);
}

/// design 15.5's worked example: a windmill 30 degrees off a 10 m/s wind
/// and a water mill at full flow on 10 shaft cells and 3 gearboxes deliver
/// 7.46 kW, and the pump asking 2.0 runs whole; the mill off, the wind at
/// 6 m/s and 60 degrees off, it runs at 0.35; head on, at 0.75.
#[test]
fn the_worked_example_gives_its_shares() {
    let s = PowerSettings::default();
    let mill = Piece::of_block(crate::terrain::Material::Windmill, cell(-1, 0), L - 1).unwrap();
    let wheel = Piece::new(cell(7, 3), L, PieceKind::Source);
    let pump = Piece::pump_house(cell(11, 0), L - 1);
    let mut pieces = vec![mill, wheel, pump, gearbox(0, 0)];
    pieces.extend((1..=5).map(|q| shaft(q, 0, 0)));
    pieces.push(gearbox(6, 0));
    pieces.extend((7..=10).map(|q| shaft(q, 0, 0)));
    // A spur along axis 1 from the junction to the water wheel.
    pieces.push(shaft(6, 1, 1));
    pieces.push(gearbox(6, 2));
    pieces.push(Piece::new(cell(6, 3), L, PieceKind::Gearbox));
    // (6, 2) and (6, 3) are two gearboxes: take one back to keep three.
    pieces.pop();
    pieces.push(shaft(6, 3, 1));
    // The wheel stands beside the spur's last shaft, which must point at
    // it: (6, 3) to (6, 4) is axis 1; set the wheel there.
    pieces.retain(|p| p.id != wheel.id);
    let wheel = Piece::new(cell(6, 4), L, PieceKind::Source);
    pieces.push(wheel);
    let n = networks(&pieces, &s.shaft, ring, ground);
    let id = n.network(pump.id).expect("the pump is on the network");
    assert_eq!(n.network(mill.id), Some(id));
    assert_eq!(n.network(wheel.id), Some(id));
    assert_eq!(n.ids().len(), 1);
    assert_eq!((n.shafts[&id], n.gearboxes[&id]), (11, 3));
    // The example has 10 shaft cells: count one fewer for its numbers.
    let eff = efficiency(&s.shaft, 10, 3);
    assert!((eff - 0.868).abs() < 1e-3, "{eff}");
    let mut ten = n.clone();
    ten.shafts.insert(id, 10);
    let facing = |deg: f32| deg.to_radians().cos().max(0.0);
    let windmill = |wind_share: f32, off: f32| s.windmill.shaft_kw * wind_share * facing(off);
    let run = |supply: &[(u64, f32)]| {
        let supply: BTreeMap<u64, f32> = supply.iter().copied().collect();
        let loads = BTreeMap::from([(
            pump.id,
            s.appliance(crate::power::DOCK_PUMP).unwrap().draw_kw,
        )]);
        tick(&ten, &supply, &loads, &s)[&id]
    };
    let both = run(&[(mill.id, windmill(1.0, 30.0)), (wheel.id, 6.0)]);
    assert!((both.made_kw - 8.598).abs() < 1e-2, "{}", both.made_kw);
    assert!((both.sent_kw - 7.46).abs() < 2e-2, "{}", both.sent_kw);
    assert_eq!(both.share, 20);
    assert!(both.turns());
    let weak = run(&[(mill.id, windmill(0.6, 60.0)), (wheel.id, 0.0)]);
    assert!((weak.sent_kw - 0.78).abs() < 1e-2, "{}", weak.sent_kw);
    assert_eq!(weak.share, 7, "0.35, from 0.39");
    let head_on = run(&[(mill.id, windmill(0.6, 0.0))]);
    assert!((head_on.sent_kw - 1.56).abs() < 1e-2);
    assert_eq!(head_on.share, 15, "0.75");
    // The cap: two wheels on shafts (12 kW) deliver 8.
    let capped = run(&[(mill.id, 6.0), (wheel.id, 6.0)]);
    assert_eq!(capped.sent_kw, s.shaft.cap_kw);
    // Nothing drives it: it stands, and the share is 0.
    let still = run(&[]);
    assert!(!still.turns());
    assert_eq!(still.share, 0);
    // Nothing draws: whole.
    let idle = tick(
        &ten,
        &BTreeMap::from([(wheel.id, 6.0)]),
        &BTreeMap::new(),
        &s,
    )[&id];
    assert_eq!(idle.share, 20);
}

/// The planet's own cells: a run set along one side of a real hexagon
/// joins cell to cell, each shaft's axis found from its own ring.
#[test]
fn a_run_joins_on_the_planets_own_cells() {
    use crate::roads;
    let start = roads::nearest_key(glam::Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
    // Walk straight: out the side opposite the one we came in by.
    let mut cells = vec![start, roads::ring(start)[0]];
    for _ in 0..6 {
        let (a, b) = (cells[cells.len() - 2], cells[cells.len() - 1]);
        let r = roads::ring(b);
        if r.len() != 6 {
            break;
        }
        let back = r.iter().position(|c| *c == a).unwrap();
        cells.push(r[(back + 3) % 6]);
    }
    let mut pieces = Vec::new();
    for w in cells.windows(2) {
        let r = roads::ring(w[0]);
        if r.len() != 6 {
            continue;
        }
        let k = r.iter().position(|c| *c == w[1]).unwrap();
        pieces.push(Piece::new(w[0], L, PieceKind::Shaft((k % 3) as u8)));
    }
    assert!(pieces.len() >= 5);
    let n = networks_on_planet(&pieces, &settings(), ground);
    assert_eq!(n.ids().len(), 1, "one straight run");
    for p in &pieces {
        assert_eq!(
            may_set(&pieces, p, &settings(), roads::ring, ground),
            Ok(())
        );
    }
}

/// design 16.2: a station is driven when a shaft's end or a gearbox meets
/// it at its layer; a shaft lying across it does not.
#[test]
fn a_shafts_end_or_a_gearbox_reaches_a_station() {
    use crate::terrain::Material as M;
    let at = |blocks: &'static [(i32, i32, M)]| {
        move |c: u32, l: u16| {
            blocks
                .iter()
                .find(|(q, r, _)| cell(*q, *r) == c && l == L)
                .map(|b| b.2)
        }
    };
    let here = cell(0, 0);
    assert!(reaches(here, L, &ring, &at(&[(1, 0, M::WoodenShaft0)])));
    assert!(!reaches(here, L, &ring, &at(&[(1, 0, M::WoodenShaft1)])));
    assert!(reaches(here, L, &ring, &at(&[(0, 1, M::Gearbox)])));
    assert!(!reaches(here, L, &ring, &at(&[(0, 1, M::ShaftTrestle)])));
    assert!(!reaches(here, L, &ring, &at(&[(0, 1, M::Windmill)])));
    assert!(!reaches(here, L + 1, &ring, &at(&[(0, 1, M::Gearbox)])));
    assert!(!reaches(here, L, &ring, &at(&[])));
}

/// `steam-and-coal-power` design 5 and 7: a steam engine is a source and
/// the rolling mill and the advanced blast furnace consumers, each with its
/// row; one engine's 8 kW rolls at full share, and both smelters at work on
/// it (9 kW asked) run at 85%. With no steam nothing moves.
#[test]
fn a_steam_engine_drives_the_steel_ladders_second_rung() {
    let of = |m: Material, q: i32| Piece::of_block(m, cell(q, 0), L).unwrap();
    let engine = of(Material::SteamEngine, 0);
    assert_eq!(engine.kind, PieceKind::Source);
    let mill = of(Material::RollingMill, 3);
    let furnace = Piece::of_block(Material::AdvancedBlastFurnace, cell(2, 1), L).unwrap();
    assert_eq!(mill.kind, PieceKind::Consumer);
    assert_eq!(furnace.kind, PieceKind::Consumer);
    let s = PowerSettings::default();
    let row = |m: Material| s.appliance(shaft_code(m).unwrap()).unwrap().draw_kw;
    assert_eq!(row(Material::RollingMill), 5.0);
    assert_eq!(row(Material::AdvancedBlastFurnace), 4.0);
    assert_eq!(drive_name(Material::RollingMill), Some("rolling-mill"));
    assert_eq!(
        drive_name(Material::AdvancedBlastFurnace),
        Some("shaft-furnace")
    );
    // engine - shaft - gearbox - mill, the furnace on the gearbox's side 1.
    let pieces = [engine, shaft(1, 0, 0), gearbox(2, 0), mill, furnace];
    let n = nets(&pieces);
    let net = n.network(engine.id).unwrap();
    assert_eq!(n.network(mill.id), Some(net));
    assert_eq!(n.network(furnace.id), Some(net));
    let run = |kw: f32, loads: &[(u64, f32)]| {
        let supply = [(engine.id, kw)].into_iter().collect();
        let loads = loads.iter().copied().collect();
        tick(&n, &supply, &loads, &s)[&net]
    };
    // One shaft cell and a gearbox: 8 * 0.995 * 0.97 = 7.72 kW for 5.
    let rolling = run(8.0, &[(mill.id, 5.0)]);
    assert!(rolling.turns());
    assert_eq!(rolling.share, s.full());
    // Both at work: 7.72 of 9 asked, 17 twentieths.
    let both = run(8.0, &[(mill.id, 5.0), (furnace.id, 4.0)]);
    assert_eq!(both.share, 17);
    // The fire out: nothing turns and nothing is rolled.
    let cold = run(0.0, &[(mill.id, 5.0)]);
    assert!(!cold.turns());
    assert_eq!(cold.share, 0);
}
