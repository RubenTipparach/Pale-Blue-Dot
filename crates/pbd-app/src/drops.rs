//! Floating drops in the running game: the dug block hovering where it was
//! cut, pulled in when the walker comes near (`inventory-grid` decision 4).
//!
//! The rules are `pbd_core::drops`. This is the frame that runs them, and the
//! durable lines they write: a dig's line carries the drop it made
//! (`desktop/digging.rs`), and a pickup is a line of its own, written before
//! the slots change, so the disk and the hand never disagree about where a
//! block is.
//!
//! They are drawn as Tenebris draws them: a block as a small hex prism of its
//! own ground texture, bobbing and turning, and a light as its own icon on a
//! card that faces the camera. Each is lit by the field, so a drop in a cave
//! is as dark as the cave and one by a lantern is lit by it. Which texture an
//! item wears is the desktop's to say (`desktop/drops_view.rs`, beside the
//! slot thumbnails it shares), through [`DropLooks`].

use crate::hotbar::Hotbar;
use crate::planet::PlanetRenderFrame;
use crate::saves::WorldSave;
use crate::sky::Sun;
use crate::walking::{HALF_HEIGHT, Walker, WalkingReadout};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_core::drops::{self, ItemDrop, Moved};
use pbd_core::inventory::Item;
use std::collections::HashMap;

/// Runs the drops each frame: [`gather`], then [`draw`], in [`DropsSet`].
pub struct DropsPlugin;

/// Where the drops run, for the desktop to order after the dig that makes
/// them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DropsSet;

impl Plugin for DropsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drops>()
            .init_resource::<Toss>()
            .init_resource::<Falling>()
            .add_message::<crate::hotbar::PickedUp>()
            .add_systems(
                Update,
                (toss, settle, gather, draw).chain().in_set(DropsSet),
            );
    }
}

/// Every drop floating in the world, in the order it was made.
#[derive(Resource, Default, Debug)]
pub struct Drops {
    pub live: Vec<ItemDrop>,
}

impl Drops {
    /// The drops a save's log says are still floating.
    pub fn restore(save: &WorldSave) -> Self {
        Self {
            live: save.drops.clone(),
        }
    }

    /// The drop a dug block makes: one of `item`, at `centre` (the body's
    /// frame, f64) pushed aside by the scatter, named by the save's next id
    /// and made at world time `now_s`. It is not added here: the dig's line
    /// has to be accepted first.
    pub fn make(save: &WorldSave, item: Item, centre: DVec3, now_s: f64) -> ItemDrop {
        let id = save.next_drop_id();
        ItemDrop {
            id,
            item,
            count: 1,
            position: drops::scattered(centre, id),
            made_s: now_s,
        }
    }
}

/// Where a drop made at a cell lands (`drop-and-trash` design 6): the top
/// of the cell's generated ground, half a cell up, in the body's frame in
/// f64. `None` for a key with no direction.
pub fn at_cell_ground(cell: u32) -> Option<DVec3> {
    let direction = pbd_core::cell_key::key_direction(cell)?
        .as_dvec3()
        .normalize();
    let layer = crate::builds::ground_layer(cell)?;
    Some(
        direction
            * (f64::from(crate::planet::planet_radius())
                + f64::from(pbd_core::column::layer_altitude(usize::from(layer)))
                + 0.5),
    )
}

/// Give `count` of `item` into `slots`, and drop what does not fit at `at`
/// (`drop-and-trash` design 6: a full pack never stops an action). The
/// drop is written with the slots before the action's own line, so a load
/// never loses it. How many went into the slots, or `None` where the save
/// refused the drop's line (nothing changed then).
pub fn give_or_drop(
    save: &mut WorldSave,
    drops: &mut Drops,
    slots: &mut pbd_core::inventory::Slots,
    (item, count): (Item, u16),
    at: Option<DVec3>,
    now_s: f64,
) -> Option<u16> {
    let left = slots.give(item, count);
    if left == 0 {
        return Some(count);
    }
    let Some(at) = at else {
        // Nowhere to put it: what fitted is kept, the rest is not made.
        warn!("DROP_NOWHERE {left} {item:?}: no place to drop it");
        return Some(count - left);
    };
    let mut drop = Drops::make(save, item, at, now_s);
    drop.count = left;
    if !save.record_toss(&drop, slots) {
        error!("drop BLOCKED: {left} {item:?}: the save did not accept it");
        return None;
    }
    info!("PACK_FULL_DROP {left} {item:?} as drop {}", drop.id);
    drops.live.push(drop);
    Some(count - left)
}

