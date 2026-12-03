//! The shipyard's baked props (`vehicle-yards` design 11.1,
//! `tools/art/shipyard_props.py`): the caisson gate, the keel blocks, the
//! pump house, the yard office, the gantry crane and the coping lamp,
//! each several meshes in their own settlement textures, loaded once and
//! never built here (CLAUDE.md, "Models are baked"). The crane's trolley,
//! rope and hook are their own nodes, moved by transforms; the windows'
//! and the lamps' glass glow at night by their emissive maps.

use crate::models::BakeMesh;
use bevy::prelude::*;
use std::collections::BTreeMap;

pub const SHIPYARD_PROPS_GLB: &str = "assets/models/props/shipyard_props.glb";
const PROPS: &[u8] = include_bytes!("../../../assets/models/props/shipyard_props.glb");
const PROPS_RON: &str = include_str!("../../../assets/models/props/shipyard_props.ron");

/// A prop: its root node and its height as baked, metres.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PartRow {
    pub id: String,
    pub height_m: f32,
}

/// A node the game moves: its parent and where it rests.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct NodeRow {
    pub name: String,
    pub parent: String,
    pub at: (f32, f32, f32),
    #[serde(default = "unit")]
    pub scale: (f32, f32, f32),
}

fn unit() -> (f32, f32, f32) {
    (1.0, 1.0, 1.0)
}

/// A mesh: its prop, the node it hangs under, its texture and its glow.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct MeshRow {
    pub model: String,
    pub part: String,
    pub node: String,
    pub texture: String,
    pub glow: Option<String>,
    pub height_m: f32,
}

/// `shipyard_props.ron`.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Table {
    pub parts: Vec<PartRow>,
    pub nodes: Vec<NodeRow>,
    pub meshes: Vec<MeshRow>,
}

/// A prop's height as baked, metres, from the table alone.
pub fn part_height(id: &str) -> Option<f32> {
    let table: Table = ron::from_str(PROPS_RON).ok()?;
    table.parts.iter().find(|p| p.id == id).map(|p| p.height_m)
}

/// The hangars' bake (`tools/art/hangar_props.py`, `vehicle-yards` design
/// 13): the door leaves, the bench, the mooring mast and the lamp.
pub const HANGAR_PROPS_GLB: &str = "assets/models/props/hangar_props.glb";
const HANGAR_PROPS: &[u8] = include_bytes!("../../../assets/models/props/hangar_props.glb");
const HANGAR_PROPS_RON: &str = include_str!("../../../assets/models/props/hangar_props.ron");

/// The committed bake: the table, and each mesh with its row; the
/// shipyard's and the hangars' together.
pub fn committed() -> Result<(Table, Vec<(BakeMesh, MeshRow)>), String> {
    let (mut table, mut rows) = committed_of(PROPS_RON, PROPS, SHIPYARD_PROPS_GLB)?;
    let (hangar, more) = committed_of(HANGAR_PROPS_RON, HANGAR_PROPS, HANGAR_PROPS_GLB)?;
    table.parts.extend(hangar.parts);
    table.nodes.extend(hangar.nodes);
    table.meshes.extend(hangar.meshes);
    rows.extend(more);
    Ok((table, rows))
}

