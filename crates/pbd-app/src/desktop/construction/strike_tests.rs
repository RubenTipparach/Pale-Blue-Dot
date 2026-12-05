//! `vehicle-yards` task 10.5: F on a shipyard's pieces, through the
//! strike system itself on the shipped world's ground: a dig piece whose
//! cell is open is marked dug; a piece of a later stage is refused with its
//! reason and nothing is built; a structure piece is struck with its tool
//! and built from the pack's goods.

use super::*;
use bevy::time::TimeUpdateStrategy;
use pbd_core::building::shipyard::{self, Part, ShipyardPlan};
use std::time::Duration;

struct Yard {
    app: App,
    site: u64,
    pieces: Vec<Piece>,
}

fn yard() -> Yard {
    let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
        "--walk".into(),
        "--spawn".into(),
        "fields".into(),
    ]));
    let (fine, contact) = pbd_app::planet::test_ground(anchor);
    let data = pbd_app::construction::load();
    let preset = data.presets.yard("shipyard").unwrap().clone();
    let origin = pbd_core::roads::nearest_key(anchor).unwrap();
    let patch = patch_round(
        pbd_core::cell_key::key_direction(origin).unwrap(),
        PATCH_REACH_M,
    );
    let laid = shipyard::lay(
        &preset,
        &shipyard::plan_cells(&patch, &preset, origin, 0).unwrap(),
    )
    .unwrap();
    // The yard's sea set high over the ground here, so every dig piece's
    // cell is open air: F marks it dug, as it does a cave's.
    let empty = WorldSave::memory_only();
    let ground = (0..pbd_core::column::LAYERS as u16)
        .rev()
        .find(|&l| {
            super::super::digging::material_of(&fine, &empty, (origin, usize::from(l)))
                .is_some_and(|m| m != Material::Air && !m.is_water())
        })
        .expect("ground under the yard");
    let sea = ground + 30;
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea,
        ground: laid.footprint().into_iter().map(|c| (c, sea + 1)).collect(),
    };
    let body = shipyard::site_body(&preset, plan, origin, 0);
    let mut save = WorldSave::memory_only();
    let site = pbd_app::construction::set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let pieces: Vec<Piece> = sites.by_id[&site]
        .charted
        .iter()
        .map(|(_, p)| p.clone())
        .collect();
    let hotbar = super::super::slots::Hotbar::restore(&mut save);
    let mut builds = Builds::default();
    builds.follow_save(&save);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(fine)
        .insert_resource(contact)
        .insert_resource(save)
        .insert_resource(hotbar)
        .insert_resource(sites)
        .insert_resource(builds)
        .insert_resource(data)
        .insert_resource(Screen::Playing)
        .insert_resource(pbd_app::walking::WalkingReadout {
            active: true,
            captured: true,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Interact>()
        .init_resource::<Striking>()
        .init_resource::<pbd_app::construction::SiteStrike>()
        .init_resource::<crate::desktop::digging::SiteDig>()
        .init_resource::<FarmNote>()
        .init_resource::<SiteTick>()
        .add_message::<pbd_app::missions::Did>()
        .add_message::<DigShaft>()
        .add_systems(Update, strike);
    Yard { app, site, pieces }
}

impl Yard {
    fn first(&self, part: Part) -> Piece {
        let built = &self.app.world().resource::<Builds>().pieces;
        self.pieces
            .iter()
            .find(|p| pbd_core::building::yard::part_of(p) == Some(part) && !is_built(built, p))
            .unwrap()
            .clone()
    }

    /// The camera a pace from `piece`, looking straight at it.
    fn look_at(&mut self, piece: &Piece) {
        let at = super::super::build_mode::reference(piece).unwrap();
        let up = at.normalize();
        let side = up.any_orthonormal_vector();
        let eye = at + side * 1.6 + up * 0.4;
        let world = self.app.world_mut();
        let mut cams = world.query_filtered::<Entity, With<Camera3d>>();
        let old: Vec<Entity> = cams.iter(world).collect();
        for e in old {
            world.despawn(e);
        }
        world.spawn((
            Camera3d::default(),
            Camera::default(),
            Transform::from_translation(eye).looking_at(at, up),
        ));
        self.app.update();
    }

    /// F held for `frames` frames.
    fn hold_f(&mut self, frames: usize) {
        self.app
            .world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        for i in 0..frames {
            self.app.update();
            if i == 0 {
                self.app
                    .world_mut()
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .clear();
            }
        }
        let mut keys = self.app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyF);
        keys.clear();
        self.app.update();
    }

    fn built(&self, piece: &Piece) -> bool {
        is_built(&self.app.world().resource::<Builds>().pieces, piece)
    }

    fn said(&self) -> String {
        self.app.world().resource::<FarmNote>().text.clone()
    }
}

