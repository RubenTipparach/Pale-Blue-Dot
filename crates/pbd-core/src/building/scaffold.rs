//! Scaffolding round a site's upper storey (`building-planner` design 6):
//! a board walk at the storey's floor line outside each outer edge, carried
//! on timber poles at the edge's corners, each pole bound with rope where the
//! boards cross it. Cut in one tangent frame like a plot, so the walker
//! stands on the boards; drawn in the settlement set's poles, planks and
//! rope.
//!
//! A pole is one tapered hexagonal post, its normals smooth round it and
//! hard only at its ends; a board is one bevelled slab. Nothing is placed on
//! a surface as a separate box: the rope is a collar fitted round its pole.

use super::Cells;
use super::cut::frame_at;
use crate::column::layer_altitude;
use crate::settlement::pieces::{BuildingSolids, Frame, MeshBuf, Meshes, Solid, Surface};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

/// How far out from the wall the boards start and end, metres.
pub const BOARD_IN_M: f32 = 0.35;
pub const BOARD_OUT_M: f32 = 1.05;
/// A board's thickness, metres.
pub const BOARD_M: f32 = 0.06;
/// How far over the boards a pole stands, metres: a hand rail's height.
pub const POLE_OVER_M: f32 = 1.1;
/// A pole's radius at its foot and its head, metres.
pub const POLE_FOOT_M: f32 = 0.07;
pub const POLE_HEAD_M: f32 = 0.05;
/// The rope collar's length along the pole, metres.
pub const ROPE_M: f32 = 0.14;

/// The ladder bay (design, "The scaffold's ladder bay"): a ship's ladder
/// off the first bay, its treads' rise (under `walking::HOLD_M`, 0.35 m),
/// their run, and its half width.
pub const LADDER_RISE_M: f32 = 0.25;
pub const LADDER_RUN_M: f32 = 0.22;
pub const LADDER_HALF_M: f32 = 0.4;
/// A tread's and a stringer's thickness, and a stringer's depth.
pub const TREAD_M: f32 = 0.05;
pub const STRINGER_W_M: f32 = 0.06;
pub const STRINGER_D_M: f32 = 0.16;

/// One bay: the outer edge it stands outside, as the two cells it divides
/// (`inside` the storey's, `outside` beyond).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bay {
    pub inside: u32,
    pub outside: u32,
}

/// The scaffolding of `bays` round a storey whose floor is on `floor`, its
/// poles standing on the ground at `ground`: its meshes by texture (points
/// planet-centred) and its solids in a frame at `anchor`. `None` where a
/// bay's cells are not in `cells`.
pub fn scaffold(
    cells: &Cells,
    anchor: u32,
    bays: &[Bay],
    ground: u16,
    floor: u16,
    radius_m: f32,
) -> Option<(Meshes, BuildingSolids)> {
    scaffold_laddered(cells, anchor, bays, ground, floor, radius_m, Some(0))
}

