use super::*;
use crate::building::plan::PlanPiece;
use crate::goods::Good;
use crate::roads;
use crate::station::{RecipeBook, RecipeFile};
use glam::Vec3;

fn book() -> RecipeBook {
    RecipeFile::default().resolve().unwrap()
}

/// A cell well away from the pentagons, and one beside it.
fn start() -> (u32, u32) {
    let a = roads::nearest_key(Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let b = roads::neighbours(a)[0];
    (a, b)
}

/// A hall of two floor cells with a door on the edge to `outside`.
fn hall(inside: u32, outside: u32) -> Charted {
    let other = roads::neighbours(inside)
        .into_iter()
        .find(|&c| c != outside)
        .unwrap();
    let floor = |cell| {
        (
            PlanPiece::Floor {
                cell: (0, 0),
                storey: 0,
            },
            Piece::new("timber", Shape::Floor { cell, layer: 10 }),
        )
    };
    let (a, b) = if inside < outside {
        (inside, outside)
    } else {
        (outside, inside)
    };
    vec![
        floor(inside),
        floor(other),
        (
            PlanPiece::Door {
                cell: (0, 0),
                side: 0,
                storey: 0,
            },
            Piece::new("timber", Shape::Door { a, b, layer: 10 }),
        ),
    ]
}

/// Design 38: the door is read from the hall's pieces, the cell outside
/// it first, and the spur runs straight on from there, each cell across a
/// side of the one before.
#[test]
fn the_spur_runs_straight_out_of_the_door() {
    let (inside, outside) = start();
    assert_eq!(door(&hall(inside, outside)), Some((inside, outside)));
    let cells = spur_cells(inside, outside, 8);
    assert_eq!(cells.len(), 8);
    assert_eq!(cells[0], outside);
    let mut prev = inside;
    for w in cells.windows(2) {
        assert!(roads::neighbours(w[0]).contains(&w[1]));
        assert_eq!(track::turn(prev, w[0], w[1]), Some(track::Turn::Straight));
        prev = w[0];
    }
    let mut seen = cells.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), cells.len(), "no cell twice");
}

/// The spur is laid by the track's own rules on flat ground, and stops at
/// the first cell refused: a wet or planted one, or a drop the bank cannot
/// make up.
#[test]
fn the_spur_is_laid_by_the_tracks_rules_and_stops_short() {
    let s = RailSettings::default();
    let (inside, outside) = start();
    let cells = spur_cells(inside, outside, s.spur_cells);
    let flat = lay_spur(&s, 7, &cells, &|_| Some(2.0), &|_| true).unwrap();
    assert_eq!(flat.cells, cells);
    assert_eq!(flat.id, 7);
    assert!(flat.check(&s).is_ok());
    let blocked = cells[3];
    let short = lay_spur(&s, 7, &cells, &|_| Some(2.0), &|c| c != blocked).unwrap();
    assert_eq!(short.cells, cells[..3]);
    let cliff = cells[2];
    let steep = lay_spur(
        &s,
        7,
        &cells,
        &|c| Some(if c == cliff { 20.0 } else { 2.0 }),
        &|_| true,
    )
    .unwrap();
    assert!(steep.len() < 3, "stopped at the cliff");
    assert!(lay_spur(&s, 7, &cells, &|_| Some(2.0), &|_| false).is_none());
}

/// Trains only at a finished rail yard: the cars are the rail yard's
/// recipes, no workbench makes one, and Build takes the goods only at a
/// finished yard with track at its door and the recipe open.
#[test]
fn a_car_is_built_only_at_a_finished_yard() {
    let book = book();
    for code in ["tank-engine", "coach", "wagon"] {
        let r = book.get(code).unwrap();
        assert_eq!(r.station.code, crate::station::RAIL_YARD, "{code}");
        assert!(car_of(r).is_some());
    }
    for r in &book.recipes {
        if car_of(r).is_some() {
            assert_eq!(r.station.code, crate::station::RAIL_YARD, "{}", r.code);
        }
    }
    let wagon = book.get("wagon").unwrap();
    let mut pack = Slots::default();
    for &(item, n) in &wagon.inputs {
        assert_eq!(pack.give(item, n), 0);
    }
    assert_eq!(
        build(wagon, false, true, None, &pack),
        Err(Refused::Unfinished)
    );
    assert_eq!(
        build(wagon, true, false, None, &pack),
        Err(Refused::NoTrack)
    );
    assert_eq!(
        build(wagon, true, true, Some("A freight car"), &pack),
        Err(Refused::Locked("A freight car".into()))
    );
    let after = build(wagon, true, true, None, &pack).unwrap();
    for &(item, _) in &wagon.inputs {
        assert_eq!(after.count(item), 0, "every good taken");
    }
    assert_eq!(after.count(Item::Good(Good::by_code("wagon").unwrap())), 0);
    let short = Slots::default();
    assert!(matches!(
        build(wagon, true, true, None, &short),
        Err(Refused::Short(_))
    ));
    let planks = book.get("planks").unwrap();
    assert_eq!(
        build(planks, true, true, None, &pack),
        Err(Refused::NotACar)
    );
}
