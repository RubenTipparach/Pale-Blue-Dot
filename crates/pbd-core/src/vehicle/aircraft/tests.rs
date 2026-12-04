//! The M24 page's numbers, reproduced from `aircraft.ron`'s presets: each
//! value below is what `docs/mockups/hangar.html`'s `stats`, `checks`,
//! `airshipStats` and `airshipChecks` give for the same preset (run under
//! node, 2026-12-03).

use super::airship;
use super::plane::{self, Check, Kind};
use super::record::{AircraftFile, AircraftRecord, Body, Design, Livery, read};
use super::roll::{self, Bay, Refused};
use super::*;
use glam::{DQuat, DVec3};

fn config() -> AircraftConfig {
    AircraftConfig::shipped().expect("aircraft.ron is valid")
}

fn plane_of(rows: &[&str]) -> PlaneDesign {
    let c = config();
    let mut g = PlaneDesign::default();
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch != '.' {
                let p = c.plane.parts.iter().find(|s| s.glyph == ch).unwrap().part;
                g.cells.insert((x as i32, y as i32), p);
            }
        }
    }
    g
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} against the page's {b}");
}

/// The page's numbers for each plane preset: mass, centre of mass, wing
/// area, stall, hover margin, power, top speed, range, width, length.
const PLANES: [(&str, [f64; 10]); 5] = [
    (
        "sharky",
        [
            970.0, 8.2701, 48.0, 21.4065, 0.0, 420.0, 78.8525, 135.1757, 9.0, 8.0,
        ],
    ),
    (
        "bumble",
        [
            870.0,
            8.3092,
            0.0,
            f64::INFINITY,
            1.1624,
            450.0,
            48.5042,
            60.6302,
            9.0,
            12.0,
        ],
    ),
    (
        "puffin",
        [
            825.0, 7.3545, 36.0, 22.7959, 1.0157, 540.0, 82.9409, 92.1566, 12.0, 8.0,
        ],
    ),
    (
        "gull",
        [
            1076.0, 7.4201, 54.0, 21.2564, 0.0, 420.0, 73.9066, 126.697, 11.0, 9.0,
        ],
    ),
    (
        "dart",
        [
            1027.0, 6.242, 48.0, 22.0265, 0.0, 420.0, 69.743, 157.3149, 9.0, 9.0,
        ],
    ),
];

#[test]
fn every_plane_preset_gives_the_pages_numbers_and_passes() {
    let c = config();
    for (id, want) in PLANES {
        let d = c.plane_preset(id).unwrap();
        let s = plane::stats(&c, &d);
        let got = [
            s.mass_kg,
            s.cg,
            s.wing_m2,
            s.stall_m_s,
            s.hover,
            s.power_kw,
            s.top_m_s,
            s.range_km,
            s.width_m,
            s.length_m,
        ];
        let names = [
            "mass", "cg", "wing", "stall", "hover", "power", "top", "range", "width", "length",
        ];
        for ((g, w), n) in got.iter().zip(want).zip(names) {
            if w.is_infinite() {
                assert!(g.is_infinite(), "{id} {n}");
            } else {
                close(*g, w, 1e-3, &format!("{id} {n}"));
            }
        }
        let checks = plane::check(&c, &d);
        assert!(
            checks.passes(),
            "{id} fails {:?}",
            checks.failing().collect::<Vec<_>>()
        );
    }
    assert_eq!(
        plane::stats(&c, &c.plane_preset("bumble").unwrap()).kind(),
        Kind::Helicopter
    );
    assert_eq!(
        plane::stats(&c, &c.plane_preset("puffin").unwrap()).kind(),
        Kind::Vtol
    );
    assert_eq!(
        plane::stats(&c, &c.plane_preset("sharky").unwrap()).kind(),
        Kind::Plane
    );
}

#[test]
fn more_wing_stalls_slower_by_the_root_of_the_areas() {
    // Two more wing cells on Sharky: the stall falls by sqrt(S / (S + 2
    // cells)) at the same weight, so the extra wings' own mass is held out.
    let c = config();
    let d = c.plane_preset("sharky").unwrap();
    let mut more = d.clone();
    more.cells.insert((6, 0), PlanePart::Wing);
    more.cells.insert((6, 10), PlanePart::Wing);
    let (a, b) = (plane::stats(&c, &d), plane::stats(&c, &more));
    let s = a.wing_m2;
    let cell = c.plane_spec(PlanePart::Wing).wing_m2;
    let same_weight = b.stall_m_s * (a.mass_kg / b.mass_kg).sqrt();
    close(
        same_weight,
        a.stall_m_s * (s / (s + 2.0 * cell)).sqrt(),
        1e-9,
        "stall",
    );
}

