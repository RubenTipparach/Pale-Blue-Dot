//! A dead world's ruins (`intro-cutscene` design 23y, Necromoria's ruins):
//! where its dead civilisation's houses, windmills, poles, mills and trees
//! stand, and what each is.
//!
//! Everything here is derived from the world's seed and
//! `assets/config/ruins.ron`, and never saved. A site is a point of the
//! icosahedral lattice at a coarse level whose roll is under the data's
//! chance and whose ground is dry and flat; its pieces are laid in its
//! tangent plane from the site's own roll. Only the generators the data
//! names have ruins: no other world falls back onto them.
//!
//! A ruined house is the building planner's own preset charted onto the real
//! cells ([`ruined_pieces`]) and cut broken by
//! [`crate::building::cut::cut_ruin`]. A dead trunk is the tree kit's own
//! tree with its leaves left out ([`dead_trunk`]).

use crate::building::presets::Preset;
use crate::building::site::Size;
use crate::building::{Piece, Shape};
use crate::planet_gen::{self, TerrainConfig};
use crate::scatter::{hash, roll};
use crate::settlement::chart::Patch;
use glam::{Vec2, Vec3};
use serde::Deserialize;

/// `assets/config/ruins.ron`: which worlds have ruins, how many and of what.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuinsData {
    /// The generator ids whose worlds have ruins.
    pub generators: Vec<u32>,
    /// The lattice level a site is a point of.
    pub site_level: u8,
    /// The share of the lattice's points that are a site's, before the
    /// ground is asked.
    pub chance: f32,
    /// A site's ground is flat: across a ring this far round it, metres,
    /// its height varies by no more than `flat_rise_m`.
    pub flat_reach_m: f32,
    pub flat_rise_m: f32,
    /// How far round its middle a site's pieces are laid, metres.
    pub spread_m: f32,
    /// Ruined houses a site, the least and the most.
    pub houses: (u32, u32),
    /// The planner's presets a ruined house is, at their small size.
    pub presets: Vec<String>,
    /// The kits (`kits.ron`) its walls are of.
    pub kits: Vec<String>,
    /// Derelict windmills a site, and the share of them fallen.
    pub windmills: (u32, u32),
    /// Broken towers a site, the least and the most: a stump standing and
    /// its shaft fallen beside it (`intro-cutscene` design 29).
    pub towers: (u32, u32),
    /// A great hall's broken shell a site, the least and the most.
    #[serde(default)]
    pub halls: (u32, u32),
    pub fallen_share: f32,
    /// Power poles in a leaning line, the least and the most.
    pub poles: (u32, u32),
    /// The chance a site has a water mill, and a saw bench.
    pub water_mill: f32,
    pub saw: f32,
    /// Dead trees a site, and the share of them snapped.
    pub trees: (u32, u32),
    pub snapped_share: f32,
    /// The rust the game's props are tinted, sRGB 0 to 1.
    pub rust: (f32, f32, f32),
    /// Dead wood's tint, sRGB 0 to 1.
    pub dead_wood: (f32, f32, f32),
    /// The dust the ruined houses' masonry is under, a tint, sRGB 0 to 1.
    pub dust: (f32, f32, f32),
    /// A site is drawn within this far of the eye, metres.
    pub shown_m: f32,
}

impl RuinsData {
    /// The shipped data.
    pub fn shipped() -> Self {
        ron::from_str(include_str!("../../../assets/config/ruins.ron")).expect("ruins.ron parses")
    }

    /// Whether the world a generator makes has ruins.
    pub fn on(&self, generator: u32) -> bool {
        self.generators.contains(&generator)
    }