/// How the drops are falling (`drop-and-trash` design 7): the speed of each
/// one falling, and where each at rest lies, which is not asked again until
/// the ground or the builds change or the magnet moves it.
#[derive(Resource, Default, Debug)]
pub struct Falling {
    pub speed: HashMap<u64, f64>,
    pub resting: HashMap<u64, DVec3>,
}

/// Each drop not at rest falls a step toward the surface under it
/// (`pbd_core::drops::fall`), the walker's own surface: terrain, a built
/// floor, a ship's deck. Every drop is asked again when the column tier or
/// the player's builds change, so one whose ground is dug away falls. Where
/// a drop rests is derived from its stored point and the world, so nothing
/// is written (design 7).
pub fn settle(
    time: Res<Time>,
    world: crate::walking::WalkWorld,
    contact: Option<Res<crate::planet::PlanetContact>>,
    builds: Option<Res<crate::walking::PlayerStructures>>,
    mut drops: ResMut<Drops>,
    mut falling: ResMut<Falling>,
) {
    if contact.as_ref().is_some_and(|c| c.is_changed())
        || builds.as_ref().is_some_and(|b| b.is_changed())
    {
        falling.resting.clear();
    }
    let Some(query) = world.query() else {
        return;
    };
    let dt = f64::from(time.delta_secs());
    let Falling { speed, resting } = &mut *falling;
    speed.retain(|id, _| drops.live.iter().any(|d| d.id == *id));
    resting.retain(|id, at| drops.live.iter().any(|d| d.id == *id && d.position == *at));
    for drop in drops.live.iter_mut() {
        if resting.contains_key(&drop.id) {
            continue;
        }
        let Some((floor, wet)) = query.floor_under(drop.position, drops::REST_M as f32) else {
            continue;
        };
        let up = drop.up();
        let radius = drop.position.length();
        let v = speed.get(&drop.id).copied().unwrap_or(0.0);
        let (to, v, rests) = drops::fall(radius, floor, v, dt, wet);
        drop.position = up * to;
        if rests {
            speed.remove(&drop.id);
            resting.insert(drop.id, drop.position);
        } else {
            speed.insert(drop.id, v);
        }
    }
}

/// A stack to drop this frame (`drop-and-trash`): the slot and how many,
/// asked by Q or by a stack dragged off the pack.
#[derive(Resource, Default, Debug)]
pub struct Toss(pub Option<(usize, u16)>);

/// How far ahead a dropped stack lands, m: past the magnet
/// ([`drops::MAGNET_M`]), so it is not pulled straight back.
pub const TOSS_AHEAD_M: f64 = 3.2;

/// Drop the stack [`Toss`] asks for: the drop made ahead of the chest along
/// the look's level heading, written with the slots after it, then the
/// slots and the live drops changed (the durable path first).
#[allow(clippy::too_many_arguments)]
pub fn toss(
    sun: Res<Sun>,
    mut asked: ResMut<Toss>,
    walkers: Query<&Transform, With<Walker>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut drops: ResMut<Drops>,
    mut hotbar: ResMut<Hotbar>,
    mut save: ResMut<WorldSave>,
    space: crate::SimSpace,
    // Logs thrown over water float (`log-drives`).
    water: (
        Option<Res<crate::planet::PlanetContact>>,
        Option<ResMut<crate::logs::Logs>>,
    ),
) {
    let Some((slot, count)) = asked.0.take() else {
        return;
    };
    let Some(walker) = walkers.iter().next() else {
        return;
    };
    let Some(stack) = hotbar.0.get(slot) else {
        return;
    };
    let count = count.min(stack.count);
    if count == 0 {
        return;
    }
    let chest = chest(&space.origin(), walker.translation);
    let up = chest.normalize_or(bevy::math::DVec3::Y);
    let look = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(at, _)| at.forward().as_vec3().as_dvec3())
        .unwrap_or(bevy::math::DVec3::X);
    let level = (look - up * look.dot(up)).normalize_or(up.any_orthonormal_vector());
    // A log over water goes in as a floating log, one a press.
    if let (Some(contact), Some(mut logs)) = water
        && crate::logs::throw_in(
            &mut save,
            &mut logs,
            &mut hotbar,
            &contact,
            slot,
            chest + level * TOSS_AHEAD_M,
            up.cross(level),
        )
    {
        return;
    }
    let at = chest + level * TOSS_AHEAD_M;
    // A joined game asks the host and changes nothing: the drop and the
    // slots come back from it (`multiplayer` design 25).
    if save.joined() {
        let at_mm = [at.x, at.y, at.z].map(|v| (v * 1000.0).round() as i64);
        save.send_request(pbd_core::net::protocol::Request::Toss {
            slot: slot as u8,
            count,
            at_mm,
        });
        return;
    }
    let (slots, drop) = match save.decide_toss(slot, count, at, sun.clock.seconds, &hotbar.0) {
        Ok(decided) => decided,
        Err(refusal) => {
            error!("toss BLOCKED: {count} {:?}: {refusal:?}", stack.item);
            return;
        }
    };
    info!("TOSS {count} {:?} as drop {}", drop.item, drop.id);
    hotbar.0 = slots;
    drops.live.push(drop);
}