/// [`scaffold`] with its ladder bay off the bay numbered `ladder_bay` in
/// `bays`, or none: a shipyard's staging puts each walk's off a different
/// bay, so no flight stands inside another's (`vehicle-yards` design 10).
pub fn scaffold_laddered(
    cells: &Cells,
    anchor: u32,
    bays: &[Bay],
    ground: u16,
    floor: u16,
    radius_m: f32,
    ladder_bay: Option<usize>,
) -> Option<(Meshes, BuildingSolids)> {
    let frame = frame_at(cells, anchor, ground, radius_m)?;
    let floor_y = layer_altitude(usize::from(floor)) - layer_altitude(usize::from(ground));
    let mut meshes = Meshes::new();
    let mut solids = Vec::new();
    let mut poles: BTreeMap<(i32, i32), Vec2> = BTreeMap::new();
    let mut reach = 0.0f32;
    let mut surfaces = Vec::new();
    for (n, bay) in bays.iter().enumerate() {
        let (a, b) = cells.edge(bay.inside, bay.outside)?;
        let inside = frame.plane(cells.cell(bay.inside)?.direction);
        let (pa, pb) = (frame.plane(a), frame.plane(b));
        let mid = (pa + pb) * 0.5;
        let out = (mid - inside).normalize_or(Vec2::X);
        // The board: a slab outside the edge, its ends cut square to it.
        let quad = [
            pa + out * BOARD_IN_M,
            pb + out * BOARD_IN_M,
            pb + out * BOARD_OUT_M,
            pa + out * BOARD_OUT_M,
        ];
        slab(
            meshes.entry("plank".into()).or_default(),
            &frame,
            &quad,
            floor_y - BOARD_M,
            floor_y,
        );
        // A one-way platform (`vehicle-yards` design 20): stood on from
        // above, jumped up through from below.
        surfaces.push(Surface::Platform {
            outline: ccw(quad.to_vec()),
            top: floor_y,
        });
        // The ladder bay: off the first bay, straight out from the boards.
        if Some(n) == ladder_bay && floor_y > LADDER_RISE_M {
            reach = reach
                .max(ladder(&mut meshes, &mut surfaces, &frame, mid, out, floor_y).length() + 1.0);
        }
        // A pole at each end, outside the boards' middle line, shared with
        // the next bay round.
        for p in [pa, pb] {
            let at = p + out * (BOARD_IN_M + BOARD_OUT_M) * 0.5;
            let key = ((at.x * 10.0).round() as i32, (at.y * 10.0).round() as i32);
            poles.entry(key).or_insert(at);
            reach = reach.max(at.length() + 1.0);
        }
    }
    let top = floor_y + POLE_OVER_M;
    for at in poles.values() {
        post(
            meshes.entry("poles".into()).or_default(),
            &frame,
            *at,
            0.0,
            top,
            POLE_FOOT_M,
            POLE_HEAD_M,
        );
        // Bound with rope where the boards cross it.
        let r = POLE_FOOT_M + (POLE_HEAD_M - POLE_FOOT_M) * (floor_y / top) + 0.012;
        post(
            meshes.entry("rope".into()).or_default(),
            &frame,
            *at,
            floor_y - ROPE_M * 0.5,
            floor_y + ROPE_M * 0.5,
            r,
            r,
        );
        let s = POLE_FOOT_M;
        solids.push(Solid {
            outline: ccw(vec![
                *at + Vec2::new(-s, -s),
                *at + Vec2::new(s, -s),
                *at + Vec2::new(s, s),
                *at + Vec2::new(-s, s),
            ]),
            y0: 0.0,
            y1: top,
        });
    }
    Some((
        meshes,
        BuildingSolids {
            frame,
            reach_m: reach,
            solids,
            roof_plan: Vec::new(),
            surfaces,
            doors: Vec::new(),
            rooms: Meshes::new(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        },
    ))
}

/// Which built staging bay carries a shipyard's upright ladder: the
/// `(cell, layer)` of the built `Scaffold` piece with the lowest cell. The
/// one rule the cut and the bot's route model both read.
pub fn staging_ladder_bay<'p>(
    built: impl IntoIterator<Item = &'p super::Piece>,
) -> Option<(u32, u16)> {
    built
        .into_iter()
        .filter_map(|p| match p.shape {
            super::Shape::Yard {
                cell,
                layer,
                part: super::shipyard::Part::Scaffold,
                ..
            } => Some((cell, layer)),
            _ => None,
        })
        .min()
}