    /// Every range in order, every share a share, every preset shipped.
    pub fn validate(&self, presets: &crate::building::presets::Presets) -> Result<(), String> {
        for (name, (lo, hi)) in [
            ("houses", self.houses),
            ("windmills", self.windmills),
            ("towers", self.towers),
            ("halls", self.halls),
            ("poles", self.poles),
            ("trees", self.trees),
        ] {
            if lo > hi {
                return Err(format!("{name}: {lo} is over {hi}"));
            }
        }
        for (name, v) in [
            ("chance", self.chance),
            ("fallen_share", self.fallen_share),
            ("water_mill", self.water_mill),
            ("saw", self.saw),
            ("snapped_share", self.snapped_share),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return Err(format!("{name} {v} is not a share"));
            }
        }
        if self.presets.is_empty() || self.kits.is_empty() {
            return Err("a ruin needs a preset and a kit".into());
        }
        if let Some(p) = self.presets.iter().find(|p| presets.get(p).is_none()) {
            return Err(format!("no preset {p}"));
        }
        if !(1..=10).contains(&self.site_level) {
            return Err(format!("site_level {} is off the lattice", self.site_level));
        }
        Ok(())
    }
}

/// A ruin site: where its middle is and its own seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub direction: Vec3,
    pub seed: u32,
}

/// What a piece of a ruin is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A ruined house: the planner's preset in a kit.
    House {
        preset: String,
        kit: String,
    },
    /// A derelict windmill, standing leaning or fallen.
    Windmill {
        fallen: bool,
    },
    Pole,
    /// A broken tower: its stump, and its shaft fallen along its turn.
    Tower,
    /// A great hall's broken shell.
    Hall,
    WaterMill,
    Saw,
    /// A dead tree, whole or snapped.
    Trunk {
        snapped: bool,
    },
}

/// A piece of a ruin: what, where it stands (a unit direction), its turn
/// about its up from north, how far it leans (radians, toward its turn), how
/// far it is sunk into the ground (metres) and its own seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub direction: Vec3,
    pub yaw: f32,
    pub lean: f32,
    pub sink_m: f32,
    pub seed: u32,
}

/// The world's seed folded to the scatter's word.
fn world_word(cfg: &TerrainConfig) -> u32 {
    hash((cfg.seed ^ (cfg.seed >> 32)) as u32 ^ 0x5eed_0dd5)
}

/// Whether the ground at `direction` is dry and, across a ring `reach_m`
/// round it, rises and falls no more than `rise_m`.
pub fn flat(cfg: &TerrainConfig, direction: Vec3, reach_m: f32, rise_m: f32) -> bool {
    let d = direction.normalize_or(Vec3::Y);
    let h = |x: Vec3| planet_gen::surface_altitude(cfg, x);
    let centre = h(d);
    if centre < cfg.sea_level_m + 0.5 {
        return false;
    }
    let (north, east) = crate::geo::north_east(d);
    let angle = reach_m / cfg.radius_m;
    let (mut lo, mut hi) = (centre, centre);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let t = east * a.cos() + north * a.sin();
        let at = h((d + t * angle).normalize());
        lo = lo.min(at);
        hi = hi.max(at);
    }
    lo >= cfg.sea_level_m + 0.5 && hi - lo <= rise_m
}

/// Every ruin site of the world `cfg` makes, by `data`: none for a
/// generator off its roster.
pub fn sites(generator: u32, cfg: &TerrainConfig, data: &RuinsData) -> Vec<Site> {
    if !data.on(generator) {
        return Vec::new();
    }
    let world = world_word(cfg);
    let mut out = Vec::new();
    crate::cell_key::each_point(data.site_level, |a| {
        let id = u32::from(a.face) << 26 | a.i << 13 | a.j;
        let seed = hash(id ^ world);
        if roll(seed, 1) >= data.chance {
            return;
        }
        let direction = crate::cell_key::direction(a);
        if flat(cfg, direction, data.flat_reach_m, data.flat_rise_m) {
            out.push(Site { direction, seed });
        }
    });
    out
}

/// A number in `lo..=hi` from a roll.
fn count((lo, hi): (u32, u32), r: f32) -> u32 {
    (lo + (r * (hi - lo + 1) as f32) as u32).min(hi)
}