fn fails(rows: &[&str], what: fn(&Check) -> bool) {
    let c = config();
    let checks = plane::check(&c, &plane_of(rows));
    assert!(
        checks.failing().any(what),
        "{rows:?} should fail; failing {:?}",
        checks.failing().collect::<Vec<_>>()
    );
}

#[test]
fn each_plane_check_fails_on_its_own_fault() {
    let c = config();
    // Empty.
    assert!(plane::check(&c, &PlaneDesign::default()).has(&Check::Empty));
    // Bumble without its tail rotor: "the body spins".
    let mut bumble = c.plane_preset("bumble").unwrap();
    bumble.cells.remove(&(1, 5));
    let checks = plane::check(&c, &bumble);
    assert!(checks.has(&Check::NoTailRotor));
    // ... and with it too close to the mast.
    let mut close_tail = c.plane_preset("bumble").unwrap();
    close_tail.cells.remove(&(1, 5));
    close_tail.cells.insert((6, 5), PlanePart::TailRotor);
    assert!(plane::check(&c, &close_tail).has(&Check::TailRotorTooClose));
    fails(&["....", ".FF.", "...."], |k| *k == Check::NoCockpit);
    fails(&[".WGC", "FFEC", ".WGC"], |k| {
        matches!(k, Check::CockpitBlocked { .. }) || *k == Check::NoEngine
    });
    fails(&["CFEP", "....", "G..G"], |k| {
        matches!(k, Check::Loose { .. })
    });
    fails(&["GFFG", "CFEF", "...."], |k| *k == Check::NoEngine);
    fails(&["GFFG", "CFEPF", "...."], |k| *k == Check::PropDiscBlocked);
    fails(&["GFFG", "FJCEF", "...."], |k| {
        *k == Check::JetExhaustBlocked
    });
    fails(&["GFFG", "FFCP", "...."], |k| *k == Check::NoFuel);
    fails(&["....", "FECP", "...."], |k| *k == Check::NothingToStandOn);
    // One wing cell on a heavy plane: it cannot take off.
    fails(&["GFWG", "FECP", "...."], |k| {
        matches!(k, Check::CannotTakeOff { .. })
    });
    // A rotor and no wing that cannot lift: rotors too weak.
    // Bumble with three more full tanks: its rotor lifts under its weight.
    let mut laden = c.plane_preset("bumble").unwrap();
    for at in [(4, 4), (5, 4), (4, 6)] {
        laden.cells.insert(at, PlanePart::FuelTank);
    }
    let laden = plane::check(&c, &laden);
    assert!(
        laden
            .failing()
            .any(|k| matches!(k, Check::RotorsTooWeak { .. })),
        "{:?}",
        laden.failing().collect::<Vec<_>>()
    );
    // Nothing that flies.
    fails(&["G..G", "FECP", "G..G"], |k| {
        *k == Check::CannotFly || matches!(k, Check::Runway { .. })
    });
    // A lone nacelle.
    let mut puffin = c.plane_preset("puffin").unwrap();
    puffin.cells.remove(&(7, 9));
    assert!(plane::check(&c, &puffin).has(&Check::NacelleUnpaired));
    // Sharky without its tailplane and fin: no elevator, no rudder.
    let mut bare = c.plane_preset("sharky").unwrap();
    bare.cells
        .retain(|_, p| !matches!(p, PlanePart::Tailplane | PlanePart::Fin));
    let bare = plane::check(&c, &bare);
    assert!(bare.has(&Check::NoElevator) && bare.has(&Check::NoRudder));
    // Sharky with its tail weighted: tail heavy.
    let mut heavy = c.plane_preset("sharky").unwrap();
    for y in 3..8 {
        heavy.cells.insert((3, y), PlanePart::FuelTank);
        heavy.cells.insert((2, y), PlanePart::FuelTank);
    }
    let heavy = plane::check(&c, &heavy);
    assert!(
        heavy
            .failing()
            .any(|k| matches!(k, Check::TailHeavy { .. })),
        "{:?}",
        heavy.failing().collect::<Vec<_>>()
    );
    // Gull's floats spread to the grid's edge: too wide for the door.
    let mut wide = c.plane_preset("gull").unwrap();
    for x in 5..8 {
        wide.cells.insert((x, 0), PlanePart::Wing);
    }
    for y in [0, 10] {
        for x in 0..13 {
            wide.cells.entry((x, y)).or_insert(PlanePart::Wing);
        }
    }
    let rotor = plane::check(&c, &wide);
    assert!(
        rotor.failing().any(|k| matches!(k, Check::TooWide { .. })) || rotor.stats.width_m <= 12.0
    );
}

