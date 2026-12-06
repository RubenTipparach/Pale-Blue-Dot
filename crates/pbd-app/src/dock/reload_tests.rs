//! `vehicle-yards` design 22: a drained dock stays drained across a reload.
//! The dock's walls and shut gate are read from the reopened save alone,
//! so they are in place before the planet's first build floods it.

use super::*;
use crate::builds::{Builds, PATCH_REACH_M, patch_round};
use crate::construction::{load, set_out};
use pbd_core::building::shipyard::ShipyardPlan;

#[test]
fn a_reloaded_dock_has_its_walls_before_the_planet_is_built() {
    let root = std::env::temp_dir().join(format!("pbd-dock-reload-{}", std::process::id()));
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
    let (before, basin) = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let id = set_out(&mut save, &body).unwrap();
        let mut sites = Sites::default();
        sites.follow(&save);
        let mut builds = Builds::default();
        builds.follow_save(&save);
        let yard = Yard::of(&sites, &data.presets, id).expect("a shipyard");
        let all: Vec<Piece> = yard.pieces().cloned().collect();
        assert!(builds.place(&mut save, all));
        // Flooded by the sluices, shut, then pumped dry by the lever.
        let m = material(&save);
        act(&mut save, &yard, &builds.pieces, Action::Flood, &m).unwrap();
        let mut carry = 0.0;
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
        let m = material(&save);
        act(&mut save, &yard, &builds.pieces, Action::Drain, &m).unwrap();
        let hand = PumpDrive {
            hand: true,
            strokes: 1,
            share: 0.0,
        };
        for _ in 0..7 {
            let m = material(&save);
            assert_eq!(
                work_water(&mut save, &yard, Works::Drain, hand, 0.0, &mut carry, &m).len(),
                50
            );
        }
        let (closed, _) = gates(&save, &sites, &data.presets, &builds.pieces);
        assert_eq!(
            closed.len(),
            yard.laid.wall_edges().len() + yard.laid.gate_edges().len()
        );
        (closed, yard.basin())
        // The app is dropped: the save closes here.
    };
    // Reopened from the same folder, with no system run yet: what the
    // loading thread primes before it builds the planet.
    let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
    let m = material(&reopened);
    assert!(
        basin.iter().all(|&(c, l)| m(c, l) == Some(Material::Air)),
        "the pump's cells came back"
    );
    let (primed, lamps) = closed_of(&reopened);
    assert_eq!(
        primed, before,
        "every wall and the shut gate, before any tick"
    );
    assert!(!lamps.is_empty(), "the finished yard's lamps too");
    let _ = std::fs::remove_dir_all(&root);
}
