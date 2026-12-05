//! The vortex's floating islands (`intro-cutscene` design 33, round 7b; the
//! owner: "it would be cool to have like a chunk of land on the
//! buildings"): a chunk of the world torn out, for whatever stands on the
//! ground to fly on.
//!
//! An island is real hex cells: the planner's flat disc
//! (`building::plan::flat_patch`, the gold standard's 2.833 m cells on a
//! 300 m body), read in the tangent frame at its middle cell, as a plot is
//! cut. Each cell is a column cut the way the terrain is, in the terrain
//! atlas's own tiles (`tilesets/atlas.png`; every sheet has (0,0) its
//! ground, (1,0) that ground fading into the earth, (2,0) the earth and
//! (3,0) the stone), by whole 1 m layers: its top, its sides down to its
//! foot, and its foot. The columns run deeper toward the middle with a
//! hash's jitter, and a rim column or two hangs lower, so the underside is
//! jagged and tapers to a point. A road is the towns' `roaddirt` on the
//! cells it crosses; a pond is its cells sunk half a layer in sand, with
//! still water over them. Terrain is built in code (CLAUDE.md, "Models are
//! baked": the exception for terrain meshes and houses); the houses on the
//! islands are the building planner's own presets, cut by its own cut.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_core::building::Cells;
use pbd_core::settlement::pieces::{Frame, Meshes};
use std::collections::HashMap;

/// The flat disc's body radius, m (`flat_patch`'s).
const BODY_M: f32 = 300.0;
/// The layer the islands' ground and the houses' floors stand on: the one
/// at the body's radius (`column::BASE_M` is -145), where the disc's cells
/// are the gold standard's 2.833 m.
const BASE: u16 = (-pbd_core::column::BASE_M) as u16;
/// The atlas's sheets the islands wear (`planet_terrain::TILESETS`' order).
const BEACH: u32 = 2;
const FIELDS: u32 = 4;
/// How far a pond's cells are sunk, and its water under the rim, m.
const POND_SINK_M: f32 = 0.5;
const WATER_M: f32 = 0.15;

/// What an island carries on its top.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Top {
    /// Grass all over.
    Grass,
    /// Grass with a dirt road along its middle row.
    Road,
    /// Sand round a pond of still water in its middle ring.
    Pond,
}

/// The height of the water's surface on a pond island, m, in its frame.
pub const POND_WATER_Y: f32 = -WATER_M;

fn hash(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(747_796_405) ^ k.wrapping_mul(2_891_336_453);
    x ^= x >> 16;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    (x % 10_000) as f32 / 10_000.0
}

/// A triangle list being gathered for one material.
#[derive(Default)]
struct Buf {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    u: Vec<[f32; 2]>,
}

impl Buf {
    /// A convex polygon (fan) facing `normal`, wound to face it.
    fn poly(&mut self, pts: &[Vec3], uvs: &[Vec2], normal: Vec3) {
        for k in 1..pts.len() - 1 {
            let (a, mut b, mut c) = (0, k, k + 1);
            let face = (pts[b] - pts[a]).cross(pts[c] - pts[a]);
            if face.dot(normal) < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            for i in [a, b, c] {
                self.p.push(pts[i].to_array());
                self.n.push(normal.to_array());
                self.u.push(uvs[i].to_array());
            }
        }
    }

    fn mesh(self) -> Option<Mesh> {
        if self.p.is_empty() {
            return None;
        }
        let count = self.p.len() as u32;
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.u)
            .with_inserted_indices(Indices::U32((0..count).collect())),
        )
    }
}

/// A tile of the atlas: its uv at (s, t) in 0..1 across it (t down).
fn tile(sheet: u32, col: u32, row: u32, s: f32, t: f32) -> Vec2 {
    let inset = 0.5 / 512.0;
    let size = 32.0 / 512.0 - 2.0 * inset;
    let u0 = ((sheet % 4) * 128 + col * 32) as f32 / 512.0 + inset;
    let v0 = ((sheet / 4) * 128 + row * 32) as f32 / 512.0 + inset;
    Vec2::new(u0 + s.clamp(0.0, 1.0) * size, v0 + t.clamp(0.0, 1.0) * size)
}

/// The flat disc's cells and its frame, `rings` round the middle.
pub struct Ground {
    pub patch: pbd_core::settlement::chart::Patch,
    pub frame: Frame,
}

