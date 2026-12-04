//! A dead world's ruins drawn (`intro-cutscene` design 23y, Necromoria's
//! ruins): where `pbd_core::ruins` says they stand on the live planet, only
//! while that planet is one the data names.
//!
//! A ruined house is the building planner's pieces cut broken
//! (`building::cut::cut_ruin`), drawn as a player's building is: the town
//! textures, field-lit like the terrain. Windmills, poles, the water mill and
//! the saw are the game's baked props (`power_props.glb`,
//! `automation_props.glb`), tinted rust by their material and never rebuilt.
//! Dead trees are the tree kit's own oak with its leaves left out, made once
//! when the ruins are first shown.
//!
//! Nothing here is saved. On any switch of the live generator every ruin
//! goes and the sites are worked out again for the new world, on a thread.
//! A site near the eye is cut on a thread and fades in through the terrain's
//! screen-door; one gone past its range fades out and goes.

use crate::field_light::{
    BakedField, Faded, LitByField, LitLikeTerrain, RoomLights, UNBAKED, UNBAKED_BEFORE,
};
use crate::planet::{PlanetRenderFrame, generator_version, planet_radius, terrain_config};
use crate::towns::TownRoot;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_core::building::Cells;
use pbd_core::building::presets::Presets;
use pbd_core::ruins::{self, Item, Kind, RuinsData, Site};
use pbd_core::settlement::pieces::{MeshBuf, Meshes};
use std::collections::BTreeMap;
use std::sync::Arc;

const POWER_PROPS: &[u8] = include_bytes!("../../../assets/models/props/power_props.glb");
const AUTOMATION_PROPS: &[u8] = include_bytes!("../../../assets/models/props/automation_props.glb");
const POWER_PROPS_RON: &str = include_str!("../../../assets/models/props/power_props.ron");
const AUTOMATION_PROPS_RON: &str =
    include_str!("../../../assets/models/props/automation_props.ron");
const RUIN_TOWERS: &[u8] = include_bytes!("../../../assets/models/props/ruin_towers.glb");
const RUIN_TOWERS_RON: &str = include_str!("../../../assets/models/props/ruin_towers.ron");

/// How far past its range a shown site is kept before it fades, m.
const MARGIN_M: f32 = 40.0;
/// How long a site fades in or out, s.
const FADE_S: f32 = 0.8;
/// How often the sites in range are looked for, s.
const LOOK_S: f32 = 0.25;
/// How far round a house's middle its cells are fetched, m.
const HOUSE_REACH_M: f32 = 16.0;
/// Where the sails' hub is on the windmill, and the wheel's axle on the
/// mill house, in the model's frame (`tools/art/power_props.py`; the
/// same points `desktop::power` turns them about).
const HUB: Vec3 = Vec3::new(0.0, 4.1, 1.05);
const AXLE: Vec3 = Vec3::new(1.8, 0.9, 0.0);
/// The oak's variants a dead tree is made from, and how much bigger it
/// stands than the kit's.
const TREE_VARIANTS: u32 = 4;
const TREE_SCALE: f32 = 1.25;
/// The broken wood of a snapped tree.
const WOOD: &str = "timber_weathered";
const BARK: &str = "bark";

/// One baked mesh's row in a props table.
#[derive(Clone, Debug, serde::Deserialize)]
struct PropRow {
    model: String,
    texture: String,
}

/// A part of a ruin's model: a mesh, its material, where it sits in the
/// model's frame, and its points there (for where it rests on the ground).
#[derive(Clone)]
struct Part {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    at: Transform,
    points: Arc<Vec<Vec3>>,
}

/// The ruins' looks, made once.
#[derive(Resource)]
struct RuinLooks {
    /// Each model's parts by name: windmill, pole, water_mill, saw.
    models: BTreeMap<&'static str, Vec<Part>>,
    /// The dead trees, whole and snapped, a variant each.
    whole: Vec<Vec<Part>>,
    snapped: Vec<Vec<Part>>,
    /// The houses' town textures under the dead world's dust, by texture.
    dust: BTreeMap<String, Handle<StandardMaterial>>,
}

