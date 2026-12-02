//! A ruin cut (`intro-cutscene` design 23y, Necromoria's ruins): the
//! planner's own pieces, its walls broken at uneven heights and its floors
//! strewn with rubble and a fallen slab of its roof.
//!
//! A broken wall is one masonry run, as the planner's wall is, whose top is a
//! broken line stepped in courses ([`COURSE_M`]): down to the floor across a
//! doorway, to the sill across a window. A rubble heap is one low mound with
//! an irregular rim and smooth normals; the fallen slab is a broken-edged
//! slab of the kit's roof material lying tilted on the floor. Everything is
//! drawn from the ruin's seed, so the same ruin is cut the same every time.

use super::{Cells, Cut, Cutter, FLOOR_LIFT_M, SILL_M, ccw, cut_with};
use crate::building::{Opening, Piece, Shape};
use crate::scatter::{hash, roll};
use crate::settlement::pieces::Solid;
use crate::settlement::{Kit, Kits, WallFaces};
use glam::{Vec2, Vec3};

/// A broken wall's top steps in courses this high, metres.
pub const COURSE_M: f32 = 0.25;
/// A broken wall's top is drawn a piece this long at a time, metres.
const PIECE_M: f32 = 0.6;
/// The least share of its storey a ruined wall keeps.
const LOWEST: f32 = 0.3;
/// The most share of its storey a ruined wall keeps.
const HIGHEST: f32 = 0.95;
/// The texture rubble is drawn in.
pub const RUBBLE: &str = "rubble";
/// The share of a ruin's floors that carry a rubble heap.
const RUBBLE_SHARE: f32 = 0.6;
/// A rubble heap's rim, in points round it.
const RIM: usize = 10;
/// A fallen slab's thickness, metres, and how far it is tipped, radians.
const SLAB_THICK_M: f32 = 0.09;
const SLAB_TILT: f32 = 0.22;

/// `pieces` cut as a ruin: [`super::cut_on`]'s cut, every wall broken and
/// the floors strewn with debris, all drawn from `seed`. The caller passes
/// only what a ruin keeps (walls and floors; no roof, door or furniture).
#[allow(clippy::too_many_arguments)]
pub fn cut_ruin(
    cells: &Cells,
    anchor: u32,
    pieces: &[&Piece],
    kits: &Kits,
    repeat: &dyn Fn(&str) -> f32,
    radius_m: f32,
    ground: &dyn Fn(u32) -> Option<u16>,
    seed: u32,
) -> Option<Cut> {
    cut_with(
        cells,
        anchor,
        pieces,
        kits,
        repeat,
        radius_m,
        ground,
        Some(seed),
    )
}

