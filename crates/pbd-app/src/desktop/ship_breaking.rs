//! Changing a laid ship's blocks in the game (`vehicle-yards` design 14;
//! the owner, 2026-12-03: "yes you can modify blocks on the ship ANYTIME it
//! is in DOCK", "by dock I mean shipyard", "blocks on ships should be
//! aboutg 10x stronger", "thisis only outside of a dock though").
//!
//! The eye ray meets a ship before the ground behind it: while it does, the
//! click is the ship's ([`ShipClaim`]) and the ground's dig and place leave
//! it alone. Holding a digging tool on a ship's cell breaks it on
//! `pbd_core::dig`'s hold at `hex_ship::breaking::secs` (a wooden block's
//! time in a shipyard, ten times it out of one), the crack overlay drawn on
//! the cell in the ship's frame; a ship block in hand is placed in the
//! empty cell before the one aimed at, only in a shipyard. The changes
//! themselves are `pbd_app::ships::apply_break` and `apply_place`.

use super::farm::FarmNote;
use super::slots::Hotbar;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_app::planet::PlanetRenderFrame;
use pbd_app::ships::{
    HexShip, NotBroken, NotPlaced, Ships, Shipyards, apply_break, apply_place, ship_frame,
};
use pbd_core::DVec3;
use pbd_core::dig::{Breaking, Digger, Refusal, Step, stage};
use pbd_core::inventory::Item;
use pbd_core::locale::tr;
use pbd_core::records::Author;
use pbd_core::vehicle::hex_ship::breaking;
use pbd_core::vehicle::hex_ship::deck::outline;
use pbd_core::vehicle::hex_ship::{Block, ShipCell};

/// The eye ray is on a ship this frame: the ground's dig and place wait.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipClaim(pub bool);

/// The ship's block being broken, kept between frames.
#[derive(Resource, Default)]
pub struct ShipBreak {
    breaking: Breaking<(Entity, ShipCell)>,
}

impl ShipBreak {
    pub fn progress(&self) -> Option<((Entity, ShipCell), f32)> {
        self.breaking.progress()
    }
}

/// The ship cracks' overlay: what it shows.
#[derive(Component, Default)]
pub struct ShipCracks {
    at: Option<(Entity, ShipCell)>,
    stage: Option<u8>,
}

/// The nearest ship on the eye ray within reach, and what the ray meets on
/// it.
pub fn aim_ship<'a>(
    ships: impl Iterator<Item = (Entity, &'a HexShip)>,
    centre: DVec3,
    eye: Vec3,
    look: Vec3,
    reach: f32,
) -> Option<(Entity, breaking::ShipAim)> {
    let mut best: Option<(Entity, breaking::ShipAim)> = None;
    for (entity, ship) in ships {
        let frame = ship_frame(&ship.afloat, centre);
        let from = frame.local(eye).as_dvec3();
        let dir = Vec3::new(look.dot(frame.x), look.dot(frame.y), look.dot(frame.z)).as_dvec3();
        if let Some(hit) = breaking::aim(&ship.design, from, dir, f64::from(reach))
            && best.is_none_or(|b| hit.distance < b.1.distance)
        {
            best = Some((entity, hit));
        }
    }
    best
}