/// The ruins of the live planet.
#[derive(Resource)]
pub struct Ruins {
    data: Arc<RuinsData>,
    presets: Arc<Presets>,
    /// The generator the sites are for, and its switch count.
    generator: Option<(u32, u64)>,
    sites: Vec<Site>,
    finding: Option<(u32, u64, Task<Vec<Site>>)>,
    cutting: Option<(usize, u64, Task<Option<Cut>>)>,
    shown: BTreeMap<usize, Entity>,
    since: f32,
}

impl Default for Ruins {
    fn default() -> Self {
        let data = RuinsData::shipped();
        let presets = Presets::shipped();
        data.validate(&presets)
            .unwrap_or_else(|e| panic!("assets/config/ruins.ron: {e}"));
        Self {
            data: Arc::new(data),
            presets: Arc::new(presets),
            generator: None,
            sites: Vec::new(),
            finding: None,
            cutting: None,
            shown: BTreeMap::new(),
            since: 0.0,
        }
    }
}

impl Ruins {
    /// The sites of the live world, once worked out.
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }
}

/// A site cut: its pieces, and each ruined house's meshes.
struct Cut {
    items: Vec<Item>,
    houses: Vec<Meshes>,
}

/// A ruin site drawn.
#[derive(Component)]
pub struct RuinRoot {
    pub site: usize,
    pub leaving: bool,
}

/// Each ruined house of `items` cut on the live planet: its cells fetched
/// round it, charted and cut broken.
fn cut_houses(
    items: &[Item],
    presets: &Presets,
    kits: &pbd_core::settlement::Kits,
    repeat: &dyn Fn(&str) -> f32,
) -> Vec<Meshes> {
    let radius = planet_radius();
    let mut out = Vec::new();
    for item in items {
        let Kind::House { preset, kit } = &item.kind else {
            continue;
        };
        let Some(preset) = presets.get(preset) else {
            continue;
        };
        let patch = crate::builds::patch_round(item.direction, HOUSE_REACH_M);
        let Some(at) = patch.nearest(item.direction) else {
            continue;
        };
        let turn = (item.seed % 6) as usize;
        let ground = crate::builds::ground_layer;
        let pieces = match ruins::ruined_pieces(&patch, at, turn, preset, kit, &ground) {
            Ok(p) => p,
            Err(why) => {
                warn!("RUINS a house did not chart: {why}");
                continue;
            }
        };
        let cells = Cells::new(&patch);
        let refs: Vec<_> = pieces.iter().collect();
        if let Some(c) = pbd_core::building::cut::cut_ruin(
            &cells,
            patch.keys[at],
            &refs,
            kits,
            repeat,
            radius,
            &ground,
            item.seed,
        ) {
            out.push(c.meshes);
        }
    }
    out
}

fn read_props(
    glb: &[u8],
    ron_text: &str,
) -> Result<BTreeMap<String, (crate::models::BakeMesh, String)>, String> {
    let rows: Vec<PropRow> = ron::from_str(ron_text).map_err(|e| e.to_string())?;
    let meshes = crate::models::read_glb(glb)?;
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("no mesh {}", row.model))?;
            Ok((row.model, (mesh, row.texture)))
        })
        .collect()
}

/// A material of a town texture tinted, shared by every part that wears it.
fn tinted(
    world: &mut World,
    cache: &mut BTreeMap<String, Handle<StandardMaterial>>,
    texture: &str,
    tint: (f32, f32, f32),
) -> Handle<StandardMaterial> {
    if let Some(h) = cache.get(texture) {
        return h.clone();
    }
    let image = crate::towns::texture(world.resource::<AssetServer>(), texture);
    let handle = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: Color::srgb(tint.0, tint.1, tint.2),
            base_color_texture: Some(image),
            perceptual_roughness: 0.95,
            ..default()
        });
    cache.insert(texture.to_string(), handle.clone());
    handle
}

