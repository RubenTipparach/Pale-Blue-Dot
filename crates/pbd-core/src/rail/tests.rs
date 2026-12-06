use super::span;
use super::track::{self, Line, Refused, Track, Turn};
use super::train::{self, Car, CarKind, Met, NoRoom, Train};
use super::*;
use crate::goods::Good;
use crate::records::Records;
use crate::roads;
use crate::steam::SteamSettings;
use glam::{DVec3, Vec3};

const SEA: f64 = 4800.0;

fn settings() -> RailSettings {
    RailSettings::default()
}

/// A cell well away from the pentagons, and one beside it.
fn start() -> (u32, u32) {
    let a = roads::nearest_key(Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let b = roads::neighbours(a)[0];
    (a, b)
}

/// `n` cells in a straight line.
fn straight_cells(n: usize) -> Vec<u32> {
    let (a, b) = start();
    let mut cells = vec![a, b];
    while cells.len() < n {
        let k = cells.len();
        cells.push(track::straight_on(cells[k - 2], cells[k - 1]).unwrap());
    }
    cells
}

fn laid(cells: &[u32], tops: &[f32]) -> Result<Track, Refused> {
    let s = settings();
    let mut t = Track::start(1, cells[0], tops[0])?;
    for k in 1..cells.len() {
        t = t.extended(&s, cells[k], tops[k], true)?;
    }
    Ok(t)
}

fn flat_track(n: usize) -> Track {
    laid(&straight_cells(n), &vec![0.0; n]).unwrap()
}

#[test]
fn the_shipped_file_is_valid_and_is_the_code_defaults() {
    assert_eq!(*RailSettings::shipped(), RailSettings::default());
    assert!(RailSettings::default().validate().is_ok());
    let mut bad = RailSettings::default();
    bad.bend_gap = 2;
    assert!(bad.validate().is_err());
}

/// The cells of a hexagon of six left bends, `side` cells a side: the
/// last step would land on the first cell again.
fn hexagon(side: usize) -> (Vec<u32>, u32) {
    let (a, b) = start();
    let mut cells = vec![a, b];
    for m in 1..6 * side {
        let k = cells.len();
        let (prev, at) = (cells[k - 2], cells[k - 1]);
        let next = if m % side == 0 {
            track::bend_to(prev, at, true)
        } else {
            track::straight_on(prev, at)
        };
        cells.push(next.unwrap());
    }
    let back = cells.pop().unwrap();
    (cells, back)
}

/// Design 16: six bends with straights between them close a loop, each
/// bend rounded by an arc near 9.8 m.
#[test]
fn six_bends_close_a_loop_with_wide_arcs() {
    let s = settings();
    let (cells, back) = hexagon(5);
    assert_eq!(back, cells[0], "the hexagon comes back to its first cell");
    assert_eq!(cells.len(), 30);
    let open = laid(&cells, &vec![0.0; 30]).unwrap();
    assert!(!open.closed);
    let closed = open.extended(&s, cells[0], 0.0, true).unwrap();
    assert!(closed.closed);
    assert_eq!(closed.cells.len(), 30);
    let line = Line::of(&closed, &s, SEA);
    let (first, last) = (line.points[0], *line.points.last().unwrap());
    assert!(first.distance(last) < 0.05, "{}", first.distance(last));
    assert!(line.u.windows(2).all(|w| w[1] > w[0]), "places rise");
    assert!(line.s.windows(2).all(|w| w[1] > w[0]));
    // Shorter than the cell-to-cell polygon, by the corners it cuts.
    let polygon = 30.0 * 2.833;
    assert!(line.length() < polygon && line.length() > polygon * 0.85);
    // The tightest turn anywhere on it, by three points three metres apart
    // (wider than the arc's own facets).
    let mut tightest = f64::MAX;
    let mut at = 3.0;
    while at < line.length() - 3.0 {
        let (a, b, c) = (line.at(at - 3.0).0, line.at(at).0, line.at(at + 3.0).0);
        let area = (b - a).cross(c - a).length() * 0.5;
        if area > 1e-6 {
            let r = a.distance(b) * b.distance(c) * c.distance(a) / (4.0 * area);
            tightest = tightest.min(r);
        }
        at += 0.5;
    }
    assert!(tightest > 7.0 && tightest < 12.5, "{tightest}");
    // Every point stands at the rail's height over the flat ground.
    for p in &line.points {
        assert!((p.length() - (SEA + f64::from(s.rail_over_m))).abs() < 1e-6);
    }
}

#[test]
fn a_sharp_turn_a_close_bend_and_a_pentagon_are_refused() {
    let s = settings();
    let cells = straight_cells(4);
    let t = laid(&cells, &[0.0; 4]).unwrap();
    // A sharp turn off the end.
    let sharp = roads::neighbours(cells[3])
        .into_iter()
        .find(|&n| track::turn(cells[2], cells[3], n) == Some(Turn::Sharp) && n != cells[2])
        .unwrap();
    assert_eq!(t.extended(&s, sharp, 0.0, true), Err(Refused::Sharp));
    // Not beside the end, and a cell it holds already.
    let far = straight_cells(8)[7];
    assert_eq!(t.extended(&s, far, 0.0, true), Err(Refused::NotBeside));
    // Two bends two cells apart.
    let b1 = track::bend_to(cells[2], cells[3], true).unwrap();
    let t = t.extended(&s, b1, 0.0, true).unwrap();
    let s1 = track::straight_on(cells[3], b1).unwrap();
    let t = t.extended(&s, s1, 0.0, true).unwrap();
    let b2 = track::bend_to(b1, s1, false).unwrap();
    assert_eq!(
        t.extended(&s, b2, 0.0, true).err(),
        Some(Refused::BendTooSoon)
    );
    // One of the twelve pentagons.
    let (vertices, _) = crate::topology::icosahedron();
    let pentagon = roads::nearest_key(vertices[0]).unwrap();
    assert_eq!(roads::neighbours(pentagon).len(), 5);
    assert_eq!(Track::start(2, pentagon, 0.0), Err(Refused::Pentagon));
    let beside = roads::neighbours(pentagon)[0];
    let t = Track::start(2, beside, 0.0).unwrap();
    assert_eq!(t.extended(&s, pentagon, 0.0, true), Err(Refused::Pentagon));
}

/// Design 17: a one-layer terrace is climbed over eight cells on a bank,
/// and a bank over 3 m is refused.
#[test]
fn a_terrace_is_climbed_at_one_in_eight() {
    let s = settings();
    let cells = straight_cells(24);
    let mut tops = vec![0.0f32; 24];
    for t in tops.iter_mut().skip(12) {
        *t = 1.0;
    }
    let t = laid(&cells, &tops).unwrap();
    let rail = t.rail_heights(&s);
    assert_eq!(rail[0], 0.0);
    assert_eq!(rail[12], 1.0);
    assert!((rail[11] - 0.875).abs() < 1e-9 && (rail[4] - 0.0).abs() < 1e-9);
    assert!(rail.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.125 + 1e-9));
    assert!(rail.iter().zip(&tops).all(|(h, g)| *h >= f64::from(*g)));
    tops[12] = 5.0;
    assert_eq!(laid(&cells, &tops).err(), Some(Refused::BankTooHigh));
}