/// A shipyard staging's upright ladder (`vehicle-yards` design 10, "The
/// staging's ladder"): on `bay`'s boards' outer edge, from the dock floor
/// at `ground` to the coping at `top`, stepped off onto the coping behind
/// the wall. `shift_m` moves it along the edge, clear of a flight off the
/// same bay. Its meshes and its surfaces in a frame at `anchor`.
pub fn staging_ladder(
    cells: &Cells,
    anchor: u32,
    bay: Bay,
    ground: u16,
    top: u16,
    radius_m: f32,
    shift_m: f32,
) -> Option<(Meshes, BuildingSolids)> {
    let frame = frame_at(cells, anchor, ground, radius_m)?;
    let top_y = layer_altitude(usize::from(top)) - layer_altitude(usize::from(ground));
    let (a, b) = cells.edge(bay.inside, bay.outside)?;
    let inside = frame.plane(cells.cell(bay.inside)?.direction);
    let (pa, pb) = (frame.plane(a), frame.plane(b));
    let mid = (pa + pb) * 0.5 + (pa - pb).normalize_or(Vec2::X) * shift_m;
    let out = (mid - inside).normalize_or(Vec2::X);
    let at = mid + out * BOARD_OUT_M;
    let mut meshes = Meshes::new();
    let mut surfaces = Vec::new();
    upright_ladder(
        &mut meshes,
        &mut surfaces,
        &frame,
        at,
        out,
        top_y,
        mid - out * 0.4,
    );
    Some((
        meshes,
        BuildingSolids {
            frame,
            reach_m: at.length() + 1.0,
            solids: Vec::new(),
            roof_plan: Vec::new(),
            surfaces,
            doors: Vec::new(),
            rooms: Meshes::new(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        },
    ))
}

/// An outline wound counter-clockwise about its middle.
fn ccw(mut points: Vec<Vec2>) -> Vec<Vec2> {
    let area: f32 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum();
    if area < 0.0 {
        points.reverse();
    }
    points
}

fn push(buf: &mut MeshBuf, frame: &Frame, p: Vec3, n: Vec3, uv: Vec2) {
    let w = frame.world(p);
    let wn = (frame.x * n.x + frame.y * n.y + frame.z * n.z).normalize_or_zero();
    buf.positions.push(w.to_array());
    buf.normals.push(wn.to_array());
    buf.uvs.push(uv.to_array());
}

/// A triangle, wound to face `facing`.
fn tri(buf: &mut MeshBuf, frame: &Frame, p: [Vec3; 3], n: [Vec3; 3], uv: [Vec2; 3], facing: Vec3) {
    let order = if (p[1] - p[0]).cross(p[2] - p[0]).dot(facing) >= 0.0 {
        [0, 1, 2]
    } else {
        [0, 2, 1]
    };
    for i in order {
        push(buf, frame, p[i], n[i], uv[i]);
    }
}

/// A quad as two triangles, wound to face `n`.
fn quad(buf: &mut MeshBuf, frame: &Frame, p: [Vec3; 4], n: Vec3, uv: [Vec2; 4]) {
    let facing = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) >= 0.0;
    let order: [usize; 6] = if facing {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    for i in order {
        push(buf, frame, p[i], n, uv[i]);
    }
}

/// A slab over an outline of four points between `y0` and `y1`, its texture
/// laid at a metre a unit along the outline's first side (the boards' run).
fn slab(buf: &mut MeshBuf, frame: &Frame, outline: &[Vec2; 4], y0: f32, y1: f32) {
    let along = (outline[1] - outline[0]).normalize_or(Vec2::X);
    let across = Vec2::new(-along.y, along.x);
    let uv = |p: Vec2| Vec2::new(p.dot(along), p.dot(across)) * 0.5;
    let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let o = outline;
    quad(
        buf,
        frame,
        [at(o[0], y1), at(o[1], y1), at(o[2], y1), at(o[3], y1)],
        Vec3::Y,
        [uv(o[0]), uv(o[1]), uv(o[2]), uv(o[3])],
    );
    quad(
        buf,
        frame,
        [at(o[0], y0), at(o[1], y0), at(o[2], y0), at(o[3], y0)],
        -Vec3::Y,
        [uv(o[0]), uv(o[1]), uv(o[2]), uv(o[3])],
    );
    let middle = (o[0] + o[1] + o[2] + o[3]) * 0.25;
    for k in 0..4 {
        let (a, b) = (o[k], o[(k + 1) % 4]);
        let mid = (a + b) * 0.5;
        let n2 = (mid - middle).normalize_or(Vec2::X);
        let n = Vec3::new(n2.x, 0.0, n2.y);
        let run = (b - a).length() * 0.5;
        let t = (y1 - y0) * 0.5;
        quad(
            buf,
            frame,
            [at(a, y0), at(b, y0), at(b, y1), at(a, y1)],
            n,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(run, 0.0),
                Vec2::new(run, t),
                Vec2::new(0.0, t),
            ],
        );
    }
}

