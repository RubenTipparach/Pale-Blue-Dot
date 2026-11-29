//! The water life's baked bodies (`baked-models` design 7).
//!
//! Every body the builders make (each fish's four variants and every other
//! model) is baked once, offline, by [`bake`] (the `bake_models` example)
//! into `assets/models/fish/bodies.glb`: one mesh a body, its rigid base
//! first and each moving part after it, every part's vertices weighted to
//! its own joint at its pivot. What the game needs besides the geometry
//! (kind, sway, length, nose, spine, span, wave row, each part's name, pivot
//! and yaw) is in `bodies.ron`. The game loads them ([`load`]); no body is
//! built at run time.

use super::{Body, Kind, MODELS, Part, Shape, Sway};
use crate::models::{self, BakeMesh};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const GLB_PATH: &str = "assets/models/fish/bodies.glb";
pub const RON_PATH: &str = "assets/models/fish/bodies.ron";

const GLB: &[u8] = include_bytes!("../../../../../assets/models/fish/bodies.glb");
const RON: &str = include_str!("../../../../../assets/models/fish/bodies.ron");

/// A moving part's place: its name, pivot, yaw and vertex count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedPart {
    pub name: String,
    pub at: [f32; 3],
    pub yaw: f32,
    pub vertices: usize,
}

/// One baked body's numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedBody {
    /// A fish's species and variant, or another model's name (variant 0).
    pub model: String,
    pub fish: bool,
    pub variant: u32,
    pub kind: Kind,
    pub sway: Sway,
    pub length: f32,
    pub nose: f32,
    pub spine: f32,
    pub span: f32,
    pub wave_row: u32,
    pub base_vertices: usize,
    pub parts: Vec<BakedPart>,
}

fn record(model: &str, fish: bool, variant: u32, b: &Body) -> BakedBody {
    BakedBody {
        model: model.to_string(),
        fish,
        variant,
        kind: b.kind,
        sway: b.sway,
        length: b.length,
        nose: b.nose,
        spine: b.spine,
        span: b.span,
        wave_row: b.wave_row,
        base_vertices: b.base.positions.len(),
        parts: b
            .parts
            .iter()
            .map(|p| BakedPart {
                name: p.name.to_string(),
                at: p.at.to_array(),
                yaw: p.yaw,
                vertices: p.shape.positions.len(),
            })
            .collect(),
    }
}

fn mesh_of(name: &str, b: &Body) -> BakeMesh {
    let mut m = BakeMesh {
        name: name.to_string(),
        rest: vec![Transform::default()],
        ..default()
    };
    let mut push = |s: &Shape, joint: u16| {
        for ((p, c), uv) in s.positions.iter().zip(&s.colours).zip(&s.uvs) {
            m.indices.push(m.positions.len() as u32);
            m.positions.push(p.to_array());
            m.colours.push(*c);
            m.uvs.push(*uv);
            m.joints.push([joint, 0, 0, 0]);
            m.weights.push([1.0, 0.0, 0.0, 0.0]);
        }
    };
    push(&b.base, 0);
    for (k, p) in b.parts.iter().enumerate() {
        push(&p.shape, k as u16 + 1);
    }
    m.rest.extend(
        b.parts
            .iter()
            .map(|p| Transform::from_translation(p.at).with_rotation(Quat::from_rotation_y(p.yaw))),
    );
    m
}

/// Every body the builders make, in a stable order: the fish by atlas row,
/// then the other models in `MODELS` order.
fn built() -> Vec<(BakedBody, Body)> {
    let mut out: Vec<(BakedBody, Body)> = super::built_fish_bodies()
        .into_iter()
        .map(|((id, v), b)| (record(&id, true, v, &b), b))
        .collect();
    out.extend(
        super::built_other_bodies()
            .into_iter()
            .map(|(m, b)| (record(m, false, 0, &b), b)),
    );
    out
}

/// The bake: the glb's bytes and the bodies' numbers.
pub fn bake() -> (Vec<u8>, String) {
    let all = built();
    let meshes: Vec<BakeMesh> = all
        .iter()
        .map(|(r, b)| mesh_of(&format!("{}.{}", r.model, r.variant), b))
        .collect();
    let records: Vec<&BakedBody> = all.iter().map(|(r, _)| r).collect();
    let ron = ron::ser::to_string_pretty(&records, ron::ser::PrettyConfig::default())
        .expect("the bodies serialise");
    (models::write_glb(&meshes), ron + "\n")
}

/// The builders' bodies, for the tests.
pub fn built_bodies() -> Vec<(BakedBody, Body)> {
    built()
}

/// The body a baked record and mesh make.
fn body_of(r: &BakedBody, m: &BakeMesh) -> Body {
    let shape = |from: usize, n: usize| Shape {
        positions: m.positions[from..from + n]
            .iter()
            .map(|p| Vec3::from(*p))
            .collect(),
        colours: m.colours[from..from + n].to_vec(),
        uvs: m.uvs[from..from + n].to_vec(),
    };
    let mut at = r.base_vertices;
    let parts = r
        .parts
        .iter()
        .map(|p| {
            let part = Part {
                // Each name once, for the life of the game.
                name: Box::leak(p.name.clone().into_boxed_str()),
                at: Vec3::from(p.at),
                yaw: p.yaw,
                shape: shape(at, p.vertices),
            };
            at += p.vertices;
            part
        })
        .collect();
    Body {
        kind: r.kind,
        sway: r.sway,
        base: shape(0, r.base_vertices),
        parts,
        length: r.length,
        nose: r.nose,
        spine: r.spine,
        span: r.span,
        wave_row: r.wave_row,
    }
}

/// The committed bake, read: each body's record and mesh.
pub fn committed() -> Result<Vec<(BakedBody, BakeMesh)>, String> {
    let meshes = models::read_glb(GLB)?;
    let records: Vec<BakedBody> = ron::from_str(RON).map_err(|e| e.to_string())?;
    if meshes.len() != records.len() {
        return Err(format!(
            "{} meshes for {} bodies",
            meshes.len(),
            records.len()
        ));
    }
    for (r, m) in records.iter().zip(&meshes) {
        let n = r.base_vertices + r.parts.iter().map(|p| p.vertices).sum::<usize>();
        if m.positions.len() != n || m.colours.len() != n || m.uvs.len() != n {
            return Err(format!(
                "{}: {} vertices, {n} named",
                r.model,
                m.positions.len()
            ));
        }
    }
    Ok(records.into_iter().zip(meshes).collect())
}

/// The fish's bodies by species and variant, and the other models' by name.
#[allow(clippy::type_complexity)]
pub fn load() -> (Vec<((String, u32), Body)>, Vec<(&'static str, Body)>) {
    let all = committed().unwrap_or_else(|e| panic!("{GLB_PATH}: {e}"));
    let mut fish = Vec::new();
    let mut others = Vec::new();
    for (r, m) in &all {
        let body = body_of(r, m);
        if r.fish {
            fish.push(((r.model.clone(), r.variant), body));
        } else if let Some(name) = MODELS.iter().find(|n| **n == r.model) {
            others.push((*name, body));
        }
    }
    (fish, others)
}