#[test]
fn a_track_record_reads_back_and_a_cell_at_the_start_keeps_the_places() {
    let s = settings();
    let cells = straight_cells(8);
    let t = laid(&cells[1..], &[0.0; 7]).unwrap();
    let line = Line::of(&t, &s, SEA);
    let (at_three, _) = line.at(line.s_of(3.0));
    let longer = t.extended(&s, cells[0], 0.0, false).unwrap();
    assert_eq!(longer.base, -1);
    assert_eq!(longer.index_of(cells[4]), Some(3));
    let line2 = Line::of(&longer, &s, SEA);
    assert!(line2.at(line2.s_of(3.0)).0.distance(at_three) < 1e-6);
    let mut records = Records::new();
    records.put(longer.record());
    assert_eq!(track::tracks(&records), vec![longer.clone()]);
    assert_eq!(track::next_track_id(&records), 2);
    // Taken up from the end, then whole.
    let shorter = longer.shortened(true).unwrap();
    assert_eq!(shorter.cells.len(), 7);
    assert_eq!(longer.shortened(false).unwrap().base, 0);
    assert!(
        Track::start(3, cells[0], 0.0)
            .unwrap()
            .shortened(true)
            .is_none()
    );
    records.put(longer.gone_record());
    assert!(track::tracks(&records).is_empty());
    assert_eq!(track::next_track_id(&records), 2, "an id is never reused");
}