/// The walker's chest, from its local (physics) body centre: where a drop is
/// pulled to, a point in the body's frame in f64 (`world-frames` 10.4).
pub fn chest(origin: &pbd_core::world_frame::SimOrigin, walker: Vec3) -> DVec3 {
    let at = origin.with_radius(
        walker,
        origin.radius_at(walker) - f64::from(HALF_HEIGHT) + f64::from(drops::CHEST_M),
    );
    origin.to_world(at).pos
}

/// One frame of every drop. Those past their time go, and write nothing: a
/// load would not restore them either. On foot, the rest are pulled toward
/// the walker and picked up by the give order. A pickup is written before the
/// slots change; one the save refuses leaves the drop where it is.
#[allow(clippy::too_many_arguments)]
pub fn gather(
    time: Res<Time>,
    sun: Res<Sun>,
    walking: Option<Res<WalkingReadout>>,
    walkers: Query<&Transform, With<Walker>>,
    mut drops: ResMut<Drops>,
    mut hotbar: ResMut<Hotbar>,
    mut save: ResMut<WorldSave>,
    space: crate::SimSpace,
    mut picked: MessageWriter<crate::hotbar::PickedUp>,
) {
    let now = sun.clock.seconds;
    drops.live.retain(|drop| !drop.expired(now));
    let on_foot = walking.is_some_and(|readout| readout.active);
    let Some(walker) = walkers.iter().next().filter(|_| on_foot) else {
        return;
    };
    // The walker's body is local; drops are body-frame f64 points
    // (`world-frames` 10.4), so nothing here is rounded at the planet's scale.
    let chest = chest(&space.origin(), walker.translation);
    let dt = time.delta_secs();
    if let Some(nearest) = drops
        .live
        .iter()
        .map(|d| (d.position - chest).length())
        .reduce(f64::min)
    {
        trace!(
            "{} drops, nearest {nearest:.2} m from the chest",
            drops.live.len()
        );
    }
    let mut gone = Vec::new();
    for (index, drop) in drops.live.iter_mut().enumerate() {
        let mut moved = *drop;
        let mut slots = hotbar.0.clone();
        match drops::step(&mut moved, chest, dt, &mut slots) {
            Moved::Picked { taken } if save.joined() => {
                // A joined game asks the host, once, and changes nothing:
                // what it took comes back as the drop's news and the slots
                // (`multiplayer` design 23). A full pack does not ask.
                if taken > 0
                    && save.send_request(pbd_core::net::protocol::Request::Pick { drop: drop.id })
                {
                    debug!("asked the host for drop {}", drop.id);
                }
            }
            Moved::Picked { taken } => {
                // The magnet brought it in; whether it is picked up, and how
                // many, is the server's (`multiplayer` design 19), from the
                // slots as they stood. Its answer is the one kept.
                let (decided, left) = match save.decide_pick(drop.id, &hotbar.0) {
                    Ok(decided) => decided,
                    Err(refusal) => {
                        error!("pickup BLOCKED: drop {}: {refusal:?}", drop.id);
                        continue;
                    }
                };
                if decided != slots || left != moved.count {
                    warn!(
                        "SERVER_DISAGREES drop {}: the server left {left} where the magnet left {}",
                        drop.id, moved.count
                    );
                    slots = decided;
                    moved.count = left;
                }
                debug!("picked up {taken} of {:?} (drop {})", moved.item, moved.id);
                hotbar.0 = slots;
                if taken > 0 {
                    picked.write(crate::hotbar::PickedUp {
                        item: moved.item,
                        count: taken,
                    });
                }
                *drop = moved;
                if drop.count == 0 {
                    gone.push(index);
                }
            }
            Moved::Pulled => *drop = moved,
            Moved::Stayed => {}
        }
    }
    for index in gone.into_iter().rev() {
        drops.live.remove(index);
    }
}