#[test]
fn every_check_has_its_words() {
    use crate::locale::tr;
    let c = config();
    let mut all: Vec<Check> = Vec::new();
    for p in &c.plane.presets {
        all.extend(
            plane::check(&c, &c.plane_preset(&p.id).unwrap())
                .results
                .into_iter()
                .map(|r| r.1),
        );
    }
    all.extend([
        Check::Empty,
        Check::NoCockpit,
        Check::CockpitBlocked {
            by: PlanePart::Wing,
        },
        Check::Loose { count: 2 },
        Check::NoEngine,
        Check::PropDiscBlocked,
        Check::JetExhaustBlocked,
        Check::NoFuel,
        Check::Wheels {
            count: 2,
            skids: true,
        },
        Check::NothingToStandOn,
        Check::VerticalOnly {
            stall_m_s: 40.0,
            limit_m_s: 32.0,
        },
        Check::CannotTakeOff {
            stall_m_s: 40.0,
            limit_m_s: 32.0,
        },
        Check::RotorsTooWeak { margin: 0.8 },
        Check::CannotFly,
        Check::TailRotorTooClose,
        Check::NoTailRotor,
        Check::Contrarotating { masts: 2 },
        Check::NacelleUnpaired,
        Check::TailHeavy { behind_m: 0.3 },
        Check::NoseHeavy { ahead_m: 2.0 },
        Check::TipsOver {
            off_m: 1.0,
            ahead: true,
        },
        Check::TipsOver {
            off_m: 1.0,
            ahead: false,
        },
        Check::NoAileron,
        Check::NoElevator,
        Check::NoRudder,
        Check::TooWide {
            width_m: 14.0,
            door_m: 12.0,
        },
    ]);
    for k in &all {
        let text = roll::check_text(k).to_string();
        assert!(
            !text.is_empty() && !text.contains("aircraft.check"),
            "{k:?}: {text}"
        );
    }
    let _ = tr("aircraft.roll.occupied");
}

/// The page's airship numbers: envelope, lift, free lift, the height it
/// floats to, seats, power, top speed, length, width, height.
const AIRSHIPS: [(&str, Gas, [f64; 10]); 4] = [
    (
        "puff",
        Gas::Helium,
        [
            1147.988, 847.789, 364.789, 3033.658, 1.0, 60.0, 20.5913, 30.0, 14.0, 11.6,
        ],
    ),
    (
        "puff",
        Gas::Hydrogen,
        [
            1147.988, 912.077, 429.077, 3274.862, 1.0, 60.0, 20.5913, 30.0, 14.0, 11.6,
        ],
    ),
    (
        "albatross",
        Gas::Helium,
        [
            2093.864, 1546.319, 298.319, 1884.332, 13.0, 120.0, 25.9435, 36.0, 14.0, 11.6,
        ],
    ),
    (
        "albatross",
        Gas::Hydrogen,
        [
            2093.864, 1663.575, 415.575, 2125.535, 13.0, 120.0, 25.9435, 36.0, 14.0, 11.6,
        ],
    ),
];

#[test]
fn every_airship_preset_gives_the_pages_numbers_and_passes() {
    let c = config();
    for (id, gas, want) in AIRSHIPS {
        let d = c.airship_preset(id).unwrap();
        let s = airship::stats(&c, &d, gas);
        let got = [
            s.envelope_m3,
            s.lift_kg,
            s.free_kg,
            s.floats_m,
            f64::from(s.seats),
            s.power_kw,
            s.top_m_s,
            s.length_m,
            s.width_m,
            s.height_m,
        ];
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            close(*g, w, 2e-3, &format!("{id} {gas:?} [{i}]"));
        }
        let checks = airship::check(&c, &d, gas);
        assert!(
            checks.passes(),
            "{id}: {:?}",
            checks.failing().collect::<Vec<_>>()
        );
        assert!(checks.has(&airship::Check::Mooring));
    }
}