/// One bake: its table and each mesh with its row.
fn committed_of(
    ron_text: &str,
    glb: &[u8],
    path: &str,
) -> Result<(Table, Vec<(BakeMesh, MeshRow)>), String> {
    let table: Table = ron::from_str(ron_text).map_err(|e| e.to_string())?;
    let meshes = crate::models::read_glb(glb)?;
    let rows = table
        .meshes
        .iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("{path}: no mesh {}", row.model))?;
            Ok((mesh, row.clone()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((table, rows))
}

/// The props drawn on their own, not by a plot's cut.
const DRAWN_ALONE: [&str; 2] = [
    pbd_core::building::cut::GANTRY_CRANE,
    pbd_core::building::cut::COPING_LAMP,
];

/// A mesh loaded: the node it hangs under, and its mesh and material.
#[derive(Clone)]
pub struct Look {
    pub node: String,
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

/// The bake loaded once: each prop's height and meshes, the moving nodes,
/// and the materials that glow at night.
#[derive(Resource, Default)]
pub struct YardProps {
    pub parts: BTreeMap<String, (f32, Vec<Look>)>,
    pub nodes: BTreeMap<String, NodeRow>,
    pub glowing: Vec<Handle<StandardMaterial>>,
}

impl YardProps {
    /// Loaded into `world` the first time it is asked for.
    pub fn ensure(world: &mut World) {
        if world
            .get_resource::<YardProps>()
            .is_some_and(|p| !p.parts.is_empty())
        {
            return;
        }
        let (table, baked) = committed().unwrap_or_else(|e| panic!("{SHIPYARD_PROPS_GLB}: {e}"));
        let mut by_texture: BTreeMap<(String, Option<String>), Handle<StandardMaterial>> =
            BTreeMap::new();
        let mut props = YardProps {
            nodes: table
                .nodes
                .iter()
                .map(|n| (n.name.clone(), n.clone()))
                .collect(),
            ..default()
        };
        for p in &table.parts {
            props
                .parts
                .insert(p.id.clone(), (p.height_m.max(0.01), Vec::new()));
        }
        for (mesh, row) in baked {
            let key = (row.texture.clone(), row.glow.clone());
            let material = match by_texture.get(&key) {
                Some(m) => m.clone(),
                None => {
                    let assets = world.resource::<AssetServer>();
                    let base = crate::towns::texture(assets, &row.texture);
                    let glow = row
                        .glow
                        .as_deref()
                        .map(|g| crate::towns::texture(assets, g));
                    let glass = row.texture.contains("glass");
                    let m =
                        world
                            .resource_mut::<Assets<StandardMaterial>>()
                            .add(StandardMaterial {
                                base_color_texture: Some(base),
                                emissive_texture: glow.clone(),
                                emissive: LinearRgba::BLACK,
                                perceptual_roughness: if row.texture == "iron" || glass {
                                    0.5
                                } else {
                                    0.92
                                },
                                ..default()
                            });
                    if glow.is_some() {
                        props.glowing.push(m.clone());
                    }
                    by_texture.insert(key, m.clone());
                    m
                }
            };
            // The props a plot's cut places carry the field's bake lanes,
            // as the wall props do (`builds::spawn_props`); the crane and
            // the lamps, drawn on their own, do not.
            let n = mesh.positions.len();
            let mut m = mesh.to_mesh();
            if !DRAWN_ALONE.contains(&row.part.as_str()) {
                m = m
                    .with_inserted_attribute(
                        Mesh::ATTRIBUTE_UV_1,
                        vec![crate::field_light::UNBAKED; n],
                    )
                    .with_inserted_attribute(
                        Mesh::ATTRIBUTE_COLOR,
                        vec![crate::field_light::UNBAKED_BEFORE; n],
                    );
            }
            let handle = world.resource_mut::<Assets<Mesh>>().add(m);
            if let Some((_, looks)) = props.parts.get_mut(&row.part) {
                looks.push(Look {
                    node: row.node.clone(),
                    mesh: handle,
                    material,
                });
            }
        }
        world.insert_resource(props);
    }

    /// Whether `model` is one of the shipyard's props.
    pub fn has(&self, model: &str) -> bool {
        self.parts.contains_key(model)
    }

    /// The meshes of prop `part` that hang under node `node`.
    pub fn under<'a>(&'a self, part: &str, node: &'a str) -> impl Iterator<Item = &'a Look> + 'a {
        self.parts
            .get(part)
            .into_iter()
            .flat_map(|(_, looks)| looks.iter())
            .filter(move |l| l.node == node)
    }

    /// A moving node's rest transform under its parent.
    pub fn rest(&self, node: &str) -> Transform {
        self.nodes
            .get(node)
            .map_or(Transform::IDENTITY, |n| Transform {
                translation: Vec3::new(n.at.0, n.at.1, n.at.2),
                scale: Vec3::new(n.scale.0, n.scale.1, n.scale.2),
                ..default()
            })
    }

    /// A prop's own meshes (those under its root node) spawned under
    /// `parent`, which places it.
    pub fn spawn_still(&self, commands: &mut ChildSpawnerCommands, part: &str) {
        for look in self.under(part, part) {
            commands.spawn((
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.material.clone()),
            ));
        }
    }
}

/// How strongly the windows and the lamps' glass glow at full night.
const GLOW_NIGHT: f32 = 2.5;

