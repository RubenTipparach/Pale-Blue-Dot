//! `vehicle-yards` design 13, tasks 13.1 to 13.4: each hangar preset charts
//! on a field with the Yards tab's stages and counts, its stages are built
//! in order, it is set out only on dry, level-enough ground, and its walls,
//! roof and props are cut where it stands.

use super::*;
use crate::building::Cells;
use crate::building::plan::flat_patch;
use crate::building::presets::Presets;
use crate::building::yard::{self, Refused as Held, Stage, may_build, stage, stage_count};
use std::collections::BTreeMap;

const FLOOR: u16 = 201;

fn preset(id: &str) -> YardPreset {
    Presets::shipped().yard(id).unwrap().clone()
}

/// A hangar laid on a flat patch: its spec, plan, laid cells and pieces.
fn laid_out(id: &str) -> (crate::settlement::chart::Patch, YardPreset, HangarPlan) {
    let patch = flat_patch(20);
    let p = preset(id);
    let plan = HangarPlan {
        preset: id.into(),
        floor: FLOOR,
    };
    (patch, p, plan)
}

fn part(p: &Piece) -> Part {
    match p.shape {
        Shape::Yard { part, .. } => part,
        _ => panic!("a yard piece"),
    }
}

fn count(pieces: &[Piece], want: Part) -> usize {
    pieces.iter().filter(|p| part(p) == want).count()
}

#[test]
fn each_hangar_charts_on_a_field_with_the_tabs_stages_and_counts() {
    // (id, walls, roof, doors bench and mast, lamps)
    for (id, walls, roof, fittings, lamps) in
        [("hangar", 15, 15, 7, 5), ("airship_hangar", 23, 18, 8, 6)]
    {
        let (patch, p, plan) = laid_out(id);
        let spec = p.hangar.as_ref().expect("a hangar's numbers");
        spec.validate(id).unwrap();
        let cells = plan_cells(&patch, spec, patch.keys[0], 0).expect("it charts");
        let laid = lay(spec, &cells).unwrap();
        let pieces = pieces(spec, &plan, &laid);
        let l = layout(spec);
        assert_eq!(
            count(&pieces, Part::HangarFloor),
            l.footprint().len(),
            "{id}"
        );
        let walls_now = count(&pieces, Part::HangarWall) + count(&pieces, Part::HangarHeader);
        assert_eq!(walls_now, walls, "{id} walls");
        let roof_now = count(&pieces, Part::RoofRib)
            + count(&pieces, Part::RoofSheet)
            + count(&pieces, Part::Gable);
        assert_eq!(roof_now, roof, "{id} roof");
        let fit = count(&pieces, Part::HangarDoor)
            + count(&pieces, Part::HangarBench)
            + count(&pieces, Part::MooringMast);
        assert_eq!(fit, fittings, "{id} doors, bench and mast");
        assert_eq!(count(&pieces, Part::HangarLamp), lamps, "{id} lamps");
        // Every piece its own.
        let ids: BTreeSet<u64> = pieces.iter().map(|p| p.id()).collect();
        assert_eq!(ids.len(), pieces.len(), "{id}: a piece named twice");
        // Their stages in the tab's order.
        let stages: Vec<Stage> = pieces.iter().map(|p| part(p).stage()).collect();
        assert!(
            stages.windows(2).all(|w| w[0] <= w[1]),
            "{id} in stage order"
        );
        assert_eq!(stages[0], Stage::Floor);
        assert_eq!(*stages.last().unwrap(), Stage::Lamps);
    }
    // The airship hangar is the taller and longer.
    let (h, a) = (preset("hangar"), preset("airship_hangar"));
    let (h, a) = (h.hangar.unwrap(), a.hangar.unwrap());
    assert!(a.wall_m > h.wall_m && a.roof_rise_m > h.roof_rise_m);
    assert!(a.bay.1 - a.bay.0 > h.bay.1 - h.bay.0);
    assert!(a.mast.is_some() && h.mast.is_none());
}

#[test]
fn a_hangar_is_built_stage_by_stage() {
    let (patch, p, plan) = laid_out("hangar");
    let spec = p.hangar.as_ref().unwrap();
    let cells = plan_cells(&patch, spec, patch.keys[0], 0).unwrap();
    let laid = lay(spec, &cells).unwrap();
    let pieces = pieces(spec, &plan, &laid);
    let mut built: BTreeMap<u64, Piece> = BTreeMap::new();
    let first = |s: Stage| pieces.iter().find(|q| part(q).stage() == s).unwrap();
    // Each stage refused until the one before is done, with its reason.
    for (now, later, why) in [
        (Stage::Floor, Stage::Walls, Held::HangarFloor),
        (Stage::Walls, Stage::Roof, Held::HangarWalls),
        (Stage::Roof, Stage::Fittings, Held::HangarRoof),
        (Stage::Fittings, Stage::Lamps, Held::HangarFittings),
    ] {
        assert_eq!(stage(&pieces, &built), now);
        assert_eq!(may_build(&pieces, &built, first(later)), Err(why));
        assert_eq!(may_build(&pieces, &built, first(now)), Ok(()));
        for q in pieces.iter().filter(|q| part(q).stage() == now) {
            built.insert(q.id(), q.clone());
        }
        let (b, t) = stage_count(&pieces, &built, now);
        assert_eq!(b, t);
    }
    for q in pieces.iter().filter(|q| part(q).stage() == Stage::Lamps) {
        built.insert(q.id(), q.clone());
    }
    assert_eq!(stage(&pieces, &built), Stage::Done);
    assert!(why_keys_have_words());
}

