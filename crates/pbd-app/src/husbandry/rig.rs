//! An animal's body, posed and built as one mesh each frame (S11).
//!
//! Every species is built from boxes in its hide (`super::forms`,
//! `animal-husbandry` design 17, M26's blocky animals): a leg swings from its hip
//! and a head dips from its neck. The pose is the behaviour's
//! (`super::Beast`): a gait phase advanced by ground distance over stride
//! (so feet never slide), a head pitch for a peck or a graze, a glance, a
//! tail flick, a weight shift, and how far it has lain down.
//!
//! Rig space is metres from the feet: X forward, Y up, Z to the right of
//! X x Y. The mesh is built in the body's frame round the animal's feet.
//! The [`Builder`] also builds the pen's textured boxes.

use bevy::prelude::*;
use pbd_core::husbandry::{Genome, LandSpecies, Plan, Sex};

/// A mesh being built: flat-shaded boxes with a colour each, or (for a pen
/// piece, `animal-husbandry` design 14) boxes wearing a texture.
#[derive(Default)]
pub struct Builder {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colours: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Whether any box was textured: only then are UVs written, so an
    /// animal's mesh keeps the layout its pipeline was built for.
    pub textured: bool,
    /// When set, a hide box is recorded here instead of built: the
    /// boxes' places for the joints of a skinned animal ([`place`]).
    pub record: Option<Vec<Placed>>,
}

/// One hide box of an animal as placed this frame (`play-slowdown` 4.2):
/// its centre and turn in the form's frame, and what its geometry is made
/// from. Two frames with the same layout share one mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub o: Vec3,
    pub q: Quat,
    pub dims: Vec3,
    pub cell: u8,
    pub row: u8,
    pub tint: [f32; 3],
}

impl Placed {
    /// Whether two boxes share a mesh: the same hide, tint and tile cuts
    /// (a stretching neck is one box scaled by its joint).
    fn same_shape(&self, other: &Placed) -> bool {
        super::forms::pieces(self.cell, self.dims) == super::forms::pieces(other.cell, other.dims)
            && self.cell == other.cell
            && self.row == other.row
            && self.tint == other.tint
    }
}

/// Whether two animals' boxes build the same mesh.
pub fn same_layout(a: &[Placed], b: &[Placed]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same_shape(y))
}

impl Builder {
    /// A box: its centre and three half-axes (each a direction times a half
    /// extent), in the mesh's space. The colour is sRGB, as the data and a
    /// `Color::srgb` are; a vertex colour is linear, so it is converted.
    pub fn cuboid(&mut self, centre: Vec3, axes: [Vec3; 3], colour: [f32; 3]) {
        self.boxed(centre, axes, colour, None);
    }

    /// A box wearing a texture that repeats every `repeat_m` metres along
    /// each face (the settlement manifest's scale), untinted.
    pub fn textured_cuboid(&mut self, centre: Vec3, axes: [Vec3; 3], repeat_m: f32) {
        self.textured = true;
        self.boxed(centre, axes, [1.0, 1.0, 1.0], Some(repeat_m.max(0.05)));
    }

    fn boxed(&mut self, centre: Vec3, axes: [Vec3; 3], colour: [f32; 3], repeat: Option<f32>) {
        let [r, g, b, _] = Color::srgb(colour[0], colour[1], colour[2])
            .to_linear()
            .to_f32_array();
        let c = [r, g, b, 1.0];
        for k in 0..3 {
            let (a, b, d) = (axes[k], axes[(k + 1) % 3], axes[(k + 2) % 3]);
            for sign in [1.0f32, -1.0] {
                let n = (a * sign).normalize_or(Vec3::Y);
                let face = centre + a * sign;
                let (u, v) =
                    repeat.map_or((0.0, 0.0), |m| (2.0 * b.length() / m, 2.0 * d.length() / m));
                let mut quad = [
                    (face - b - d, [0.0, 0.0]),
                    (face + b - d, [u, 0.0]),
                    (face + b + d, [u, v]),
                    (face - b + d, [0.0, v]),
                ];
                if (quad[1].0 - quad[0].0).cross(quad[2].0 - quad[0].0).dot(n) < 0.0 {
                    quad.reverse();
                }
                let base = self.positions.len() as u32;
                for (p, uv) in quad {
                    self.positions.push(p.to_array());
                    self.normals.push(n.to_array());
                    self.colours.push(c);
                    self.uvs.push(uv);
                }
                self.indices.extend_from_slice(&[
                    base,
                    base + 1,
                    base + 2,
                    base,
                    base + 2,
                    base + 3,
                ]);
            }
        }
    }

