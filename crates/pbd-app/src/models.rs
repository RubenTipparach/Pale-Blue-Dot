//! Baked models (`baked-models`): a small glTF 2.0 binary writer for the bake
//! step and a reader that turns a baked file back into Bevy meshes.
//!
//! The writer keeps one mesh per variant, each its own node; a skinned mesh
//! has a skin whose joints are nodes at the rest pose with identity inverse
//! binds (its vertices are in each joint's own space), so the file opens
//! posed in Blender. The JSON's keys are sorted, so a bake is byte for byte
//! the same each time it runs.
//!
//! A developer tool: its strings are glTF's own names, never shown.
//! locale: dev

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use serde_json::{Value, json};

/// One mesh to bake.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakeMesh {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Linear vertex colours.
    pub colours: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// Four joints and weights a vertex, empty when rigid.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// The joints' rest poses, written as the skin's nodes.
    pub rest: Vec<Transform>,
    pub indices: Vec<u32>,
}

impl BakeMesh {
    /// A Bevy mesh's attributes, as the bake writes them.
    pub fn from_mesh(name: &str, mesh: &Mesh, rest: Vec<Transform>) -> Self {
        use VertexAttributeValues as V;
        let mut out = BakeMesh {
            name: name.to_string(),
            rest,
            ..default()
        };
        if let Some(V::Float32x3(v)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            out.positions = v.clone();
        }
        if let Some(V::Float32x3(v)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            out.normals = v.clone();
        }
        if let Some(V::Float32x4(v)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            out.colours = v.clone();
        }
        if let Some(V::Float32x2(v)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            out.uvs = v.clone();
        }
        if let Some(V::Uint16x4(v)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) {
            out.joints = v.clone();
        }
        if let Some(V::Float32x4(v)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) {
            out.weights = v.clone();
        }
        out.indices = mesh
            .indices()
            .map(|i| i.iter().map(|k| k as u32).collect())
            .unwrap_or_default();
        out
    }

    /// The Bevy mesh of these attributes.
    pub fn to_mesh(&self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        if !self.normals.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone());
        }
        if !self.colours.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colours.clone());
        }
        if !self.uvs.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone());
        }
        if !self.joints.is_empty() {
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(self.joints.clone()),
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, self.weights.clone());
        }
        mesh.insert_indices(Indices::U32(self.indices.clone()));
        mesh
    }
}

const FLOAT: u32 = 5126;
const USHORT: u32 = 5123;
const UINT: u32 = 5125;
const ARRAY: u32 = 34962;
const ELEMENTS: u32 = 34963;

struct Writer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Writer {
    /// One accessor over a new view of `bytes`; its index.
    fn accessor(
        &mut self,
        bytes: &[u8],
        count: usize,
        comp: u32,
        ty: &str,
        target: Option<u32>,
        extra: Value,
    ) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let mut view =
            json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()});
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        let mut acc = json!({"bufferView": self.views.len() - 1, "componentType": comp, "count": count, "type": ty});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                acc[k] = v;
            }
        }
        self.accessors.push(acc);
        self.accessors.len() - 1
    }

    fn floats<const N: usize>(&mut self, v: &[[f32; N]], ty: &str, extra: Value) -> usize {
        let bytes: Vec<u8> = v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        self.accessor(&bytes, v.len(), FLOAT, ty, Some(ARRAY), extra)
    }
}