fn steamed(car: &mut Car) {
    let steam = SteamSettings::default();
    let t = car.tender.as_mut().unwrap();
    assert!(t.stoke(&steam, Good::by_code("coal").unwrap(), 4, 0.0));
    assert!(t.fill(&steam, 1, 0.0));
}

/// Design 19 and 20: no steam, no move; with steam it comes up to its top
/// speed and stops at the buffer.
#[test]
fn a_train_runs_on_steam_and_stops_at_the_buffer() {
    let s = settings();
    let t = flat_track(40);
    let line = Line::of(&t, &s, SEA);
    let mut engine = Car::new(10, CarKind::TankEngine);
    let mut train = train::set_on(&[], &line, &s, t.id, engine, 11, 20.0, 1.0).unwrap();
    assert!(!train.steaming(0.0));
    for _ in 0..120 {
        let out = train.step(&line, &s, 1.0, train.steaming(0.0), &[], 1.0 / 60.0);
        assert_eq!(out.moved_m, 0.0);
    }
    steamed(&mut engine);
    train.cars[0] = engine;
    assert!(train.steaming(1.0));
    let mut met = None;
    let mut fastest: f64 = 0.0;
    for _ in 0..60 * 60 {
        let out = train.step(&line, &s, 1.0, true, &[], 1.0 / 60.0);
        fastest = fastest.max(train.speed);
        if out.met.is_some() {
            met = out.met;
            break;
        }
    }
    assert!((fastest - 12.0).abs() < 1e-6, "{fastest}");
    assert_eq!(met, Some(Met::Buffer));
    assert_eq!(train.speed, 0.0);
    let (_, hi) = train.stretch(&line, &s);
    assert!((hi - (line.length() - f64::from(s.buffer_m))).abs() < 1e-6);
    // Backing is slower, and the fire out stops it.
    for _ in 0..600 {
        train.step(&line, &s, -1.0, true, &[], 1.0 / 60.0);
    }
    assert!((train.speed + 6.0).abs() < 1e-6, "{}", train.speed);
    for _ in 0..60 * 20 {
        train.step(&line, &s, -1.0, false, &[], 1.0 / 60.0);
    }
    assert_eq!(train.speed, 0.0);
    // The fire burns by the world's clock: four coal last four minutes.
    assert!(engine.tender.unwrap().steaming(239.0));
    assert!(!engine.tender.unwrap().steaming(241.0));
}

