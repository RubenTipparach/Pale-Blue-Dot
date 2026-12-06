//! A track as drawn (`land-transport` design 16 to 18): the ballast bed
//! banked up to the rail's grade, the sleepers, the two rails, and a
//! platform's timber edge. Generated, as roads and bridges are: a track
//! spans the points it was laid through.
//!
//! Every position is relative to [`Span::anchor`], a body-local `f64`
//! point, so the mesh is small `f32` wherever the track lies.

use super::RailSettings;
use super::track::{Line, Track, Turn, turn};
use crate::roads;
use glam::{DVec3, Vec2, Vec3};
use std::collections::BTreeMap;

/// The textures a span is drawn in (`assets/textures/settlement`).
pub const BED: &str = "gravel";
pub const SLEEPER: &str = "timber";
pub const RAIL: &str = "iron";

/// A rail's height and its head's width, m; a sleeper's depth and length
/// along the line.
const RAIL_M: f32 = 0.1;
const HEAD_M: f32 = 0.06;
const FOOT_M: f32 = 0.11;
const SLEEPER_DEEP_M: f32 = 0.1;
const SLEEPER_LONG_M: f32 = 0.24;
/// How far a bank's foot runs out for each metre it stands, and how far
/// it is sunk into the ground, m.
const BANK_RUN: f32 = 0.7;
const BANK_SUNK_M: f32 = 0.25;
/// A texture's repeat, m.
const REPEAT_M: f32 = 2.0;
/// A platform edge's half length along the line, its width and depth, m.
const EDGE_HALF_M: f32 = 0.74;
const EDGE_WIDE_M: f32 = 0.6;
const EDGE_DEEP_M: f32 = 0.14;

