//! `vehicle-yards` design 10, tasks 9.1, 9.2 and 9.5: the shipyard's
//! preset charted on a coast, its three stages walked through, each
//! stage's early pieces refused, the sea kept out until the gate stands,
//! and a yard that works only once all three are done.

use super::*;
use crate::building::costs::CostTable;
use crate::building::plan::flat_patch;
use crate::building::presets::Presets;
use crate::building::site::{Progress, SiteBody, is_built};
use crate::building::yard::{self, Refused, Stage, may_build, stage, stage_count};
use crate::building::{Cells, Piece, Shape};
use crate::fauna::WaterClass;
use crate::vehicle::hex_ship::ShipConfig;
use crate::vehicle::hex_ship::site::{YardRefused, yard_site};

const SEA: u16 = 200;

fn preset() -> YardPreset {
    Presets::shipped().yard("shipyard").unwrap().clone()
}

/// The shipyard laid on a flat patch, every cell's ground one layer over
/// the sea but the coping's long rows, two over it.
fn laid_out(turn: u8) -> (crate::settlement::chart::Patch, ShipyardPlan) {
    let patch = flat_patch(14);
    let p = preset();
    let cells = plan_cells(&patch, &p, patch.keys[0], turn).unwrap();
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
    (patch, plan)
}

fn body(turn: u8) -> (crate::settlement::chart::Patch, SiteBody) {
    let (patch, plan) = laid_out(turn);
    let origin = patch.keys[0];
    (patch, site_body(&preset(), plan, origin, turn))
}

fn the_pieces(turn: u8) -> (crate::settlement::chart::Patch, Vec<Piece>) {
    let (patch, body) = body(turn);
    let pieces = site_pieces(&body, &Presets::shipped(), &patch).expect("it charts");
    (patch, pieces)
}

fn part(p: &Piece) -> Part {
    match p.shape {
        Shape::Yard { part, .. } => part,
        _ => panic!("not a yard piece"),
    }
}

fn count(pieces: &[Piece], want: Part) -> usize {
    pieces.iter().filter(|p| part(p) == want).count()
}

