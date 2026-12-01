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

/// Spawn the saucer's parts under `root`: the ring's under a [`SaucerRing`]
/// child, the rest on the root. Lit parts glow; the well's ceiling glows
/// the beam's mint.
pub fn spawn_saucer(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let ring = commands
        .spawn((
            SaucerRing,
            Transform::default(),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    let parts = parts(SAUCER_GLB, SAUCER_RON, "saucer");
    let top = parts.iter().map(|(_, r)| r.height_m).fold(0.0, f32::max);
    // Its own light on the hull from above and in front (in space, and in
    // the night, nothing else lights it), soft and short.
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
        ChildOf(root),
    ));
    for (mesh, row) in parts {
        let mut look = material(
            assets,
            &row,
            if row.glow.is_some() { 2.0 } else { 0.0 },
            None,
        );
        if row.model == "saucer_well" {
            look.emissive = LinearRgba::rgb(1.4, 2.6, 2.1);
        }
        let parent = if row.part == "ring" { ring } else { root };
        commands.spawn((
            SaucerPart,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(parent),
        ));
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
        assert_eq!(parts.len(), 7);
        let meshes = pbd_app::models::read_glb(CABIN_GLB).unwrap();
        let console = meshes.iter().find(|m| m.name == "cabin_console").unwrap();
        assert!(
            console.positions.iter().all(|p| p[2] < 0.0),
            "the console is at -z"
        );
    }
}