/// One texture's triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buf {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl Buf {
    fn tri(&mut self, p: [Vec3; 3], n: Vec3, uv: [Vec2; 3]) {
        let base = self.positions.len() as u32;
        for k in 0..3 {
            self.positions.push(p[k].to_array());
            self.normals.push(n.to_array());
            self.uvs.push(uv[k].to_array());
        }
        self.indices.extend([base, base + 1, base + 2]);
    }

    fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4]) {
        let base = self.positions.len() as u32;
        for k in 0..4 {
            self.positions.push(p[k].to_array());
            self.normals.push(n[k].to_array());
            self.uvs.push(uv[k].to_array());
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// A flat quad facing `toward`, its corners in either order.
    fn flat(&mut self, p: [Vec3; 4], toward: Vec3, uv: [Vec2; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.dot(toward) < 0.0 {
            let n = (-n).normalize_or_zero();
            self.quad(
                [p[0], p[3], p[2], p[1]],
                [n; 4],
                [uv[0], uv[3], uv[2], uv[1]],
            );
        } else {
            let n = n.normalize_or_zero();
            self.quad(p, [n; 4], uv);
        }
    }
}

/// A track's meshes, by texture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    /// Body-local, m: what every position is relative to.
    pub anchor: DVec3,
    pub bed: Buf,
    pub sleepers: Buf,
    pub rails: Buf,
    /// The platform cells found, by key: each one's top over the sea, m.
    pub platforms: BTreeMap<u32, f32>,
}

/// The frame across the line at a point: its side (to the right of rising
/// distance) and its up.
fn across(p: DVec3, tangent: DVec3) -> (DVec3, DVec3) {
    let up = p.normalize_or(DVec3::Y);
    let side = tangent.cross(up).normalize_or(up.any_orthonormal_vector());
    (side, up)
}

/// The platform cells beside `track` (design 18): a cell across a side of
/// a straight track cell whose top stands `platform_low_m` to
/// `platform_high_m` over the rail there. `top_of` gives a cell's ground
/// over the sea, m.
pub fn platforms(
    track: &Track,
    s: &RailSettings,
    top_of: &dyn Fn(u32) -> Option<f32>,
) -> BTreeMap<u32, f32> {
    let n = track.cells.len();
    let rail = track.rail_heights(s);
    let straight = |k: usize| -> bool {
        if k == 0 || k + 1 >= n {
            return !track.closed || n < 3;
        }
        turn(track.cells[k - 1], track.cells[k], track.cells[k + 1]) == Some(Turn::Straight)
    };
    let mut out = BTreeMap::new();
    #[allow(clippy::needless_range_loop)]
    for k in 0..n {
        let near_bend = (k.saturating_sub(1)..=(k + 1).min(n - 1)).any(|j| !straight(j));
        if near_bend {
            continue;
        }
        for cell in roads::neighbours(track.cells[k]) {
            if track.cells.contains(&cell) {
                continue;
            }
            let Some(top) = top_of(cell) else { continue };
            let over = f64::from(top) - rail[k];
            if over >= f64::from(s.platform_low_m) && over <= f64::from(s.platform_high_m) {
                out.insert(cell, top);
            }
        }
    }
    out
}

/// The span of `track` along its `line`.
pub fn span(
    track: &Track,
    line: &Line,
    s: &RailSettings,
    sea_radius_m: f64,
    top_of: &dyn Fn(u32) -> Option<f32>,
) -> Span {
    let mut out = Span {
        anchor: line.points.first().copied().unwrap_or(DVec3::Y),
        ..Span::default()
    };
    if line.points.len() < 2 {
        return out;
    }
    let anchor = out.anchor;
    let rel = |p: DVec3| (p - anchor).as_vec3();
    let n = track.cells.len();
    // The ground the track was laid on at a place, over the sea, m.
    let ground = |u: f64| -> f64 {
        let place = u - track.base as f64;
        let lo = place.floor().max(0.0) as usize;
        let f = (place - lo as f64).clamp(0.0, 1.0);
        let a = f64::from(track.tops[lo % n]);
        let b = if lo + 1 < n || track.closed {
            f64::from(track.tops[(lo + 1) % n])
        } else {
            a
        };
        a + (b - a) * f
    };
    // The lowest ground the banks' feet are on there (design 36): the
    // track's own, or lower ground across a side of the cells it is
    // between, so a bank reaches down where the ground drops beside it.
    let feet: Vec<f32> = (0..n).map(|k| track.foot_ground(k, top_of)).collect();
    let foot = |u: f64| -> f64 {
        let place = u - track.base as f64;
        let lo = (place.floor().max(0.0) as usize).min(n - 1);
        let hi = if lo + 1 < n || track.closed {
            (lo + 1) % n
        } else {
            lo
        };
        f64::from(feet[lo % n].min(feet[hi])).min(ground(u))
    };
    let half_bed = f64::from(s.bed_m) * 0.5;
    let ballast_below = f64::from(RAIL_M + SLEEPER_DEEP_M * 0.5);
    let open = !line.closed;
    let last = line.points.len() - 1;

    // The bed: a top and two banks, their shoulders hard creases.
    let mut prev: Option<([DVec3; 4], [Vec3; 2], f32)> = None;
    for k in 0..line.points.len() {
        let p = line.points[k];
        let tangent = if k + 1 < line.points.len() {
            line.points[k + 1] - p
        } else {
            p - line.points[k - 1]
        }
        .normalize_or(DVec3::X);
        let (side, up) = across(p, tangent);
        let top = p - up * ballast_below;
        let stands =
            (top.length() - (sea_radius_m + foot(line.u[k]))).max(0.0) + f64::from(BANK_SUNK_M);
        let run = stands * f64::from(BANK_RUN);
        let ring = [
            top - side * (half_bed + run) - up * stands,
            top - side * half_bed,
            top + side * half_bed,
            top + side * (half_bed + run) - up * stands,
        ];
        let slope = |out: DVec3| (up + out * f64::from(BANK_RUN)).normalize().as_vec3();
        let normals = [slope(-side), slope(side)];
        let v = line.s[k] as f32 / REPEAT_M;
        if let Some((was, was_n, was_v)) = prev {
            let upn = up.as_vec3();
            let w = (half_bed as f32 * 2.0) / REPEAT_M;
            let b = (stands as f32) / REPEAT_M;
            out.bed.quad(
                [rel(was[1]), rel(was[2]), rel(ring[2]), rel(ring[1])],
                [upn; 4],
                [
                    Vec2::new(0.0, was_v),
                    Vec2::new(w, was_v),
                    Vec2::new(w, v),
                    Vec2::new(0.0, v),
                ],
            );
            out.bed.quad(
                [rel(was[0]), rel(was[1]), rel(ring[1]), rel(ring[0])],
                [was_n[0], was_n[0], normals[0], normals[0]],
                [
                    Vec2::new(-b, was_v),
                    Vec2::new(0.0, was_v),
                    Vec2::new(0.0, v),
                    Vec2::new(-b, v),
                ],
            );
            out.bed.quad(
                [rel(was[2]), rel(was[3]), rel(ring[3]), rel(ring[2])],
                [was_n[1], was_n[1], normals[1], normals[1]],
                [
                    Vec2::new(w, was_v),
                    Vec2::new(w + b, was_v),
                    Vec2::new(w + b, v),
                    Vec2::new(w, v),
                ],
            );
        }
        // An open track's bed ends in a bank too, with its corners, so
        // nothing is seen under it from its end.
        if open && (k == 0 || k == last) {
            let out_dir = if k == 0 { -tangent } else { tangent };
            let reach = out_dir * run;
            let (fl, fr) = (ring[0] + reach, ring[3] + reach);
            let n_end = slope(out_dir);
            let b = (stands as f32) / REPEAT_M;
            let w = (half_bed as f32 * 2.0) / REPEAT_M;
            let uv = [
                Vec2::new(0.0, v),
                Vec2::new(w, v),
                Vec2::new(w, v + b),
                Vec2::new(0.0, v + b),
            ];
            let corner = |side_out: DVec3| {
                (up + (side_out + out_dir) * f64::from(BANK_RUN))
                    .normalize()
                    .as_vec3()
            };
            let (nl, nr) = (corner(-side), corner(side));
            let t3 = [uv[0], uv[3], uv[2]];
            if k == 0 {
                out.bed.quad(
                    [rel(ring[2]), rel(ring[1]), rel(fl), rel(fr)],
                    [n_end; 4],
                    uv,
                );
                out.bed.tri([rel(ring[1]), rel(ring[0]), rel(fl)], nl, t3);
                out.bed.tri([rel(ring[2]), rel(fr), rel(ring[3])], nr, t3);
            } else {
                out.bed.quad(
                    [rel(ring[1]), rel(ring[2]), rel(fr), rel(fl)],
                    [n_end; 4],
                    uv,
                );
                out.bed.tri([rel(ring[1]), rel(fl), rel(ring[0])], nl, t3);
                out.bed.tri([rel(ring[2]), rel(ring[3]), rel(fr)], nr, t3);
            }
        }
        prev = Some((ring, normals, v));
    }

    // The rails: a head and two sides each, smooth along the line.
    let half_gauge = f64::from(s.gauge_m) * 0.5;
    for sign in [-1.0, 1.0] {
        let mut was: Option<([DVec3; 4], [Vec3; 3], f32)> = None;
        for k in 0..line.points.len() {
            let p = line.points[k];
            let tangent = if k + 1 < line.points.len() {
                line.points[k + 1] - p
            } else {
                p - line.points[k - 1]
            }
            .normalize_or(DVec3::X);
            let (side, up) = across(p, tangent);
            let c = p + side * (half_gauge * sign);
            let (head, foot) = (f64::from(HEAD_M) * 0.5, f64::from(FOOT_M) * 0.5);
            let ring = [
                c - side * foot - up * f64::from(RAIL_M),
                c - side * head,
                c + side * head,
                c + side * foot - up * f64::from(RAIL_M),
            ];
            let normals = [(-side).as_vec3(), up.as_vec3(), side.as_vec3()];
            let v = line.s[k] as f32 / REPEAT_M;
            if let Some((r, nn, wv)) = was {
                for f in 0..3 {
                    let u0 = f as f32 * 0.1;
                    out.rails.quad(
                        [rel(r[f]), rel(r[f + 1]), rel(ring[f + 1]), rel(ring[f])],
                        [nn[f], nn[f], normals[f], normals[f]],
                        [
                            Vec2::new(u0, wv),
                            Vec2::new(u0 + 0.1, wv),
                            Vec2::new(u0 + 0.1, v),
                            Vec2::new(u0, v),
                        ],
                    );
                }
            }
            was = Some((ring, normals, v));
        }
    }

    // The sleepers, a board across the line every `sleeper_every_m`.
    let every = f64::from(s.sleeper_every_m);
    let count = (line.length() / every).floor() as usize;
    let half_long = f64::from(SLEEPER_LONG_M) * 0.5;
    let half_wide = f64::from(s.sleeper_m) * 0.5;
    for j in 0..count {
        let at_s = (j as f64 + 0.5) * every;
        let (p, tangent) = line.at(at_s);
        let (side, up) = across(p, tangent);
        let top = p - up * f64::from(RAIL_M);
        let corner = |a: f64, b: f64, down: f64| {
            rel(top + tangent * (a * half_long) + side * (b * half_wide)
                - up * (down * f64::from(SLEEPER_DEEP_M)))
        };
        let (wide, long, deep) = (
            s.sleeper_m / REPEAT_M,
            SLEEPER_LONG_M / REPEAT_M,
            SLEEPER_DEEP_M / REPEAT_M,
        );
        // The grain runs along the board, across the line.
        let face = |w: f32, h: f32| {
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(w, 0.0),
                Vec2::new(w, h),
                Vec2::new(0.0, h),
            ]
        };
        out.sleepers.flat(
            [
                corner(-1.0, -1.0, 0.0),
                corner(-1.0, 1.0, 0.0),
                corner(1.0, 1.0, 0.0),
                corner(1.0, -1.0, 0.0),
            ],
            up.as_vec3(),
            face(wide, long),
        );
        for a in [-1.0, 1.0] {
            out.sleepers.flat(
                [
                    corner(a, -1.0, 0.0),
                    corner(a, 1.0, 0.0),
                    corner(a, 1.0, 1.0),
                    corner(a, -1.0, 1.0),
                ],
                (tangent * a).as_vec3(),
                face(wide, deep),
            );
            out.sleepers.flat(
                [
                    corner(-1.0, a, 0.0),
                    corner(1.0, a, 0.0),
                    corner(1.0, a, 1.0),
                    corner(-1.0, a, 1.0),
                ],
                (side * a).as_vec3(),
                face(long, deep),
            );
        }
    }

    // A platform's timber edge, reaching toward the cars.
    out.platforms = platforms(track, s, top_of);
    for (&cell, &top) in &out.platforms {
        let Some(centre) = roads::centre(cell) else {
            continue;
        };
        let stood = centre.as_dvec3().normalize() * (sea_radius_m + f64::from(top));
        let (at_s, _) = line.nearest(stood);
        let (p, tangent) = line.at(at_s);
        let (side, up) = across(p, tangent);
        let sign = if (stood - p).dot(side) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let level = up * (sea_radius_m + f64::from(top) + 0.02 - p.dot(up));
        let near = f64::from(s.platform_edge_m);
        let far = near + f64::from(EDGE_WIDE_M);
        let corner = |a: f64, b: f64, down: f64| {
            rel(
                p + level + tangent * (a * f64::from(EDGE_HALF_M)) + side * (sign * b)
                    - up * (down * f64::from(EDGE_DEEP_M)),
            )
        };
        let uv = |w: f32, h: f32| {
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(w, 0.0),
                Vec2::new(w, h),
                Vec2::new(0.0, h),
            ]
        };
        let long = 2.0 * EDGE_HALF_M / REPEAT_M;
        out.sleepers.flat(
            [
                corner(-1.0, near, 0.0),
                corner(1.0, near, 0.0),
                corner(1.0, far, 0.0),
                corner(-1.0, far, 0.0),
            ],
            up.as_vec3(),
            uv(long, EDGE_WIDE_M / REPEAT_M),
        );
        out.sleepers.flat(
            [
                corner(-1.0, near, 0.0),
                corner(1.0, near, 0.0),
                corner(1.0, near, 1.0),
                corner(-1.0, near, 1.0),
            ],
            (side * -sign).as_vec3(),
            uv(long, EDGE_DEEP_M / REPEAT_M),
        );
        for a in [-1.0, 1.0] {
            out.sleepers.flat(
                [
                    corner(a, near, 0.0),
                    corner(a, far, 0.0),
                    corner(a, far, 1.0),
                    corner(a, near, 1.0),
                ],
                (tangent * a).as_vec3(),
                uv(EDGE_WIDE_M / REPEAT_M, EDGE_DEEP_M / REPEAT_M),
            );
        }
    }
    out
}
