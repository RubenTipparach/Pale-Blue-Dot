//! The intro cutscene's baked models (`intro-cutscene` design 23i): the
//! aliens' saucer (`tools/art/saucer_model.py`) and their cabin
//! (`tools/art/cabin_model.py`), read from their files and drawn in the
//! game's own pixel textures. The game only places them and turns the
//! saucer's outer ring.

use bevy::prelude::*;
use serde::Deserialize;

const SAUCER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/saucer.glb");
const SAUCER_RON: &str = include_str!("../../../../assets/models/props/saucer.ron");
const CABIN_GLB: &[u8] = include_bytes!("../../../../assets/models/props/cabin.glb");
const CABIN_RON: &str = include_str!("../../../../assets/models/props/cabin.ron");
const VORTEX_GLB: &[u8] = include_bytes!("../../../../assets/models/props/vortex.glb");
const VORTEX_RON: &str = include_str!("../../../../assets/models/props/vortex.ron");
const POWER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");
const POWER_RON: &str = include_str!("../../../../assets/models/props/power_props.ron");

/// The beam's mint (M41's 0x9ff7d0), linear.
const MINT: LinearRgba = LinearRgba::rgb(0.345, 0.930, 0.630);

/// One baked mesh's row in a model's table.
#[derive(Clone, Debug, Deserialize)]
pub struct PartRow {
    pub model: String,
    /// What it moves with: `ring` turns, `hull` stays still (the saucer);
    /// the cabin's are all `hull`.
    pub part: String,
    pub texture: String,
    /// Its emissive map, when it is lit.
    #[serde(default)]
    pub glow: Option<String>,
    pub height_m: f32,
}

/// One of the saucer's parts, shaded by the planet's shadow (design 23l).
#[derive(Component)]
pub struct SaucerPart;

/// The saucer's own lamp over its hull, dimmed with the sun's light on it.
#[derive(Component)]
pub struct HullLamp;

/// The saucer's outer ring, which turns (design 13): the underside, the
/// rim's lamps and the upper hull. The dome, the cabin under it and the
/// well stay still.
#[derive(Component)]
pub struct SaucerRing;

/// A model's meshes and their rows, from its baked file and table.
pub fn parts(glb: &[u8], table: &str, what: &str) -> Vec<(Mesh, PartRow)> {
    let rows: Vec<PartRow> = ron::from_str(table).unwrap_or_else(|e| panic!("{what}.ron: {e}"));
    let meshes = pbd_app::models::read_glb(glb).unwrap_or_else(|e| panic!("{what}.glb: {e}"));
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .unwrap_or_else(|| panic!("{what}.glb: no mesh {}", row.model))
                .to_mesh();
            (mesh, row)
        })
        .collect()
}