#[test]
fn f_on_a_shipyards_pieces_digs_refuses_and_builds() {
    let mut y = yard();
    // A dig piece over open air: F marks it dug.
    let dig = y.first(Part::Dig);
    y.look_at(&dig);
    assert_eq!(
        y.app
            .world()
            .resource::<Striking>()
            .target
            .as_ref()
            .map(|t| t.piece.id()),
        Some(dig.id()),
        "F is offered on the dig piece"
    );
    y.hold_f(2);
    assert!(y.built(&dig), "the open cell is marked dug");
    // The gate, a stage 2 piece, while the dig remains: not built. F digs
    // the nearest dig block in reach instead (`building-planner`, "One
    // rule"), silently with a tool carried, and with no shovel or pickaxe carried says so; with none in
    // reach, the stage's reason.
    let gate = y.first(Part::Gate);
    y.look_at(&gate);
    y.hold_f(120);
    assert!(!y.built(&gate), "not before the dig is done");
    let said = y.said();
    assert!(
        [
            pbd_core::building::yard::Refused::Clearing.text(),
            pbd_app::ui_kit::tr("shipyard.needs_shovel"),
            pbd_app::ui_kit::tr("shipyard.needs_pickaxe"),
        ]
        .iter()
        .any(|l| said.eq_ignore_ascii_case(l))
            // Or it digs (or marks open) a dig block in reach, silently.
            || said.is_empty(),
        "said: {said}"
    );
    // The dig done: the gate struck with the hammer from the pack's goods.
    {
        let rest: Vec<Piece> = y
            .pieces
            .iter()
            .filter(|p| pbd_core::building::yard::part_of(p) == Some(Part::Dig))
            .cloned()
            .collect();
        let world = y.app.world_mut();
        world.resource_scope(|world, mut builds: Mut<Builds>| {
            let mut save = world.resource_mut::<WorldSave>();
            assert!(builds.place(&mut save, rest));
        });
    }
    let data = pbd_app::construction::load();
    let cost = data.costs.cost_of(&gate, data.tun.cost_scale).unwrap();
    {
        let mut hotbar = y.app.world_mut().resource_mut::<Hotbar>();
        hotbar.0.give(
            Item::Good(pbd_core::building::hammer::Striker::Iron.good()),
            1,
        );
        for (good, n) in &cost {
            hotbar
                .0
                .give(pbd_core::station::item_named(good).unwrap(), *n as u16);
        }
    }
    y.look_at(&gate);
    y.hold_f(60 * 30);
    assert!(y.built(&gate), "the gate is built: {}", y.said());
    let planned = setting(y.app.world().resource::<WorldSave>()) == BuildingSetting::Planned;
    let hotbar = &y.app.world().resource::<Hotbar>().0;
    for (good, _) in &cost {
        let item = pbd_core::station::item_named(good).unwrap();
        assert_eq!(
            hotbar.count(item) == 0,
            planned,
            "{good} spent in a planned world"
        );
    }
    let _ = y.site;
}

