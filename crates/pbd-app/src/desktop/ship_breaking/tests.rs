//! `vehicle-yards` 14.2: a ship's block breaks on the hold, ten times a
//! wooden block's time out of a shipyard and a wooden block's in one; a
//! ship block is placed in a shipyard and refused out of one.

use super::*;
use bevy::time::TimeUpdateStrategy;
use pbd_app::saves::WorldSave;
use pbd_core::dig::DigSettings;
use pbd_core::inventory::{Tier, Tool};
use pbd_core::vehicle::hex_ship::ShipConfig;
use pbd_core::vehicle::hex_ship::record::ShipPose;
use std::time::Duration;

const FPS: f64 = 60.0;

/// A sloop upright on the planet's up at `(0, 4800, 0)` in the body's frame,
/// and a player three metres off its starboard side looking at a hull cell:
/// the app, the ship and the cell. `in_yard` stands a shipyard under it;
/// `axe` puts a stone axe in the tool slot, swung by the left button.
fn app_at_a_ship(hand: Option<Item>, in_yard: bool, axe: bool) -> (App, Entity, ShipCell) {
    let config = ShipConfig::shipped().unwrap();
    let design = config.preset("sloop").unwrap();
    let (lo, _) = design.layers().unwrap();
    let cell = *design
        .cells
        .iter()
        .filter(|(c, b)| c.layer == lo + 1 && **b == Block::Hull)
        .map(|(c, _)| c)
        .max_by(|a, b| a.z().total_cmp(&b.z()).then(b.q.cmp(&a.q)))
        .expect("a starboard hull cell");
    let at = DVec3::new(0.0, 4800.0, 0.0);
    let target = (at + breaking::middle(cell)).as_vec3();
    let eye = target + Vec3::X * 3.0;
    let pose = ShipPose {
        position: at,
        orientation: pbd_core::DQuat::IDENTITY,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };
    let mut save = WorldSave::memory_only();
    let mut hotbar = Hotbar::restore(&mut save);
    if let Some(item) = hand {
        assert_eq!(hotbar.0.give(item, 4), 0);
        hotbar.0.select(0);
    }
    let mut tools = pbd_app::fish::ToolSlot::default();
    if axe {
        assert!(tools.0.hold(Tool::Axe));
    }
    let mut yards = Shipyards::default();
    if in_yard {
        // The cell under the ship's middle (its centre of mass), and those
        // round it: its shipyard's footprint.
        let middle = HexShip::new(1, &config, design.clone(), pose)
            .afloat
            .body
            .position;
        for dx in -12..=12 {
            for dz in -12..=12 {
                let p = middle + DVec3::new(f64::from(dx), 0.0, f64::from(dz));
                yards
                    .0
                    .insert(pbd_core::roads::nearest_key(p.normalize().as_vec3()).unwrap());
            }
        }
        assert!(yards.holds(middle));
    }
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / FPS,
        )))
        .insert_resource(save)
        .insert_resource(hotbar)
        .insert_resource(tools)
        .insert_resource(yards)
        .insert_resource(pbd_app::walking::WalkingReadout {
            active: true,
            captured: true,
            ..default()
        })
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<pbd_app::config::DigConfig>()
        .init_resource::<Ships>()
        .init_resource::<ShipBreak>()
        .init_resource::<ShipClaim>()
        .init_resource::<FarmNote>()
        .add_systems(Update, break_ships)
        // As the input plugin does: a press is new for one frame.
        .add_systems(Last, |mut b: ResMut<ButtonInput<MouseButton>>| b.clear());
    let ship = app
        .world_mut()
        .spawn(HexShip::new(1, &config, design, pose))
        .id();
    let camera = Transform::from_translation(eye).looking_at(target, Vec3::Y);
    app.world_mut()
        .spawn((Camera3d::default(), Camera::default(), camera));
    app.update();
    (app, ship, cell)
}

fn has(app: &App, ship: Entity, cell: ShipCell) -> bool {
    app.world()
        .get::<HexShip>(ship)
        .is_some_and(|s| s.design.at(cell).is_some())
}

/// Hold the left button (the tool slot's axe) for `s` seconds.
fn hold(app: &mut App, s: f32) {
    for _ in 0..(s * FPS as f32).round() as usize {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
    }
}