impl Ground {
    pub fn new(rings: i32) -> Self {
        let patch = pbd_core::building::plan::flat_patch(rings);
        let frame = {
            let cells = Cells::new(&patch);
            pbd_core::building::cut::frame_at(&cells, patch.keys[0], BASE, BODY_M)
                .expect("the disc's middle cell")
        };
        Self { patch, frame }
    }

    /// A point of the body (planet-centred) in the frame.
    pub fn local(&self, p: Vec3) -> Vec3 {
        let d = p - self.frame.origin;
        Vec3::new(
            d.dot(self.frame.x),
            d.dot(self.frame.y),
            d.dot(self.frame.z),
        )
    }

    /// A direction in the frame.
    pub fn turn(&self, n: Vec3) -> Vec3 {
        Vec3::new(
            n.dot(self.frame.x),
            n.dot(self.frame.y),
            n.dot(self.frame.z),
        )
    }

    /// A direction from the body's centre at `h` m over the base layer's
    /// floor, in the frame.
    fn at(&self, dir: Vec3, h: f32) -> Vec3 {
        let r = BODY_M + pbd_core::column::layer_altitude(BASE as usize) + h;
        self.local(dir.normalize() * r)
    }

    /// Meshes cut on the body (a plot's), in the frame.
    pub fn meshes_in_frame(&self, meshes: &Meshes) -> Vec<(String, Mesh)> {
        meshes
            .iter()
            .filter(|(_, b)| !b.positions.is_empty())
            .map(|(name, b)| {
                let p: Vec<[f32; 3]> = b
                    .positions
                    .iter()
                    .map(|p| self.local(Vec3::from(*p)).to_array())
                    .collect();
                let n: Vec<[f32; 3]> = b
                    .normals
                    .iter()
                    .map(|n| self.turn(Vec3::from(*n)).to_array())
                    .collect();
                let count = p.len() as u32;
                let mesh = Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::default(),
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs.clone())
                .with_inserted_indices(Indices::U32((0..count).collect()));
                (name.clone(), mesh)
            })
            .collect()
    }
}

/// An island's meshes: in the terrain atlas, and by settlement texture
/// (the road's dirt, the pond's water).
pub struct Island {
    pub atlas: Mesh,
    pub textured: Vec<(String, Mesh)>,
}

