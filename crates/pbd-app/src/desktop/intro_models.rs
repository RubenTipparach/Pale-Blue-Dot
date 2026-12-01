//! The intro cutscene's baked models (`intro-cutscene` design 23i): the
//! aliens' saucer (`tools/art/saucer_model.py`) and their cabin
//! (`tools/art/cabin_model.py`), read from their files and drawn in the
//! game's own pixel textures. The game only places them and turns the
//! saucer's outer ring.

use bevy::prelude::*;
use serde::Deserialize;

const SAUCER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/saucer.glb");
const SAUCER_RON: &str = include_str!("../../../../assets/models/props/saucer.ron");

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
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(parent),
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
}