/// A point `offset` metres (east, north) from `direction` in its tangent
/// plane, on a body `radius_m` round.
pub fn offset(direction: Vec3, offset: Vec2, radius_m: f32) -> Vec3 {
    let (north, east) = crate::geo::north_east(direction);
    (direction * radius_m + east * offset.x + north * offset.y).normalize()
}

/// How much room each piece wants round it, and how flat its ground must
/// be: (clear radius, rise), metres.
fn room(kind: &Kind) -> (f32, f32) {
    match kind {
        Kind::House { .. } => (8.5, 2.5),
        Kind::Windmill { fallen: true } => (6.0, 3.0),
        Kind::Windmill { fallen: false } => (3.0, 2.0),
        Kind::Pole => (0.6, 3.0),
        Kind::Tower => (7.0, 4.0),
        Kind::Hall => (14.0, 3.5),
        Kind::WaterMill => (3.0, 2.0),
        Kind::Saw => (1.4, 2.0),
        Kind::Trunk { .. } => (1.2, 3.0),
    }
}

/// A site's pieces, laid from its seed: houses near its middle, windmills
/// round them, a line of poles, a mill and a saw, and dead trees further
/// out. A piece whose ground is not flat enough or that would crowd
/// another is tried elsewhere a few times, then left out.
pub fn lay(site: &Site, cfg: &TerrainConfig, data: &RuinsData) -> Vec<Item> {
    let mut k = 100u32;
    let mut next = || {
        k += 1;
        roll(site.seed, k)
    };
    let mut items: Vec<(Item, Vec2, f32)> = Vec::new();
    let spread = data.spread_m;
    let place = |items: &mut Vec<(Item, Vec2, f32)>,
                 next: &mut dyn FnMut() -> f32,
                 kind: Kind,
                 near: f32,
                 far: f32,
                 at: Option<Vec2>| {
        let (clear, rise) = room(&kind);
        let attempts = if at.is_some() { 1 } else { 10 };
        for attempt in 0..attempts {
            let p = match at {
                Some(p) if attempt == 0 => p,
                _ => {
                    let a = next() * std::f32::consts::TAU;
                    let r = near + (far - near) * next().sqrt();
                    Vec2::new(a.cos(), a.sin()) * r
                }
            };
            if items.iter().any(|(_, q, c)| q.distance(p) < clear + c) {
                continue;
            }
            let direction = offset(site.direction, p, cfg.radius_m);
            if !flat(cfg, direction, clear.max(1.0), rise) {
                continue;
            }
            let seed = hash(site.seed ^ (items.len() as u32).wrapping_mul(0x9e37_79b9));
            let r = |s: u32| roll(seed, s);
            let (lean, sink_m) = match &kind {
                Kind::House { .. } => (0.0, 0.0),
                Kind::Windmill { fallen: true } => (1.45 + 0.12 * r(2), 0.15),
                Kind::Windmill { fallen: false } => (0.05 + 0.2 * r(2), 0.15 + 0.3 * r(3)),
                Kind::Pole => (0.08 + 0.4 * r(2), 0.1),
                // its stump is baked a metre into the ground
                Kind::Tower => (0.0, 1.0),
                // its walls are baked 0.8 m into the ground
                Kind::Hall => (0.0, 0.8),
                Kind::WaterMill => (0.08 + 0.12 * r(2), 0.4 + 0.3 * r(3)),
                Kind::Saw => (1.3 + 0.25 * r(2), 0.05),
                Kind::Trunk { snapped } => (if *snapped { 0.05 } else { 0.03 } + 0.12 * r(2), 0.05),
            };
            items.push((
                Item {
                    kind,
                    direction,
                    yaw: r(1) * std::f32::consts::TAU,
                    lean,
                    sink_m,
                    seed,
                },
                p,
                clear,
            ));
            return;
        }
    };
    for _ in 0..count(data.houses, next()) {
        let preset = data.presets
            [(next() * data.presets.len() as f32) as usize % data.presets.len()]
        .clone();
        let kit = data.kits[(next() * data.kits.len() as f32) as usize % data.kits.len()].clone();
        place(
            &mut items,
            &mut next,
            Kind::House { preset, kit },
            0.0,
            spread * 0.55,
            None,
        );
    }
    for _ in 0..count(data.windmills, next()) {
        let fallen = next() < data.fallen_share;
        place(
            &mut items,
            &mut next,
            Kind::Windmill { fallen },
            spread * 0.3,
            spread * 0.9,
            None,
        );
    }
    for _ in 0..count(data.towers, next()) {
        place(
            &mut items,
            &mut next,
            Kind::Tower,
            spread * 0.2,
            spread * 0.9,
            None,
        );
    }
    for _ in 0..count(data.halls, next()) {
        place(
            &mut items,
            &mut next,
            Kind::Hall,
            spread * 0.3,
            spread * 1.0,
            None,
        );
    }
    // The poles in a line across the site, each a few metres on.
    let poles = count(data.poles, next());
    let a = next() * std::f32::consts::TAU;
    let along = Vec2::new(a.cos(), a.sin());
    let start = Vec2::new(next() - 0.5, next() - 0.5) * spread * 0.6 - along * 3.5 * poles as f32;
    for i in 0..poles {
        let p = start + along * 7.0 * i as f32;
        place(&mut items, &mut next, Kind::Pole, 0.0, spread, Some(p));
    }
    if next() < data.water_mill {
        place(
            &mut items,
            &mut next,
            Kind::WaterMill,
            spread * 0.3,
            spread * 0.9,
            None,
        );
    }
    if next() < data.saw {
        place(&mut items, &mut next, Kind::Saw, 0.0, spread * 0.6, None);
    }
    for _ in 0..count(data.trees, next()) {
        let snapped = next() < data.snapped_share;
        place(
            &mut items,
            &mut next,
            Kind::Trunk { snapped },
            spread * 0.45,
            spread * 1.15,
            None,
        );
    }
    items.into_iter().map(|(item, _, _)| item).collect()
}