/// Task 9.1: the preset's numbers are the design's (10 by 5 cells, 7
/// layers under the sea, a coping a layer over it), it charts on a coast,
/// and each stage's pieces are counted.
#[test]
fn the_shipyard_charts_on_a_coast_and_counts_each_stage() {
    let p = preset();
    assert_eq!((p.basin_cells, p.basin_rows), (10, 5));
    assert_eq!((p.basin_layers, p.coping_layers, p.walk_layers), (7, 1, 3));
    assert_eq!(p.kind, YardKind::Shipyard);
    assert_eq!((p.floor(SEA), p.top(SEA)), (193, 201));
    assert_eq!(p.walks(SEA), vec![196, 199]);
    let l = layout(&p);
    assert_eq!(l.basin.len(), 50);
    assert_eq!(l.seaward.len(), 5, "a cell a row at the seaward end");
    assert!(l.seaward.contains(&l.gate));
    assert!(!l.mouth.is_empty());
    // About 28 by 13 m: ten cells along, five rows across.
    let xs: Vec<f32> = l.basin.iter().map(|&c| middle(c).0 * 1.636).collect();
    let zs: Vec<f32> = l.basin.iter().map(|&c| middle(c).1 * 1.636).collect();
    let span = |v: &[f32]| {
        v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
    };
    assert!((span(&xs) - 26.9).abs() < 1.5, "{}", span(&xs));
    assert!((span(&zs) - 9.8).abs() < 1.0, "{}", span(&zs));
    for turn in [0, 2, 5] {
        let (_, pieces) = the_pieces(turn);
        let slots: BTreeSet<String> = pieces.iter().map(|q| q.shape.slot()).collect();
        assert_eq!(slots.len(), pieces.len(), "every piece its own slot");
        let by_stage = |s: Stage| pieces.iter().filter(|q| part(q).stage() == s).count();
        // Stage 1: 45 basin cells, 8 layers each (floor 193 up to the
        // ground's 201), and each long coping cell's one layer over 201.
        let long = l.long.len();
        assert_eq!(count(&pieces, Part::Dig), 45 * 8 + long, "turn {turn}");
        assert_eq!(by_stage(Stage::Clear), 360 + long);
        // Stage 2.
        assert_eq!(count(&pieces, Part::Gate), 1);
        assert_eq!(count(&pieces, Part::SeaCut), 5 * 8);
        assert_eq!(count(&pieces, Part::DockFloor), 50);
        assert_eq!(count(&pieces, Part::KeelBlock), 9);
        assert_eq!(count(&pieces, Part::PumpHouse), 1);
        assert_eq!(count(&pieces, Part::Office), 1);
        assert_eq!(count(&pieces, Part::CraneRail), long - 1);
        assert_eq!(count(&pieces, Part::Gantry), 1, "the gantry crane");
        let walls = count(&pieces, Part::DockWall);
        assert_eq!(
            by_stage(Stage::Structure),
            1 + 40 + 50 + walls + 9 + (long - 1) + 1 + 2
        );
        // Stage 3: a bay down each long side's basin cell, both sides.
        assert_eq!(count(&pieces, Part::Scaffold), 20);
        assert_eq!(by_stage(Stage::Scaffold), 20);
        if turn == 0 {
            eprintln!(
                "shipyard pieces: dig {}, structure {} ({walls} walls, {long} long coping), \
                 scaffold {}",
                by_stage(Stage::Clear),
                by_stage(Stage::Structure),
                by_stage(Stage::Scaffold)
            );
        }
    }
    // On a coast at the sea's height it may stand; off the coast, or on a
    // cliff over the sea, it may not (design 7).
    let spec = ShipConfig::shipped().unwrap().yard;
    let (_, plan) = laid_out(0);
    let ground = plan.ground.values().map(|&g| i32::from(g));
    let mouth = |class| l.mouth.iter().map(move |_| (1u16, Some(class)));
    assert_eq!(
        yard_site(
            &spec,
            i32::from(SEA),
            ground.clone(),
            mouth(WaterClass::Shallows)
        ),
        Ok(())
    );
    assert_eq!(
        yard_site(
            &spec,
            i32::from(SEA),
            ground.clone(),
            mouth(WaterClass::River)
        ),
        Err(YardRefused::NoOcean)
    );
    assert_eq!(
        yard_site(
            &spec,
            i32::from(SEA),
            plan.ground.values().map(|&g| i32::from(g) + 3),
            mouth(WaterClass::Deep)
        ),
        Err(YardRefused::TooHigh)
    );
}

/// The listed order digs from the top layer down, landward first, and the
/// seaward bank is no stage 1 piece.
#[test]
fn the_dig_goes_top_down_and_landward_first() {
    let (patch, pieces) = the_pieces(0);
    let dig: Vec<&Piece> = pieces.iter().filter(|q| part(q) == Part::Dig).collect();
    let layers: Vec<u16> = dig.iter().map(|q| q.shape.layer()).collect();
    assert!(layers.windows(2).all(|w| w[0] >= w[1]), "top layer first");
    let cells = Cells::new(&patch);
    let x = |q: &Piece| {
        let c = cells.cell(q.shape.cells()[0]).unwrap().direction;
        c.x
    };
    for w in dig.windows(2) {
        if w[0].shape.layer() == w[1].shape.layer() {
            assert!(x(w[0]) <= x(w[1]) + 1e-4, "landward first");
        }
    }
    let l = layout(&preset());
    let (_, plan) = laid_out(0);
    let cells_p = plan_cells(&patch, &preset(), patch.keys[0], 0).unwrap();
    let laid = lay(&preset(), &cells_p).unwrap();
    let seaward: BTreeSet<u32> = l.seaward.iter().map(|c| laid.keys[c]).collect();
    assert_eq!(laid.footprint().len(), plan.ground.len());
    for q in &pieces {
        let Shape::Yard { cell, part, .. } = q.shape else {
            unreachable!()
        };
        if seaward.contains(&cell) && part.dug() {
            assert_eq!(part, Part::SeaCut, "the bank is dug only behind the gate");
        }
    }
}

