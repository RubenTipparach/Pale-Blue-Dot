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
    let p = preset();
    let l = layout(&p);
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
    let t = Travel::of(&l, &p);
    let r = crate::building::shipyard::cell_radius_m();
    assert!((t.along_m - (hi - lo) * r).abs() < 1e-3);
    for k in 0..=10 {
        let place = Place {
            along_m: t.along_m * k as f32 / 10.0,
            across_m: 0.0,
            hook_m: 0.0,
        };
        let (along, _) = on_plan(&l, place);
        assert!(along >= lo - 1e-4 && along <= hi + 1e-4);
    }
}

/// A walker walks onto a dock wall's top from the coping ground, along it
/// and off it, and the gate's top is stood on; the wall's face below its
/// top is still a wall (the owner's "walls of ship yard have no way for me
/// to walk on them", 2026-12-04; design 10, "Walking the dock walls").
/// Asked of the piece's own `BuildingSolids`, which the walker and the
/// bot's route model both read.
#[test]
fn a_walker_walks_on_the_dock_walls_and_the_gate() {
    use crate::building::cut::{FLOOR_LIFT_M, cut};
    use glam::{Vec2, Vec3};
    const HALF: f32 = 0.9;
    const RADIUS: f32 = 0.3;
    const SKIN: f32 = 0.015;
    const REACH: f32 = 0.3;
    let (patch, pieces) = the_pieces(0);
    let cells = Cells::new(&patch);
    let kits = crate::building::tests::kits();
    let p = preset();
    let mut walls = 0;
    for wall in pieces.iter().filter(|q| part(q) == Part::DockWall) {
        let Shape::Yard {
            cell,
            across,
            layer,
            ..
        } = wall.shape
        else {
            unreachable!()
        };
        let top_layer = layer + p.basin_layers + p.coping_layers;
        let ground_r = 300.0 + crate::column::layer_altitude(top_layer as usize);
        let floor_r = 300.0 + crate::column::layer_altitude(layer as usize);
        let c = cut(&cells, cell, &[wall], &kits, &|_| 2.0, 300.0).unwrap();
        let s = &c.solids;
        // A radius's height in the frame over a plan point.
        let height = |q: Vec2, r: f32| {
            let mut y = 0.0;
            for _ in 0..8 {
                y -= s.frame.world(Vec3::new(q.x, y, q.y)).length() - r;
            }
            y
        };
        let (e0, e1) = cells.edge(cell, across).unwrap();
        let plan = |d: Vec3| {
            let l = s.frame.local(d.normalize() * ground_r);
            Vec2::new(l.x, l.z)
        };
        let (a, b) = (plan(e0), plan(e1));
        let mid = (a + b) * 0.5;
        let out = mid.normalize();
        let along = (b - a).normalize();
        let drawn_top = height(mid, ground_r) + FLOOR_LIFT_M;
        // Feet put where the walker would stand: on a floor within reach,
        // else on the ground.
        let stand = |q: Vec2, feet: f32| {
            let (f, _) = s.stand_in(Vec3::new(q.x, feet, q.y), REACH);
            let ground = height(q, ground_r) + SKIN;
            f.map_or(ground, |f| (f + SKIN).max(ground))
        };
        let held = |q: Vec2, feet: f32| s.holds_in(Vec3::new(q.x, feet + HALF, q.y), HALF, RADIUS);
        // From the coping ground, in onto the top's middle, then back off.
        let from = mid + out * 1.4;
        let mut feet = height(from, ground_r) + SKIN;
        for k in 0..=40 {
            let q = from.lerp(mid + out * 0.25, k as f32 / 40.0);
            assert!(
                !held(q, feet),
                "wall {cell}-{across}: walked in at step {k}"
            );
            feet = stand(q, feet);
        }
        assert!(
            (feet - SKIN - drawn_top).abs() < 0.02,
            "wall {cell}-{across}: stands {} m off the drawn top",
            feet - SKIN - drawn_top
        );
        // Along the top, end to end.
        let half_len = (b - a).length() * 0.5 - 0.1;
        for k in -10..=10 {
            let q = mid + out * 0.25 + along * half_len * k as f32 / 10.0;
            let f = stand(q, feet);
            assert!(
                (f - feet).abs() < 0.03,
                "wall {cell}-{across}: along at {k}"
            );
            assert!(!held(q, f), "wall {cell}-{across}: held along at {k}");
        }
        // Back off onto the coping.
        for k in 0..=20 {
            let q = (mid + out * 0.25).lerp(from, k as f32 / 20.0);
            assert!(!held(q, feet), "wall {cell}-{across}: walked off at {k}");
            feet = stand(q, feet);
        }
        // From the basin's floor, the face is a wall.
        let foot = height(mid, floor_r) + SKIN;
        assert!(
            held(mid - out * 0.4, foot),
            "wall {cell}-{across}: its face"
        );
        assert!(
            held(mid - out * 0.2, drawn_top - 1.0),
            "wall {cell}-{across}: high on its face"
        );
        walls += 1;
    }
    assert!(walls > 0);
    // The gate's top is stood on and its face is a wall.
    let gate = pieces.iter().find(|q| part(q) == Part::Gate).unwrap();
    let Shape::Yard {
        cell,
        across,
        layer,
        ..
    } = gate.shape
    else {
        unreachable!()
    };
    let c = cut(&cells, cell, &[gate], &kits, &|_| 2.0, 300.0).unwrap();
    let s = &c.solids;
    let (e0, e1) = cells.edge(cell, across).unwrap();
    let mid_d = (e0.normalize() + e1.normalize()).normalize();
    let top_r =
        300.0 + crate::column::layer_altitude((layer + p.basin_layers + p.coping_layers) as usize);
    let m = s.frame.local(mid_d * top_r);
    let (f, _) = s.stand_in(m + Vec3::Y * 0.05, REACH);
    let f = f.expect("the gate's top is a floor");
    assert!(
        (f - m.y).abs() < 0.05,
        "the gate's top at {f}, drawn at {}",
        m.y
    );
    assert!(!s.holds_in(Vec3::new(m.x, f + SKIN + HALF, m.z), HALF, RADIUS));
    assert!(s.holds_in(Vec3::new(m.x, f - 1.5, m.z), HALF, RADIUS));
}