/// A tapered post of six sides between `y0` and `y1` at `at`, its normals
/// smooth round it, capped flat at the top.
fn post(buf: &mut MeshBuf, frame: &Frame, at: Vec2, y0: f32, y1: f32, r0: f32, r1: f32) {
    const SIDES: usize = 6;
    let ring = |k: usize| {
        let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
        Vec2::new(a.cos(), a.sin())
    };
    let height = y1 - y0;
    for k in 0..SIDES {
        let (d0, d1) = (ring(k), ring(k + 1));
        let p = |d: Vec2, r: f32, y: f32| Vec3::new(at.x + d.x * r, y, at.y + d.y * r);
        let n = |d: Vec2| Vec3::new(d.x, (r0 - r1) / height.max(1e-3), d.y).normalize();
        let u0 = k as f32 / SIDES as f32;
        let u1 = (k + 1) as f32 / SIDES as f32;
        let pts = [p(d0, r0, y0), p(d1, r0, y0), p(d1, r1, y1), p(d0, r1, y1)];
        let ns = [n(d0), n(d1), n(d1), n(d0)];
        let uvs = [
            Vec2::new(u0 * 0.5, 0.0),
            Vec2::new(u1 * 0.5, 0.0),
            Vec2::new(u1 * 0.5, height * 0.5),
            Vec2::new(u0 * 0.5, height * 0.5),
        ];
        let out = Vec3::new((d0 + d1).x, 0.0, (d0 + d1).y);
        for t in [[0, 1, 2], [0, 2, 3]] {
            tri(
                buf,
                frame,
                t.map(|i| pts[i]),
                t.map(|i| ns[i]),
                t.map(|i| uvs[i]),
                out,
            );
        }
        // The cap.
        let c = Vec3::new(at.x, y1, at.y);
        tri(
            buf,
            frame,
            [c, pts[3], pts[2]],
            [Vec3::Y; 3],
            [Vec2::ZERO, d0 * r1, d1 * r1],
            Vec3::Y,
        );
    }
}

/// An upright ladder's half width, its rungs' spacing and thickness, its
/// rails' radius and how far they stand over its top as hand holds, metres
/// (`vehicle-yards` design 10, "The staging's ladder").
pub const UPRIGHT_HALF_M: f32 = 0.25;
pub const RUNG_EVERY_M: f32 = 0.3;
pub const RUNG_M: f32 = 0.045;
pub const RAIL_R_M: f32 = 0.04;
pub const RAIL_OVER_M: f32 = 0.9;

/// An upright ladder (`vehicle-yards` design 10, "The staging's ladder"):
/// two poles for rails standing on the ground on the plan line through
/// `at`, rungs of plank between them up to `top`, climbed from the side
/// `face` points to and stepped off at the top onto `landing`. Its
/// [`Surface::Ladder`] is what the walker grips.
pub fn upright_ladder(
    meshes: &mut Meshes,
    surfaces: &mut Vec<Surface>,
    frame: &Frame,
    at: Vec2,
    face: Vec2,
    top: f32,
    landing: Vec2,
) {
    surfaces.push(Surface::Ladder {
        at,
        face,
        half_width: UPRIGHT_HALF_M,
        bottom: 0.0,
        top,
        landing,
    });
    let side = Vec2::new(-face.y, face.x);
    let poles = meshes.entry("poles".into()).or_default();
    for s in [-1.0f32, 1.0] {
        post(
            poles,
            frame,
            at + side * (s * UPRIGHT_HALF_M),
            0.0,
            top + RAIL_OVER_M,
            RAIL_R_M * 1.2,
            RAIL_R_M,
        );
    }
    let planks = meshes.entry("plank".into()).or_default();
    let mut y = RUNG_EVERY_M;
    while y < top + RAIL_OVER_M * 0.5 {
        let quad = [
            at - side * UPRIGHT_HALF_M - face * RUNG_M,
            at + side * UPRIGHT_HALF_M - face * RUNG_M,
            at + side * UPRIGHT_HALF_M + face * RUNG_M,
            at - side * UPRIGHT_HALF_M + face * RUNG_M,
        ];
        slab(planks, frame, &quad, y - RUNG_M, y);
        y += RUNG_EVERY_M;
    }
}