/// Task 9.2: built in its listed order, every piece is allowed when its
/// turn comes, and the stage moves Clear, Structure, Scaffold, Done; in
/// each stage a piece of a later one is refused with its reason.
#[test]
fn a_site_walks_through_the_three_stages() {
    let (_, pieces) = the_pieces(0);
    let mut built: BTreeMap<u64, Piece> = BTreeMap::new();
    let first = |want: Part, built: &BTreeMap<u64, Piece>| {
        pieces
            .iter()
            .find(|q| part(q) == want && !is_built(built, q))
            .unwrap()
            .clone()
    };
    assert_eq!(stage(&pieces, &built), Stage::Clear);
    // Stage 1: nothing of stage 2 or 3 yet.
    for early in [Part::Gate, Part::DockWall, Part::SeaCut, Part::Office] {
        assert_eq!(
            may_build(&pieces, &built, &first(early, &built)),
            Err(Refused::Clearing),
            "{early:?}"
        );
    }
    assert_eq!(
        may_build(&pieces, &built, &first(Part::Scaffold, &built)),
        Err(Refused::Clearing)
    );
    let mut seen = vec![Stage::Clear];
    for q in &pieces {
        assert_eq!(may_build(&pieces, &built, q), Ok(()), "{:?}", q.shape);
        built.insert(q.id(), q.clone());
        let now = stage(&pieces, &built);
        if seen.last() != Some(&now) {
            seen.push(now);
            if now == Stage::Structure {
                // Stage 2, before the gate: the bank, a floor or wall in it,
                // a keel block before its floor, and the staging, refused.
                let bank = first(Part::SeaCut, &built);
                assert_eq!(may_build(&pieces, &built, &bank), Err(Refused::Gate));
                let Shape::Yard { cell: sea_cell, .. } = bank.shape else {
                    unreachable!()
                };
                let floor_there = pieces
                    .iter()
                    .find(|q| {
                        matches!(q.shape, Shape::Yard { cell, part: Part::DockFloor, .. }
                            if cell == sea_cell)
                    })
                    .unwrap();
                assert_eq!(
                    may_build(&pieces, &built, floor_there),
                    Err(Refused::DigFirst)
                );
                assert_eq!(
                    may_build(&pieces, &built, &first(Part::KeelBlock, &built)),
                    Err(Refused::FloorFirst)
                );
                assert_eq!(
                    may_build(&pieces, &built, &first(Part::Scaffold, &built)),
                    Err(Refused::Yard)
                );
                // The gantry waits on every rail (design 11).
                assert_eq!(
                    may_build(&pieces, &built, &first(Part::Gantry, &built)),
                    Err(Refused::RailsFirst)
                );
                let long = layout(&preset()).long.len();
                assert_eq!(
                    stage_count(&pieces, &built, Stage::Clear),
                    (360 + long, 360 + long),
                    "stage 1 all dug"
                );
            }
        }
    }
    assert_eq!(
        seen,
        vec![Stage::Clear, Stage::Structure, Stage::Scaffold, Stage::Done]
    );
    let total: usize = Stage::BUILT
        .iter()
        .map(|&s| stage_count(&pieces, &built, s).1)
        .sum();
    assert_eq!(total, pieces.len());
}

/// Task 9.2: whatever order the player builds in, among the pieces the
/// stage rule allows, no cell of the seaward bank is dug before the gate
/// stands: the basin is never open to the sea without it.
#[test]
fn the_basin_is_never_open_to_the_sea_before_the_gate() {
    let (_, pieces) = the_pieces(1);
    for seed in 0..3u64 {
        let mut built: BTreeMap<u64, Piece> = BTreeMap::new();
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        loop {
            let now = stage(&pieces, &built);
            let open: Vec<&Piece> = pieces
                .iter()
                .filter(|q| {
                    !is_built(&built, q) && yard::may_build_in(now, &pieces, &built, q).is_ok()
                })
                .collect();
            if open.is_empty() {
                break;
            }
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let q = open[(rng % open.len() as u64) as usize];
            built.insert(q.id(), q.clone());
            let gate = pieces
                .iter()
                .any(|g| part(g) == Part::Gate && is_built(&built, g));
            let bank = pieces
                .iter()
                .any(|b| part(b) == Part::SeaCut && is_built(&built, b));
            assert!(
                !bank || gate,
                "seed {seed}: the bank opened before the gate"
            );
        }
        assert_eq!(
            built.len(),
            pieces.len(),
            "seed {seed}: it can always finish"
        );
        assert_eq!(stage(&pieces, &built), Stage::Done);
    }
}