/// A ruined house's pieces: `preset` at its small size in `kit`, charted
/// onto `patch` with its middle on patch cell `at`, its side 0 on that
/// cell's side `turn`, on the highest ground under it (`ground`, the first
/// layer over the ground in a cell). Only its ground storey's walls and
/// floors are kept: no roof, door, stair, lantern or furniture.
pub fn ruined_pieces(
    patch: &Patch,
    at: usize,
    turn: usize,
    preset: &Preset,
    kit: &str,
    ground: &dyn Fn(u32) -> Option<u16>,
) -> Result<Vec<Piece>, String> {
    let mut plan = preset.plan(Size::Small);
    plan.kit = kit.to_string();
    let probe = crate::building::plan::chart_plan(patch, &plan, at, turn, 0)?;
    let base = probe
        .iter()
        .filter_map(|(_, p)| match p.shape {
            Shape::Floor { cell, .. } => ground(cell),
            _ => None,
        })
        .max()
        .ok_or("a ruin with no floor")?;
    let charted = crate::building::plan::chart_plan(patch, &plan, at, turn, base)?;
    Ok(charted
        .into_iter()
        .map(|(_, p)| p)
        .filter(|p| match p.shape {
            Shape::Wall { layer, .. } | Shape::Floor { layer, .. } => layer == base,
            _ => false,
        })
        .collect())
}

/// A triangle list: each corner's position, normal and texture coordinates.
pub type Tris = Vec<([f32; 3], [f32; 3], [f32; 2])>;