/// The windows and lamp glass glow by night and not by day: their
/// emissive raised as the daylight at the eye goes.
pub fn glow_at_night(
    props: Option<Res<YardProps>>,
    sun: Option<Res<crate::sky::Sun>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<f32>,
) {
    let (Some(props), Some(sun)) = (props, sun) else {
        return;
    };
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| crate::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    let night = (1.0 - sun.clock.daylight(eye)).clamp(0.0, 1.0);
    if (night - *last).abs() < 0.02 {
        return;
    }
    *last = night;
    let k = night * GLOW_NIGHT;
    for handle in &props.glowing {
        if let Some(m) = materials.get_mut(handle) {
            m.emissive = LinearRgba::rgb(k, k * 0.85, k * 0.6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": every
    /// shipyard prop is in the committed bake, each mesh in a settlement
    /// texture that exists with its texture coordinates; the gate is baked
    /// as tall as the shipped dock is deep; the crane's moving nodes are
    /// named as the game moves them; the windows and the lamp's glass glow.
    #[test]
    fn the_shipyard_props_are_baked_and_textured() {
        use pbd_core::building::cut::{
            CAISSON_GATE, COPING_LAMP, GANTRY_CRANE, KEEL_BLOCK, PUMP_HOUSE, YARD_OFFICE,
        };
        let (table, baked) = committed().unwrap();
        let dir = crate::paths::assets_dir().join("textures/settlement");
        for name in [
            CAISSON_GATE,
            KEEL_BLOCK,
            PUMP_HOUSE,
            YARD_OFFICE,
            GANTRY_CRANE,
            COPING_LAMP,
        ] {
            assert!(table.parts.iter().any(|p| p.id == name), "{name}");
            let meshes: Vec<_> = baked.iter().filter(|(_, r)| r.part == name).collect();
            assert!(meshes.len() > 1, "{name}: more than one material");
            for (mesh, row) in meshes {
                let tex = dir.join(format!("{}.png", row.texture));
                assert!(tex.exists(), "{name}: {}", tex.display());
                if let Some(glow) = &row.glow {
                    assert!(dir.join(format!("{glow}.png")).exists(), "{glow}");
                }
                assert_eq!(mesh.uvs.len(), mesh.positions.len(), "{}", row.model);
                assert!(!mesh.indices.is_empty(), "{}", row.model);
            }
        }
        let p = pbd_core::building::shipyard::shipped().unwrap();
        let gate = table.parts.iter().find(|q| q.id == CAISSON_GATE).unwrap();
        assert!((gate.height_m - f32::from(p.basin_layers + p.coping_layers)).abs() < 1e-3);
        for node in ["gantry_trolley", "gantry_rope", "gantry_hook"] {
            assert!(table.nodes.iter().any(|n| n.name == node), "{node}");
            assert!(
                baked.iter().any(|(_, r)| r.node == node),
                "{node} has a mesh"
            );
        }
        for glowing in [
            "pump_house_windows",
            "yard_office_windows",
            "coping_lamp_glass",
        ] {
            assert!(
                baked
                    .iter()
                    .any(|(_, r)| r.model == glowing && r.glow.is_some()),
                "{glowing}"
            );
        }
        // Every mesh has a normal a vertex; the lamp's round iron post is
        // smooth round it, not flat shaded.
        for (mesh, row) in &baked {
            assert_eq!(mesh.normals.len(), mesh.positions.len(), "{}", row.model);
        }
        let (post, _) = baked
            .iter()
            .find(|(_, r)| r.model == "coping_lamp_iron")
            .unwrap();
        let round = post
            .normals
            .iter()
            .filter(|n| n.iter().filter(|c| c.abs() > 0.999).count() == 0)
            .count();
        assert!(round * 2 > post.normals.len(), "the lamp post is smooth");
        let locale = pbd_core::locale::Locale::english();
        for part in pbd_core::building::shipyard::Part::ALL {
            let key = format!("build.piece.{}", part.id());
            assert!(locale.get(&key).is_some(), "{key}");
        }
    }

    /// `vehicle-yards` design 13: the hangars' door leaves, bench, mooring
    /// mast and lamp are in the committed bake, several meshes each in
    /// settlement textures that exist; the airship hangar's leaf is as tall
    /// as its doorway and the mast's beacon and the lamp's glass glow.
    #[test]
    fn the_hangar_props_are_baked_and_textured() {
        use pbd_core::building::hangar::{
            AIRSHIP_DOOR, HANGAR_BENCH, HANGAR_DOOR, HANGAR_LAMP, MOORING_MAST,
        };
        let (table, baked) = committed().unwrap();
        let dir = crate::paths::assets_dir().join("textures/settlement");
        for name in [
            HANGAR_DOOR,
            AIRSHIP_DOOR,
            HANGAR_BENCH,
            MOORING_MAST,
            HANGAR_LAMP,
        ] {
            assert!(table.parts.iter().any(|p| p.id == name), "{name}");
            let meshes: Vec<_> = baked.iter().filter(|(_, r)| r.part == name).collect();
            assert!(meshes.len() > 1, "{name}: more than one material");
            for (mesh, row) in meshes {
                assert!(dir.join(format!("{}.png", row.texture)).exists(), "{name}");
                assert_eq!(mesh.uvs.len(), mesh.positions.len(), "{}", row.model);
                assert_eq!(mesh.normals.len(), mesh.positions.len(), "{}", row.model);
            }
        }
        let presets = pbd_core::building::presets::Presets::shipped();
        let airship = presets
            .yard("airship_hangar")
            .unwrap()
            .hangar
            .clone()
            .unwrap();
        let leaf = table.parts.iter().find(|p| p.id == AIRSHIP_DOOR).unwrap();
        assert!(
            (leaf.height_m - (airship.wall_m - 0.85)).abs() < 0.3,
            "the leaf fills the doorway: {}",
            leaf.height_m
        );
        for glowing in ["mooring_mast_beacon", "hangar_lamp_glass"] {
            assert!(
                baked
                    .iter()
                    .any(|(_, r)| r.model == glowing && r.glow.is_some()),
                "{glowing}"
            );
        }
    }
}