#[test]
fn a_train_couples_to_one_it_meets_and_uncouples_again() {
    let s = settings();
    let t = flat_track(40);
    let line = Line::of(&t, &s, SEA);
    let mut engine = Car::new(10, CarKind::TankEngine);
    steamed(&mut engine);
    let mut train = train::set_on(&[], &line, &s, t.id, engine, 11, 20.0, 1.0).unwrap();
    let wagon = train::set_on(
        &[train.clone()],
        &line,
        &s,
        t.id,
        Car::new(12, CarKind::Wagon),
        13,
        60.0,
        1.0,
    )
    .unwrap();
    assert_eq!(wagon.id, 13, "out of reach, a train of its own");
    let other = [(
        wagon.id,
        wagon.stretch(&line, &s).0,
        wagon.stretch(&line, &s).1,
    )];
    let mut met = None;
    for _ in 0..60 * 30 {
        let out = train.step(&line, &s, 1.0, true, &other, 1.0 / 60.0);
        if out.met.is_some() {
            met = out.met;
            break;
        }
    }
    assert_eq!(met, Some(Met::Train(13)));
    let (_, hi) = train.stretch(&line, &s);
    assert!((other[0].1 - hi - f64::from(s.coupling_m)).abs() < 1e-6);
    let both = train.coupled(&wagon, &line, &s);
    assert_eq!(both.id, 11);
    // The wagon was ahead: it is the front car now, the engine behind.
    assert_eq!(
        both.cars.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![12, 10]
    );
    let (a, b) = (both.pose(0, &line, &s), both.pose(1, &line, &s));
    let apart = f64::from(s.wagon.length_m + s.engine.length_m) * 0.5 + f64::from(s.coupling_m);
    assert!(
        (a.at.distance(b.at) - apart).abs() < 1e-3,
        "{}",
        a.at.distance(b.at)
    );
    assert!(
        (b.at.distance(train.pose(0, &line, &s).at)) < 1e-6,
        "the engine has not moved"
    );
    assert!(a.forward.dot(b.forward) > 0.999 && a.up.dot(a.at.normalize()) > 0.999);
    // A car behind slows it by its drag.
    assert!((both.top(&line, &s, 1.0) - 12.0 * 0.96).abs() < 1e-6);
    // Records: the train reads back with both cars. Before the wagon's
    // own record is marked gone both name it: the longer train keeps it.
    let mut records = Records::new();
    records.put(wagon.record());
    records.put(both.record());
    let back = train::trains(&records);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].cars, both.cars);
    assert!(back[0].cars[1].tender.is_some_and(|t| t.steaming(1.0)));
    assert!((back[0].u - both.u).abs() < 1e-12);
    records.put(wagon.gone_record());
    assert_eq!(train::trains(&records).len(), 1);
    assert_eq!(train::highest_id(&records), Some(13));
    // Uncoupled, each stands where it was.
    let (front, rear) = both.uncoupled(1, 14, &line, &s).unwrap();
    assert_eq!((front.cars.len(), rear.cars.len()), (1, 1));
    assert!(rear.pose(0, &line, &s).at.distance(b.at) < 1e-6);
    assert!(front.pose(0, &line, &s).at.distance(a.at) < 1e-6);
    assert!(both.uncoupled(0, 14, &line, &s).is_none());
    // The end car taken up leaves the rest where it was.
    let (rest, taken) = both.without_end(true, &line, &s);
    assert_eq!(taken.id, 12);
    assert!(rest.unwrap().pose(0, &line, &s).at.distance(b.at) < 1e-6);
    let (none, _) = front.without_end(false, &line, &s);
    assert!(none.is_none());
}

#[test]
fn a_car_set_down_by_a_train_couples_and_a_taken_place_is_refused() {
    let s = settings();
    let t = flat_track(40);
    let line = Line::of(&t, &s, SEA);
    let engine = train::set_on(
        &[],
        &line,
        &s,
        t.id,
        Car::new(10, CarKind::TankEngine),
        11,
        30.0,
        -1.0,
    )
    .unwrap();
    let (lo, hi) = engine.stretch(&line, &s);
    // Just past its high end (its back: it faces the start).
    let joined = train::set_on(
        &[engine.clone()],
        &line,
        &s,
        t.id,
        Car::new(12, CarKind::Coach),
        13,
        hi + 2.0,
        1.0,
    )
    .unwrap();
    assert_eq!(joined.id, 11);
    assert_eq!(
        joined.cars.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![10, 12]
    );
    let (jlo, jhi) = joined.stretch(&line, &s);
    assert!((jlo - lo).abs() < 1e-6);
    assert!((jhi - hi - f64::from(s.coupling_m + s.coach.length_m)).abs() < 1e-6);
    // A track too short for a car.
    let short = flat_track(2);
    let short_line = Line::of(&short, &s, SEA);
    assert_eq!(
        train::set_on(
            &[],
            &short_line,
            &s,
            2,
            Car::new(20, CarKind::Wagon),
            21,
            1.0,
            1.0
        ),
        Err(NoRoom::Short)
    );
    // Near the end of the track a car is set inside the buffer.
    let end = train::set_on(
        &[],
        &line,
        &s,
        t.id,
        Car::new(30, CarKind::Wagon),
        31,
        0.0,
        1.0,
    )
    .unwrap();
    assert!((end.stretch(&line, &s).0 - f64::from(s.buffer_m)).abs() < 1e-6);
}