/// Task 10.3: the gantry crane is listed after the last rail and stands on
/// the landward rail cell of the long side away from the office; with all
/// but one rail laid it is still refused, and with the last it may stand.
#[test]
fn the_gantry_is_built_after_its_rails() {
    let (_, pieces) = the_pieces(0);
    let at = |want: Part| pieces.iter().position(|q| part(q) == want);
    let last_rail = pieces
        .iter()
        .rposition(|q| part(q) == Part::CraneRail)
        .unwrap();
    assert!(
        at(Part::Gantry).unwrap() > last_rail,
        "listed after the rails"
    );
    let l = layout(&preset());
    assert!(l.long.contains(&l.gantry_cell()));
    assert_ne!(
        l.gantry_cell().1,
        l.office.1,
        "the far side from the office"
    );
    // Everything but the gantry and the last rail built, then the rail.
    let gantry = pieces[at(Part::Gantry).unwrap()].clone();
    let mut built: BTreeMap<u64, Piece> = pieces
        .iter()
        .enumerate()
        .filter(|&(i, q)| i != last_rail && part(q) != Part::Gantry)
        .map(|(_, q)| (q.id(), q.clone()))
        .collect();
    assert_eq!(stage(&pieces, &built), Stage::Structure);
    assert_eq!(
        may_build(&pieces, &built, &gantry),
        Err(Refused::RailsFirst)
    );
    let rail = pieces[last_rail].clone();
    built.insert(rail.id(), rail);
    assert_eq!(may_build(&pieces, &built, &gantry), Ok(()));
    assert_eq!(
        Refused::RailsFirst.text().to_string(),
        "Lay the rails first"
    );
    // The lamps stand along both copings, every fourth rail cell and the
    // seaward ends.
    let lamps = l.lamps(preset().lamp_every_cells);
    let rails: usize = l.rails().iter().map(Vec::len).sum();
    assert!(
        lamps.len() >= 4 && lamps.len() < rails,
        "{} of {rails}",
        lamps.len()
    );
    assert!(lamps.iter().all(|c| l.long.contains(c)));
}

/// Task 9.5: a shipyard works only with all three stages done.
#[test]
fn a_shipyard_works_only_with_all_three_stages_done() {
    let (patch, body) = body(0);
    let pieces = site_pieces(&body, &Presets::shipped(), &patch).unwrap();
    let mut built: BTreeMap<u64, Piece> = BTreeMap::new();
    let progress = |built: &BTreeMap<u64, Piece>| {
        let n = pieces.iter().filter(|q| is_built(built, q)).count();
        Progress {
            built: n,
            total: pieces.len(),
            finished: n == pieces.len(),
        }
    };
    for q in &pieces {
        let now = stage(&pieces, &built);
        assert_eq!(yard::working(&body, &progress(&built), now), None);
        built.insert(q.id(), q.clone());
    }
    let done = stage(&pieces, &built);
    assert_eq!(done, Stage::Done);
    assert_eq!(
        yard::working(&body, &progress(&built), done),
        Some(YardKind::Shipyard)
    );
    // Every piece built but a stage not read done is still not working.
    assert_eq!(
        yard::working(&body, &progress(&built), Stage::Scaffold),
        None
    );
    // A house's site has no stages.
    assert_eq!(stage(std::iter::empty::<&Piece>(), &built), Stage::Done);
}