/// The ladder bay (design, "The scaffold's ladder bay"): a ship's ladder
/// from the ground `out` from the board walk's outer edge at `mid` up to it,
/// its last tread level with the boards at `floor_y`. Its treads are plank
/// slabs and its two stringers poles laid along its pitch; what the walker
/// stands on is its flight. Returns its foot, in plan.
pub fn ladder(
    meshes: &mut Meshes,
    surfaces: &mut Vec<Surface>,
    frame: &Frame,
    mid: Vec2,
    out: Vec2,
    floor_y: f32,
) -> Vec2 {
    let risers = (floor_y / LADDER_RISE_M).round().max(1.0) as u32;
    let rise = floor_y / risers as f32;
    let len = LADDER_RUN_M * risers as f32;
    let head = mid + out * BOARD_OUT_M;
    let foot = head + out * len;
    let dir = -out;
    let across = Vec2::new(-dir.y, dir.x);
    surfaces.push(Surface::Flight {
        foot,
        dir,
        len,
        half_width: LADDER_HALF_M,
        base: 0.0,
        rise,
        risers,
    });
    let planks = meshes.entry("plank".into()).or_default();
    for i in 0..risers {
        let a = foot + dir * (LADDER_RUN_M * i as f32);
        let b = a + dir * LADDER_RUN_M;
        let top = rise * (i + 1) as f32;
        let quad = [
            a - across * LADDER_HALF_M,
            b - across * LADDER_HALF_M,
            b + across * LADDER_HALF_M,
            a + across * LADDER_HALF_M,
        ];
        slab(planks, frame, &quad, top - TREAD_M, top);
    }
    // The stringers: a slab each along the pitch, from the ground at the
    // foot to the boards' top at the head, outside the treads' ends.
    let poles = meshes.entry("poles".into()).or_default();
    for side in [-1.0f32, 1.0] {
        let off = across * side * (LADDER_HALF_M + STRINGER_W_M * 0.5);
        stringer(poles, frame, foot + off, head + off, floor_y, dir);
    }
    foot
}

/// A stringer from `a` on the ground to `b` at `top`: a square-cut beam of
/// [`STRINGER_W_M`] by [`STRINGER_D_M`], its faces hard at its edges, its
/// grain along it.
fn stringer(buf: &mut MeshBuf, frame: &Frame, a: Vec2, b: Vec2, top: f32, dir: Vec2) {
    let side = Vec2::new(-dir.y, dir.x) * (STRINGER_W_M * 0.5);
    let pitch = Vec3::new(b.x - a.x, top, b.y - a.y);
    let length = pitch.length();
    let along = pitch / length.max(1e-3);
    let s3 = Vec3::new(side.x, 0.0, side.y);
    // Square to the pitch, up out of it: the beam's depth.
    let up = s3.normalize().cross(along).normalize();
    let up = if up.y < 0.0 { -up } else { up };
    let lo = |p: Vec3| p - up * (STRINGER_D_M * 0.5);
    let hi = |p: Vec3| p + up * (STRINGER_D_M * 0.5);
    let pa = Vec3::new(a.x, STRINGER_D_M * 0.5, a.y);
    let pb = Vec3::new(b.x, top - STRINGER_D_M * 0.5, b.y);
    let corner = |p: Vec3, s: f32, high: bool| {
        let q = p + s3 * s;
        if high { hi(q) } else { lo(q) }
    };
    let faces = [
        (
            s3,
            [
                corner(pa, 1.0, false),
                corner(pb, 1.0, false),
                corner(pb, 1.0, true),
                corner(pa, 1.0, true),
            ],
        ),
        (
            -s3,
            [
                corner(pa, -1.0, false),
                corner(pb, -1.0, false),
                corner(pb, -1.0, true),
                corner(pa, -1.0, true),
            ],
        ),
        (
            up,
            [
                corner(pa, -1.0, true),
                corner(pb, -1.0, true),
                corner(pb, 1.0, true),
                corner(pa, 1.0, true),
            ],
        ),
        (
            -up,
            [
                corner(pa, -1.0, false),
                corner(pb, -1.0, false),
                corner(pb, 1.0, false),
                corner(pa, 1.0, false),
            ],
        ),
        (
            -along,
            [
                corner(pa, -1.0, false),
                corner(pa, 1.0, false),
                corner(pa, 1.0, true),
                corner(pa, -1.0, true),
            ],
        ),
        (
            along,
            [
                corner(pb, -1.0, false),
                corner(pb, 1.0, false),
                corner(pb, 1.0, true),
                corner(pb, -1.0, true),
            ],
        ),
    ];
    for (n, p) in faces {
        let n = n.normalize_or_zero();
        let uv = p.map(|q| {
            Vec2::new(
                (q - pa).dot(along) * 0.5,
                (q - pa).dot(up) * 0.5 + (q - pa).dot(s3.normalize()) * 0.5,
            )
        });
        quad(buf, frame, p, n, uv);
    }
}