    pub fn write(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colours);
        if self.textured {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(self.indices));
    }
}

/// How an animal stands this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Gait phase, radians.
    pub phase: f32,
    /// How far the legs swing, 0 (standing) to about 0.6 rad.
    pub swing: f32,
    /// Head pitch down, radians (a peck, a graze).
    pub head_down: f32,
    /// Head turn, radians left of ahead.
    pub glance: f32,
    /// Head forward and back with the steps (a bird's bob), m in rig units.
    pub bob: f32,
    /// Tail lift (bird) or swish (beast), radians.
    pub tail: f32,
    /// Side-to-side weight shift, radians of roll.
    pub shift: f32,
    /// 0 standing to 1 lying or roosting.
    pub down: f32,
    /// A blanket where a rider sits (`land-transport` riding).
    pub saddled: bool,
}

/// An animal's colours: body, accent, legs and head, its coat and pattern
/// applied.
pub fn colours(species: &LandSpecies, genome: &Genome) -> ([[f32; 3]; 4], usize) {
    let mut c = species.colours;
    let Some(keep) = species.keep.as_ref() else {
        return (c, 0);
    };
    let tint = |name: &str| -> Option<[f32; 3]> {
        Some(match name {
            "russet" => [0.62, 0.30, 0.14],
            "black" => [0.13, 0.12, 0.11],
            "grey" => [0.60, 0.60, 0.58],
            "red" => [0.55, 0.22, 0.12],
            "dun" => [0.72, 0.60, 0.42],
            "golden" => [0.95, 0.72, 0.25],
            "melanic" => [0.08, 0.08, 0.09],
            "albino" => [0.97, 0.95, 0.93],
            "bay" => [0.45, 0.28, 0.16],
            "chestnut" => [0.58, 0.3, 0.14],
            "dapple" => [0.7, 0.68, 0.64],
            // The rootling's (M26's sounder): pink is its own colour.
            "ginger" => [0.77, 0.43, 0.15],
            "gold" => [0.98, 0.69, 0.36],
            "sooty" => [0.40, 0.21, 0.23],
            _ => return None,
        })
    };
    let coat = genome.coat();
    if genome.morph() {
        if let Some(t) = tint(&keep.morph) {
            c[0] = t;
        }
    } else if coat > 0
        && let Some(t) = keep.coats.get(coat).and_then(|n| tint(n))
    {
        c[0] = t;
        if species.plan == Plan::Bird {
            c[3] = t;
        }
    }
    (c, genome.pattern())
}

/// An animal's coat for its form: its colours with its coat and pattern
/// applied.
pub fn coat(species: &LandSpecies, genome: &Genome) -> super::forms::Coat {
    let (c, pattern) = colours(species, genome);
    super::forms::Coat {
        body: c[0],
        pale: c[1],
        legs: c[2],
        head: c[3],
        pattern,
        // The coat against the species' own colour tints its hide.
        tint: [0, 1, 2].map(|i| c[0][i] / species.colours[0][i].max(0.02)),
    }
}

/// Build an animal at its pose: its form in model space (+X right, +Y up,
/// -Z forward), turned through `basis` (forward, up, right) into the mesh's
/// space round its feet.
#[allow(clippy::too_many_arguments)]
pub fn build(
    out: &mut Builder,
    species: &LandSpecies,
    genome: &Genome,
    sex: Sex,
    pose: &Pose,
    basis: [Vec3; 3],
) {
    let mut body = Builder::default();
    form(&mut body, species, genome, sex, pose);
    let m = Mat3::from_cols(basis[0], basis[1], basis[2]);
    // Model space faces -Z with +X right; the rig's basis is forward, up,
    // right.
    let to = |p: [f32; 3]| m * Vec3::new(-p[2], p[1], p[0]);
    let base = out.positions.len() as u32;
    for (p, n) in body.positions.iter().zip(&body.normals) {
        out.positions.push(to(*p).to_array());
        out.normals.push(to(*n).normalize_or(Vec3::Y).to_array());
    }
    out.colours.extend(body.colours);
    out.uvs.extend(body.uvs);
    out.textured |= body.textured;
    out.indices.extend(body.indices.iter().map(|i| i + base));
}