#[test]
fn each_airship_check_fails_on_its_own_fault() {
    use airship::Check as A;
    let c = config();
    let gas = Gas::Helium;
    let puff = c.airship_preset("puff").unwrap();
    let without = |part: AirshipPart| {
        let mut d = puff.clone();
        d.cells.retain(|_, p| *p != part);
        airship::check(&c, &d, gas)
    };
    assert!(without(AirshipPart::Gondola).has(&A::NoGondola));
    assert!(
        without(AirshipPart::EnginePod)
            .failing()
            .any(|k| *k == A::NoEngine || matches!(k, A::Loose { .. }))
    );
    assert!(without(AirshipPart::AirshipFin).has(&A::NoRudder));
    assert!(without(AirshipPart::MooringCone).has(&A::NoMooring));
    assert!(
        without(AirshipPart::MooringCone).passes(),
        "a missing cone only warns"
    );
    let mut lone = puff.clone();
    lone.cells.insert((17, 6), AirshipPart::GasCell);
    assert!(
        airship::check(&c, &lone, gas)
            .failing()
            .any(|k| matches!(k, A::Loose { .. }))
    );
    // A gondola hung where no gas is over it.
    let mut hung = puff.clone();
    hung.cells.insert((15, 3), AirshipPart::Gondola);
    assert!(airship::check(&c, &hung, gas).has(&A::GondolaUnhung));
    // Ballast everywhere under the envelope: too heavy.
    let mut heavy = puff.clone();
    for v in heavy.cells.values_mut() {
        if *v == AirshipPart::GasCell {
            *v = AirshipPart::BallastTank;
        }
    }
    for x in 3..13 {
        heavy.cells.insert((x, 2), AirshipPart::Gondola);
    }
    assert!(
        airship::check(&c, &heavy, gas)
            .failing()
            .any(|k| matches!(k, A::TooHeavy { .. }))
    );
    // A side fin alone: no elevator once the side fins are gone.
    let mut no_elev = puff.clone();
    no_elev.cells.remove(&(1, 2));
    no_elev.cells.remove(&(1, 4));
    assert!(airship::check(&c, &no_elev, gas).has(&A::NoElevator));
    assert!(airship::check(&c, &AirshipDesign::default(), gas).has(&A::Empty));
    // Too big for the shed: Albatross stands 11.6 m, so a shed with a 10 m
    // door refuses it.
    let mut small = c.clone();
    small.airship.door_height_m = 10.0;
    let big = airship::check(&small, &c.airship_preset("albatross").unwrap(), gas);
    assert!(
        big.failing().any(|k| matches!(k, A::TooBig { .. })),
        "{:?}",
        big.stats
    );
}

fn parked(c: &AircraftConfig, id: &str) -> AircraftRecord {
    AircraftRecord::plane(
        3,
        c,
        &c.plane_preset(id).unwrap(),
        Livery {
            base: "teal".into(),
            trim: "sunny".into(),
            shark: true,
            number: "106".into(),
            roundel: Some("dot".into()),
        },
        "planet:0",
        DVec3::new(1.0, 2.0, 6.4e6),
        DQuat::from_rotation_y(0.3),
    )
}