/// Cut an island of `ground`'s cells, its top `top`, its jitter by `seed`.
pub fn island(ground: &Ground, top: Top, seed: u32) -> Island {
    let patch = &ground.patch;
    let n = patch.cells.len();
    let centre: Vec<Vec3> = patch
        .cells
        .iter()
        .map(|c| ground.at(c.direction, 0.0))
        .collect();
    // the middles' spacing as cut at the base layer's height (the disc's
    // 2.833 m at its body's radius, a little wider up at the layer)
    let spacing = centre
        .iter()
        .map(|c| Vec2::new(c.x, c.z).length())
        .filter(|d| *d > 0.5)
        .fold(f32::MAX, f32::min);
    let ring_of = |p: Vec3| (Vec2::new(p.x, p.z).length() / spacing).round() as i32;
    let rings = centre.iter().map(|c| ring_of(*c)).max().unwrap_or(0);
    // each cell's top and foot, m in the frame
    let mut tops = vec![0.0f32; n];
    let mut feet = vec![0.0f32; n];
    let mut road = vec![false; n];
    for i in 0..n {
        let d = ring_of(centre[i]);
        let jitter = (hash(seed, i as u32) * 2.0).floor();
        // whole layers, a step and a half deeper each ring in, the middle
        // a layer more: a stepped cone
        let mut depth = (2.0 + (rings - d) as f32 * 1.5 + jitter * 0.5).round();
        if d == 0 && rings > 1 {
            depth += 1.0;
        }
        // a stone hangs from the rim here and there
        if d == rings && hash(seed + 7, i as u32) > 0.75 {
            depth += 1.0;
        }
        feet[i] = -depth.max(2.0);
        if top == Top::Pond && d < rings {
            tops[i] = -POND_SINK_M;
        }
        road[i] = top == Top::Road && centre[i].z.abs() < 0.8;
    }
    // each edge's other cell, by its two corners
    let key = |p: Vec3| ((p.x * 50.0).round() as i32, (p.z * 50.0).round() as i32);
    type Edge = ((i32, i32), (i32, i32));
    let mut edges: HashMap<Edge, Vec<usize>> = HashMap::new();
    let corners: Vec<Vec<Vec3>> = patch
        .cells
        .iter()
        .map(|c| c.corners.iter().map(|k| ground.at(*k, 0.0)).collect())
        .collect();
    for (i, cs) in corners.iter().enumerate() {
        for k in 0..cs.len() {
            let (a, b) = (key(cs[k]), key(cs[(k + 1) % cs.len()]));
            edges
                .entry(if a < b { (a, b) } else { (b, a) })
                .or_default()
                .push(i);
        }
    }
    let mut atlas = Buf::default();
    let mut dirt = Buf::default();
    let mut water = Buf::default();
    for i in 0..n {
        let c = &patch.cells[i];
        let cs = &corners[i];
        let top_y = tops[i];
        let at = |dir: Vec3, y: f32| ground.at(dir, y);
        // the top
        let pts: Vec<Vec3> = c.corners.iter().map(|k| at(*k, top_y)).collect();
        let mid = at(c.direction, top_y);
        let mut fan = vec![mid];
        fan.extend(pts.iter().copied());
        fan.push(pts[0]);
        let flat = |p: Vec3| ((p.x - mid.x) / 3.0 + 0.5, (p.z - mid.z) / 3.0 + 0.5);
        if road[i] {
            let uv: Vec<Vec2> = fan
                .iter()
                .map(|p| Vec2::new(p.x / 2.0, p.z / 2.0))
                .collect();
            fan_into(&mut dirt, &fan, &uv, Vec3::Y);
        } else {
            let sheet = if top == Top::Pond { BEACH } else { FIELDS };
            let uv: Vec<Vec2> = fan
                .iter()
                .map(|p| {
                    let (s, t) = flat(*p);
                    tile(sheet, 0, 0, s, t)
                })
                .collect();
            fan_into(&mut atlas, &fan, &uv, Vec3::Y);
        }
        // the pond's water over a sunk cell
        if top == Top::Pond && top_y < 0.0 {
            let w: Vec<Vec3> = c.corners.iter().map(|k| at(*k, -WATER_M)).collect();
            let wm = at(c.direction, -WATER_M);
            let mut wf = vec![wm];
            wf.extend(w.iter().copied());
            wf.push(w[0]);
            let uv: Vec<Vec2> = wf.iter().map(|p| Vec2::new(p.x / 2.0, p.z / 2.0)).collect();
            fan_into(&mut water, &wf, &uv, Vec3::Y);
        }
        // the foot
        let foot: Vec<Vec3> = c.corners.iter().map(|k| at(*k, feet[i])).collect();
        let fm = at(c.direction, feet[i]);
        let mut ff = vec![fm];
        ff.extend(foot.iter().copied());
        ff.push(foot[0]);
        let uv: Vec<Vec2> = ff
            .iter()
            .map(|p| {
                let (s, t) = flat(*p);
                tile(FIELDS, 3, 0, s, t)
            })
            .collect();
        fan_into(&mut atlas, &ff, &uv, Vec3::NEG_Y);
        // the sides: where no cell is beside it, or the one beside it is
        // shallower or lower
        let sheet = if top == Top::Pond { BEACH } else { FIELDS };
        for k in 0..cs.len() {
            let (ka, kb) = (c.corners[k], c.corners[(k + 1) % cs.len()]);
            let (a, b) = (key(cs[k]), key(cs[(k + 1) % cs.len()]));
            let other = edges
                .get(&if a < b { (a, b) } else { (b, a) })
                .and_then(|v| v.iter().copied().find(|&j| j != i));
            let out = {
                let m = (cs[k] + cs[(k + 1) % cs.len()]) * 0.5 - centre[i];
                Vec3::new(m.x, 0.0, m.z).normalize_or(Vec3::X)
            };
            let mut spans: Vec<(f32, f32)> = Vec::new();
            match other {
                None => spans.push((top_y, feet[i])),
                Some(j) => {
                    if tops[j] < top_y {
                        spans.push((top_y, tops[j]));
                    }
                    if feet[j] > feet[i] {
                        spans.push((feet[j], feet[i]));
                    }
                }
            }
            for (hi, lo) in spans {
                // in whole layers, each in the tile its depth wears
                let mut y = hi;
                while y > lo + 1e-3 {
                    // to the next whole layer down
                    let next = (y - 1e-3).floor().max(lo);
                    let layer = (-y + 1e-4).floor();
                    let (t0, t1) = (-y - layer, (-next - layer).min(1.0));
                    let col = if layer < 1.0 {
                        1
                    } else if layer < 3.0 {
                        2
                    } else {
                        3
                    };
                    let q = [at(ka, y), at(kb, y), at(kb, next), at(ka, next)];
                    let uv = [
                        tile(sheet, col, 0, 0.0, t0),
                        tile(sheet, col, 0, 1.0, t0),
                        tile(sheet, col, 0, 1.0, t1),
                        tile(sheet, col, 0, 0.0, t1),
                    ];
                    atlas.poly(&q, &uv, out);
                    y = next;
                }
            }
        }
    }
    let mut textured = Vec::new();
    if let Some(m) = dirt.mesh() {
        textured.push(("roaddirt".to_string(), m));
    }
    if let Some(m) = water.mesh() {
        textured.push(("still_water".to_string(), m));
    }
    Island {
        atlas: atlas.mesh().expect("an island has ground"),
        textured,
    }
}

