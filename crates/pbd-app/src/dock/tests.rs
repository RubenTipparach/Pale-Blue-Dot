//! `vehicle-yards` task 10.2: the pump house's actions through the
//! durable path, the gate's edges closed and let open, the pump's cells
//! journaled under the yard's author, and the dock's state the same after
//! a reload.

use super::*;
use crate::builds::{Builds, PATCH_REACH_M, patch_round};
use crate::construction::{load, set_out};
use pbd_core::building::shipyard::ShipyardPlan;

#[test]
fn the_pump_house_works_the_dock_and_it_comes_back() {
    let root = std::env::temp_dir().join(format!("pbd-dock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Dock", 34).unwrap();
    let data = load();
    let preset = data.presets.yard("shipyard").unwrap().clone();
    let d = Vec3::new(-0.42, 0.55, 0.72).normalize();
    let origin = pbd_core::roads::nearest_key(d).unwrap();
    let patch = patch_round(
        pbd_core::cell_key::key_direction(origin).unwrap(),
        PATCH_REACH_M,
    );
    let laid = shipyard::lay(
        &preset,
        &shipyard::plan_cells(&patch, &preset, origin, 0).unwrap(),
    )
    .unwrap();
    let sea = 200;
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea,
        ground: laid.footprint().into_iter().map(|c| (c, sea + 1)).collect(),
    };
    let body = shipyard::site_body(&preset, plan, origin, 0);
    let mut save = WorldSave::open(root.clone(), slot.clone());
    let id = set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let mut builds = Builds::default();
    builds.follow_save(&save);
    // What is in the world: the save's edits, air where none.
    let material = |save: &WorldSave| {
        let edits = save.edits.clone();
        move |c: u32, l: u16| {
            Some(
                edits
                    .for_cell(c)
                    .iter()
                    .find(|&&(el, _)| el == l)
                    .map_or(Material::Air, |&(_, m)| m),
            )
        }
    };
    let yard = Yard::of(&sites, &data.presets, id).expect("a shipyard");
    assert_eq!(yard.basin().len(), 50 * 7);
    // Not finished: the pump house does nothing.
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::Flood, &m)
        },
        Err(Refused::Unfinished)
    );
    assert_eq!(
        Refused::Unfinished.text().to_string(),
        "Finish the yard first"
    );
    let (closed, _) = gates(&save, &sites, &data.presets, &builds.pieces);
    assert!(closed.is_empty(), "no gate yet, no wall");
    // Every piece built.
    let all: Vec<Piece> = yard.pieces().cloned().collect();
    assert!(builds.place(&mut save, all));
    assert!(yard.working(&builds.pieces));
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Dry);
    // The shut gate and the dock's walls, which hold its water whatever the
    // gate does (design 11, "The dock's walls hold its water").
    let walls = yard.laid.wall_edges().len();
    assert!(walls > 0);
    let edges = yard.laid.gate_edges().len() + walls;
    let (closed, open) = gates(&save, &sites, &data.presets, &builds.pieces);
    assert_eq!(
        (closed.len(), open.len()),
        (edges, 0),
        "the shut gate holds"
    );
    // Open is refused dry; Flood lets the sea through the sluices.
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::OpenGate, &m)
        },
        Err(Refused::FloodFirst)
    );
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::Flood, &m)
        },
        Ok(Works::Flood)
    );
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Flooding);
    let (closed, open) = gates(&save, &sites, &data.presets, &builds.pieces);
    assert_eq!(
        (closed.len(), open.len()),
        (edges, 0),
        "the sluices are metered: the gate holds the rule's flow (design 16)"
    );
    // The sluices: five cells a second, the floor first, the yard's.
    let mut carry = 0.0;
    let m = material(&save);
    let first = work_water(
        &mut save,
        &yard,
        Works::Flood,
        PumpDrive::default(),
        1.0,
        &mut carry,
        &m,
    );
    assert_eq!(first.len(), 5);
    let floor = preset.floor(sea);
    assert!(
        first
            .iter()
            .all(|e| e.layer == floor && e.material == Material::Water)
    );
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Flooding);
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::OpenGate, &m)
        },
        Err(Refused::FloodFirst),
        "part full: the gate stays shut"
    );
    // Seventy seconds of frames fill the 350 cells.
    for _ in 0..70 * 10 {
        let m = material(&save);
        work_water(
            &mut save,
            &yard,
            Works::Flood,
            PumpDrive::default(),
            0.1,
            &mut carry,
            &m,
        );
    }
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Flooded);
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::OpenGate, &m)
        },
        Ok(Works::Open)
    );
    assert_eq!(state_of(&yard, &save, &material(&save)), State::GateOpen);
    let (closed, open) = gates(&save, &sites, &data.presets, &builds.pieces);
    assert_eq!(closed.len(), walls, "the gate open, the walls still hold");
    assert!(!open.is_empty());
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::Drain, &m)
        },
        Err(Refused::ShutFirst)
    );
    // The gate open to the sea: a stroke would only refill.
    assert_eq!(
        {
            let m = material(&save);
            hand_stroke(&mut save, &yard, &builds.pieces, &m)
        },
        Err(Refused::ShutFirst)
    );
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::ShutGate, &m)
        },
        Ok(Works::Shut)
    );
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Flooded);
    assert_eq!(
        {
            let m = material(&save);
            act(&mut save, &yard, &builds.pieces, Action::Drain, &m)
        },
        Ok(Works::Drain)
    );
    // Nothing at the pump: nothing drains, and the panel says why.
    let mut carry = 0.0;
    let rates = preset.pump_rates();
    let m = material(&save);
    assert!(
        work_water(
            &mut save,
            &yard,
            Works::Drain,
            PumpDrive::default(),
            5.0,
            &mut carry,
            &m
        )
        .is_empty()
    );
    assert!(dock::needs_work(
        Works::Drain,
        yard.water(&material(&save)),
        rates,
        PumpDrive::default()
    ));
    // A hand at the pump (design 17; the owner: "each lever pull should
    // drain a layer"): the pull is allowed, and one pull lifts the whole
    // top layer, its 50 cells; the gauge falls a layer a pull.
    assert_eq!(
        {
            let m = material(&save);
            hand_stroke(&mut save, &yard, &builds.pieces, &m)
        },
        Ok(())
    );
    let hand = PumpDrive {
        hand: true,
        strokes: 1,
        share: 0.0,
    };
    assert!(!dock::needs_work(
        Works::Drain,
        yard.water(&material(&save)),
        rates,
        hand
    ));
    assert_eq!(wet_layers(&yard, &material(&save)), 7);
    let m = material(&save);
    let taken = work_water(&mut save, &yard, Works::Drain, hand, 0.0, &mut carry, &m);
    assert_eq!(taken.len(), 50);
    assert!(
        taken
            .iter()
            .all(|e| e.layer == sea - 1 && e.material == Material::Air)
    );
    assert_eq!(wet_layers(&yard, &material(&save)), 6);
    // The next pull, the next layer down.
    let m = material(&save);
    let taken = work_water(&mut save, &yard, Works::Drain, hand, 0.0, &mut carry, &m);
    assert_eq!(taken.len(), 50);
    assert!(taken.iter().all(|e| e.layer == sea - 2));
    assert_eq!(wet_layers(&yard, &material(&save)), 5); // A mill's share through the interface (design 16): its whole share,
    // four a second; the shafts will set it.
    let mut drives = DockDrives::default();
    drives.set_share(id, 1.0);
    let m = material(&save);
    let n = work_water(
        &mut save,
        &yard,
        Works::Drain,
        drives.drive(id),
        0.25,
        &mut carry,
        &m,
    )
    .len();
    assert_eq!(n, 1, "a quarter second at four a second");
    drives.set_share(id, 0.0);
    assert_eq!(drives.drive(id), PumpDrive::default());
    let water = yard.water(&material(&save));
    assert_eq!((water.wet, water.cells), (350 - 101, 350));
    assert_eq!(state_of(&yard, &save, &material(&save)), State::Draining);
    save.drain();
    drop(save);
    // The pump's edits are the yard's, in the journal.
    let token = yard_author(id).token();
    let journaled = std::fs::read_dir(root.join(&slot.id))
        .unwrap()
        .flatten()
        .any(|f| std::fs::read_to_string(f.path()).is_ok_and(|t| t.contains(&token)));
    assert!(journaled, "{token} in the journal");
    // A restart: the same works, the same water, the same state.
    let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
    let mut sites = Sites::default();
    sites.follow(&reopened);
    let mut builds = Builds::default();
    builds.follow_save(&reopened);
    let yard = Yard::of(&sites, &data.presets, id).unwrap();
    assert_eq!(dock_of(&reopened, id).works, Works::Drain);
    assert_eq!(yard.water(&material(&reopened)).wet, 249);
    assert!(yard.working(&builds.pieces));
    assert_eq!(
        state_of(&yard, &reopened, &material(&reopened)),
        State::Draining
    );
    let (closed, _) = gates(&reopened, &sites, &data.presets, &builds.pieces);
    assert_eq!(closed.len(), edges, "draining, the gate holds");
    let _ = std::fs::remove_dir_all(&root);
}