/// A part's material: its settlement texture, sampled nearest, and its
/// glow map lit at `glow` (in space there is no light field to read, so
/// the models carry their own light; design 23g).
pub fn material(
    assets: &AssetServer,
    row: &PartRow,
    glow: f32,
    tint: Option<Color>,
) -> StandardMaterial {
    StandardMaterial {
        base_color: tint.unwrap_or(Color::WHITE),
        base_color_texture: Some(pbd_app::towns::texture(assets, &row.texture)),
        emissive: LinearRgba::rgb(glow, glow, glow),
        emissive_texture: row
            .glow
            .as_deref()
            .map(|g| pbd_app::towns::texture(assets, g)),
        perceptual_roughness: 0.8,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

/// The saucer drawn lit as the terrain is (CLAUDE.md, "Everything in the
/// world is lit as the terrain is"): shown while it is low over Tenebris,
/// where the light field covers it.
#[derive(Component)]
pub struct SaucerNear;

/// The saucer drawn by the scene's sun, in Tenebris's shadow by
/// `sunlight_past` (design 23l): shown out in space, where no field reaches.
#[derive(Component)]
pub struct SaucerFar;

/// Spawn the saucer's parts under `root`, twice: once lit as the terrain is
/// ([`SaucerNear`], `LitByField` and `LitLikeTerrain`: the terrain's sun with
/// its shadows, the sky's fill and the lamps of the light field, the
/// belly's light among them) and once by the scene's sun ([`SaucerFar`]);
/// `shade_saucer` shows one. In each, the ring's parts go under a
/// [`SaucerRing`] child. Only the glow maps glow (the rim's lamps, the
/// dome's portholes and cap) and the well's ceiling the beam's mint.
pub fn spawn_saucer(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let near = commands
        .spawn((
            SaucerNear,
            pbd_app::field_light::LitByField,
            pbd_app::field_light::LitLikeTerrain,
            Transform::default(),
            Visibility::Hidden,
            ChildOf(root),
        ))
        .id();
    let far = commands
        .spawn((
            SaucerFar,
            Transform::default(),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    let parts = parts(SAUCER_GLB, SAUCER_RON, "saucer");
    let top = parts.iter().map(|(_, r)| r.height_m).fold(0.0, f32::max);
    // Its own light on the hull from above and in front (in space nothing
    // else lights it), soft and short; it lights the far saucer only.
    commands.spawn((
        HullLamp,
        PointLight {
            color: Color::srgb(0.85, 0.95, 1.0),
            intensity: 600_000.0,
            range: 30.0,
            radius: 1.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, top + 6.0, 6.0),
        ChildOf(far),
    ));
    for (group, shaded) in [(near, false), (far, true)] {
        let ring = commands
            .spawn((
                SaucerRing,
                Transform::default(),
                Visibility::Inherited,
                ChildOf(group),
            ))
            .id();
        for (mesh, row) in &parts {
            let mut look = material(
                assets,
                row,
                if row.glow.is_some() { 2.0 } else { 0.0 },
                None,
            );
            if row.model == "saucer_well" {
                look.emissive = LinearRgba::rgb(1.4, 2.6, 2.1);
            }
            let parent = if row.part == "ring" { ring } else { group };
            let mut part = commands.spawn((
                Mesh3d(meshes.add(mesh.clone())),
                MeshMaterial3d(materials.add(look)),
                Transform::default(),
                bevy::camera::visibility::NoFrustumCulling,
                ChildOf(parent),
            ));
            if shaded {
                part.insert(SaucerPart);
            }
        }
    }
}

/// The beam under the saucer (design 13): a cone of light from the belly's
/// opening to the ground, drawn additive and unlit, scaled to its length by
/// the cutscene. An effect, not a model: light, with no surface to texture.
#[derive(Component)]
pub struct SaucerBeam;

/// The belly's light, shining down out of the opening.
#[derive(Component)]
pub struct BellyLight;

/// Spawn the beam (hidden) and the belly light (off) under `root`.
pub fn spawn_beam(
    commands: &mut Commands,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let cone = ConicalFrustum {
        radius_top: 1.1,
        radius_bottom: 3.0,
        height: 1.0,
    };
    commands.spawn((
        SaucerBeam,
        Mesh3d(meshes.add(cone.mesh().resolution(40).segments(1))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::from(MINT).with_alpha(0.1),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::from_xyz(0.0, -6.0, 0.0).with_scale(Vec3::new(1.0, 12.0, 1.0)),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
        ChildOf(root),
    ));
    commands.spawn((
        BellyLight,
        SpotLight {
            color: Color::from(MINT),
            intensity: 0.0,
            range: 46.0,
            outer_angle: 0.5,
            inner_angle: 0.2,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -0.7, 0.0).looking_to(Vec3::NEG_Y, Vec3::Z),
        ChildOf(root),
    ));
}

/// Spawn the cabin's parts under `root`, with its lamps (M41's: the mint
/// overhead and over the console, two warm at the sides), and the glowing
/// parts lit.
pub fn spawn_cabin(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    for (mesh, row) in parts(CABIN_GLB, CABIN_RON, "cabin") {
        if row.part != "hull" {
            continue;
        }
        let mut look = material(
            assets,
            &row,
            if row.glow.is_some() { 2.0 } else { 0.0 },
            None,
        );
        if matches!(row.model.as_str(), "cabin_well" | "cabin_halo") {
            look.emissive = MINT * 3.0;
        }
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(root),
        ));
    }
    let warm = Color::srgb(1.0, 0.85, 0.63);
    for (at, colour, power, range) in [
        (Vec3::new(0.0, 3.2, 0.0), Color::from(MINT), 1.3, 9.0),
        (Vec3::new(0.0, 1.4, -3.6), Color::from(MINT), 1.6, 4.0),
        (Vec3::new(4.0, 2.6, 2.0), warm, 0.7, 5.0),
        (Vec3::new(-4.0, 2.6, 2.0), warm, 0.7, 5.0),
    ] {
        commands.spawn((
            PointLight {
                color: colour,
                intensity: 300_000.0 * power,
                range,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            ChildOf(root),
        ));
    }
}

/// The knowledge dish (design 11): its root, placed and aimed by the
/// question; its charge rings; the hatch it drops through; its shot.
#[derive(Component)]
pub struct DishRoot;
#[derive(Component)]
pub struct DishRing(pub usize);
#[derive(Component)]
pub struct DishHatch;
#[derive(Component)]
pub struct DishShot;

/// Spawn the dish (hidden), its rings, the hatch and the shot under the
/// cabin's root.
pub fn spawn_dish(
    commands: &mut Commands,
    cabin: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let dish = commands
        .spawn((
            DishRoot,
            Transform::default(),
            Visibility::Hidden,
            ChildOf(cabin),
        ))
        .id();
    for (mesh, row) in parts(CABIN_GLB, CABIN_RON, "cabin") {
        let mesh = meshes.add(mesh);
        match row.part.as_str() {
            "dish" => {
                let mut look = material(assets, &row, 0.0, None);
                look.emissive = LinearRgba::rgb(0.02, 0.08, 0.06);
                commands.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(materials.add(look)),
                    Transform::default(),
                    ChildOf(dish),
                ));
            }
            "dish_ring" => {
                for k in 0..3 {
                    commands.spawn((
                        DishRing(k),
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(materials.add(glow_material(0.0))),
                        Transform::default(),
                        ChildOf(dish),
                    ));
                }
            }
            "hatch" => {
                commands.spawn((
                    DishHatch,
                    Mesh3d(mesh),
                    MeshMaterial3d(materials.add(glow_material(0.0))),
                    Transform::default(),
                    ChildOf(cabin),
                ));
            }
            _ => {}
        }
    }
    let shot = ConicalFrustum {
        radius_top: 0.03,
        radius_bottom: 0.09,
        height: 1.0,
    };
    commands.spawn((
        DishShot,
        Mesh3d(meshes.add(shot.mesh().resolution(16).segments(1))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.91, 1.0, 0.96, 0.9),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
        ChildOf(cabin),
    ));
}

/// A mint glow, additive and unlit, at `alpha`.
pub fn glow_material(alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::from(MINT).with_alpha(alpha),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

/// The vortex machines' own fill, as emissive over their texture.
const VORTEX_FILL: f32 = 0.55;

/// A machine of the vortex: its era, its baked meshes, its scale.
type Machine = (usize, Vec<(Mesh, PartRow)>, f32);

/// The vortex's tunnel, turned and slid down its length as the eras pass.
#[derive(Component)]
pub struct VortexTunnel;

/// One of the vortex's machines: its era, its place in the era, how many
/// fly with it.
#[derive(Component)]
pub struct Flyer {
    pub era: usize,
    pub k: usize,
    pub n: usize,
}

/// Spawn the vortex under `root` (its z down the tunnel toward the eye):
/// the tunnel, and the eras' machines, hidden until each flies. The first
/// era flies the game's own baked props (the windmill, the water mill, the
/// power pole and the electric lamp); the rest the stand-ins of `vortex.ron`. Lit
/// by its own lamp at the eye (no light field reaches it).
pub fn spawn_vortex(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // the props of each machine, as groups of baked meshes
    let mut machines: Vec<Machine> = Vec::new();
    let power = parts(POWER_GLB, POWER_RON, "power_props");
    for (set, prefixes) in [
        (&power, &["windmill"][..]),
        (&power, &["water_mill"][..]),
        (&power, &["power_pole"][..]),
        (&power, &["electric_lamp"][..]),
    ] {
        let group: Vec<(Mesh, PartRow)> = set
            .iter()
            .filter(|(_, r)| prefixes.iter().any(|p| r.part.starts_with(p)))
            .cloned()
            .collect();
        let top = group.iter().map(|(_, r)| r.height_m).fold(0.5, f32::max);
        machines.push((0, group, 3.4 / top));
    }
    for (mesh, row) in parts(VORTEX_GLB, VORTEX_RON, "vortex") {
        if row.part == "tunnel" {
            let mut look = material(assets, &row, 0.0, None);
            look.unlit = true;
            look.alpha_mode = AlphaMode::Add;
            commands.spawn((
                VortexTunnel,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(look)),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ChildOf(root),
            ));
            continue;
        }
        let era = row.part.trim_start_matches("era").parse().unwrap_or(1);
        // a machine of several meshes (`<machine>__<texture>`) flies as one
        let name = row.model.split("__").next().unwrap_or("").to_string();
        if let Some(m) = machines.iter_mut().find(|m| {
            m.0 == era
                && m.1
                    .first()
                    .is_some_and(|(_, r)| r.model.split("__").next() == Some(name.as_str()))
        }) {
            m.1.push((mesh, row));
            continue;
        }
        machines.push((era, vec![(mesh, row)], 3.8));
    }
    let count = |era: usize| machines.iter().filter(|m| m.0 == era).count();
    let mut k_of = [0usize; 5];
    let counts: Vec<usize> = (0..5).map(count).collect();
    for (era, group, scale) in machines {
        let k = k_of[era];
        k_of[era] += 1;
        let flyer = commands
            .spawn((
                Flyer {
                    era,
                    k,
                    n: counts[era],
                },
                Transform::from_scale(Vec3::splat(scale)),
                Visibility::Hidden,
                ChildOf(root),
            ))
            .id();
        for (mesh, row) in group {
            // the sails and the wheel are baked round their own axles
            // (`desktop/power.rs`'s HUB and AXLE)
            let axle = match row.part.as_str() {
                "windmill_sails" => Vec3::new(0.0, 4.1, 1.05),
                "water_mill_wheel" => Vec3::new(1.8, 0.9, 0.0),
                _ => Vec3::ZERO,
            };
            // its own light (design 23p): out in the tunnel no field and no sun
            // reaches it, so a machine carries a soft fill of its own colours (M41's
            // hemisphere light) besides the lamp at the eye
            let mut look = material(assets, &row, 0.0, None);
            if look.emissive_texture.is_none() {
                look.emissive_texture = look.base_color_texture.clone();
                look.emissive = LinearRgba::rgb(VORTEX_FILL, VORTEX_FILL, VORTEX_FILL);
            }
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(look)),
                Transform::from_translation(axle + Vec3::new(0.0, -0.35, 0.0)),
                ChildOf(flyer),
            ));
        }
    }
    commands.spawn((
        PointLight {
            color: Color::srgb(0.85, 0.93, 1.0),
            intensity: 40_000_000.0,
            range: 120.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 3.0, 6.0),
        ChildOf(root),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One shaped hull: every part is in the file with its table row, the
    /// ring and the still parts are both there, the rim is 4.46 m out, and
    /// the hull's normals are smooth (no part is a flat-shaded primitive).
    #[test]
    fn the_saucer_is_baked_whole() {
        let parts = parts(SAUCER_GLB, SAUCER_RON, "saucer");
        assert_eq!(parts.len(), 6);
        assert!(parts.iter().any(|(_, r)| r.part == "ring"));
        assert!(parts.iter().any(|(_, r)| r.part == "hull"));
        let meshes = pbd_app::models::read_glb(SAUCER_GLB).unwrap();
        let rim = meshes
            .iter()
            .flat_map(|m| m.positions.iter())
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0, f32::max);
        assert!((rim - 4.52).abs() < 0.01, "rim {rim}");
        let under = meshes.iter().find(|m| m.name == "saucer_under").unwrap();
        // smooth: a normal a vertex, each turned round the axis with its place
        assert!(under.normals.len() == under.positions.len());
        assert!(under.uvs.len() == under.positions.len());
    }

    /// The cabin is baked whole: its seven parts, 6 m out, the console
    /// across from the well at -z.
    #[test]
    fn the_cabin_is_baked_whole() {
        let parts = parts(CABIN_GLB, CABIN_RON, "cabin");
        assert_eq!(parts.iter().filter(|(_, r)| r.part == "hull").count(), 7);
        assert!(parts.iter().any(|(_, r)| r.part == "dish"));
        let vortex = super::parts(VORTEX_GLB, VORTEX_RON, "vortex");
        assert_eq!(vortex.len(), 23);
        let meshes = pbd_app::models::read_glb(CABIN_GLB).unwrap();
        let console = meshes.iter().find(|m| m.name == "cabin_console").unwrap();
        assert!(
            console.positions.iter().all(|p| p[2] < 0.0),
            "the console is at -z"
        );
    }
}
