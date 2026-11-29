//! The herd's baked bodies (`baked-models` design 5).
//!
//! Every layout of hide boxes an animal of the roster can stand or lie in
//! is baked once, offline, by [`bake`] (run by
//! `cargo run --profile fast -p pbd-app --example bake_models`) into
//! `assets/models/herd/herd.glb`, with the layouts in `herd.ron`. The game
//! loads them ([`BakedHerd::load`]) and never builds an animal's mesh: an
//! animal picks the variant of its layout and is posed by its joints.

use super::rig::{self, Placed};
use crate::models::{self, BakeMesh};
use bevy::prelude::*;
use pbd_core::husbandry::{Genome, HusbandrySettings, Sex, genome};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GLB_PATH: &str = "assets/models/herd/herd.glb";
pub const RON_PATH: &str = "assets/models/herd/herd.ron";

/// The committed bake, built into the game as the critters' bodies are.
const GLB: &[u8] = include_bytes!("../../../../assets/models/herd/herd.glb");
const RON: &str = include_str!("../../../../assets/models/herd/herd.ron");

/// One baked box: what its geometry is made from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedBox {
    pub row: u8,
    pub cell: u8,
    pub tint: [f32; 3],
    pub dims: [f32; 3],
}

impl BakedBox {
    fn placed(&self) -> Placed {
        Placed {
            o: Vec3::ZERO,
            q: Quat::IDENTITY,
            dims: Vec3::from(self.dims),
            cell: self.cell,
            row: self.row,
            tint: self.tint,
        }
    }
}

/// One baked variant: a species' layout of boxes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub species: String,
    pub boxes: Vec<BakedBox>,
}

impl Variant {
    pub fn layout(&self) -> Vec<Placed> {
        self.boxes.iter().map(BakedBox::placed).collect()
    }

    fn name(&self, k: usize) -> String {
        format!("{}.{k}", self.species)
    }
}

fn of(p: &Placed) -> BakedBox {
    BakedBox {
        row: p.row,
        cell: p.cell,
        tint: p.tint,
        dims: p.dims.to_array(),
    }
}

/// Every distinct layout of every species in `settings`, in a stable
/// order: each body's roster, by sex, coat, morph, pattern, stance and
/// genome size step.
pub fn variants(settings: &HusbandrySettings) -> Vec<Variant> {
    let mut out: Vec<Variant> = Vec::new();
    let mut seen: BTreeMap<String, Vec<Vec<Placed>>> = BTreeMap::new();
    let stances = [
        rig::Pose::default(),
        rig::Pose {
            down: 1.0,
            ..rig::Pose::default()
        },
        // Ridden (`land-transport` riding): the blanket where a rider sits.
        rig::Pose {
            saddled: true,
            ..rig::Pose::default()
        },
    ];
    for roster in settings.land.values() {
        for sp in roster {
            let (coats, patterns) = sp
                .keep
                .as_ref()
                .map_or((1, 1), |k| (k.coats.len().max(1), k.patterns.len().max(1)));
            for sex in [Sex::F, Sex::M] {
                for coat in 0..coats {
                    for morph in [0u8, 1] {
                        for pattern in 0..patterns {
                            for pose in &stances {
                                for size in 0..=510u32 {
                                    let mut g = Genome::default();
                                    g.0[2 * genome::SIZE] = (size / 2) as u8;
                                    g.0[2 * genome::SIZE + 1] = (size - size / 2) as u8;
                                    g.0[2 * genome::COAT] = coat as u8;
                                    g.0[2 * genome::COAT + 1] = coat as u8;
                                    g.0[2 * genome::PATTERN] = pattern as u8;
                                    g.0[2 * genome::PATTERN + 1] = pattern as u8;
                                    g.0[2 * genome::MORPH] = morph;
                                    g.0[2 * genome::MORPH + 1] = morph;
                                    let boxes = rig::place(sp, &g, sex, pose);
                                    let known = seen.entry(sp.id.clone()).or_default();
                                    if known.iter().any(|k| rig::same_layout(k, &boxes)) {
                                        continue;
                                    }
                                    known.push(boxes.clone());
                                    out.push(Variant {
                                        species: sp.id.clone(),
                                        boxes: boxes.iter().map(of).collect(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// The rest pose of a variant's joints: each box at the origin, as the
/// skinned mesh's vertices are in its joint's space.
fn bake_mesh(k: usize, v: &Variant) -> BakeMesh {
    let layout = v.layout();
    let mesh = rig::skin(&layout);
    BakeMesh::from_mesh(&v.name(k), &mesh, vec![Transform::default(); layout.len()])
}

/// The bake: the glb's bytes and the layouts' text.
pub fn bake(settings: &HusbandrySettings) -> (Vec<u8>, String) {
    let vs = variants(settings);
    let meshes: Vec<BakeMesh> = vs
        .iter()
        .enumerate()
        .map(|(k, v)| bake_mesh(k, v))
        .collect();
    let glb = models::write_glb(&meshes);
    let ron = ron::ser::to_string_pretty(&vs, ron::ser::PrettyConfig::default())
        .expect("the herd's layouts serialise");
    (glb, ron + "\n")
}

/// The baked herd, loaded: a mesh and its layout per variant, by species.
#[derive(Resource, Default)]
pub struct BakedHerd {
    pub variants: Vec<(Handle<Mesh>, Vec<Placed>)>,
    pub binds: Vec<Handle<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    by_species: BTreeMap<String, Vec<usize>>,
}

/// The committed bake's meshes and layouts.
pub fn committed() -> Result<(Vec<BakeMesh>, Vec<Variant>), String> {
    let meshes = models::read_glb(GLB)?;
    let vs: Vec<Variant> = ron::from_str(RON).map_err(|e| e.to_string())?;
    if meshes.len() != vs.len() {
        return Err(format!("{} meshes for {} layouts", meshes.len(), vs.len()));
    }
    Ok((meshes, vs))
}

impl BakedHerd {
    /// Every committed variant into `meshes`, once.
    pub fn load(
        meshes: &mut Assets<Mesh>,
        binds: &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ) -> Self {
        let (baked, vs) = committed().unwrap_or_else(|e| panic!("{GLB_PATH}: {e}"));
        let mut herd = BakedHerd::default();
        for (k, (m, v)) in baked.iter().zip(&vs).enumerate() {
            herd.variants.push((meshes.add(m.to_mesh()), v.layout()));
            herd.binds.push(
                binds.add(bevy::mesh::skinning::SkinnedMeshInverseBindposes::from(
                    vec![Mat4::IDENTITY; v.boxes.len()],
                )),
            );
            herd.by_species
                .entry(v.species.clone())
                .or_default()
                .push(k);
        }
        herd
    }

    /// The variant an animal of `species` with these boxes is drawn from:
    /// its own layout, else one of the same hides and tints whose boxes
    /// its joints stretch (design 5).
    pub fn pick(&self, species: &str, boxes: &[Placed]) -> Option<usize> {
        let list = self.by_species.get(species)?;
        let exact = list
            .iter()
            .copied()
            .find(|&k| rig::same_layout(&self.variants[k].1, boxes));
        exact.or_else(|| {
            list.iter().copied().find(|&k| {
                let l = &self.variants[k].1;
                l.len() == boxes.len()
                    && l.iter()
                        .zip(boxes)
                        .all(|(a, b)| a.cell == b.cell && a.row == b.row && a.tint == b.tint)
            })
        })
    }
}
