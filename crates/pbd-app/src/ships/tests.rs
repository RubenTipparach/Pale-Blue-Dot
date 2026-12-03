//! `vehicle-yards` 11.1 and 11.2 in the app: a preset laid down at a
//! finished yard takes its blocks from the pack, writes its record, sits on
//! the keel blocks and is there after a reload; a failing design and a
//! short pack are refused with their reasons.

use super::*;
use crate::builds::{Builds, PATCH_REACH_M, patch_round};
use crate::construction::{load, set_out};
use crate::dock::state_of;
use pbd_core::building::dock::State;
use pbd_core::building::shipyard::{self, ShipyardPlan};
use pbd_core::terrain::Material;
use pbd_core::vehicle::hex_ship::Block;

/// A finished shipyard in a fresh save on disk: the save, the root, the
/// sites and the builds.
type Finished = (
    WorldSave,
    std::path::PathBuf,
    crate::saves::Slot,
    Sites,
    Builds,
    u64,
);

fn finished_yard(name: &str) -> Finished {
    let root = std::env::temp_dir().join(format!("pbd-ships-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Ships", 36).unwrap();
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
    let all: Vec<Piece> = {
        let yard = Yard::of(&sites, &data.presets, id).unwrap();
        yard.pieces().cloned().collect()
    };
    assert!(builds.place(&mut save, all));
    (save, root, slot, sites, builds, id)
}

/// A pack holding `bill`, each block `short` fewer where it is `less`.
fn pack(bill: &BTreeMap<Block, u32>, less: Option<Block>) -> Slots {
    let mut s = Slots::default();
    for (&b, &n) in bill {
        let n = n - u32::from(less == Some(b));
        assert_eq!(s.give(Item::Good(b.good()), n as u16), 0, "room for {b:?}");
    }
    s
}

#[test]
fn a_preset_is_laid_down_on_the_blocks_and_comes_back() {
    let (mut save, root, slot, sites, builds, id) = finished_yard("lay");
    let data = load();
    let yard = Yard::of(&sites, &data.presets, id).unwrap();
    assert!(yard.working(&builds.pieces));
    let material = |_: u32, _: u16| Some(Material::Air);
    assert_eq!(state_of(&yard, &save, &material), State::Dry);
    let mut ships = Ships::default();
    let design = ships.config.preset("sloop").unwrap();
    let bill = lay::bill(&design);
    let carried = pack(&bill, None);
    let laid = lay_down(
        &mut save,
        &mut ships,
        &[],
        &yard,
        &builds.pieces,
        true,
        &design,
        &carried,
    )
    .expect("laid down");
    // Every block taken, nothing else.
    for b in bill.keys() {
        assert_eq!(laid.carried.count(Item::Good(b.good())), 0, "{b:?}");
    }
    // On the keel blocks: its keel's foot on their tops, upright.
    let (_, pose) = laid.record.open(&ships.config).unwrap();
    let tops = keel_tops(&yard);
    let (lo, _) = design.layers().unwrap();
    let keel = pose.position.length() + f64::from(lo);
    let top = tops.iter().map(|k| k.radius).sum::<f64>() / tops.len() as f64;
    assert!(
        (keel - top).abs() < 0.1,
        "the keel at {keel}, the blocks' tops at {top}"
    );
    let up = pose.position.normalize();
    let tilt = (pose.orientation * DVec3::Y).angle_between(up).to_degrees();
    assert!(tilt < 1.0, "laid down {tilt} degrees off upright");
    // A second ship on the same blocks is refused.
    let again = lay_down(
        &mut save,
        &mut ships,
        std::slice::from_ref(&laid.record),
        &yard,
        &builds.pieces,
        true,
        &design,
        &carried,
    );
    assert_eq!(again.unwrap_err(), Refused::Occupied);
    // Written through the durable path: the ships file after a reload.
    save.drain();
    let back = WorldSave::open(root.clone(), slot);
    let file = back.ships.clone().expect("a ships file");
    assert_eq!(file.ships.len(), 1);
    assert_eq!(file.ships[0].id, laid.id);
    let (opened, _) = file.ships[0].open(&ships.config).unwrap();
    assert_eq!(opened, design);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failing_design_a_short_pack_and_a_wet_dock_are_refused() {
    let (mut save, root, _, sites, builds, id) = finished_yard("refuse");
    let data = load();
    let yard = Yard::of(&sites, &data.presets, id).unwrap();
    let mut ships = Ships::default();
    let design = ships.config.preset("sloop").unwrap();
    let bill = lay::bill(&design);
    let lay = |save: &mut WorldSave, ships: &mut Ships, dry, d: &ShipDesign, carried: &Slots| {
        lay_down(save, ships, &[], &yard, &builds.pieces, dry, d, carried)
    };
    let short = lay(
        &mut save,
        &mut ships,
        true,
        &design,
        &pack(&bill, Some(Block::Hull)),
    );
    assert!(
        matches!(
            short,
            Err(Refused::Short {
                block: Block::Hull,
                ..
            })
        ),
        "{short:?}"
    );
    assert_eq!(
        short.unwrap_err().text().to_string(),
        "Needs 1 more hull block"
    );
    let mut helmless = design.clone();
    helmless.cells.retain(|_, b| *b != Block::Helm);
    let fails = lay(&mut save, &mut ships, true, &helmless, &pack(&bill, None));
    assert!(matches!(fails, Err(Refused::Fails(_))), "{fails:?}");
    let wet = lay(&mut save, &mut ships, false, &design, &pack(&bill, None));
    assert_eq!(wet.unwrap_err(), Refused::NotDry);
    assert!(save.ships.is_none(), "nothing written");
    let _ = std::fs::remove_dir_all(&root);
}

/// `vehicle-yards` 11.4: at the helm, W and S step the telegraph a press
/// at a time, and A and D put the rudder over while held, A to port.
#[test]
fn the_helms_keys_step_the_telegraph_and_hold_the_rudder() {
    let config = ShipConfig::shipped().unwrap();
    let mut keys = ButtonInput::<KeyCode>::default();
    let mut helm = Helm::default();
    keys.press(KeyCode::KeyW);
    helm_orders(&mut helm, &config, &keys);
    assert_eq!(helm.telegraph, config.helm.telegraph_step);
    // Held, not pressed again: no further step.
    keys.clear();
    helm_orders(&mut helm, &config, &keys);
    assert_eq!(helm.telegraph, config.helm.telegraph_step);
    keys.press(KeyCode::KeyA);
    helm_orders(&mut helm, &config, &keys);
    assert_eq!(helm.rudder, 1.0);
    keys.release(KeyCode::KeyA);
    keys.press(KeyCode::KeyD);
    helm_orders(&mut helm, &config, &keys);
    assert_eq!(helm.rudder, -1.0);
    keys.release(KeyCode::KeyD);
    keys.clear();
    for _ in 0..4 {
        keys.press(KeyCode::KeyS);
        helm_orders(&mut helm, &config, &keys);
        keys.release(KeyCode::KeyS);
        keys.clear();
    }
    assert_eq!(helm.telegraph, -config.helm.astern);
    assert_eq!(helm.rudder, 0.0);
}