/// A weapon's parts lying in the world, and how they are laid about its
/// middle.
pub type LaidModel = (Vec<(Handle<Mesh>, Handle<StandardMaterial>)>, Transform);

/// What each item's drop looks like: a block's prism, its faces' tiles in
/// its mesh, and the material they are drawn with; a light's card wears its
/// icon. An item with no look is not drawn, which is a missing picture rather
/// than a wrong one.
#[derive(Resource, Default)]
pub struct DropLooks {
    pub prisms: HashMap<Item, (Handle<Mesh>, Handle<StandardMaterial>)>,
    pub cards: HashMap<Item, Handle<StandardMaterial>>,
    /// A weapon lies as its own model (`survival-mode` design 16: a thrown
    /// spear lands as a drop), laid on its flat side about its middle by
    /// the transform: its parts' meshes and materials. Drawn in place of
    /// its card.
    pub models: HashMap<Item, LaidModel>,
}

/// Where in a texture each face of a prism is drawn from, as UV rectangles:
/// its top cap, its six sides and its lower cap, as the ground draws a block
/// (`inventory-grid` decision 7).
#[derive(Clone, Copy, Debug)]
pub struct PrismFaces {
    pub top: Rect,
    pub side: Rect,
    pub under: Rect,
}

impl Default for PrismFaces {
    /// The whole texture on every face.
    fn default() -> Self {
        let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
        Self {
            top: whole,
            side: whole,
            under: whole,
        }
    }
}

/// The drawn drop with this id.
#[derive(Component)]
pub struct DropView(pub u64);