/// A shipyard site comes back from its record whole; an older site with
/// no `shipyard` reads with none and writes none.
#[test]
fn a_shipyard_site_reads_back_and_an_old_one_is_unchanged() {
    let (_, yard) = body(3);
    let text = ron::to_string(&yard).unwrap();
    let back: SiteBody = ron::from_str(&text).unwrap();
    assert_eq!(back, yard);
    let mut old = yard.clone();
    old.shipyard = None;
    old.yard = None;
    let text = ron::to_string(&old).unwrap();
    assert!(!text.contains("shipyard:"), "{text}");
    let back: SiteBody = ron::from_str(&text).unwrap();
    assert_eq!(back.shipyard, None);
}

/// Every piece has its row: the dug cells cost nothing, each built piece
/// costs goods the game makes, and the stage rule's words are in the
/// locale file.
#[test]
fn every_piece_is_costed_and_every_refusal_has_words() {
    let table = CostTable::shipped();
    table.validate().unwrap();
    assert_eq!(table.yards, crate::building::costs::YardCosts::default());
    let (_, pieces) = the_pieces(0);
    for q in &pieces {
        let goods = table.cost_of(q, 1.0).unwrap();
        assert_eq!(goods.is_empty(), part(q).dug(), "{:?}", part(q));
        assert!(table.tool_of(q).unwrap().is_some());
    }
    for r in [
        Refused::Clearing,
        Refused::Yard,
        Refused::Gate,
        Refused::DigFirst,
        Refused::FloorFirst,
        Refused::RailsFirst,
    ] {
        assert!(!r.text().to_string().is_empty(), "{}", r.key());
    }
    for s in Stage::BUILT {
        assert!(!crate::locale::tr(s.key()).to_string().is_empty());
    }
}

/// The finished yard cut: the dug cells and the staging draw nothing, the
/// floor and the walls are solid stone, and the gate, the keel blocks, the
/// pump house and the office are their baked models.
#[test]
fn a_finished_yard_cuts_its_floor_walls_rails_and_props() {
    use crate::building::cut::{CAISSON_GATE, KEEL_BLOCK, PUMP_HOUSE, YARD_OFFICE, cut};
    let (patch, pieces) = the_pieces(0);
    let cells = Cells::new(&patch);
    let kits = crate::building::tests::kits();
    let refs: Vec<&Piece> = pieces.iter().collect();
    let c = cut(&cells, patch.keys[0], &refs, &kits, &|_| 2.0, 300.0).unwrap();
    let models: Vec<&str> = c.props.iter().map(|p| p.model).collect();
    assert_eq!(models.iter().filter(|m| **m == CAISSON_GATE).count(), 1);
    assert_eq!(models.iter().filter(|m| **m == KEEL_BLOCK).count(), 9);
    assert_eq!(models.iter().filter(|m| **m == PUMP_HOUSE).count(), 1);
    assert_eq!(models.iter().filter(|m| **m == YARD_OFFICE).count(), 1);
    let gate = c.props.iter().find(|p| p.model == CAISSON_GATE).unwrap();
    assert!(
        (gate.tall_m.unwrap() - 8.0).abs() < 0.05,
        "the gate stands floor to coping"
    );
    for t in ["stone", "flag", "iron", "timber"] {
        assert!(c.meshes.contains_key(t), "{t}");
    }
    assert!(c.solids.solids.len() > 50);
    let digs: Vec<&Piece> = pieces.iter().filter(|q| part(q).dug()).collect();
    assert!(
        cut(&cells, patch.keys[0], &digs, &kits, &|_| 2.0, 300.0).is_none_or(|c| {
            c.meshes.values().all(|m| m.positions.is_empty()) && c.props.is_empty()
        })
    );
}