fn why_keys_have_words() -> bool {
    let english = crate::locale::Locale::english();
    [
        Held::HangarFloor,
        Held::HangarWalls,
        Held::HangarRoof,
        Held::HangarFittings,
    ]
    .iter()
    .all(|r| english.get(r.key()).is_some())
        && [Refused::Wet, Refused::Uneven]
            .iter()
            .all(|r| english.get(r.key()).is_some())
        && [
            Stage::Floor,
            Stage::Walls,
            Stage::Roof,
            Stage::Fittings,
            Stage::Lamps,
        ]
        .iter()
        .all(|s| english.get(s.key()).is_some())
}

#[test]
fn a_hangar_is_set_out_on_dry_level_ground_only() {
    for id in ["hangar", "airship_hangar"] {
        let spec = preset(id).hangar.unwrap();
        let l = layout(&spec);
        let field = |_: Hex| Some((FLOOR, false));
        assert_eq!(site(&spec, &field), Ok(FLOOR), "{id}");
        // A step of a layer is level enough; two are not.
        let corner = l.bay[0];
        let step1 = move |c: Hex| Some((FLOOR + u16::from(c == corner), false));
        assert_eq!(site(&spec, &step1), Ok(FLOOR));
        let step2 = move |c: Hex| Some((FLOOR + 2 * u16::from(c == corner), false));
        assert_eq!(site(&spec, &step2), Err(Refused::Uneven));
        let pond = l.apron[0];
        let wet = move |c: Hex| Some((FLOOR, c == pond));
        assert_eq!(site(&spec, &wet), Err(Refused::Wet));
        let off = move |c: Hex| (c != pond).then_some((FLOOR, false));
        assert_eq!(site(&spec, &off), Err(Refused::Wet));
    }
}

#[test]
fn a_finished_hangar_cuts_its_walls_roof_and_props() {
    for (id, masts) in [("hangar", 0), ("airship_hangar", 1)] {
        let (patch, p, plan) = laid_out(id);
        let spec = p.hangar.as_ref().unwrap();
        let cells = plan_cells(&patch, spec, patch.keys[0], 0).unwrap();
        let laid = lay(spec, &cells).unwrap();
        let c = Cells::new(&patch);
        let radius = 300.0;
        let bay = BayFrame::of(spec, &laid, &|k| c.cell(k).map(|d| d.direction), radius).unwrap();
        let f = bay.frame;
        assert!(
            f.x.dot(f.y).abs() < 1e-4 && f.x.dot(f.z).abs() < 1e-4 && f.y.dot(f.z).abs() < 1e-4
        );
        let cut = structure(
            spec,
            &plan,
            &laid,
            &bay,
            &|k| c.cell(k).map(|d| d.corners.clone()),
            &|_| true,
            &|_| 2.0,
        );
        for t in ["flag", "fieldstone", "boards", "timber", "iron"] {
            assert!(
                cut.meshes.get(t).is_some_and(|m| !m.positions.is_empty()),
                "{id}: {t}"
            );
        }
        let models = |m: &str| cut.props.iter().filter(|p| p.model == m).count();
        assert_eq!(models(HANGAR_DOOR) + models(AIRSHIP_DOOR), 6, "{id}");
        assert_eq!(models(HANGAR_LAMP), 5 + masts, "{id}");
        assert_eq!(models(HANGAR_BENCH), 1, "{id}");
        assert_eq!(models(MOORING_MAST), masts, "{id}");
        assert_eq!(cut.lamps.len(), 5 + masts, "{id}");
        assert_eq!(
            cut.solids.solids.len(),
            count(&pieces(spec, &plan, &laid), Part::HangarWall)
        );
        // The roof stands over the bay: every iron point within its width
        // (and the eaves) and under the walls plus the rise.
        let l = &laid.layout;
        let half = (l.x1 - l.x0) * cell_radius_m() * 0.5;
        let cx = bay.local(Vec2::new(l.centre_x(), l.z1), 0.0).x;
        for v in &cut.meshes["iron"].positions {
            let q = f.local(Vec3::from(*v));
            assert!(
                (q.x - cx).abs() <= half + 0.5,
                "{id}: iron {q} out past the walls"
            );
            assert!(
                q.y <= spec.wall_m + spec.roof_rise_m + 0.2,
                "{id}: iron {q} over the roof"
            );
        }
        // The walker stands on its floor at the doors.
        let (floor, _) = cut.solids.stand_in(Vec3::new(cx, 0.5, -1.0), 1.0);
        assert!(
            floor.is_some_and(|y| (y - 0.04).abs() < 1e-3),
            "{id}: {floor:?}"
        );
        // Nothing built, nothing cut.
        let none = structure(spec, &plan, &laid, &bay, &|_| None, &|_| false, &|_| 2.0);
        assert!(none.meshes.is_empty() && none.props.is_empty());
    }
    let _ = yard::YardKind::Hangar;
}