/// The broken top of a wall `len` metres long in a storey `storey_m` high:
/// its runs along the wall, each `(from, to, height)` in metres over the
/// floor, a gap where the height is zero. `opening` is the span of a
/// doorway or a window along the wall and the most the wall keeps across it
/// (nothing across a doorway, the sill across a window).
pub fn broken_top(
    len: f32,
    storey_m: f32,
    opening: Option<(f32, f32, f32)>,
    seed: u32,
) -> Vec<(f32, f32, f32)> {
    let r = |k: u32| roll(seed, k);
    let n = ((len / PIECE_M).round() as usize).max(2);
    // The wall's own height, and one end left a little higher.
    let share = LOWEST + (HIGHEST - LOWEST) * r(1);
    let tilt = (r(2) - 0.5) * 0.9;
    // A walk along the wall: mostly small steps, now and then a deep break
    // where the masonry fell, so the top is a ragged line and never a row
    // of teeth.
    let mut h = share * (0.6 + 0.4 * r(3));
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = (i as f32 + 0.5) / n as f32 - 0.5;
            let k = 10 + 3 * i as u32;
            if i > 0 {
                h += (r(k) - 0.5) * 0.35 * share;
                if r(k + 1) < 0.12 {
                    h -= 0.35 * share;
                } else if r(k + 2) < 0.2 {
                    h = h.max(share * 0.8);
                }
            }
            h = h.clamp(0.1, HIGHEST);
            h + tilt * t * share
        })
        .collect();
    let heights: Vec<f32> = (0..n)
        .map(|i| {
            let (a, c) = (raw[i.saturating_sub(1)], raw[(i + 1).min(n - 1)]);
            let h = (0.2 * a + 0.6 * raw[i] + 0.2 * c).clamp(0.12, HIGHEST) * storey_m;
            ((h / COURSE_M).round().max(1.0) * COURSE_M).min(storey_m)
        })
        .collect();
    let mut breaks: Vec<f32> = (0..=n).map(|k| k as f32 * len / n as f32).collect();
    if let Some((o0, o1, _)) = opening {
        breaks.extend([o0.clamp(0.0, len), o1.clamp(0.0, len)]);
    }
    breaks.sort_by(f32::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut runs: Vec<(f32, f32, f32)> = Vec::new();
    for w in breaks.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid = (a + b) * 0.5;
        let index = ((mid / len * n as f32) as usize).min(n - 1);
        let mut h = heights[index];
        if let Some((o0, o1, cap)) = opening
            && mid > o0
            && mid < o1
        {
            h = h.min(cap);
        }
        match runs.last_mut() {
            Some(last) if (last.2 - h).abs() < 1e-4 => last.1 = b,
            _ => runs.push((a, b, h)),
        }
    }
    runs
}