/// A dead tree's mesh, from the tree kit's own tree `model` with its leaves
/// left out: its bark's triangles, in the tree's frame, y up, metres.
/// `snap`, when given, is the height it broke at and the break's seed: the
/// trunk under a jagged line about it is kept, and closed by a splintered
/// crown in the second list (the broken wood).
pub fn dead_trunk(model: &crate::tree_kit::TreeModel, snap: Option<(f32, u32)>) -> (Tris, Tris) {
    let bark = &model.vertices[..model.bark];
    let Some((snap, seed)) = snap else {
        return (
            bark.iter().map(|v| (v.position, v.normal, v.uv)).collect(),
            Vec::new(),
        );
    };
    // The break: a jagged line about `snap`, by the angle round the trunk.
    let teeth = 5.0 + (roll(seed, 1) * 3.0).floor();
    let phase = roll(seed, 2) * std::f32::consts::TAU;
    let line = |p: Vec3| {
        let a = p.z.atan2(p.x) + phase;
        let saw = (a * teeth / std::f32::consts::TAU).fract();
        snap + (saw - 0.5).abs() * 0.7 - 0.17
    };
    let f = |p: Vec3| p.y - line(p);
    let mut kept: Tris = Vec::new();
    let mut cut: Vec<[Vec3; 2]> = Vec::new();
    for tri in bark.chunks_exact(3) {
        let p: Vec<Vec3> = tri.iter().map(|v| Vec3::from(v.position)).collect();
        let d: Vec<f32> = p.iter().map(|&q| f(q)).collect();
        if d.iter().all(|&x| x <= 0.0) {
            kept.extend(tri.iter().map(|v| (v.position, v.normal, v.uv)));
            continue;
        }
        if d.iter().all(|&x| x > 0.0) {
            continue;
        }
        // Clip the triangle to the part under the line.
        let mut poly: Vec<([f32; 3], [f32; 3], [f32; 2])> = Vec::new();
        let mut on: Vec<Vec3> = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (a, b) = (&tri[i], &tri[j]);
            if d[i] <= 0.0 {
                poly.push((a.position, a.normal, a.uv));
            }
            if (d[i] <= 0.0) != (d[j] <= 0.0) {
                let t = d[i] / (d[i] - d[j]);
                let lerp3 = |x: [f32; 3], y: [f32; 3]| {
                    (Vec3::from(x) + (Vec3::from(y) - Vec3::from(x)) * t).to_array()
                };
                let uv = (Vec2::from(a.uv) + (Vec2::from(b.uv) - Vec2::from(a.uv)) * t).to_array();
                let q = lerp3(a.position, b.position);
                poly.push((q, lerp3(a.normal, b.normal), uv));
                on.push(Vec3::from(q));
            }
        }
        for i in 1..poly.len().saturating_sub(1) {
            kept.extend([poly[0], poly[i], poly[i + 1]]);
        }
        if on.len() == 2 {
            cut.push([on[0], on[1]]);
        }
    }
    // Close the break: each cut edge fanned to a splinter's tip inside it,
    // a little lower, so the broken wood shows.
    let mut wood: Tris = Vec::new();
    if !cut.is_empty() {
        let n = (cut.len() * 2) as f32;
        let mid = cut
            .iter()
            .flat_map(|c| c.iter())
            .fold(Vec3::ZERO, |s, p| s + *p)
            / n;
        let tip = mid - Vec3::Y * 0.12;
        for [a, b] in cut {
            let (a, b) = if (b - a).cross(tip - a).y < 0.0 {
                (b, a)
            } else {
                (a, b)
            };
            let normal = (b - a).cross(tip - a);
            let normal = normal.normalize_or(Vec3::Y).to_array();
            let uv = |p: Vec3| [p.x * 2.0 + p.y, p.z * 2.0 + p.y];
            wood.extend([
                (a.to_array(), normal, uv(a)),
                (b.to_array(), normal, uv(b)),
                (tip.to_array(), normal, uv(tip)),
            ]);
        }
    }
    (kept, wood)
}

#[cfg(test)]
mod tests;