#[test]
fn a_grade_slows_a_train() {
    let s = settings();
    let cells = straight_cells(30);
    let mut tops = vec![0.0f32; 30];
    for t in tops.iter_mut().skip(20) {
        *t = 1.0;
    }
    let t = laid(&cells, &tops).unwrap();
    let line = Line::of(&t, &s, SEA);
    let on_grade = line.s_of(16.0);
    let up = Train::of_car(1, 1, Car::new(2, CarKind::TankEngine), &line, on_grade, 1.0);
    assert!(
        (up.top(&line, &s, 1.0) - 12.0 * 0.6).abs() < 0.6,
        "{}",
        up.top(&line, &s, 1.0)
    );
    assert!(
        (up.top(&line, &s, -1.0) - 12.0).abs() < 1e-6,
        "downhill is not slowed"
    );
    let pose = up.pose(0, &line, &s);
    assert!(
        pose.forward.dot(pose.at.normalize()) > 0.02,
        "it leans into the climb"
    );
}

#[test]
fn a_span_is_whole_and_finds_its_platforms() {
    let s = settings();
    let t = flat_track(12);
    let line = Line::of(&t, &s, SEA);
    let none = span::span(&t, &line, &s, SEA, &|_| None);
    assert!(none.platforms.is_empty());
    let raised = span::span(&t, &line, &s, SEA, &|_| Some(1.0));
    assert!(!raised.platforms.is_empty());
    assert!(raised.sleepers.positions.len() > none.sleepers.positions.len());
    assert!(
        span::platforms(&t, &s, &|_| Some(0.0)).is_empty(),
        "level ground is no platform"
    );
    assert!(
        span::platforms(&t, &s, &|_| Some(2.0)).is_empty(),
        "nor is a wall"
    );
    for buf in [&raised.bed, &raised.sleepers, &raised.rails] {
        assert!(!buf.positions.is_empty());
        assert_eq!(buf.positions.len(), buf.normals.len());
        assert_eq!(buf.positions.len(), buf.uvs.len());
        assert!(
            buf.indices
                .iter()
                .all(|&i| (i as usize) < buf.positions.len())
        );
        for (p, n) in buf.positions.iter().zip(&buf.normals) {
            assert!(
                p.iter().all(|v| v.is_finite() && v.abs() < 200.0),
                "small and relative"
            );
            let len = Vec3::from(*n).length();
            assert!((len - 1.0).abs() < 1e-3, "{len}");
        }
        // Every face looks outward or sideways, never down into the ground.
        let up = raised.anchor.normalize().as_vec3();
        for tri in buf.indices.chunks(3) {
            let p = |k: usize| Vec3::from(buf.positions[tri[k] as usize]);
            let n = (p(1) - p(0)).cross(p(2) - p(0)).normalize_or_zero();
            let stored = Vec3::from(buf.normals[tri[0] as usize]);
            assert!(n.dot(stored) > 0.3, "wound as its normal says");
            assert!(n.dot(up) > -0.2);
        }
    }
    assert!(raised.anchor.distance(DVec3::from(line.points[0])) < 1e-9);
}

/// Design 28: two tracks whose ends meet are one track under the longer
/// one's id, its places unmoved, the other's cells turned round where it
/// ran the other way; a train on either stands on the same rail after.
#[test]
fn two_tracks_whose_ends_meet_join_and_their_trains_keep_their_places() {
    let s = settings();
    let cells = straight_cells(14);
    let a = laid(&cells[..8], &[0.0; 8]).unwrap();
    // The other laid toward the first: its last cell is beside a's end.
    let back: Vec<u32> = cells[8..].iter().rev().copied().collect();
    let mut b = laid(&back, &[0.0; 6]).unwrap();
    b.id = 2;
    assert_eq!(a.meets(&b), vec![(true, true)]);
    assert!(a.meets(&laid(&cells[10..], &[0.0; 4]).unwrap()).is_empty());
    let one = a.joined(&b, &s).unwrap();
    assert_eq!((one.id, one.base, one.cells.as_slice()), (1, 0, &cells[..]));
    // Joined at the start, the kept track's places do not move.
    let c = laid(&cells[6..], &[0.0; 8]).unwrap();
    let mut d = laid(&cells[..6], &[0.0; 6]).unwrap();
    d.id = 2;
    let other = c.joined(&d, &s).unwrap();
    assert_eq!((other.base, other.cells.as_slice()), (-6, &cells[..]));
    assert_eq!(other.index_of(cells[8]), c.index_of(cells[8]));
    // A place on the turned track is the same point on the joined one.
    let (lb, lone) = (Line::of(&b, &s, SEA), Line::of(&one, &s, SEA));
    let (u, facing) = track::rehomed(&b, &one, 1.25, 1.0).unwrap();
    assert_eq!(facing, -1.0);
    assert!((u - 11.75).abs() < 1e-9);
    assert!(lb.at(lb.s_of(1.25)).0.distance(lone.at(lone.s_of(u)).0) < 0.05);
    assert_eq!(track::rehomed(&a, &one, 3.5, -1.0), Some((3.5, -1.0)));
    assert_eq!(track::rehomed(&b, &a, 1.0, 1.0), None);
    // A join that would bend too sharply is refused as a lay is.
    let near = roads::neighbours(cells[7]);
    let sharp = near
        .iter()
        .copied()
        .find(|c| *c != cells[6] && roads::neighbours(*c).contains(&cells[6]))
        .unwrap();
    let mut e = Track::start(3, sharp, 0.0).unwrap();
    e.id = 3;
    assert_eq!(a.joined(&e, &s), Err(Refused::Sharp));
}