/// `vehicle-yards` design 13 (task 13.5): F on a hangar's pieces, through
/// the same strike: a floor flag built from the pack with its tool, and a
/// wall refused with its reason while the floor is unfinished.
#[test]
fn f_on_a_hangars_pieces_builds_the_floor_and_refuses_a_wall() {
    use pbd_core::building::hangar::{self, HangarPlan};
    let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
        "--walk".into(),
        "--spawn".into(),
        "fields".into(),
    ]));
    let (fine, contact) = pbd_app::planet::test_ground(anchor);
    let data = pbd_app::construction::load();
    let preset = data.presets.yard("hangar").unwrap().clone();
    let origin = pbd_core::roads::nearest_key(anchor).unwrap();
    let empty = WorldSave::memory_only();
    let floor = (0..pbd_core::column::LAYERS as u16)
        .rev()
        .find(|&l| {
            super::super::digging::material_of(&fine, &empty, (origin, usize::from(l)))
                .is_some_and(|m| m != Material::Air && !m.is_water())
        })
        .expect("ground under the hangar")
        + 1;
    let body = hangar::site_body(
        &preset,
        HangarPlan {
            preset: "hangar".into(),
            floor,
        },
        origin,
        0,
    );
    let mut save = WorldSave::memory_only();
    let site = pbd_app::construction::set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let pieces: Vec<Piece> = sites.by_id[&site]
        .charted
        .iter()
        .map(|(_, p)| p.clone())
        .collect();
    assert!(!pieces.is_empty(), "the hangar charts");
    let hotbar = super::super::slots::Hotbar::restore(&mut save);
    let mut builds = Builds::default();
    builds.follow_save(&save);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(fine)
        .insert_resource(contact)
        .insert_resource(save)
        .insert_resource(hotbar)
        .insert_resource(sites)
        .insert_resource(builds)
        .insert_resource(data)
        .insert_resource(Screen::Playing)
        .insert_resource(pbd_app::walking::WalkingReadout {
            active: true,
            captured: true,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Interact>()
        .init_resource::<Striking>()
        .init_resource::<pbd_app::construction::SiteStrike>()
        .init_resource::<FarmNote>()
        .init_resource::<SiteTick>()
        .add_message::<pbd_app::missions::Did>()
        .add_message::<DigShaft>()
        .add_systems(Update, strike);
    let mut y = Yard { app, site, pieces };
    // The tools in the pack: the reason heard is the stage's, not a tool's.
    {
        let mut hotbar = y.app.world_mut().resource_mut::<Hotbar>();
        hotbar.0.give(Item::Good(pbd_core::goods::Good::MALLET), 1);
        hotbar.0.give(
            Item::Good(pbd_core::building::hammer::Striker::Iron.good()),
            1,
        );
    }
    // A wall while the floor is unfinished: refused with its reason.
    let wall = y.first(Part::HangarWall);
    y.look_at(&wall);
    y.hold_f(120);
    assert!(!y.built(&wall), "no wall before the floor");
    assert!(
        y.said()
            .eq_ignore_ascii_case(&pbd_core::building::yard::Refused::HangarFloor.text()),
        "said: {}",
        y.said()
    );
    // A flag of the floor, from the pack with its tool.
    let flag = y.first(Part::HangarFloor);
    let data = pbd_app::construction::load();
    let cost = data.costs.cost_of(&flag, data.tun.cost_scale).unwrap();
    {
        let mut hotbar = y.app.world_mut().resource_mut::<Hotbar>();
        for (good, n) in &cost {
            hotbar
                .0
                .give(pbd_core::station::item_named(good).unwrap(), *n as u16 * 4);
        }
    }
    y.look_at(&flag);
    y.hold_f(60 * 30);
    assert!(y.built(&flag), "the flag is laid: {}", y.said());
}

/// F digs the nearest dig block in reach, the higher on a tie, and none
/// past reach (`building-planner`, "One rule").
#[test]
fn f_picks_the_nearest_dig_block_in_reach() {
    use bevy::math::Vec3;
    let eye = Vec3::new(0.0, 100.0, 0.0);
    let blocks = [
        Vec3::new(3.0, 100.0, 0.0), // 3 m
        Vec3::new(0.0, 98.0, 1.0),  // ~2.24 m, the nearest
        Vec3::new(0.0, 100.0, 9.0), // past reach
    ];
    assert_eq!(super::nearest_dig(eye, 4.0, blocks), Some(1));
    // A tie: the higher one.
    let tie = [Vec3::new(0.0, 98.0, 0.0), Vec3::new(0.0, 102.0, 0.0)];
    assert_eq!(super::nearest_dig(eye, 4.0, tie), Some(1));
    assert_eq!(super::nearest_dig(eye, 1.0, blocks), None);
}
