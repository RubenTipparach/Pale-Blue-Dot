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

/// `vehicle-yards` 14.2: a laid ship broken cell by cell keeps each break
/// in its record through a reload, and its last cell takes it away.
#[test]
fn a_ship_broken_block_by_block_is_saved_and_gone_with_its_last_cell() {
    let root = std::env::temp_dir().join(format!("pbd-ships-break-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Break", 36).unwrap();
    let mut world = World::new();
    world.insert_resource(WorldSave::open(root.clone(), slot.clone()));
    world.insert_resource(crate::hotbar::Hotbar::default());
    world.init_resource::<Ships>();
    world.init_resource::<ShipDecks>();
    world.init_resource::<AtHelm>();
    let config = world.resource::<Ships>().config.clone();
    let mut design = ShipDesign::default();
    let cells = [
        ShipCell::new(0, 0, 0),
        ShipCell::new(1, 0, 0),
        ShipCell::new(0, 0, 1),
    ];
    design.cells.insert(cells[0], Block::Keel);
    design.cells.insert(cells[1], Block::Hull);
    design.cells.insert(cells[2], Block::Deck);
    let pose = ShipPose {
        position: DVec3::new(0.0, 0.0, 6.4e6),
        orientation: pbd_core::DQuat::IDENTITY,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };
    let ship = world.spawn(HexShip::new(7, &config, design, pose)).id();
    world.resource_mut::<Ships>().spawned = true;
    world.resource_mut::<AtHelm>().0 = Some(ship);
    let out = apply_break(&mut world, ship, cells[1], &Author::Player(0)).unwrap();
    assert!(!out.gone);
    assert_eq!(
        apply_break(&mut world, ship, cells[1], &Author::Player(0)),
        Err(NotBroken::Gone),
        "a cell broken once is gone"
    );
    assert_eq!(
        world
            .resource::<crate::hotbar::Hotbar>()
            .0
            .count(Item::Good(Block::Hull.good())),
        1
    );
    // Through the durable path: after a reload, the ship without the cell
    // and the break with its author.
    world.resource_mut::<WorldSave>().drain();
    let back = WorldSave::open(root.clone(), slot.clone());
    let file = back.ships.clone().expect("a ships file");
    assert_eq!(file.ships.len(), 1);
    let (opened, _) = file.ships[0].open(&config).unwrap();
    assert_eq!(opened.cells.len(), 2);
    assert!(opened.at(cells[1]).is_none());
    assert_eq!(file.ships[0].edits[0].by, "@p");
    // The last two: the ship and its record are gone, the helm let go.
    apply_break(&mut world, ship, cells[2], &Author::Player(0)).unwrap();
    let last = apply_break(&mut world, ship, cells[0], &Author::Player(0)).unwrap();
    assert!(last.gone);
    assert!(world.get_entity(ship).is_err());
    assert_eq!(world.resource::<AtHelm>().0, None);
    world.resource_mut::<WorldSave>().drain();
    let back = WorldSave::open(root.clone(), slot);
    assert!(back.ships.clone().expect("a ships file").ships.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// A pack with no room keeps the block in the ship.
#[test]
fn a_full_pack_leaves_the_block_in_the_ship() {
    let mut world = World::new();
    world.insert_resource(WorldSave::memory_only());
    let mut full = crate::hotbar::Hotbar::default();
    while full.0.give(Item::Good(pbd_core::goods::Good::PLANKS), 99) == 0 {}
    world.insert_resource(full);
    world.init_resource::<Ships>();
    let config = world.resource::<Ships>().config.clone();
    let design = config.preset("launch").unwrap();
    let cell = *design.cells.keys().next().unwrap();
    let pose = ShipPose {
        position: DVec3::new(0.0, 0.0, 6.4e6),
        orientation: pbd_core::DQuat::IDENTITY,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };
    let ship = world.spawn(HexShip::new(1, &config, design, pose)).id();
    assert_eq!(
        apply_break(&mut world, ship, cell, &Author::Player(0)),
        Err(NotBroken::NoRoom)
    );
    assert!(
        world
            .get::<HexShip>(ship)
            .unwrap()
            .design
            .at(cell)
            .is_some()
    );
}

/// `vehicle-yards` 14.2: a ship on a finished shipyard's keel blocks is in
/// the shipyard, and takes a block there; the same ship out at sea does
/// not, and back in the shipyard it does again.
#[test]
fn a_ship_takes_blocks_in_the_shipyard_and_not_out_of_it() {
    let (mut save, root, _, sites, builds, id) = finished_yard("refit");
    let data = load();
    let yards = Shipyards::of(&sites, &data, &builds.pieces);
    let yard = Yard::of(&sites, &data.presets, id).unwrap();
    let basin: std::collections::BTreeSet<u32> = yard.basin().into_iter().map(|(c, _)| c).collect();
    assert_eq!(yards.0, basin, "the basin's cells");
    let config = ShipConfig::shipped().unwrap();
    let design = config.preset("sloop").unwrap();
    let pose = lay_pose(&yard, &design).unwrap();
    // Its middle (the centre of mass) over the basin.
    let at = HexShip::new(5, &config, design.clone(), pose)
        .afloat
        .body
        .position;
    assert!(yards.holds(at), "on the keel blocks");
    let away = pbd_core::DQuat::from_axis_angle(DVec3::Y, 0.05) * at;
    assert!(!yards.holds(away), "at sea, three hundred metres off");
    let mut carried = Slots::default();
    carried.give(Item::Good(Block::Rail.good()), 4);
    save.record_pack(&carried);
    let mut world = World::new();
    world.insert_resource(save);
    world.insert_resource(crate::hotbar::Hotbar(carried));
    world.init_resource::<Ships>();
    let ship = world
        .spawn(HexShip::new(5, &config, design.clone(), pose))
        .id();
    let top = design.layers().unwrap().1;
    let on = *design.cells.keys().find(|k| k.layer == top).unwrap();
    let in_yard = |w: &World| yards.holds(w.get::<HexShip>(ship).unwrap().afloat.body.position);
    let here = in_yard(&world);
    assert!(here);
    let edit = apply_place(
        &mut world,
        ship,
        on.up(1),
        Block::Rail,
        here,
        &Author::Player(0),
    )
    .unwrap();
    assert_eq!(edit.change, breaking::Change::Placed);
    assert_eq!(
        world
            .resource::<crate::hotbar::Hotbar>()
            .0
            .count(Item::Good(Block::Rail.good())),
        3
    );
    // Out to sea: refused, and nothing taken.
    world.get_mut::<HexShip>(ship).unwrap().afloat.body.position = away;
    let out = in_yard(&world);
    assert!(!out);
    // Above the rail just placed: beside the ship.
    let other = on.up(1);
    assert_eq!(
        apply_place(
            &mut world,
            ship,
            other.up(1),
            Block::Rail,
            out,
            &Author::Player(0)
        ),
        Err(NotPlaced::Refused(PlaceRefused::NotInDock))
    );
    // Back in the shipyard: it takes one again.
    world.get_mut::<HexShip>(ship).unwrap().afloat.body.position = at;
    let back = in_yard(&world);
    assert!(back);
    assert!(
        apply_place(
            &mut world,
            ship,
            other.up(1),
            Block::Rail,
            back,
            &Author::Player(0)
        )
        .is_ok()
    );
    let file = world.resource::<WorldSave>().ships.clone().unwrap();
    assert_eq!(file.ships[0].edits.len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

/// Design 18: Lay down sets a site out (nothing taken), F strikes its
/// layers from the keel up, a half-built site is no ship and the dock will
/// not flood round it, and the last layer makes the ship, all through the
/// durable path; an older ships file reads with no sites.
#[test]
fn a_design_is_set_out_and_struck_layer_by_layer_into_a_ship() {
    use pbd_core::building::dock::{Action, Refused as DockRefused};
    use pbd_core::vehicle::hex_ship::build::NotStruck;
    let (mut save, root, slot, sites, builds, id) = finished_yard("site");
    let data = load();
    let yard = Yard::of(&sites, &data.presets, id).unwrap();
    let mut ships = Ships::default();
    let design = ships.config.preset("sloop").unwrap();
    let carried = pack(&lay::bill(&design), None);
    let (after, site) = super::set_out(
        &mut save,
        &mut ships,
        &[],
        &yard,
        &builds.pieces,
        true,
        &design,
        &carried,
    )
    .expect("set out");
    assert_eq!(after, carried, "setting out takes nothing");
    let layers = site.layers();
    assert!(layers.len() >= 2);
    assert_eq!(ships.sites.len(), 1);
    assert!(ships.laid.is_empty(), "a site is no ship");
    assert!(building_in(&save, id));
    // The dock is not flooded round the ghosts.
    let material = |_: u32, _: u16| Some(Material::Air);
    assert_eq!(
        crate::dock::act(&mut save, &yard, &builds.pieces, Action::Flood, &material),
        Err(DockRefused::ShipUnbuilt)
    );
    // Only the lowest layer is struck.
    assert_eq!(
        strike_layer(
            &mut save,
            &mut ships,
            &[],
            id,
            layers[1],
            &carried,
            &carried
        ),
        Err(NotStruck::LayerBelow)
    );
    let mut pack_now = carried.clone();
    for (i, &l) in layers.iter().enumerate() {
        let mut after = pack_now.clone();
        for (good, n) in pbd_core::vehicle::hex_ship::build::layer_bill(&site.design(), l) {
            let item = pbd_core::station::item_named(&good).unwrap();
            assert!(after.take_item(item, n as u16), "{good}");
        }
        let struck =
            strike_layer(&mut save, &mut ships, &[], id, l, &after, &pack_now).expect("struck");
        pack_now = after;
        if i + 1 < layers.len() {
            assert_eq!(struck, Struck::Layer);
            assert!(ships.laid.is_empty(), "half built is no ship");
            assert_eq!(ships.sites[0].built as usize, i + 1);
        } else {
            assert!(matches!(struck, Struck::Ship(_)));
        }
    }
    assert!(ships.sites.is_empty());
    assert_eq!(ships.laid.len(), 1);
    let (made, _) = ships.laid[0].open(&ships.config).unwrap();
    assert_eq!(made, design);
    for b in lay::bill(&design).keys() {
        assert_eq!(pack_now.count(Item::Good(b.good())), 0, "{b:?} spent");
    }
    // Written: the ship, no site, after a reload.
    assert_eq!(
        save.ships.as_ref().map(|f| f.ships.len()),
        Some(1),
        "in memory"
    );
    // Every line down: a strike a layer is a pack line and a ships file,
    // each made durable, more than one drain's wait on a busy disk.
    for _ in 0..30 {
        save.drain();
        if save.pending() == 0 {
            break;
        }
    }
    assert_eq!(save.pending(), 0, "the writer caught up");
    let back = WorldSave::open(root.clone(), slot);
    let file = back.ships.clone().expect("a ships file");
    assert_eq!(file.ships.len(), 1);
    assert!(file.sites.is_empty());
    assert!(!building_in(&back, id));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_ships_file_from_before_sites_reads_with_none() {
    let text = "(version: 1, next_id: 1, ships: [])";
    let file: ShipFile = ron::from_str(text).unwrap();
    assert!(file.sites.is_empty());
}

/// Design 18 (the owner: "built ship layers is missing collision, please
/// let me stand"): a site's built layers are a deck on the walker's path,
/// cut again as layers are struck, with no deck while nothing is built; the
/// finished ship's deck takes over in one step, never both at once after
/// it and never neither.
#[test]
fn a_sites_built_layers_are_a_deck_handed_to_the_ship() {
    use bevy::ecs::system::RunSystemOnce;
    use pbd_core::vehicle::hex_ship::build::ShipSite;
    let mut world = World::new();
    let ships = Ships::default();
    let design = ships.config.preset("sloop").unwrap();
    let pose = ShipPose {
        position: DVec3::new(0.0, 4800.0, 0.0),
        orientation: pbd_core::DQuat::IDENTITY,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };
    let mut site = ShipSite::new(9, &ships.config, &design, pose);
    let layers = site.layers();
    world.insert_resource(ships);
    world.init_resource::<ShipDecks>();
    let step = |world: &mut World, site: Option<&ShipSite>| {
        world.resource_mut::<Ships>().sites = site.into_iter().cloned().collect();
        world.run_system_once(move_ship_decks).unwrap();
        world.flush();
    };
    step(&mut world, Some(&site));
    assert!(
        world.resource::<ShipDecks>().list.is_empty(),
        "nothing built"
    );
    site.strike(layers[0]).unwrap();
    step(&mut world, Some(&site));
    step(&mut world, Some(&site));
    let decks = &world.resource::<ShipDecks>().list;
    assert_eq!(decks.len(), 1);
    let (built, _) = site.split();
    let keel = built
        .cells
        .iter()
        .find(|(_, b)| **b == Block::Keel)
        .map(|(c, _)| *c)
        .unwrap();
    let top = float::cell_foot(keel) + DVec3::Y * 1.2;
    let (floor, _) = decks[0].solids.stand_in(top.as_vec3(), 0.5);
    assert!(
        floor.is_some_and(|y| (y - 1.0).abs() < 0.05),
        "the keel layer's top stood on: {floor:?}"
    );
    // A ghost layer is not in it: from over layer 1's top the floor found
    // is still the keel layer's.
    let (high, _) = decks[0]
        .solids
        .stand_in((top + DVec3::Y * 1.0).as_vec3(), 0.3);
    assert!(
        high.is_some_and(|y| (y - 1.0).abs() < 0.05),
        "a ghost layer stood on: {high:?}"
    );
    // A second layer struck: cut again, still one deck.
    site.strike(layers[1]).unwrap();
    step(&mut world, Some(&site));
    step(&mut world, Some(&site));
    assert_eq!(world.resource::<ShipDecks>().list.len(), 1);
    // Finished: the site gone and the ship laid, not yet in the world: the
    // site's deck holds on.
    while let Some(l) = site.current() {
        site.strike(l).unwrap();
    }
    let record = site
        .complete(1, &world.resource::<Ships>().config, FRAME)
        .unwrap();
    world.resource_mut::<Ships>().laid.push(record.clone());
    step(&mut world, None);
    step(&mut world, None);
    assert_eq!(world.resource::<ShipDecks>().list.len(), 1, "no gap");
    // The ship in the world: its deck in, the site's out, in one step.
    let config = world.resource::<Ships>().config.clone();
    let (d, p) = record.open(&config).unwrap();
    world.resource_mut::<Ships>().laid.clear();
    let ship = world.spawn(HexShip::new(1, &config, d, p)).id();
    step(&mut world, None);
    let decks = &world.resource::<ShipDecks>().list;
    assert_eq!(decks.len(), 1, "never both");
    assert_eq!(decks[0].ship, ship);
}

/// Design 18 (the owner: "instead of this message pop up 'finish layer
/// below' just build it bro"): F aimed at an upper ghost layer works the
/// lowest unbuilt layer, within reach of its nearest cell; out of reach it
/// says how far; aimed away from the site it is not the site's.
#[test]
fn f_on_an_upper_layer_strikes_the_lowest() {
    use pbd_core::vehicle::hex_ship::build::ShipSite;
    let ships = Ships::default();
    let design = ships.config.preset("sloop").unwrap();
    let pose = ShipPose {
        position: DVec3::new(0.0, 4800.0, 0.0),
        orientation: pbd_core::DQuat::IDENTITY,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };
    let site = ShipSite::new(9, &ships.config, &design, pose);
    let layers = site.layers();
    let top = layers[2];
    let upper = *site.cells.iter().find(|(c, _)| c.layer == top).unwrap();
    let low = *site
        .cells
        .iter()
        .find(|(c, _)| c.layer == layers[0])
        .unwrap();
    let low_at = site_cell(&site, low.0).as_vec3();
    let up_at = site_cell(&site, upper.0).as_vec3();
    // Standing by the keel, looking up at the top layer.
    let eye = low_at + Vec3::new(2.0, 0.5, 0.0);
    let look = (up_at - eye).normalize();
    assert_eq!(strike_target(&site, eye, look, 4.0), Some(Ok(layers[0])));
    // Far off along the same look: how far, not a strike.
    let far = up_at - look * 12.0;
    match strike_target(&site, far, look, 4.0) {
        Some(Err(d)) => assert!(d > 4.0, "{d}"),
        other => panic!("{other:?}"),
    }
    // Looking away: not the site's.
    assert_eq!(strike_target(&site, eye, -look, 4.0), None);
}