#[test]
fn a_record_round_trips_and_a_bad_one_is_refused() {
    let c = config();
    let r = parked(&c, "sharky");
    assert_eq!(r.fuel_kg, 40.0, "rolled out full");
    let file = AircraftFile {
        version: record::AIRCRAFT_RECORD_VERSION,
        next_id: 4,
        aircraft: vec![r.clone()],
    };
    let text = ron::ser::to_string_pretty(&file, Default::default()).unwrap();
    let back = read(&text).unwrap();
    assert_eq!(back, file);
    match back.aircraft[0].open(&c).unwrap() {
        Design::Plane(d) => assert_eq!(d, c.plane_preset("sharky").unwrap()),
        other => panic!("{other:?}"),
    }
    // An airship's record opens with its gas.
    let mut ship = r.clone();
    ship.body = Body::Airship {
        cells: c
            .airship_preset("puff")
            .unwrap()
            .cells
            .iter()
            .map(|(&(x, y), &p)| (x, y, p))
            .collect(),
        gas: Gas::Hydrogen,
    };
    assert!(matches!(
        ship.open(&c).unwrap(),
        Design::Airship(_, Gas::Hydrogen)
    ));
    // Refused: another part set, a bad livery, a part off the grid, a cell
    // twice, a non-finite pose, nothing at all.
    let mut v = r.clone();
    v.parts_version = 99;
    assert!(v.open(&c).is_err());
    let mut l = r.clone();
    l.livery.base = "mauve".into();
    assert!(l.open(&c).is_err());
    let mut off = r.clone();
    if let Body::Plane { cells } = &mut off.body {
        cells.push((40, 0, PlanePart::Wing));
    }
    assert!(off.open(&c).is_err());
    let mut twice = r.clone();
    if let Body::Plane { cells } = &mut twice.body {
        let first = cells[0];
        cells.push(first);
    }
    assert!(twice.open(&c).is_err());
    let mut nan = r.clone();
    nan.position[0] = f64::NAN;
    assert!(nan.open(&c).is_err());
    let mut none = r;
    none.body = Body::Plane { cells: Vec::new() };
    assert!(none.open(&c).is_err());
    assert!(read("(version: 7, next_id: 1, aircraft: [])").is_err());
}

#[test]
fn roll_out_refuses_in_its_order_and_bills_one_part_a_cell() {
    let c = config();
    let sharky = c.plane_preset("sharky").unwrap();
    let bill = roll::bill(&sharky);
    assert_eq!(bill[&PlanePart::Wing], 16);
    assert_eq!(bill.values().sum::<u32>() as usize, sharky.cells.len());
    let all = |_: PlanePart| 99;
    let open = Bay {
        working: true,
        occupied: false,
    };
    assert_eq!(roll::check_roll(&c, &sharky, open, &all).unwrap(), bill);
    let unfinished = Bay {
        working: false,
        occupied: true,
    };
    assert_eq!(
        roll::check_roll(&c, &PlaneDesign::default(), unfinished, &all),
        Err(Refused::Unfinished)
    );
    let taken = Bay {
        working: true,
        occupied: true,
    };
    assert_eq!(
        roll::check_roll(&c, &sharky, taken, &all),
        Err(Refused::Occupied)
    );
    assert_eq!(
        roll::check_roll(&c, &PlaneDesign::default(), open, &all),
        Err(Refused::Empty)
    );
    let mut failing = c.plane_preset("bumble").unwrap();
    failing.cells.remove(&(1, 5));
    assert_eq!(
        roll::check_roll(&c, &failing, open, &all),
        Err(Refused::Fails(Check::NoTailRotor))
    );
    let short = |p: PlanePart| if p == PlanePart::Wing { 15 } else { 99 };
    assert_eq!(
        roll::check_roll(&c, &sharky, open, &short),
        Err(Refused::Short {
            part: PlanePart::Wing,
            need: 16,
            have: 15
        })
    );
    for r in [
        Refused::Unfinished,
        Refused::Occupied,
        Refused::Empty,
        Refused::Short {
            part: PlanePart::Wing,
            need: 18,
            have: 17,
        },
    ] {
        assert!(!r.text().to_string().is_empty());
    }
}

#[test]
fn every_part_is_a_good_with_one_recipe_at_the_bench() {
    let c = config();
    for p in PlanePart::ALL {
        assert_eq!(c.plane_spec(p).good, p.good().code());
        assert_eq!(p.good().stack_limit(), 16);
    }
    for p in AirshipPart::ALL {
        assert_eq!(c.airship_spec(p).good, p.good().code());
    }
    let codes: Vec<&str> = roll::PART_RECIPES.iter().map(|r| r.0).collect();
    for s in &c.plane.parts {
        assert_eq!(
            codes.iter().filter(|c| **c == s.good).count(),
            1,
            "{}",
            s.good
        );
    }
    for s in &c.airship.parts {
        assert_eq!(
            codes.iter().filter(|c| **c == s.good).count(),
            1,
            "{}",
            s.good
        );
    }
    for (code, _, inputs) in roll::PART_RECIPES {
        for (good, n) in inputs {
            assert!(*n > 0);
            assert!(
                crate::goods::Good::by_code(good).is_some(),
                "{code}: no good {good}"
            );
        }
    }
}