/// A fan (centre first, the rim closed) into `buf`, facing `normal`.
fn fan_into(buf: &mut Buf, fan: &[Vec3], uv: &[Vec2], normal: Vec3) {
    for k in 1..fan.len() - 1 {
        buf.poly(
            &[fan[0], fan[k], fan[k + 1]],
            &[uv[0], uv[k], uv[k + 1]],
            normal,
        );
    }
}

/// A building planner preset (`blueprints.ron`, small size) charted onto
/// `ground`'s middle and cut by the planner's own cut, with its doors'
/// leaves shut: its meshes by texture, in the frame.
pub fn house(ground: &Ground, preset: &str, turn: usize) -> Vec<(String, Mesh)> {
    let presets = pbd_core::building::presets::Presets::shipped();
    let Some(preset) = presets.get(preset) else {
        return Vec::new();
    };
    let plan = preset.plan(pbd_core::building::site::Size::Small);
    let Ok(charted) = pbd_core::building::plan::chart_plan(&ground.patch, &plan, 0, turn, BASE)
    else {
        return Vec::new();
    };
    let pieces: Vec<_> = charted.into_iter().map(|(_, p)| p).collect();
    let refs: Vec<_> = pieces.iter().collect();
    let kits = pbd_app::towns::load_kits();
    let repeats = pbd_app::towns::load_repeats();
    let repeat = |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0);
    let cells = Cells::new(&ground.patch);
    let Some(cut) =
        pbd_core::building::cut::cut(&cells, ground.patch.keys[0], &refs, &kits, &repeat, BODY_M)
    else {
        return Vec::new();
    };
    let mut meshes = cut.meshes;
    for leaf in &cut.solids.doors {
        for (name, buf) in leaf.mesh(cut.solids.frame, 0.0, &repeat) {
            let into = meshes.entry(name).or_default();
            into.positions.extend(buf.positions);
            into.normals.extend(buf.normals);
            into.uvs.extend(buf.uvs);
        }
    }
    meshes.remove(pbd_core::building::cut::FLAME);
    ground.meshes_in_frame(&meshes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An island is whole: its ground near the frame's top, its underside
    /// tapering below, every vertex finite; a pond island has its water; a
    /// house is cut on the same cells and stands on them.
    #[test]
    fn an_island_is_a_chunk_of_cells_and_a_house_stands_on_it() {
        use bevy::mesh::VertexAttributeValues;
        let ground = Ground::new(2);
        for top in [Top::Grass, Top::Road, Top::Pond] {
            let isl = island(&ground, top, 3);
            let Some(VertexAttributeValues::Float32x3(ps)) =
                isl.atlas.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            let hi = ps.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let lo = ps.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(hi.abs() < 0.2, "top {hi}");
            assert!(lo < -5.0, "underside {lo}");
            // the cells are the gold standard's width: two rings of 2.833 m
            // and a cell's half, across
            let xs = ps.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            assert!(
                (2.0 * 2.833 + 0.7..2.0 * 2.833 + 1.7).contains(&xs),
                "half across {xs}"
            );
            assert!(ps.iter().all(|p| p.iter().all(|v| v.is_finite())));
            assert_eq!(
                top == Top::Pond,
                isl.textured.iter().any(|(n, _)| n == "still_water")
            );
            assert_eq!(
                top == Top::Road,
                isl.textured.iter().any(|(n, _)| n == "roaddirt")
            );
        }
    }
}