/// A triangle list as a mesh.
fn tris_mesh(tris: &ruins::Tris, scale: f32) -> (Mesh, Vec<Vec3>) {
    let buf = MeshBuf {
        positions: tris
            .iter()
            .map(|t| (Vec3::from(t.0) * scale).to_array())
            .collect(),
        normals: tris.iter().map(|t| t.1).collect(),
        uvs: tris.iter().map(|t| t.2).collect(),
    };
    let points = buf.positions.iter().map(|p| Vec3::from(*p)).collect();
    (crate::towns::to_mesh(&buf), points)
}

fn load_looks(world: &mut World) -> RuinLooks {
    let data = world.resource::<Ruins>().data.clone();
    let mut rust = BTreeMap::new();
    let mut dead = BTreeMap::new();
    let mut baked =
        read_props(POWER_PROPS, POWER_PROPS_RON).unwrap_or_else(|e| panic!("power_props: {e}"));
    baked.extend(
        read_props(AUTOMATION_PROPS, AUTOMATION_PROPS_RON)
            .unwrap_or_else(|e| panic!("automation_props: {e}")),
    );
    let mut part = |world: &mut World, name: &str, at: Transform| -> Option<Part> {
        let (mesh, texture) = baked.get(name)?.clone();
        let points = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
        let material = tinted(world, &mut rust, &texture, data.rust);
        Some(Part {
            mesh: world.resource_mut::<Assets<Mesh>>().add(mesh.to_mesh()),
            material,
            at,
            points: Arc::new(points),
        })
    };
    let mut models: BTreeMap<&'static str, Vec<Part>> = BTreeMap::new();
    let still = Transform::IDENTITY;
    // The sails stuck where they stopped, a little off square.
    let sails = Transform::from_translation(HUB).with_rotation(Quat::from_rotation_z(0.35));
    let wheel = Transform::from_translation(AXLE).with_rotation(Quat::from_rotation_x(0.6));
    for (model, parts) in [
        (
            "windmill",
            vec![
                ("windmill_foot", still),
                ("windmill_tower", still),
                ("windmill_cap", still),
                ("windmill_sails", sails),
                ("windmill_hub", sails),
            ],
        ),
        (
            "pole",
            vec![
                ("power_pole", still),
                ("power_pole_arm", still),
                ("power_pole_insulators", still),
            ],
        ),
        (
            "water_mill",
            vec![
                ("water_mill_house", still),
                ("water_mill_frame", still),
                ("water_mill_roof", still),
                ("water_mill_wheel", wheel),
                ("water_mill_axle", wheel),
            ],
        ),
        (
            "saw",
            vec![
                ("saw_bench", still),
                ("saw_blade", still),
                ("saw_motor", still),
            ],
        ),
    ] {
        let made: Vec<Part> = parts
            .into_iter()
            .filter_map(|(name, at)| part(world, name, at))
            .collect();
        models.insert(model, made);
    }
    let mut trees = |snapped: bool, world: &mut World| -> Vec<Vec<Part>> {
        (0..TREE_VARIANTS)
            .map(|v| {
                let model = pbd_core::tree_kit::build(pbd_core::tree_kit::Species::Oak, v);
                let snap = snapped.then(|| (1.0 + 0.25 * v as f32, 77 + v));
                let (bark, wood) = ruins::dead_trunk(&model, snap);
                let mut parts = Vec::new();
                for (tris, texture) in [(bark, BARK), (wood, WOOD)] {
                    if tris.is_empty() {
                        continue;
                    }
                    let (mesh, points) = tris_mesh(&tris, TREE_SCALE);
                    let material = tinted(world, &mut dead, texture, data.dead_wood);
                    parts.push(Part {
                        mesh: world.resource_mut::<Assets<Mesh>>().add(mesh),
                        material,
                        at: Transform::IDENTITY,
                        points: Arc::new(points),
                    });
                }
                parts
            })
            .collect()
    };
    let whole = trees(false, world);
    let snapped = trees(true, world);
    // The broken tower (design 29): its stump, and its shaft fallen along
    // the turn in two lengths, a little sunk, under the houses' dust.
    let towers =
        read_props(RUIN_TOWERS, RUIN_TOWERS_RON).unwrap_or_else(|e| panic!("ruin_towers: {e}"));
    let mut dust = BTreeMap::new();
    // three towers, by the piece's seed: a stump with its shaft fallen in
    // two lengths; a tall stump, its shaft and an L of broken wall; a low
    // stump, a short length and a wall
    for (model, pieces) in [
        (
            "tower_a",
            vec![
                ("tower_stump", Transform::IDENTITY),
                (
                    "tower_shaft_long",
                    Transform::from_xyz(4.6, -0.4, 0.6).with_rotation(Quat::from_rotation_y(0.12)),
                ),
                (
                    "tower_shaft_short",
                    Transform::from_xyz(19.8, -0.5, 3.2)
                        .with_rotation(Quat::from_rotation_y(-0.35)),
                ),
            ],
        ),
        (
            "tower_b",
            vec![
                ("tower_stump_tall", Transform::IDENTITY),
                (
                    "tower_shaft_long",
                    Transform::from_xyz(-4.4, -0.4, -1.0).with_rotation(Quat::from_rotation_y(2.9)),
                ),
                (
                    "ruin_wall_l",
                    Transform::from_xyz(2.0, 0.0, 5.0).with_rotation(Quat::from_rotation_y(0.4)),
                ),
            ],
        ),
        (
            "tower_c",
            vec![
                ("tower_stump_low", Transform::IDENTITY),
                (
                    "tower_shaft_short",
                    Transform::from_xyz(0.5, -0.5, 4.2).with_rotation(Quat::from_rotation_y(1.4)),
                ),
                (
                    "ruin_wall_l",
                    Transform::from_xyz(-6.0, 0.0, -9.0).with_rotation(Quat::from_rotation_y(-0.7)),
                ),
            ],
        ),
        ("hall", vec![("ruin_hall", Transform::IDENTITY)]),
    ] {
        let mut made = Vec::new();
        for (name, at) in pieces {
            let Some((mesh, texture)) = towers.get(name).cloned() else {
                continue;
            };
            let points = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
            let material = tinted(world, &mut dust, &texture, data.dust);
            made.push(Part {
                mesh: world.resource_mut::<Assets<Mesh>>().add(mesh.to_mesh()),
                material,
                at,
                points: Arc::new(points),
            });
        }
        models.insert(model, made);
    }
    RuinLooks {
        models,
        whole,
        snapped,
        dust,
    }
}