/// No dock wall's top lies in the coping ground's plane: the ground's top
/// is the bottom of the coping layer, and a wall top flush with it
/// z-fights where the wall reaches back into the coping (the owner's "z
/// fighting" at the yard, 2026-12-04). It stands `FLOOR_LIFT_M` over it.
#[test]
fn dock_wall_tops_clear_the_coping_ground() {
    use crate::building::cut::{FLOOR_LIFT_M, cut};
    let (patch, pieces) = the_pieces(0);
    let cells = Cells::new(&patch);
    let kits = crate::building::tests::kits();
    let p = preset();
    let mut tops = 0;
    // Each wall cut in its own cell's frame, so the frame's plane is the
    // ground's tangent there and the heights compare straight.
    for wall in pieces.iter().filter(|q| part(q) == Part::DockWall) {
        let Shape::Yard { cell, layer, .. } = wall.shape else {
            unreachable!()
        };
        let ground_r = 300.0
            + crate::column::layer_altitude((layer + p.basin_layers + p.coping_layers) as usize);
        let c = cut(&cells, cell, &[wall], &kits, &|_| 2.0, 300.0).unwrap();
        let stone = &c.meshes["stone"];
        for (v, n) in stone.positions.iter().zip(&stone.normals) {
            let (v, n) = (glam::Vec3::from(*v), glam::Vec3::from(*n));
            let over = v.length() - ground_r;
            if n.dot(v.normalize()) > 0.99 && over.abs() < 0.5 {
                tops += 1;
                assert!(
                    over > FLOOR_LIFT_M * 0.5,
                    "a wall top {over} m from the coping ground"
                );
            }
        }
    }
    assert!(tops > 0, "the walls' tops were found");
}

/// The last crane rail on each long coping stops at the coping's edge: no
/// rail out over the mouth (the coordinator, 2026-12-03, from the Yards
/// mockup: it ran on to the mouth cell's middle).
#[test]
fn the_last_rail_stops_at_the_copings_edge() {
    use crate::building::cut::cut;
    let (patch, pieces) = the_pieces(0);
    let cells = Cells::new(&patch);
    let kits = crate::building::tests::kits();
    let rails: Vec<&Piece> = pieces
        .iter()
        .filter(|q| part(q) == Part::CraneRail)
        .collect();
    let c = cut(&cells, patch.keys[0], &rails, &kits, &|_| 2.0, 300.0).unwrap();
    let iron = &c.meshes["iron"].positions;
    let p = preset();
    let laid = lay(&p, &plan_cells(&patch, &p, patch.keys[0], 0).unwrap()).unwrap();
    // The flat-to-flat half width of a cell, less a rail's half width.
    let inner = crate::sites::FINE_SPACING_M * 0.5 - 0.1;
    let mut seen = 0;
    for &m in &laid.layout.mouth {
        let up = cells.cell(laid.key(m)).unwrap().direction.normalize();
        for v in iron {
            let v = glam::Vec3::from(*v);
            let flat = v - up * v.dot(up);
            let d = flat.length();
            if d < 4.0 {
                seen += 1;
            }
            assert!(d > inner, "a rail {d} m from a mouth cell's middle");
        }
    }
    assert!(seen > 0, "the rails reach toward the mouth");
}

/// The gantry's feet are paired by their place along the dock, not by
/// their cell's index in each row: the near row starts a cell later (the
/// office takes its first rail cell), and the crane's span is where both
/// rows have rail.
#[test]
fn the_gantry_runs_square_where_both_rows_have_rail() {
    use crate::building::gantry::{Place, Travel, on_plan};
    let l = layout(&preset());
    let rows = l.rails();
    assert_eq!(rows.len(), 2);
    let x = |c: (i32, i32)| crate::building::plan::middle(c).0;
    let starts: Vec<f32> = rows.iter().map(|r| x(r[0])).collect();
    assert!(
        (starts[0] - starts[1]).abs() > 1.0,
        "the rows start a cell apart: {starts:?}"
    );
    let (lo, hi) = l.rail_span();
    for r in &rows {
        assert!(x(r[0]) <= lo + 1e-4 && x(*r.last().unwrap()) >= hi - 1e-4);
    }
    let t = Travel::of(&l);
    let r = crate::building::shipyard::cell_radius_m();
    assert!((t.along_m - (hi - lo) * r).abs() < 1e-3);
    for k in 0..=10 {
        let place = Place {
            along_m: t.along_m * k as f32 / 10.0,
            across_m: 0.0,
        };
        let (along, _) = on_plan(&l, place);
        assert!(along >= lo - 1e-4 && along <= hi + 1e-4);
    }
}