/// The ray, the hold and the break on a ship's cell.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn break_ships(
    (cameras, frame, walking): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<PlanetRenderFrame>>,
        Option<Res<pbd_app::walking::WalkingReadout>>,
    ),
    buttons: Res<ButtonInput<MouseButton>>,
    hotbar: Res<Hotbar>,
    tools: Res<pbd_app::fish::ToolSlot>,
    held_broken: Option<Res<pbd_app::survival::HeldBroken>>,
    dig: Res<pbd_app::config::DigConfig>,
    time: Res<Time>,
    ships: Query<(Entity, &HexShip)>,
    (fleet, yards): (Option<Res<Ships>>, Option<Res<Shipyards>>),
    (mut state, mut claim, mut note): (ResMut<ShipBreak>, ResMut<ShipClaim>, ResMut<FarmNote>),
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    let between = dig.0.between_s;
    claim.0 = false;
    let captured = walking.is_some_and(|w| w.active && w.captured);
    let camera = cameras.iter().find(|(_, c)| c.is_active).map(|(t, _)| t);
    let (Some(fleet), Some(camera), true) = (fleet, camera, captured) else {
        state.breaking.step(dt, false, None, between);
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let centre = frame.as_deref().map_or(DVec3::ZERO, |f| f.physics_center());
    let Some((ship, hit)) = aim_ship(ships.iter(), centre, eye, look, pbd_core::aim::REACH_M)
    else {
        state.breaking.step(dt, false, None, between);
        return;
    };
    claim.0 = true;
    let cell = hit.cell;
    // In a shipyard: its blocks change freely, at a wooden block's effort.
    let in_yard = ships.get(ship).is_ok_and(|(_, s)| {
        yards
            .as_deref()
            .is_some_and(|y| y.holds(s.afloat.body.position))
    });
    let pressed_now =
        buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right);
    // A ship block in hand: placed in the cell before the one aimed at.
    let block = match hotbar.0.held().map(|s| s.item) {
        Some(Item::Good(g)) => Block::of_good(g),
        _ => None,
    };
    if let Some(block) = block {
        if pressed_now {
            match hit.place {
                Some(at) => commands.queue(move |world: &mut World| {
                    let why = match apply_place(world, ship, at, block, in_yard, &Author::Player(0))
                    {
                        Ok(_) => return,
                        Err(NotPlaced::Refused(r)) => r.text(),
                        Err(NotPlaced::NoBlock | NotPlaced::Gone) => return,
                    };
                    let now = world.resource::<Time>().elapsed_secs();
                    if let Some(mut note) = world.get_resource_mut::<FarmNote>() {
                        note.say(now, why);
                    }
                }),
                None => note.say(time.elapsed_secs(), tr("ship.taken")),
            }
        }
        state.breaking.step(dt, false, None, between);
        return;
    }
    let hands = tools.hands(Some(&*hotbar));
    let hand = hands.working(
        buttons.pressed(MouseButton::Left),
        buttons.pressed(MouseButton::Right),
    );
    let button = match hand {
        pbd_core::inventory::Hand::Left => MouseButton::Left,
        pbd_core::inventory::Hand::Right => MouseButton::Right,
    };
    let broken = held_broken.is_some_and(|b| b.0);
    let digger = if hands.bare(hand) || broken {
        Some(Digger::Hands)
    } else {
        hands
            .digging(hand, &tools.0)
            .map(|(tool, tier)| Digger::Tool(tool, tier))
    };
    let Some(digger) = digger else {
        state.breaking.step(dt, false, None, between);
        return;
    };
    let secs = match breaking::secs(&fleet.config, &dig.0, digger, in_yard) {
        Ok(secs) => secs,
        Err(why) => {
            if pressed_now && why == Refusal::NotByHand {
                note.say(time.elapsed_secs(), tr("digging.by_hand"));
            }
            state.breaking.step(dt, false, None, between);
            return;
        }
    };
    let step = state.breaking.step(
        dt,
        buttons.pressed(button),
        Some(((ship, cell), secs)),
        between,
    );
    if let Step::Broken((ship, cell)) = step {
        commands.queue(move |world: &mut World| {
            match apply_break(world, ship, cell, &Author::Player(0)) {
                Ok(_) => {}
                Err(NotBroken::NoRoom) => {
                    let now = world.resource::<Time>().elapsed_secs();
                    if let Some(mut note) = world.get_resource_mut::<FarmNote>() {
                        note.say(now, tr("ship.pack_full"));
                    }
                }
                Err(NotBroken::Gone) => {}
            }
        });
    }
}

/// How far the overlay stands off the cell's faces, m.
const LIFT_M: f32 = 0.02;