/// The glTF binary of `meshes`.
pub fn write_glb(meshes: &[BakeMesh]) -> Vec<u8> {
    let mut w = Writer {
        bin: Vec::new(),
        views: Vec::new(),
        accessors: Vec::new(),
    };
    let mut json_meshes = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut skins = Vec::new();
    let mut roots = Vec::new();
    for m in meshes {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &m.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if m.positions.is_empty() {
            (lo, hi) = ([0.0; 3], [0.0; 3]);
        }
        let mut attrs = serde_json::Map::new();
        attrs.insert(
            "POSITION".into(),
            json!(w.floats(&m.positions, "VEC3", json!({"min": lo, "max": hi}))),
        );
        if !m.normals.is_empty() {
            attrs.insert(
                "NORMAL".into(),
                json!(w.floats(&m.normals, "VEC3", json!({}))),
            );
        }
        if !m.colours.is_empty() {
            attrs.insert(
                "COLOR_0".into(),
                json!(w.floats(&m.colours, "VEC4", json!({}))),
            );
        }
        if !m.uvs.is_empty() {
            attrs.insert(
                "TEXCOORD_0".into(),
                json!(w.floats(&m.uvs, "VEC2", json!({}))),
            );
        }
        if !m.joints.is_empty() {
            let bytes: Vec<u8> = m
                .joints
                .iter()
                .flatten()
                .flat_map(|j| j.to_le_bytes())
                .collect();
            let j = w.accessor(
                &bytes,
                m.joints.len(),
                USHORT,
                "VEC4",
                Some(ARRAY),
                json!({}),
            );
            attrs.insert("JOINTS_0".into(), json!(j));
            attrs.insert(
                "WEIGHTS_0".into(),
                json!(w.floats(&m.weights, "VEC4", json!({}))),
            );
        }
        let bytes: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let idx = w.accessor(
            &bytes,
            m.indices.len(),
            UINT,
            "SCALAR",
            Some(ELEMENTS),
            json!({}),
        );
        json_meshes.push(json!({"name": m.name, "primitives": [{"attributes": attrs, "indices": idx, "mode": 4}]}));
        let mut node = json!({"name": m.name, "mesh": json_meshes.len() - 1});
        if !m.joints.is_empty() {
            let first = nodes.len() + 1;
            let ids: Vec<usize> = (first..first + m.rest.len()).collect();
            let ibm: Vec<[f32; 16]> = vec![Mat4::IDENTITY.to_cols_array(); m.rest.len()];
            let ibm_acc = {
                let bytes: Vec<u8> = ibm.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
                w.accessor(&bytes, ibm.len(), FLOAT, "MAT4", None, json!({}))
            };
            skins.push(json!({"joints": ids, "inverseBindMatrices": ibm_acc}));
            node["skin"] = json!(skins.len() - 1);
            roots.push(nodes.len());
            nodes.push(node);
            for (k, t) in m.rest.iter().enumerate() {
                nodes.push(json!({
                    "name": format!("{}.{k}", m.name),
                    "translation": t.translation.to_array(),
                    "rotation": t.rotation.to_array(),
                    "scale": t.scale.to_array(),
                }));
                roots.push(nodes.len() - 1);
            }
        } else {
            roots.push(nodes.len());
            nodes.push(node);
        }
    }
    while !w.bin.len().is_multiple_of(4) {
        w.bin.push(0);
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "pbd bake_models"},
        "buffers": [{"byteLength": w.bin.len()}],
        "bufferViews": w.views,
        "accessors": w.accessors,
        "meshes": json_meshes,
        "nodes": nodes,
        "scenes": [{"nodes": roots}],
        "scene": 0,
    });
    if !skins.is_empty() {
        doc["skins"] = json!(skins);
    }
    let mut text = serde_json::to_vec(&doc).expect("json");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + w.bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(w.bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&w.bin);
    out
}

/// Every mesh of a baked file, by its name, in the file's order.
pub fn read_glb(bytes: &[u8]) -> Result<Vec<BakeMesh>, String> {
    let glb = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = glb.blob.as_deref().ok_or("no binary chunk")?;
    let mut out = Vec::new();
    for mesh in glb.meshes() {
        let prim = mesh.primitives().next().ok_or("a mesh with no primitive")?;
        let r = prim.reader(|_| Some(blob));
        out.push(BakeMesh {
            name: mesh.name().unwrap_or_default().to_string(),
            positions: r.read_positions().ok_or("no positions")?.collect(),
            normals: r.read_normals().map(|i| i.collect()).unwrap_or_default(),
            colours: r
                .read_colors(0)
                .map(|c| c.into_rgba_f32().collect())
                .unwrap_or_default(),
            uvs: r
                .read_tex_coords(0)
                .map(|c| c.into_f32().collect())
                .unwrap_or_default(),
            joints: r
                .read_joints(0)
                .map(|c| c.into_u16().collect())
                .unwrap_or_default(),
            weights: r
                .read_weights(0)
                .map(|c| c.into_f32().collect())
                .unwrap_or_default(),
            rest: Vec::new(),
            indices: r
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_default(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_baked_mesh_reads_back_as_written() {
        let m = BakeMesh {
            name: "tri".into(),
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.5]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            colours: vec![[0.5, 0.25, 1.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            joints: vec![[0, 0, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0]],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
            rest: vec![Transform::default(), Transform::from_xyz(1.0, 2.0, 3.0)],
            indices: vec![0, 1, 2],
        };
        let bytes = write_glb(std::slice::from_ref(&m));
        assert_eq!(write_glb(std::slice::from_ref(&m)), bytes, "deterministic");
        let back = read_glb(&bytes).unwrap();
        assert_eq!(back.len(), 1);
        let b = &back[0];
        assert_eq!(b.name, m.name);
        assert_eq!(b.positions, m.positions);
        assert_eq!(b.normals, m.normals);
        assert_eq!(b.colours, m.colours);
        assert_eq!(b.uvs, m.uvs);
        assert_eq!(b.joints, m.joints);
        assert_eq!(b.weights, m.weights);
        assert_eq!(b.indices, m.indices);
    }
}