/// Design 28: the joined track is written, then the other marked gone; a
/// stop between the two leaves one track in the world, and a train that
/// names the other is read on the joined one either way.
#[test]
fn a_join_reads_as_one_track_however_far_its_writing_got() {
    let s = settings();
    let cells = straight_cells(14);
    let a = laid(&cells[..8], &[0.0; 8]).unwrap();
    let back: Vec<u32> = cells[8..].iter().rev().copied().collect();
    let mut b = laid(&back, &[0.0; 6]).unwrap();
    b.id = 2;
    let one = a.joined(&b, &s).unwrap();
    let lb = Line::of(&b, &s, SEA);
    let on_b = Train::of_car(9, 2, Car::new(5, CarKind::Wagon), &lb, 9.0, 1.0);
    let before = lb.at(lb.s_of(on_b.u)).0;
    let mut records = Records::new();
    records.put(a.record());
    records.put(b.record());
    records.put(on_b.record());
    assert_eq!(train::trains(&records), vec![on_b.clone()]);
    for step in 0..2 {
        if step == 0 {
            records.put(one.record());
        } else {
            records.put(b.gone_record());
        }
        assert_eq!(track::tracks(&records), vec![one.clone()], "step {step}");
        let read = train::trains(&records);
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].track, read[0].facing), (1, -1.0));
        let line = Line::of(&one, &s, SEA);
        assert!(line.at(line.s_of(read[0].u)).0.distance(before) < 0.05);
    }
    assert_eq!(track::next_track_id(&records), 3);
}

/// Design 27: a shovel stroke takes one piece of fuel from the coal cart
/// next to the engine into its firebox; no cart, no fuel and a full
/// firebox are each refused and change nothing.
#[test]
fn a_shovel_stroke_feeds_the_firebox_from_the_coal_cart() {
    use crate::inventory::{Item, Stack};
    use crate::vehicle::hold::Hold;
    let s = settings();
    let steam = SteamSettings::shipped();
    let line = Line::of(&flat_track(14), &s, SEA);
    let mut t = Train::of_car(1, 1, Car::new(2, CarKind::Coach), &line, 30.0, 1.0);
    t.cars.push(Car::new(3, CarKind::TankEngine));
    assert!(
        t.coal_carts(1).is_empty(),
        "a passenger car is no coal cart"
    );
    t.cars.push(Car::new(4, CarKind::Wagon));
    t.cars.insert(1, Car::new(5, CarKind::Wagon));
    assert_eq!(t.coal_carts(2), vec![3, 1], "the one behind first");
    let coal = Good::by_code("coal").unwrap();
    let mut tender = t.cars[2].tender.unwrap();
    let before = tender;
    assert_eq!(
        train::shovel(&mut tender, &mut [], steam, 0.0),
        Err(train::NoStroke::NoCart)
    );
    let mut carts = vec![Hold::sized(24), Hold::sized(24)];
    carts[0].slots[3] = Some(Stack::new(Item::Good(Good::RAIL_TRACK), 5));
    assert_eq!(
        train::shovel(&mut tender, &mut carts, steam, 0.0),
        Err(train::NoStroke::NoFuel)
    );
    assert_eq!(tender, before);
    carts[1].slots[7] = Some(Stack::new(Item::Good(coal), 2));
    assert_eq!(
        train::shovel(&mut tender, &mut carts, steam, 0.0),
        Ok((1, coal))
    );
    assert!(tender.steaming(0.0) || tender.left(0.0).0 > 0.0);
    assert_eq!(carts[1].get(7).map(|s| s.count), Some(1));
    assert_eq!(
        train::shovel(&mut tender, &mut carts, steam, 0.0),
        Ok((1, coal))
    );
    assert_eq!(carts[1].get(7), None, "the last piece empties the slot");
    // A full firebox takes no more and the coal stays.
    carts[0].slots[0] = Some(Stack::new(Item::Good(coal), 99));
    let mut strokes = 0;
    while train::shovel(&mut tender, &mut carts, steam, 0.0).is_ok() {
        strokes += 1;
        assert!(strokes < 99, "the firebox fills");
    }
    let left = carts[0].get(0).unwrap().count;
    assert_eq!(
        train::shovel(&mut tender, &mut carts, steam, 0.0),
        Err(train::NoStroke::Full)
    );
    assert_eq!(carts[0].get(0).unwrap().count, left);
}