/// A ship cell's prism in its reference frame, a little proud of it, each
/// face's UVs nought to one so a crack stage covers it once.
pub fn prism(cell: ShipCell) -> Mesh {
    let mut corners = outline(cell);
    let mid = corners.iter().copied().sum::<Vec2>() / corners.len() as f32;
    for c in &mut corners {
        *c = mid + (*c - mid) * (1.0 + LIFT_M);
    }
    let (y0, y1) = (cell.layer as f32 - LIFT_M, cell.layer as f32 + 1.0 + LIFT_M);
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    let k = corners.len();
    for i in 0..k {
        let (a, b) = (corners[i], corners[(i + 1) % k]);
        let normal = Vec3::new(b.y - a.y, 0.0, -(b.x - a.x)).normalize_or_zero();
        let outward = if normal.dot(Vec3::new(a.x - mid.x, 0.0, a.y - mid.y)) < 0.0 {
            -normal
        } else {
            normal
        };
        let base = p.len() as u32;
        for (q, u, v) in [(a, 0.0, 1.0), (b, 1.0, 1.0), (b, 1.0, 0.0), (a, 0.0, 0.0)] {
            let y = if v > 0.5 { y0 } else { y1 };
            p.push([q.x, y, q.y]);
            n.push(outward.to_array());
            uv.push([u, v]);
        }
        ix.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    for (y, up) in [(y1, 1.0f32), (y0, -1.0)] {
        let base = p.len() as u32;
        for c in &corners {
            p.push([c.x, y, c.y]);
            n.push([0.0, up, 0.0]);
            let w =
                (*c - mid) / (2.0 * pbd_core::vehicle::hex_ship::CELL_R as f32) + Vec2::splat(0.5);
            uv.push([w.x, w.y]);
        }
        for i in 1..k as u32 - 1 {
            ix.extend([base, base + i, base + i + 1]);
        }
    }
    // Both windings drawn: cull nothing, so the order never hides a face.
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(ix))
}

/// The overlay entity, hidden until a ship's block is being broken.
pub fn spawn_cracks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.spawn((
        Name::new("Ship cracks"),
        ShipCracks::default(),
        Mesh3d(meshes.add(prism(ShipCell::new(0, 0, 0)))),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
    ));
}

/// Follow the break on a ship: the cell's prism on the ship, its stage.
pub fn show_cracks(
    mut commands: Commands,
    state: Res<ShipBreak>,
    art: Option<Res<super::cracks::CrackArt>>,
    ships: Query<&Transform, (With<HexShip>, Without<ShipCracks>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut overlay: Query<(
        Entity,
        &mut ShipCracks,
        &mut Visibility,
        &mut Transform,
        &Mesh3d,
    )>,
) {
    let Some(art) = art else {
        return;
    };
    let Ok((entity, mut cracks, mut visibility, mut transform, mesh)) = overlay.single_mut() else {
        return;
    };
    let Some(((ship, cell), progress)) = state.progress() else {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
            cracks.at = None;
            cracks.stage = None;
        }
        return;
    };
    let Ok(at) = ships.get(ship) else {
        *visibility = Visibility::Hidden;
        return;
    };
    *transform = *at;
    if cracks.at != Some((ship, cell)) {
        if let Some(mesh) = meshes.get_mut(&mesh.0) {
            *mesh = prism(cell);
        }
        cracks.at = Some((ship, cell));
        cracks.stage = None;
    }
    let k = stage(progress);
    if cracks.stage != Some(k) {
        commands.entity(entity).insert(MeshMaterial3d(art.stage(k)));
        cracks.stage = Some(k);
    }
    *visibility = Visibility::Visible;
}

/// The systems: the break before the ground's dig, which reads the claim.
pub fn plugin(app: &mut App) {
    app.init_resource::<ShipClaim>()
        .init_resource::<ShipBreak>()
        .add_systems(Startup, spawn_cracks)
        .add_systems(
            Update,
            (
                break_ships.before(super::digging::dig_and_place),
                show_cracks.after(break_ships),
            )
                .run_if(pbd_app::world_open),
        );
}

#[cfg(test)]
mod tests;