/// The coordinator's two placement fixes (2026-12-03, from the Yards
/// mockup): the gantry runs square across the dock wherever it stands, its
/// feet paired by their place along the dock; and each coping lamp stands a
/// metre off its rail, away from the basin.
#[test]
fn the_gantry_runs_square_and_the_lamps_stand_off_the_rail() {
    use pbd_core::building::gantry::{Place, Travel};
    let root = std::env::temp_dir().join(format!("pbd-dock-square-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Square", 35).unwrap();
    let data = load();
    let preset = data.presets.yard("shipyard").unwrap().clone();
    let d = Vec3::new(0.3, -0.61, 0.73).normalize();
    let origin = pbd_core::roads::nearest_key(d).unwrap();
    let patch = patch_round(
        pbd_core::cell_key::key_direction(origin).unwrap(),
        PATCH_REACH_M,
    );
    let laid = shipyard::lay(
        &preset,
        &shipyard::plan_cells(&patch, &preset, origin, 2).unwrap(),
    )
    .unwrap();
    let sea = 200;
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea,
        ground: laid.footprint().into_iter().map(|c| (c, sea + 1)).collect(),
    };
    let body = shipyard::site_body(&preset, plan, origin, 2);
    let mut save = WorldSave::open(root.clone(), slot);
    let id = set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let yard = Yard::of(&sites, &data.presets, id).expect("a shipyard");
    let top = preset.top(sea);
    // Along the dock: the far row's first rail to its last.
    let far_r = yard.laid.layout.far_row();
    let far: Vec<_> = yard
        .laid
        .layout
        .rails()
        .into_iter()
        .find(|r| r[0].1 == far_r)
        .unwrap();
    let a = yard.foot(far[0], top).unwrap().1;
    let b = yard.foot(*far.last().unwrap(), top).unwrap().1;
    let along = (b - a).normalize();
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    for k in 0..=8 {
        let place = Place {
            along_m: travel.along_m * k as f32 / 8.0,
            across_m: 0.0,
            hook_m: 0.0,
        };
        let (f, n) = yard.gantry_feet(place).unwrap();
        let skew = (f - n).normalize().dot(along).abs().asin().to_degrees();
        assert!(
            skew < 1.0,
            "the crane stands {skew} degrees skewed at {k}/8"
        );
    }
    let basin: Vec<Vec3> = yard
        .laid
        .layout
        .basin
        .iter()
        .map(|&c| yard.foot(c, top).unwrap().1)
        .collect();
    let middle = basin.iter().copied().sum::<Vec3>() / basin.len() as f32;
    let spots = yard.lamp_spots();
    assert_eq!(spots.len(), yard.lamps().len());
    for (cell, at, up) in spots {
        let rail = crate::dock::cell_foot(cell, top).unwrap().1;
        let off = at - rail;
        let off = (off - up * off.dot(up)).length();
        assert!((off - 1.0).abs() < 0.05, "a lamp {off} m off its rail");
        assert!(
            at.distance(middle) > rail.distance(middle),
            "a lamp stands toward the basin"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The gantry stands square wherever it travels (`vehicle-yards` design
/// 11, "square"): at every place, on yards set out in several spots and
/// turns, its two feet are the same distance along the dock's axis within
/// a centimetre, and its beam is perpendicular to that axis.
#[test]
fn the_gantry_feet_stand_level_along_the_dock_axis() {
    use pbd_core::building::gantry::{Place, Travel};
    let data = load();
    let preset = data.presets.yard("shipyard").unwrap().clone();
    let spots = [
        (Vec3::new(0.3, -0.61, 0.73), 2u8),
        (Vec3::new(0.3, -0.61, 0.73), 0),
        (Vec3::new(0.69, 0.05, 0.72), 1),
        (Vec3::new(-0.2, 0.9, 0.38), 4),
        (Vec3::new(0.55, 0.55, -0.6), 5),
    ];
    for (i, (d, turn)) in spots.into_iter().enumerate() {
        let root = std::env::temp_dir().join(format!("pbd-dock-level-{}-{i}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Level", 35).unwrap();
        let origin = pbd_core::roads::nearest_key(d.normalize()).unwrap();
        let patch = patch_round(
            pbd_core::cell_key::key_direction(origin).unwrap(),
            PATCH_REACH_M,
        );
        let Some(cells) = shipyard::plan_cells(&patch, &preset, origin, turn) else {
            continue;
        };
        let laid = shipyard::lay(&preset, &cells).unwrap();
        let sea = 200;
        let plan = ShipyardPlan {
            preset: "shipyard".into(),
            sea,
            ground: laid.footprint().into_iter().map(|c| (c, sea + 1)).collect(),
        };
        let body = shipyard::site_body(&preset, plan, origin, turn);
        let mut save = WorldSave::open(root.clone(), slot);
        let id = set_out(&mut save, &body).unwrap();
        let mut sites = Sites::default();
        sites.follow(&save);
        let yard = Yard::of(&sites, &data.presets, id).expect("a shipyard");
        let (o, axis) = yard.dock_axis().expect("an axis");
        let travel = Travel::of(&yard.laid.layout, yard.preset);
        // Every travel place, the rail ends, and places read back from a
        // record (an old one without the hook, and one past each end).
        let mut places: Vec<Place> = (0..=10)
            .map(|k| Place {
                along_m: travel.along_m * k as f32 / 10.0,
                across_m: 0.0,
                hook_m: 0.0,
            })
            .collect();
        for cm in [
            [-500, 0],
            [123, 40],
            [(travel.along_m * 100.0) as i32 + 900, 0],
        ] {
            places.push(Place::from_cm(cm, None, travel));
        }
        for (k, place) in places.into_iter().enumerate() {
            let (f, n) = yard.gantry_feet(place).unwrap();
            let (sf, sn) = ((f - o).dot(axis), (n - o).dot(axis));
            assert!(
                (sf - sn).abs() < 0.01,
                "yard {i} at place {k}: the feet stand {} m apart along the dock",
                sf - sn
            );
            let cos = (f - n).normalize().dot(axis).abs();
            assert!(
                cos < 1e-3,
                "yard {i} at place {k}: the beam is {cos} off square"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