/// Design 36: where the ground drops beside the track or past its end the
/// bed's banks reach down to it, at every cell and at both ends, and the
/// bed is closed at an open end.
#[test]
fn the_beds_banks_reach_the_lowest_ground_beside_it() {
    let s = settings();
    let t = flat_track(8);
    let line = Line::of(&t, &s, SEA);
    let level = span::span(&t, &line, &s, SEA, &|_| None);
    // The ground beside it and past its ends is 2 m lower.
    let low = t.tops[0] - 2.0;
    let dropped = span::span(&t, &line, &s, SEA, &|_| Some(low));
    let lowest = |sp: &span::Span, near: DVec3| -> f64 {
        sp.bed
            .positions
            .iter()
            .map(|p| sp.anchor + glam::Vec3::from_array(*p).as_dvec3())
            .filter(|p| p.distance(near) < 6.0)
            .map(|p| p.length() - SEA)
            .fold(f64::INFINITY, f64::min)
    };
    for at in [0.0, line.length() * 0.5, line.length()] {
        let near = line.at(at).0;
        assert!(
            lowest(&dropped, near) <= f64::from(low) + 1e-3,
            "the bank reaches the low ground at {at} m: {}",
            lowest(&dropped, near)
        );
        assert!(
            lowest(&level, near) <= f64::from(t.tops[0]) + 1e-3,
            "and its own ground where nothing drops"
        );
        assert!(
            lowest(&level, near) > f64::from(low),
            "no deeper than it must"
        );
    }
    // The end is closed: the bed reaches out past the line's first point.
    let (start, tangent) = line.at(0.0);
    let past = dropped
        .bed
        .positions
        .iter()
        .map(|p| dropped.anchor + glam::Vec3::from_array(*p).as_dvec3())
        .any(|p| (p - start).dot(tangent) < -0.5);
    assert!(past, "an end bank past the first sleeper");
    let bed = &dropped.bed;
    assert_eq!(bed.positions.len(), bed.normals.len());
    assert!(bed.normals.iter().all(|n| {
        let l = glam::Vec3::from_array(*n).length();
        (l - 1.0).abs() < 1e-3
    }));
    // What a lay is held to: the rail over the lowest ground beside it.
    assert!((t.bank_at(&s, 3, &|_| Some(low)) - t.bank_at(&s, 3, &|_| None) - 2.0).abs() < 1e-6);
    assert!(t.bank_at(&s, 0, &|_| Some(t.tops[0] + 5.0)) <= t.bank_at(&s, 0, &|_| None) + 1e-9);
}

/// Design 26: there are three cars and no fourth, their ids are what a
/// save names, and they read "tank engine", "freight car" and "passenger
/// car".
#[test]
fn there_are_three_cars_and_they_read_as_the_owner_named_them() {
    assert_eq!(CarKind::ALL.len(), 3);
    let codes: Vec<&str> = CarKind::ALL.iter().map(|k| k.code()).collect();
    assert_eq!(
        codes,
        ["tank-engine", "coach", "wagon"],
        "the ids a save names"
    );
    let names: Vec<String> = CarKind::ALL
        .iter()
        .map(|k| k.name().into_string())
        .collect();
    assert_eq!(names, ["tank engine", "passenger car", "freight car"]);
}