/// The dock's walls hold its water (design 11, found at `yard-cp`
/// 2026-12-05): every edge round the basin is a dock wall's or the gate's,
/// so with both closed no basin cell has a neighbour the water reaches
/// outside the basin, and the wall edges are the `DockWall` pieces' own.
#[test]
fn every_edge_round_the_basin_is_a_wall_or_the_gate() {
    let l = layout(&preset());
    let inside: BTreeSet<Hex> = l.basin.iter().copied().collect();
    let mut held: BTreeSet<(Hex, Hex)> = l.wall_edges().into_iter().collect();
    held.extend(l.gate_edges());
    for &c in &l.basin {
        for d in 0..6u8 {
            let n = step(c, d);
            if !inside.contains(&n) {
                assert!(held.contains(&(c, n)), "{c:?} -> {n:?} holds no water");
            }
        }
    }
    let walls: BTreeSet<(Hex, Hex)> = l.wall_edges().into_iter().collect();
    assert!(walls.is_disjoint(&l.gate_edges().into_iter().collect()));
    for turn in [0, 2, 5] {
        let (patch, pieces) = the_pieces(turn);
        let cells = plan_cells(&patch, &preset(), patch.keys[0], turn).unwrap();
        let laid = lay(&preset(), &cells).unwrap();
        let edges: BTreeSet<(u32, u32)> = laid.wall_edges().into_iter().collect();
        let built: BTreeSet<(u32, u32)> = pieces
            .iter()
            .filter_map(|p| match p.shape {
                Shape::Yard {
                    cell,
                    across,
                    part: Part::DockWall,
                    ..
                } => Some((cell, across)),
                _ => None,
            })
            .collect();
        assert_eq!(edges, built, "turn {turn}");
    }
}

/// The mouth's corners (design 23, the owner's "missing segment",
/// 2026-12-05): the gate edges the straight gate does not stand across
/// (behind its face) are two, one each side of the gate's row and mirror
/// images across it, and the rest of the gate's edges are on its face or
/// seaward of it. The gate's piece draws a dock wall's steps on the two.
#[test]
fn the_mouths_corners_are_the_two_gate_edges_behind_its_face() {
    let l = layout(&preset());
    let face = x_of(l.gate) + 3f32.sqrt() / 2.0;
    let corners: BTreeSet<(Hex, Hex)> = l.corner_edges().into_iter().collect();
    assert_eq!(corners.len(), 2, "{corners:?}");
    for (c, n) in l.gate_edges() {
        let x = (x_of(c) + x_of(n)) / 2.0;
        assert_eq!(x < face - 0.1, corners.contains(&(c, n)), "{c:?} -> {n:?}");
    }
    let z = middle(l.gate).1;
    let at = |flip: bool| -> BTreeSet<(i64, i64)> {
        corners
            .iter()
            .map(|&(c, n)| {
                let (x, q) = middle(c);
                let (xn, qn) = middle(n);
                let (q, qn) = if flip {
                    (2.0 * z - q, 2.0 * z - qn)
                } else {
                    (q, qn)
                };
                (
                    ((x + xn) * 50.0).round() as i64,
                    ((q + qn) * 50.0).round() as i64,
                )
            })
            .collect()
    };
    assert_eq!(at(true), at(false), "mirror images across the gate's row");
}

/// The gate's piece stands a dock wall on each of the mouth's corners
/// (design 23): cut alone, at three turns, its solids hold a walker out of
/// both corner edges halfway up the dock, where before only the coping's
/// ground was.
#[test]
fn the_gate_walls_the_mouths_corners() {
    use crate::building::cut::cut;
    use glam::Vec3;
    let kits = crate::building::tests::kits();
    let p = preset();
    for turn in [0, 2, 5] {
        let (patch, pieces) = the_pieces(turn);
        let cells = Cells::new(&patch);
        let laid = lay(&p, &plan_cells(&patch, &p, patch.keys[0], turn).unwrap()).unwrap();
        let gate = pieces.iter().find(|q| part(q) == Part::Gate).unwrap();
        let Shape::Yard { cell, layer, .. } = gate.shape else {
            unreachable!()
        };
        let c = cut(&cells, cell, &[gate], &kits, &|_| 2.0, 300.0).unwrap();
        let s = &c.solids;
        let mid_r = 300.0 + crate::column::layer_altitude((layer + p.basin_layers / 2) as usize);
        for (a, b) in laid.layout.corner_edges() {
            let (a, b) = (laid.key(a), laid.key(b));
            let (e0, e1) = cells.edge(a, b).unwrap();
            let d = (e0.normalize() + e1.normalize()).normalize();
            let m = s.frame.local(d * mid_r);
            assert!(
                s.holds_in(Vec3::new(m.x, m.y, m.z), 0.5, 0.2),
                "turn {turn}: corner {a}-{b} open"
            );
        }
    }
}