/// An animal's form at its pose into `body`, in model space.
fn form(body: &mut Builder, species: &LandSpecies, genome: &Genome, sex: Sex, pose: &Pose) {
    use super::forms;
    let s = genome.size_factor();
    let coat = coat(species, genome);
    let stance = forms::Stance {
        phase: pose.phase,
        walk: (pose.swing / 0.45).clamp(0.0, 1.0),
        head_down: pose.head_down,
        glance: pose.glance,
        bob: pose.bob,
        tail: pose.tail,
        shift: pose.shift,
        down: pose.down,
        saddled: pose.saddled,
    };
    match (species.plan, forms::Beast::of_id(&species.id)) {
        (Plan::Bird, _) => forms::bird(body, &coat, sex, &stance, s * species.height_m / 0.42),
        (_, kind) => {
            let kind = kind.unwrap_or(if species.plan == Plan::Horse {
                forms::Beast::Horse
            } else {
                forms::Beast::Plodder
            });
            forms::beast(
                body,
                kind,
                &coat,
                &stance,
                s * species.height_m / kind.withers_m(),
            );
        }
    }
}

/// An animal's boxes at its pose, placed but not built: what [`build`]
/// would build, as one joint per box (`play-slowdown` 4.2).
pub fn place(species: &LandSpecies, genome: &Genome, sex: Sex, pose: &Pose) -> Vec<Placed> {
    let mut body = Builder {
        record: Some(Vec::new()),
        ..Builder::default()
    };
    form(&mut body, species, genome, sex, pose);
    body.record.unwrap_or_default()
}

/// A box's joint in the mesh's space, for the rig's `basis` (forward, up,
/// right: orthonormal and right-handed). The form's frame maps to the
/// rig's through `basis` alone, since model space and back cancel.
///
/// `built` is the box as the mesh was built: a box that has stretched
/// since (a neck reaching to graze) is scaled along its own axes to its
/// size now, its hide stretched with it.
pub fn joint(p: &Placed, built: &Placed, basis: [Vec3; 3]) -> Transform {
    let m = Mat3::from_cols(basis[0], basis[1], basis[2]);
    let scale = p.dims / built.dims.max(Vec3::splat(1e-6));
    Transform::from_translation(m * p.o)
        .with_rotation(Quat::from_mat3(&m) * p.q)
        .with_scale(scale)
}

/// The skinned mesh of an animal's boxes: each box built about its own
/// centre, weighted wholly to its joint (the box's index), so posing the
/// joints with [`joint`] puts every vertex where [`build`] would.
pub fn skin(boxes: &[Placed]) -> Mesh {
    use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
    let mut out = Builder::default();
    let mut joints: Vec<[u16; 4]> = Vec::new();
    // Model space back to the form's frame.
    let back = |v: &[f32; 3]| [-v[2], v[1], v[0]];
    for (j, p) in boxes.iter().enumerate() {
        let mut one = Builder::default();
        super::forms::hide_box(&mut one, p.row, p.cell, p.dims, p.tint);
        let base = out.positions.len() as u32;
        out.positions.extend(one.positions.iter().map(back));
        out.normals.extend(one.normals.iter().map(back));
        out.colours.extend(one.colours);
        out.uvs.extend(one.uvs);
        out.indices.extend(one.indices.iter().map(|i| i + base));
        joints.resize(out.positions.len(), [j as u16, 0, 0, 0]);
    }
    let weights = vec![[1.0f32, 0.0, 0.0, 0.0]; joints.len()];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, out.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out.normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, out.colours);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, out.uvs);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(joints),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
    mesh.insert_indices(Indices::U32(out.indices));
    mesh
}