fn wood_axe() -> f32 {
    DigSettings::default()
        .secs_of_class(
            pbd_core::dig::Class::Wood,
            0,
            Digger::Tool(Tool::Axe, Tier::Stone),
        )
        .unwrap()
}

#[test]
fn out_of_a_shipyard_a_ship_block_takes_ten_times_a_wooden_blocks_time() {
    let (mut app, ship, cell) = app_at_a_ship(None, false, true);
    assert!(
        app.world().resource::<ShipClaim>().0,
        "the ray is on the ship"
    );
    let wood = wood_axe();
    hold(&mut app, wood * 2.0);
    assert!(
        has(&app, ship, cell),
        "a ship block outlasts a wooden block's time"
    );
    let progress = app.world().resource::<ShipBreak>().progress().unwrap();
    assert_eq!(progress.0, (ship, cell));
    hold(&mut app, wood * 10.0 - wood * 2.0 - 0.2);
    assert!(has(&app, ship, cell), "not yet at {} s", wood * 10.0 - 0.2);
    hold(&mut app, 0.4);
    assert!(!has(&app, ship, cell), "broken by {} s", wood * 10.0 + 0.2);
    let hex = app.world().get::<HexShip>(ship).unwrap();
    assert_eq!(hex.edits.len(), 1);
    assert_eq!(hex.edits[0].cell, cell);
    assert_eq!(hex.edits[0].change, breaking::Change::Broken);
    assert_eq!(hex.edits[0].by, "@p");
    let pack = &app.world().resource::<Hotbar>().0;
    assert_eq!(pack.count(Item::Good(Block::Hull.good())), 1);
    // Written at once: the save holds the ship without the cell.
    let save = app.world().resource::<WorldSave>();
    let file = save.ships.clone().expect("the ships file written");
    assert!(!file.ships[0].cells.iter().any(|(c, _)| *c == cell));
    assert_eq!(file.ships[0].edits.len(), 1);
}

#[test]
fn in_a_shipyard_a_ship_block_takes_a_wooden_blocks_time() {
    let (mut app, ship, cell) = app_at_a_ship(None, true, true);
    let wood = wood_axe();
    hold(&mut app, wood - 0.1);
    assert!(has(&app, ship, cell));
    hold(&mut app, 0.25);
    assert!(!has(&app, ship, cell), "broken at a wooden block's time");
}

#[test]
fn bare_hands_do_not_break_a_ship_block() {
    let (mut app, ship, cell) = app_at_a_ship(None, true, false);
    for _ in 0..(10.0 * FPS) as usize {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
    }
    assert!(has(&app, ship, cell));
    assert!(app.world().resource::<ShipBreak>().progress().is_none());
}

fn click_left(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
}

#[test]
fn a_ship_block_is_placed_in_a_shipyard_and_refused_out_of_one() {
    let rail = Item::Good(Block::Rail.good());
    // Out of a shipyard: refused with its reason, nothing taken.
    let (mut app, ship, _) = app_at_a_ship(Some(rail), false, false);
    let before = app.world().get::<HexShip>(ship).unwrap().design.clone();
    click_left(&mut app);
    assert!(app.world().resource::<ShipClaim>().0);
    assert_eq!(app.world().get::<HexShip>(ship).unwrap().design, before);
    let note = &app.world().resource::<FarmNote>().text;
    assert_eq!(*note, tr("ship.fixed").to_string().to_uppercase());
    assert_eq!(app.world().resource::<Hotbar>().0.count(rail), 4);
    // In one: placed in the cell before the hull, the rail taken.
    let (mut app, ship, cell) = app_at_a_ship(Some(rail), true, false);
    click_left(&mut app);
    let hex = app.world().get::<HexShip>(ship).unwrap();
    assert_eq!(
        hex.design.cells.len(),
        before.cells.len() + 1,
        "{}",
        app.world().resource::<FarmNote>().text
    );
    let placed = hex.edits[0].cell;
    assert_eq!(hex.edits[0].change, breaking::Change::Placed);
    assert_eq!(placed.layer, cell.layer);
    assert_eq!(app.world().resource::<Hotbar>().0.count(rail), 3);
    let file = app.world().resource::<WorldSave>().ships.clone().unwrap();
    assert!(file.ships[0].cells.iter().any(|(c, _)| *c == placed));
}