/// A hex prism, [`drops::PRISM_RADIUS_M`] to its corners and
/// [`drops::PRISM_HALF_HEIGHT_M`] each way from its middle, standing on its
/// local Y. Each face takes its own rectangle of the texture: the caps fit it
/// round the hexagon, and each side is it stretched along its edge, its top
/// row at the top.
pub fn prism(faces: PrismFaces) -> Mesh {
    let at = |rect: Rect, u: f32, v: f32| {
        [
            rect.min.x + u * rect.width(),
            rect.min.y + v * rect.height(),
        ]
    };
    let (r, h) = (drops::PRISM_RADIUS_M, drops::PRISM_HALF_HEIGHT_M);
    let corner = |k: usize| {
        let a = k as f32 * std::f32::consts::TAU / 6.0;
        Vec2::new(a.cos(), a.sin())
    };
    let (mut positions, mut normals, mut uvs, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for (y, up, rect) in [(h, 1.0f32, faces.top), (-h, -1.0, faces.under)] {
        let base = positions.len() as u32;
        positions.push([0.0, y, 0.0]);
        normals.push([0.0, up, 0.0]);
        uvs.push(at(rect, 0.5, 0.5));
        for k in 0..6 {
            let c = corner(k);
            positions.push([c.x * r, y, c.y * r]);
            normals.push([0.0, up, 0.0]);
            uvs.push(at(rect, 0.5 + 0.5 * c.x, 0.5 + 0.5 * c.y));
        }
        for k in 0..6u32 {
            let (a, b) = (base + 1 + k, base + 1 + (k + 1) % 6);
            // Counter-clockwise seen from outside the cap.
            if up > 0.0 {
                indices.extend([base, b, a]);
            } else {
                indices.extend([base, a, b]);
            }
        }
    }
    for k in 0..6 {
        let (a, b) = (corner(k), corner(k + 1));
        let normal = (a + b).normalize();
        let base = positions.len() as u32;
        for (c, y, u, v) in [
            (a, h, 0.0, 0.0),
            (b, h, 1.0, 0.0),
            (b, -h, 1.0, 1.0),
            (a, -h, 0.0, 1.0),
        ] {
            positions.push([c.x * r, y, c.y * r]);
            normals.push([normal.x, 0.0, normal.y]);
            uvs.push(at(faces.side, u, v));
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Where a drop is drawn at time `t` s, in the render frame: its floating
/// point plus its bob along the local up, placed by `centre` (the planet's
/// centre in render space) in f64 before the cast. A prism turns about the
/// up; a card turns to face `eye`, upright.
fn pose(drop: &ItemDrop, centre: DVec3, t: f32, card: bool, eye: Option<Vec3>) -> Transform {
    let up64 = drop.up();
    let up = up64.as_vec3();
    let at = (centre + drop.position + up64 * f64::from(drop.bob(t))).as_vec3();
    let standing = Quat::from_rotation_arc(Vec3::Y, up);
    let rotation = match (card, eye) {
        (true, Some(eye)) => {
            let toward = eye - at;
            let flat = toward - up * toward.dot(up);
            match flat.try_normalize() {
                Some(facing) => {
                    Transform::from_translation(at)
                        .looking_to(-facing, up)
                        .rotation
                }
                None => standing,
            }
        }
        _ => Quat::from_axis_angle(up, drop.spin(t)) * standing,
    };
    Transform::from_translation(at).with_rotation(rotation)
}

/// Keep one drawn drop per live drop: spawn the new, move the rest, and let
/// the picked-up and the expired go.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    drops: Res<Drops>,
    looks: Option<Res<DropLooks>>,
    frame: Res<PlanetRenderFrame>,
    time: Res<Time>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut views: Query<(Entity, &DropView, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut card_shape: Local<Option<Handle<Mesh>>>,
) {
    let Some(looks) = looks else {
        return;
    };
    let card_mesh = card_shape
        .get_or_insert_with(|| {
            let side = 2.0 * drops::ICON_HALF_M;
            meshes.add(Rectangle::new(side, side))
        })
        .clone();
    let centre = frame.center;
    let eye = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| transform.translation());
    let t = time.elapsed_secs();
    let by_id: HashMap<u64, &ItemDrop> = drops.live.iter().map(|d| (d.id, d)).collect();
    let mut drawn = std::collections::HashSet::new();
    for (entity, view, mut transform) in &mut views {
        match by_id.get(&view.0) {
            Some(drop) => {
                let card =
                    !looks.models.contains_key(&drop.item) && looks.cards.contains_key(&drop.item);
                *transform = pose(drop, centre, t, card, eye);
                drawn.insert(view.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for drop in &drops.live {
        if drawn.contains(&drop.id) {
            continue;
        }
        if let Some((parts, laid)) = looks.models.get(&drop.item) {
            commands
                .spawn((
                    Name::new(format!("drop {}", drop.id)),
                    DropView(drop.id),
                    crate::field_light::LitByField,
                    crate::field_light::LitLikeTerrain,
                    pose(drop, centre, t, false, eye),
                    Visibility::default(),
                ))
                .with_children(|root| {
                    for (mesh, material) in parts {
                        root.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            *laid,
                        ));
                    }
                });
            continue;
        }
        let (mesh, material, card) =
            match (looks.cards.get(&drop.item), looks.prisms.get(&drop.item)) {
                (Some(card), _) => (card_mesh.clone(), card.clone(), true),
                (None, Some((mesh, material))) => (mesh.clone(), material.clone(), false),
                (None, None) => continue,
            };
        commands.spawn((
            Name::new(format!("drop {}", drop.id)),
            DropView(drop.id),
            crate::field_light::LitByField,
            // Lit as the terrain is: its own sun and shadows, not Bevy's
            // (`drop-lighting`).
            crate::field_light::LitLikeTerrain,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            pose(drop, centre, t, card, eye),
            Visibility::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::inventory::{CARRIED, Stack};
    use pbd_core::terrain::Material;

    const FEET: Vec3 = Vec3::new(0.0, 300.0, 0.0);

    fn app(drops: Vec<ItemDrop>, slots: Hotbar) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Sun::default())
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .insert_resource(Drops { live: drops })
            .insert_resource(slots)
            .insert_resource(WorldSave::memory_only())
            .add_message::<crate::hotbar::PickedUp>()
            .add_systems(Update, gather);
        app.world_mut().spawn((
            Walker,
            Transform::from_translation(FEET + Vec3::Y * HALF_HEIGHT),
        ));
        app
    }

    fn dirt(id: u64, at: Vec3, made_s: f64) -> ItemDrop {
        ItemDrop {
            id,
            item: Item::Block(Material::Dirt),
            count: 1,
            position: at.as_dvec3(),
            made_s,
        }
    }

    /// Drops floating in the world: the app's and the save's, as their lines
    /// would have made them (the server picks against the save's).
    fn seed(app: &mut App, drops: Vec<ItemDrop>) {
        app.world_mut()
            .resource_mut::<WorldSave>()
            .hold_drops(&drops);
        app.world_mut().resource_mut::<Drops>().live = drops;
    }

    fn now(app: &App) -> f64 {
        app.world().resource::<Sun>().clock.seconds
    }

    /// A drop beside the walker is picked up into the slots, and the drop is
    /// gone.
    #[test]
    fn a_drop_by_the_walker_is_picked_up() {
        let mut app = app(vec![], Hotbar::default());
        let t = now(&app);
        seed(&mut app, vec![dirt(0, FEET + Vec3::X * 0.5, t)]);
        app.update();
        assert!(app.world().resource::<Drops>().live.is_empty());
        let slots = &app.world().resource::<Hotbar>().0;
        assert_eq!(
            slots.get(0),
            Some(Stack::new(Item::Block(Material::Dirt), 1))
        );
    }

    /// With everything full it floats where it is, and nothing is taken.
    #[test]
    fn a_full_pack_leaves_it_floating() {
        let mut full = Hotbar::default();
        for k in 0..CARRIED {
            full.0.set(k, Some(Stack::new(Item::Fish(k as u16), 16)));
        }
        let mut app = app(vec![], full);
        let t = now(&app);
        let at = FEET + Vec3::X * 0.5;
        seed(&mut app, vec![dirt(3, at, t)]);
        for _ in 0..3 {
            app.update();
        }
        let live = &app.world().resource::<Drops>().live;
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].count, 1);
    }

    /// Far off, a drop stays put; past its time, it goes.
    #[test]
    fn a_far_drop_stays_and_an_old_one_goes() {
        let mut app = app(vec![], Hotbar::default());
        let t = now(&app);
        let far = FEET + Vec3::X * 10.0;
        app.world_mut().resource_mut::<Drops>().live =
            vec![dirt(1, far, t), dirt(2, far, t - drops::LIFE_S - 1.0)];
        app.update();
        let live = &app.world().resource::<Drops>().live;
        assert_eq!(live.len(), 1, "the old one went");
        assert_eq!(live[0].id, 1);
        assert_eq!(live[0].position, far.as_dvec3());
    }

    /// The prism is closed and every face points out: each triangle's
    /// winding agrees with its normal, and its corners reach the radius.
    #[test]
    fn the_prism_is_closed_and_faces_out() {
        let mesh = prism(PrismFaces::default());
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals");
        };
        let Some(Indices::U32(i)) = mesh.indices() else {
            panic!("indices");
        };
        assert_eq!(
            i.len(),
            3 * (12 + 12),
            "two caps of six and six sides of two"
        );
        for tri in i.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|k| Vec3::from(p[k as usize]));
            let face = (b - a).cross(c - a);
            assert!(
                face.dot(Vec3::from(n[tri[0] as usize])) > 0.0,
                "{tri:?} faces in"
            );
        }
        let reach = p
            .iter()
            .map(|v| Vec2::new(v[0], v[2]).length())
            .fold(0.0, f32::max);
        assert!((reach - drops::PRISM_RADIUS_M).abs() < 1e-5);
    }

    /// A drop is drawn where it floats, bobbing along its up, and a card
    /// turns to the eye.
    #[test]
    fn a_drop_is_drawn_where_it_floats() {
        let drop = dirt(0, FEET, 0.0);
        let still = pose(&drop, DVec3::ZERO, 0.0, false, None);
        let up = FEET.normalize();
        assert!(
            (still.translation - FEET).cross(up).length() < 1e-4,
            "along the up"
        );
        assert!((still.translation - FEET).length() <= drops::BOB_M + 1e-5);
        let eye = FEET + Vec3::X * 3.0;
        let card = pose(&drop, DVec3::ZERO, 0.0, true, Some(eye));
        let facing = card.rotation * Vec3::Z;
        assert!(
            facing.dot(Vec3::X) > 0.99,
            "the card's face is toward the eye"
        );
    }

    /// A new drop is named by the save's next id and scattered off the
    /// cell's centre.
    #[test]
    fn a_new_drop_takes_the_next_id() {
        let save = WorldSave::memory_only();
        let drop = Drops::make(&save, Item::Block(Material::Stone), FEET.as_dvec3(), 50.0);
        assert_eq!(drop.id, 0);
        assert_eq!(drop.count, 1);
        assert!(
            ((drop.position - FEET.as_dvec3()).length() - f64::from(drops::SCATTER_M)).abs() < 1e-4
        );
    }

    /// `world-frames` 10.6: a drop is a body-frame point, so a rebase of the
    /// local origin leaves it where it was, drawn where it was, and the pull
    /// toward a walker far from the planet's centre is continuous across it.
    #[test]
    fn a_drop_survives_a_rebase_unchanged() {
        use crate::planet::PlanetRenderFrame;
        use crate::sim_origin::{HOME, SimFrame, apply};
        use pbd_core::world_frame::{Rebase, SimOrigin};
        // The home planet's radius, off every axis, the origin near.
        let feet = DVec3::new(0.62, 0.41, -0.67).normalize() * 4436.4468;
        let origin = SimOrigin::new(HOME, (feet / 128.0).round() * 128.0);
        let local_feet = origin.to_local(pbd_core::world_frame::WorldPos::new(HOME, feet));
        let up = origin.up_at(local_feet);
        let mut app = app(vec![], Hotbar::default());
        app.insert_resource(SimFrame(origin));
        app.insert_resource(PlanetRenderFrame {
            center: -origin.origin,
            origin: DVec3::ZERO,
        });
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&mut Transform, With<Walker>>();
            let mut t = q.single_mut(app.world_mut()).unwrap();
            t.translation = local_feet + up * HALF_HEIGHT;
        }
        let t = now(&app);
        // In the magnet's reach, outside the pickup: it is pulled.
        let start = feet + up.as_dvec3() * 0.8 + DVec3::from(up.any_orthonormal_vector()) * 2.2;
        let mut drop = dirt(5, Vec3::ZERO, t);
        drop.position = start;
        seed(&mut app, vec![drop]);
        // The first frame's time step is zero.
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
        }
        let pulled = app.world().resource::<Drops>().live[0].position;
        let toward = (pulled - start).dot(chest(&origin, local_feet + up * HALF_HEIGHT) - start);
        assert!(toward > 0.0, "pulled toward the chest");
        let drawn = pose(
            &app.world().resource::<Drops>().live[0],
            -origin.origin,
            0.0,
            false,
            None,
        );
        let delta = DVec3::new(128.0, -128.0, 0.0);
        apply(
            app.world_mut(),
            Rebase {
                shift: delta.as_vec3(),
                delta,
            },
        );
        let after = app.world().resource::<Drops>().live[0].position;
        assert_eq!(
            after, pulled,
            "a rebase moves no drop in the planet's frame"
        );
        // The render frame moved with the origin: drawn where it was.
        let frame = *app.world().resource::<PlanetRenderFrame>();
        let redrawn = pose(
            &app.world().resource::<Drops>().live[0],
            frame.center,
            0.0,
            false,
            None,
        );
        assert!(
            (redrawn.translation - drawn.translation).length() < 1e-4,
            "{} {}",
            redrawn.translation,
            drawn.translation
        );
    }

    /// `drop-and-trash` design 7: an app that runs only the fall, on the
    /// real column tier at an inland cell, at 60 steps a second.
    fn fall_app(contact: crate::planet::PlanetContact, drops: Vec<ItemDrop>) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1.0 / 60.0),
            ))
            .insert_resource(contact)
            .insert_resource(Drops { live: drops })
            .init_resource::<Falling>()
            .init_resource::<crate::walking::PlayerStructures>()
            .add_systems(Update, settle);
        app
    }

    /// An inland cell's middle and the radius of its ground.
    fn inland() -> (u32, DVec3) {
        let (_, dir) = crate::planet::PlanetContact::test_flat_land(5);
        let key = pbd_core::roads::nearest_key(dir).expect("a cell");
        let up = pbd_core::cell_key::key_direction(key)
            .expect("a direction")
            .as_dvec3()
            .normalize();
        (key, up)
    }

    fn ground(contact: &crate::planet::PlanetContact, up: DVec3) -> f64 {
        contact
            .stand((up * f64::from(crate::planet::planet_radius() + 200.0)).as_vec3())
            .floor_precise
    }

    fn rested(app: &App) -> f64 {
        app.world().resource::<Drops>().live[0].position.length()
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
        }
    }

    /// A drop made 6 m over the ground falls and rests on it.
    #[test]
    fn a_drop_over_air_falls_to_the_ground() {
        let (_, up) = inland();
        let (_, contact) = crate::planet::test_ground(up.as_vec3());
        let floor = ground(&contact, up);
        let mut drop = dirt(0, Vec3::ZERO, 0.0);
        drop.position = up * (floor + 6.0);
        let mut app = fall_app(contact, vec![drop]);
        run(&mut app, 120);
        let r = rested(&app);
        assert!(
            (r - (floor + drops::REST_M)).abs() < 1e-3,
            "rested {} over the floor",
            r - floor
        );
        assert!(app.world().resource::<Falling>().resting.contains_key(&0));
    }

    /// The block under a resting drop dug away: the drop is asked again and
    /// falls onto the next block down.
    #[test]
    fn digging_under_a_resting_drop_makes_it_fall() {
        let (key, up) = inland();
        let (_, contact) = crate::planet::test_ground(up.as_vec3());
        let floor = ground(&contact, up);
        let mut drop = dirt(0, Vec3::ZERO, 0.0);
        drop.position = up * (floor + drops::REST_M);
        let mut app = fall_app(contact, vec![drop]);
        run(&mut app, 5);
        assert!((rested(&app) - (floor + drops::REST_M)).abs() < 1e-3);
        let top = pbd_core::column::layer_at(
            (floor - f64::from(crate::planet::planet_radius()) - 0.5) as f32,
        )
        .expect("a layer");
        let mut edits = pbd_core::edits::Edits::new();
        edits.set(pbd_core::edits::Edit {
            cell: key,
            layer: top as u16,
            material: Material::Air,
        });
        let (_, dug) = crate::planet::test_ground_with(up.as_vec3(), &edits);
        let lower = ground(&dug, up);
        assert!(lower < floor - 0.5, "the dig lowered the ground");
        app.insert_resource(dug);
        run(&mut app, 60);
        assert!((rested(&app) - (lower + drops::REST_M)).abs() < 1e-3);
    }

    /// A drop over a built floor rests on it, not on the ground under it.
    #[test]
    fn a_drop_rests_on_a_built_floor() {
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Surface};
        let (_, up) = inland();
        let (_, contact) = crate::planet::test_ground(up.as_vec3());
        let floor = ground(&contact, up);
        let y = up.as_vec3();
        let x = y.any_orthonormal_vector();
        let z = x.cross(y);
        let square = vec![
            Vec2::new(-2.0, -2.0),
            Vec2::new(2.0, -2.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(-2.0, 2.0),
        ];
        let deck = BuildingSolids {
            frame: Frame {
                origin: (up * floor).as_vec3(),
                x,
                y,
                z,
            },
            reach_m: 3.0,
            solids: Vec::new(),
            roof_plan: Vec::new(),
            surfaces: vec![Surface::Platform {
                outline: square,
                top: 2.0,
            }],
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 2.0,
            furniture: Vec::new(),
        };
        let mut drop = dirt(0, Vec3::ZERO, 0.0);
        drop.position = up * (floor + 6.0);
        let mut app = fall_app(contact, vec![drop]);
        app.insert_resource(crate::walking::PlayerStructures(vec![deck]));
        run(&mut app, 120);
        assert!((rested(&app) - (floor + 2.0 + drops::REST_M)).abs() < 0.01);
        // The floor taken away: it falls on to the ground.
        app.insert_resource(crate::walking::PlayerStructures(Vec::new()));
        run(&mut app, 120);
        assert!((rested(&app) - (floor + drops::REST_M)).abs() < 1e-3);
    }
}