impl Cutter<'_> {
    /// A wall from `p0` to `p1` in plan (past both corners), its floor at
    /// `y0` and its storey's top at `y1`, cut broken (`seed` its own).
    pub(super) fn broken_wall(
        &mut self,
        kit: &Kit,
        faces: &WallFaces,
        (p0, p1): (Vec2, Vec2),
        (y0, y1): (f32, f32),
        opening: Opening,
        seed: u32,
    ) {
        let len = p0.distance(p1);
        if len < 1e-3 {
            return;
        }
        let along = (p1 - p0) / len;
        let across = Vec2::new(-along.y, along.x);
        let half = faces.thickness_m * 0.5;
        let span = match opening {
            Opening::None => None,
            Opening::Door => {
                let w = kit.door_m.0;
                Some(((len - w) * 0.5, (len + w) * 0.5, 0.0))
            }
            Opening::Window => {
                let (w, _) = kit.window_m.unwrap_or(crate::settlement::pieces::WINDOW_M);
                let sill = (SILL_M / COURSE_M).floor() * COURSE_M;
                Some(((len - w) * 0.5, (len + w) * 0.5, sill))
            }
        };
        let runs = broken_top(len, y1 - y0, span, seed);
        let side = faces.outside.clone();
        let cap = faces.edge.clone();
        let rs = (self.repeat)(&side).max(0.1);
        let rc = (self.repeat)(&cap).max(0.1);
        let plan = |u: f32, off: f32| p0 + along * u + across * off;
        let at = |u: f32, off: f32, y: f32| {
            let p = plan(u, off);
            Vec3::new(p.x, y, p.y)
        };
        for &(ua, ub, h) in runs.iter().filter(|r| r.2 > 0.0) {
            let yt = y0 + h;
            for sign in [1.0, -1.0] {
                let off = half * sign;
                self.quad(
                    &side,
                    [
                        at(ua, off, y0),
                        at(ub, off, y0),
                        at(ub, off, yt),
                        at(ua, off, yt),
                    ],
                    [
                        Vec2::new(ua / rs, -y0 / rs),
                        Vec2::new(ub / rs, -y0 / rs),
                        Vec2::new(ub / rs, -yt / rs),
                        Vec2::new(ua / rs, -yt / rs),
                    ],
                    Vec3::new(across.x * sign, 0.0, across.y * sign),
                );
            }
            let outline = [
                plan(ua, -half),
                plan(ub, -half),
                plan(ub, half),
                plan(ua, half),
            ];
            self.quad(
                &cap,
                outline.map(|p| Vec3::new(p.x, yt, p.y)),
                outline.map(|p| p / rc),
                Vec3::Y,
            );
            for p in outline {
                self.reach(p);
            }
            self.solids.push(Solid {
                outline: ccw(outline.to_vec()),
                y0,
                y1: yt,
            });
        }
        // The steps between runs and the wall's two ends: each faces the
        // lower side.
        let mut edges = vec![(0.0, 0.0, runs.first().map_or(0.0, |r| r.2))];
        for w in runs.windows(2) {
            edges.push((w[0].1, w[0].2, w[1].2));
        }
        edges.push((len, runs.last().map_or(0.0, |r| r.2), 0.0));
        for (u, left, right) in edges {
            if (left - right).abs() < 1e-4 {
                continue;
            }
            let (lo, hi) = (y0 + left.min(right), y0 + left.max(right));
            let facing = if left > right { along } else { -along };
            self.quad(
                &side,
                [
                    at(u, -half, lo),
                    at(u, half, lo),
                    at(u, half, hi),
                    at(u, -half, hi),
                ],
                [
                    Vec2::new(0.0, -lo / rs),
                    Vec2::new(2.0 * half / rs, -lo / rs),
                    Vec2::new(2.0 * half / rs, -hi / rs),
                    Vec2::new(0.0, -hi / rs),
                ],
                Vec3::new(facing.x, 0.0, facing.y),
            );
        }
    }

    /// The ruin's debris on its floors: a rubble heap on some, and one slab
    /// of its roof fallen on the floor nearest its middle.
    pub(super) fn debris(&mut self, kits: &Kits, pieces: &[&Piece], seed: u32) {
        let floors: Vec<(u32, u16, &str)> = pieces
            .iter()
            .filter_map(|p| match p.shape {
                Shape::Floor { cell, layer } => Some((cell, layer, p.kit.as_str())),
                _ => None,
            })
            .collect();
        for &(cell, layer, _) in &floors {
            let s = hash(seed ^ cell);
            if roll(s, 1) < RUBBLE_SHARE {
                self.rubble(cell, layer, s);
            }
        }
        let middle = floors
            .iter()
            .filter_map(|&(c, _, _)| self.cells.cell(c).map(|d| d.direction))
            .fold(Vec3::ZERO, |a, d| a + d);
        let nearest = floors.iter().max_by(|a, b| {
            let d = |c: u32| self.cells.cell(c).map_or(-2.0, |x| x.direction.dot(middle));
            d(a.0).total_cmp(&d(b.0))
        });
        if let Some(&(cell, layer, kit)) = nearest
            && let Some(kit) = kits.get(kit)
        {
            let roof = kit.roof_material.clone();
            self.fallen_slab(&roof, cell, layer, hash(seed ^ cell ^ 0x51ab));
        }
    }

    /// One triangle in the frame with a normal at each corner, wound to face
    /// the corners' normals.
    fn tri_smooth(&mut self, texture: &str, p: [Vec3; 3], n: [Vec3; 3], uv: [Vec2; 3]) {
        let (mut p, mut n, mut uv) = (p, n, uv);
        if (p[1] - p[0]).cross(p[2] - p[0]).dot(n[0] + n[1] + n[2]) < 0.0 {
            p.swap(1, 2);
            n.swap(1, 2);
            uv.swap(1, 2);
        }
        let frame = self.frame;
        let buf = self.buf(texture);
        for k in 0..3 {
            let w = (frame.x * n[k].x + frame.y * n[k].y + frame.z * n[k].z).normalize_or_zero();
            buf.positions.push(frame.world(p[k]).to_array());
            buf.normals.push(w.to_array());
            buf.uvs.push(uv[k].to_array());
        }
    }

    /// A low heap of rubble in `cell`: one mound, its rim irregular, its
    /// normals smooth across it.
    fn rubble(&mut self, cell: u32, layer: u16, s: u32) {
        let Some(c) = self.cells.cell(cell) else {
            return;
        };
        let (centre, top) = self.plan_y(c.direction, layer);
        let top = top + FLOOR_LIFT_M;
        let inner = c
            .corners
            .iter()
            .map(|&k| self.plan_y(k, layer).0.distance(centre))
            .fold(f32::MAX, f32::min)
            * 0.8;
        let r = |k: u32| roll(s, k);
        let mid = centre + Vec2::new(r(2) - 0.5, r(3) - 0.5) * inner * 0.5;
        let size = inner * (0.55 + 0.4 * r(4));
        let tall = 0.28 + 0.4 * r(5);
        let turn = r(6) * std::f32::consts::TAU;
        // The apex, a ring part way up, and the rim on the floor.
        let mut points = vec![Vec3::new(mid.x, top + tall, mid.y)];
        for ring in 0..2 {
            for k in 0..RIM {
                let a = turn + k as f32 / RIM as f32 * std::f32::consts::TAU;
                let reach = size * (0.7 + 0.55 * r(20 + k as u32));
                let (f, y) = if ring == 0 {
                    (0.5, top + tall * (0.55 + 0.25 * r(40 + k as u32)))
                } else {
                    (1.0, top - 0.04)
                };
                let p = mid + Vec2::new(a.cos(), a.sin()) * reach * f;
                points.push(Vec3::new(p.x, y, p.y));
            }
        }
        let ring = |q: usize, k: usize| 1 + q * RIM + k % RIM;
        let mut tris = Vec::new();
        for k in 0..RIM {
            tris.push([0, ring(0, k), ring(0, k + 1)]);
            tris.push([ring(0, k), ring(1, k), ring(1, k + 1)]);
            tris.push([ring(0, k), ring(1, k + 1), ring(0, k + 1)]);
        }
        // Smooth: each point's normal the sum of its faces' (outward, up).
        let mut normals = vec![Vec3::ZERO; points.len()];
        for t in &tris {
            let mut f = (points[t[1]] - points[t[0]]).cross(points[t[2]] - points[t[0]]);
            if f.y < 0.0 {
                f = -f;
            }
            for &i in t {
                normals[i] += f;
            }
        }
        for n in &mut normals {
            *n = n.normalize_or(Vec3::Y);
        }
        let rep = (self.repeat)(RUBBLE).max(0.1);
        for t in tris {
            let p = t.map(|i| points[i]);
            self.tri_smooth(
                RUBBLE,
                p,
                t.map(|i| normals[i]),
                p.map(|q| Vec2::new(q.x + q.y * 0.5, q.z + q.y * 0.5) / rep),
            );
        }
    }

    /// A slab of the roof (`texture`) fallen into `cell`: a broken-edged
    /// slab lying tipped across the floor, one edge on it.
    fn fallen_slab(&mut self, texture: &str, cell: u32, layer: u16, s: u32) {
        let Some(c) = self.cells.cell(cell) else {
            return;
        };
        let (centre, top) = self.plan_y(c.direction, layer);
        let top = top + FLOOR_LIFT_M;
        let r = |k: u32| roll(s, k);
        let (a, b) = (0.85 + 0.15 * r(1), 0.55 + 0.12 * r(2));
        let yaw = r(3) * std::f32::consts::TAU;
        let tilt = SLAB_TILT * (0.6 + 0.6 * r(4));
        // Its broken outline in its own plane, x along, z across.
        let n = 7;
        let outline: Vec<Vec2> = (0..n)
            .map(|k| {
                let t = k as f32 / n as f32 * std::f32::consts::TAU;
                let j = 0.78 + 0.3 * r(10 + k);
                Vec2::new(t.cos() * a * j, t.sin() * b * j)
            })
            .collect();
        let (cy, sy) = (yaw.cos(), yaw.sin());
        let (ct, st) = (tilt.cos(), tilt.sin());
        let lift = b * st + 0.02;
        let place = |q: Vec2, up: f32| {
            // Tipped about its long axis, then turned, then set on the floor.
            let (y, z) = (q.y * st + up * ct, q.y * ct - up * st);
            let (x, z) = (q.x * cy - z * sy, q.x * sy + z * cy);
            Vec3::new(centre.x + x, top + lift + y, centre.y + z)
        };
        let up = (place(Vec2::ZERO, 1.0) - place(Vec2::ZERO, 0.0)).normalize_or(Vec3::Y);
        let rep = (self.repeat)(texture).max(0.1);
        let uv = |q: Vec2| q / rep;
        for k in 0..n as usize {
            let (q0, q1) = (outline[k], outline[(k + 1) % n as usize]);
            // Top and bottom, a fan from the middle.
            self.tri(
                texture,
                [place(Vec2::ZERO, 0.0), place(q0, 0.0), place(q1, 0.0)],
                [uv(Vec2::ZERO), uv(q0), uv(q1)],
                up,
            );
            let under = -SLAB_THICK_M;
            self.tri(
                texture,
                [place(Vec2::ZERO, under), place(q0, under), place(q1, under)],
                [uv(Vec2::ZERO), uv(q0), uv(q1)],
                -up,
            );
            // Its broken edge.
            let (e0, e1) = (place(q0, 0.0), place(q1, 0.0));
            let (f0, f1) = (place(q0, under), place(q1, under));
            let out = (e1 - e0).cross(up).normalize_or_zero();
            let mid = (e0 + e1) * 0.5 - place(Vec2::ZERO, 0.0);
            let out = if out.dot(mid) < 0.0 { -out } else { out };
            let run = q0.distance(q1) / rep;
            self.quad(
                texture,
                [f0, f1, e1, e0],
                [
                    Vec2::new(0.0, SLAB_THICK_M / rep),
                    Vec2::new(run, SLAB_THICK_M / rep),
                    Vec2::new(run, 0.0),
                    Vec2::ZERO,
                ],
                out,
            );
        }
        self.reach(centre + Vec2::splat(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_top_steps_in_courses_under_its_storey() {
        for seed in 0..200 {
            let runs = broken_top(3.0, 3.0, None, seed);
            assert!(!runs.is_empty());
            assert!((runs[0].0).abs() < 1e-4 && (runs.last().unwrap().1 - 3.0).abs() < 1e-3);
            for w in runs.windows(2) {
                assert!((w[0].1 - w[1].0).abs() < 1e-4, "runs meet");
                assert!((w[0].2 - w[1].2).abs() > 1e-4, "equal runs are merged");
            }
            for &(_, _, h) in &runs {
                assert!((COURSE_M - 1e-4..=3.0 + 1e-4).contains(&h), "{h}");
                let courses = h / COURSE_M;
                assert!(
                    (courses - courses.round()).abs() < 1e-3,
                    "{h} is in courses"
                );
            }
        }
    }

    #[test]
    fn a_broken_top_is_uneven_and_drawn_from_its_seed() {
        let a = broken_top(3.0, 3.0, None, 7);
        assert_eq!(a, broken_top(3.0, 3.0, None, 7));
        // Across many walls the tops differ: walls are broken at uneven
        // heights, not one cut line.
        let tops: std::collections::BTreeSet<i32> = (0..50)
            .map(|s| {
                let runs = broken_top(3.0, 3.0, None, s);
                (runs.iter().map(|r| r.2).fold(0.0, f32::max) / COURSE_M) as i32
            })
            .collect();
        assert!(tops.len() >= 4, "{tops:?}");
    }

    #[test]
    fn a_broken_wall_is_open_across_its_doorway_and_under_its_sill() {
        for seed in 0..100 {
            let door = broken_top(3.0, 3.0, Some((1.0, 2.0, 0.0)), seed);
            for &(a, b, h) in &door {
                if (a + b) * 0.5 > 1.0 && (a + b) * 0.5 < 2.0 {
                    assert_eq!(h, 0.0);
                }
            }
            let window = broken_top(3.0, 3.0, Some((1.0, 2.0, 1.0)), seed);
            for &(a, b, h) in &window {
                if (a + b) * 0.5 > 1.0 && (a + b) * 0.5 < 2.0 {
                    assert!(h <= 1.0 + 1e-4);
                }
            }
        }
    }
}