/// Where the viewer is in the planet's frame: the active camera.
fn viewer(world: &mut World) -> Option<Vec3> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>();
    cameras
        .iter(world)
        .find(|(c, _)| c.is_active)
        .map(|(_, at)| (at.translation().as_dvec3() - centre).as_vec3())
}

/// How a piece stands: its rotation on the planet, and where its model's
/// origin is (planet-local), so its lowest point is `sink_m` under the
/// ground at its foot.
fn stance(item: &Item, parts: &[Part], scale: f32) -> (Quat, Vec3) {
    let up = item.direction.normalize();
    let base = Quat::from_rotation_arc(Vec3::Y, up);
    let local = Quat::from_rotation_y(item.yaw) * Quat::from_rotation_x(item.lean);
    let lowest = parts
        .iter()
        .flat_map(|p| {
            p.points
                .iter()
                .map(move |q| (local * p.at.transform_point(*q * scale)).y)
        })
        .fold(0.0f32, f32::min);
    let ground = crate::planet::surface_height(up);
    let foot = up * (planet_radius() + ground - item.sink_m - lowest);
    (base * local, foot)
}

/// Spawn a site's cut under one root, faded out, to fade in.
fn spawn_site(world: &mut World, site: usize, cut: Cut) -> Entity {
    let centre = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let root = world
        .spawn((
            Name::new("Ruin"),
            RuinRoot {
                site,
                leaving: false,
            },
            TownRoot,
            LitByField,
            LitLikeTerrain,
            Faded(1.0),
            Transform::from_translation(centre),
            Visibility::default(),
        ))
        .id();
    // The houses: the planner's pieces, as a player's building is drawn,
    // under the dust.
    let mut looks = world.remove_resource::<RuinLooks>().expect("looks loaded");
    let dust = world.resource::<Ruins>().data.dust;
    for meshes in &cut.houses {
        for (name, buf) in meshes {
            let n = buf.positions.len();
            let mesh = crate::towns::to_mesh(buf)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![UNBAKED; n])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![UNBAKED_BEFORE; n]);
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
            let material = tinted(world, &mut looks.dust, name, dust);
            let child = world
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::default(),
                    BakedField::default(),
                    RoomLights(Vec::new()),
                ))
                .id();
            world.entity_mut(root).add_child(child);
        }
    }
    // The props and the dead trees, each standing on its ground.
    for item in &cut.items {
        let (parts, scale): (&[Part], f32) = match &item.kind {
            Kind::House { .. } => continue,
            Kind::Windmill { .. } => (&looks.models["windmill"], 1.0),
            Kind::Pole => (&looks.models["pole"], 1.0),
            Kind::Tower => (
                &looks.models[["tower_a", "tower_b", "tower_c"][(item.seed % 3) as usize]],
                1.0,
            ),
            Kind::Hall => (&looks.models["hall"], 1.0),
            Kind::WaterMill => (&looks.models["water_mill"], 1.0),
            Kind::Saw => (&looks.models["saw"], 1.0),
            Kind::Trunk { snapped } => {
                let set = if *snapped {
                    &looks.snapped
                } else {
                    &looks.whole
                };
                (&set[(item.seed as usize) % set.len()], 1.0)
            }
        };
        let (rotation, foot) = stance(item, parts, scale);
        let holder = world
            .spawn((
                Transform::from_translation(foot).with_rotation(rotation),
                Visibility::default(),
            ))
            .id();
        world.entity_mut(root).add_child(holder);
        for part in parts {
            let child = world
                .spawn((
                    Mesh3d(part.mesh.clone()),
                    MeshMaterial3d(part.material.clone()),
                    part.at,
                ))
                .id();
            world.entity_mut(holder).add_child(child);
        }
    }
    world.insert_resource(looks);
    root
}

/// Keep the live planet's ruins: worked out again on a switch of world,
/// cut and shown near the eye, faded in and out.
pub fn sync(world: &mut World) {
    if !world.contains_resource::<Ruins>() {
        world.init_resource::<Ruins>();
    }
    let dt = world.resource::<Time>().delta_secs();
    let generator = generator_version();
    let epoch = crate::planet::terrain_epoch();
    // A switch of world: everything goes, and the sites are found again.
    let stale = world.resource::<Ruins>().generator != Some((generator, epoch));
    if stale
        && world
            .resource::<Ruins>()
            .finding
            .as_ref()
            .is_none_or(|(g, e, _)| (*g, *e) != (generator, epoch))
    {
        let shown: Vec<Entity> = std::mem::take(&mut world.resource_mut::<Ruins>().shown)
            .into_values()
            .collect();
        for e in shown {
            if let Ok(e) = world.get_entity_mut(e) {
                e.despawn();
            }
        }
        let mut leaving = world.query_filtered::<Entity, With<RuinRoot>>();
        let all: Vec<Entity> = leaving.iter(world).collect();
        for e in all {
            world.entity_mut(e).despawn();
        }
        let mut ruins = world.resource_mut::<Ruins>();
        ruins.sites.clear();
        ruins.cutting = None;
        ruins.generator = None;
        let data = ruins.data.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let started = std::time::Instant::now();
            let found = ruins::sites(generator, terrain_config(), &data);
            if !found.is_empty() {
                info!(
                    "RUINS {} sites on generator {generator} in {:.0} ms",
                    found.len(),
                    started.elapsed().as_secs_f64() * 1e3
                );
            }
            found
        });
        ruins.finding = Some((generator, epoch, task));
    }
    // The sites found.
    let found = {
        let mut ruins = world.resource_mut::<Ruins>();
        match ruins.finding.as_mut() {
            Some((g, e, task)) => block_on(future::poll_once(task)).map(|s| (*g, *e, s)),
            None => None,
        }
    };
    if let Some((g, e, sites)) = found {
        let mut ruins = world.resource_mut::<Ruins>();
        ruins.finding = None;
        if (g, e) == (generator, epoch) {
            ruins.sites = sites;
            ruins.generator = Some((g, e));
        }
    }
    // Fades.
    let step = dt / FADE_S;
    let mut roots = world.query::<(Entity, &RuinRoot, &mut Faded)>();
    let mut gone = Vec::new();
    for (entity, root, mut faded) in roots.iter_mut(world) {
        let goal = if root.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if root.leaving && faded.0 >= 1.0 {
            gone.push(entity);
        }
    }
    for e in gone {
        world.entity_mut(e).despawn();
    }
    if world.resource::<Ruins>().generator != Some((generator, epoch)) {
        return;
    }
    // A cut finished: it stands.
    let done = {
        let mut ruins = world.resource_mut::<Ruins>();
        match ruins.cutting.as_mut() {
            Some((site, e, task)) => block_on(future::poll_once(task)).map(|c| (*site, *e, c)),
            None => None,
        }
    };
    if let Some((site, e, cut)) = done {
        world.resource_mut::<Ruins>().cutting = None;
        if let Some(cut) = cut.filter(|_| e == epoch) {
            if !world.contains_resource::<RuinLooks>() {
                let looks = load_looks(world);
                world.insert_resource(looks);
            }
            let at = pbd_core::geo::lat_lon(world.resource::<Ruins>().sites[site].direction);
            info!(
                "RUINS site {site} at {:.4} {:.4} stands: {} pieces, {} houses",
                at.lat.to_degrees(),
                at.lon.to_degrees(),
                cut.items.len(),
                cut.houses.len()
            );
            let root = spawn_site(world, site, cut);
            world.resource_mut::<Ruins>().shown.insert(site, root);
        }
    }
    {
        let mut ruins = world.resource_mut::<Ruins>();
        ruins.since += dt;
        if ruins.since < LOOK_S {
            return;
        }
        ruins.since = 0.0;
    }
    let Some(eye) = viewer(world) else {
        return;
    };
    let radius = planet_radius();
    let (near, far): (Vec<usize>, Vec<usize>) = {
        let ruins = world.resource::<Ruins>();
        let shown_m = ruins.data.shown_m;
        let distance = |i: usize| ruins.sites[i].direction.normalize() * radius - eye;
        let near = (0..ruins.sites.len())
            .filter(|&i| distance(i).length() <= shown_m && !ruins.shown.contains_key(&i))
            .collect();
        let far = ruins
            .shown
            .keys()
            .copied()
            .filter(|&i| distance(i).length() > shown_m + MARGIN_M)
            .collect();
        (near, far)
    };
    for i in far {
        if let Some(e) = world.resource_mut::<Ruins>().shown.remove(&i)
            && let Some(mut root) = world.get_mut::<RuinRoot>(e)
        {
            root.leaving = true;
        }
    }
    // The nearest site not yet shown is cut, one at a time.
    if world.resource::<Ruins>().cutting.is_some() {
        return;
    }
    let Some(&site) = near.iter().min_by(|&&a, &&b| {
        let ruins = world.resource::<Ruins>();
        let d = |i: usize| (ruins.sites[i].direction.normalize() * radius - eye).length();
        d(a).total_cmp(&d(b))
    }) else {
        return;
    };
    let kits = crate::builds::kits_in(world);
    let repeat = crate::towns::repeat_in(world);
    let (data, presets, s) = {
        let ruins = world.resource::<Ruins>();
        (ruins.data.clone(), ruins.presets.clone(), ruins.sites[site])
    };
    let task = AsyncComputeTaskPool::get().spawn(async move {
        if crate::planet::terrain_epoch() != epoch {
            return None;
        }
        let cfg = terrain_config();
        let items = ruins::lay(&s, cfg, &data);
        let houses = cut_houses(&items, &presets, &kits, &repeat);
        Some(Cut { items, houses })
    });
    world.resource_mut::<Ruins>().cutting = Some((site, epoch, task));
}

#[cfg(test)]
mod tests;
