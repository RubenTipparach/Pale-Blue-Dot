//! Women's bodies and the many hairstyles (`player-character` design 9 and
//! 10, M40 version 5's `hair-kit.js`, ported number for number where the
//! figure's swatch atlas allows):
//!
//! - a woman's torso is the build's own lathe, its profile times
//!   [`WOMAN_K`] along the torso;
//! - a skirt or a dress is one smooth lathe flaring from the hips;
//! - each new hairstyle is ONE shell fitted to the block head (a rounded
//!   box, a superquadric, laid a few millimetres off it, thickened by the
//!   style, its hem sunk into the head so it tapers in), and a tail, a bun,
//!   a braid or pigtails is one smooth swept form whose root is buried in
//!   the shell. Never boxes.
//!
//! The figure is coloured by swatches, not sampled textures (decision 21),
//! so the strands, curls and plaits of `tools/art/hair_textures.py` are
//! laid as their swatch shades per cell, the hair's colour and its 0.84 or
//! 0.78 shade, one colour a triangle; normals are smooth across the shell.

use super::super::look::{Build, Hair, mix, shade};
use super::{HD, HH, HW, Part};
use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// The woman's profile factor along the torso, `[t, k]` (t 0 the crotch,
/// 1 the neck): wider at the hips, a waist, narrower shoulders.
pub const WOMAN_K: [[f32; 2]; 9] = [
    [0.0, 1.04],
    [0.14, 1.09],
    [0.3, 1.05],
    [0.5, 0.86],
    [0.66, 0.93],
    [0.76, 0.96],
    [0.86, 0.85],
    [0.95, 0.86],
    [1.0, 0.9],
];
/// A woman's width scale on the build's, and the share of height added
/// to her legs.
pub const WOMAN_WIDTH: f32 = 0.97;
pub const WOMAN_LEGS: f32 = 0.015;
/// A woman's lash line is drawn this much heavier, and her brow this
/// much narrower and finer (wide, high).
pub const WOMAN_LASH: f32 = 2.1;
pub const WOMAN_BROW: [f32; 2] = [0.86, 0.62];
/// How far down the leg a skirt's and a dress's hem comes.
pub const SKIRT_HEM: f32 = 0.5;
pub const DRESS_HEM: f32 = 0.62;
/// The buzz cut's colour: between the hair's and the skin's.
pub const BUZZ_MIX: f32 = 0.58;

fn k_at(t: f32) -> f32 {
    for i in 0..WOMAN_K.len() - 1 {
        let ([a, ka], [b, kb]) = (WOMAN_K[i], WOMAN_K[i + 1]);
        if t <= b {
            return ka + (kb - ka) * (t - a) / (b - a);
        }
    }
    1.0
}

/// A build's torso profile as a woman's (the mockup's `"<build>W"`): its
/// own points and [`WOMAN_K`]'s, each radius times the factor.
pub fn woman_profile(b: Build) -> Vec<[f32; 2]> {
    let prof = b.profile();
    let mut ts: Vec<f32> = prof
        .iter()
        .map(|p| p[0])
        .chain(WOMAN_K.iter().map(|p| p[0]))
        .collect();
    ts.sort_by(f32::total_cmp);
    ts.dedup();
    ts.into_iter()
        .map(|t| [t, super::prof_at(prof, t) * k_at(t)])
        .collect()
}

/// The buzz cut's colour for this hair on this skin.
pub fn buzz(hair: u32, skin: u32) -> u32 {
    mix(hair, skin, BUZZ_MIX)
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The mockup's `hash`, in f64 so it is the same on every machine.
fn hash(i: i32, k: i32) -> f32 {
    let s = (f64::from(i) * 127.1 + f64::from(k) * 311.7).sin() * 43758.5453;
    (s - s.floor()) as f32
}

/// A smooth noise round the head, `th` radians, `f` bumps a turn.
fn ring(th: f32, k: i32, f: i32) -> f32 {
    let x = th / TAU * f as f32;
    let i = x.floor();
    let u = x - i;
    let s = u * u * (3.0 - 2.0 * u);
    let i = i as i32;
    lerp(hash(i.rem_euclid(f), k), hash((i + 1).rem_euclid(f), k), s) * 2.0 - 1.0
}

/// A grid of points, rows `j` by columns `i` (the last column repeating the
/// first when `closed`), as triangles: the quads `keep` keeps, each cell in
/// `colour(i, j)`, each triangle turned to face `outward` of its middle,
/// normals smooth across the whole grid (area weighted).
fn grid(
    g: &[Vec<Vec3>],
    keep: impl Fn(usize, usize) -> bool,
    colour: impl Fn(usize, usize) -> u32,
    outward: impl Fn(Vec3, usize) -> Vec3,
    closed: bool,
) -> Part {
    let (m, n) = (g.len(), g[0].len());
    let mut tris: Vec<([(usize, usize); 3], u32)> = Vec::new();
    let mut acc = vec![vec![Vec3::ZERO; n]; m];
    for j in 0..m - 1 {
        for i in 0..n - 1 {
            if !keep(i, j) {
                continue;
            }
            let c = colour(i, j);
            for t in [
                [(j, i), (j + 1, i), (j, i + 1)],
                [(j, i + 1), (j + 1, i), (j + 1, i + 1)],
            ] {
                let p = t.map(|(r, q)| g[r][q]);
                let cr = (p[1] - p[0]).cross(p[2] - p[0]);
                if cr.length() < 1e-9 {
                    continue;
                }
                let mid = (p[0] + p[1] + p[2]) / 3.0;
                let (t, cr) = if cr.dot(outward(mid, j)) < 0.0 {
                    ([t[0], t[2], t[1]], -cr)
                } else {
                    (t, cr)
                };
                for (r, q) in t {
                    acc[r][q] += cr;
                }
                tris.push((t, c));
            }
        }
    }
    if closed {
        for row in &mut acc {
            let s = row[0] + row[n - 1];
            row[0] = s;
            row[n - 1] = s;
        }
    }
    let mut p = Part::default();
    for (t, c) in tris {
        let pos = t.map(|(r, q)| g[r][q]);
        let nor = t.map(|(r, q)| acc[r][q].try_normalize().unwrap_or(Vec3::Y));
        p.tri(pos, nor, c);
    }
    p
}

/// A skirt or a dress: one smooth lathe, radius `r0` at `y0` (the hips)
/// flaring to `r1` at the hem `y1`, a gentle wave in its fall.
pub fn skirt(r0: f32, y0: f32, r1: f32, y1: f32, colour: u32) -> Part {
    const ROWS: usize = 8;
    const SEGS: usize = 20;
    let g: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|j| {
            let u = j as f32 / ROWS as f32;
            let (y, r) = (lerp(y0, y1, u), lerp(r0, r1, u.powf(0.8)));
            (0..=SEGS)
                .map(|i| {
                    let a = i as f32 / SEGS as f32 * TAU;
                    let wav = 1.0 + 0.035 * u * (a * 7.0).sin();
                    Vec3::new(a.cos() * r * wav, y, a.sin() * r * wav)
                })
                .collect()
        })
        .collect();
    grid(
        &g,
        |_, _| true,
        |_, _| colour,
        |c, _| Vec3::new(c.x, 0.0, c.z),
        true,
    )
}

// ================================================================ the shell
/// The rounded box's exponent, how far it is laid off the head, and its
/// rows and columns (fewer than the mockup's 56 by 30 by 18: a person in a
/// town is small on the screen).
const QN: f32 = 10.0;
pub const MARGIN: f32 = 0.007;
const NC: usize = 40;
const ND: usize = 22;
const NH: usize = 14;
const DOME_END: f32 = 0.12;
const CY: f32 = HH / 2.0;
const QA: [f32; 3] = [HW / 2.0 + MARGIN, HH / 2.0 + MARGIN, HD / 2.0 + MARGIN];

/// The point of the rounded box in direction `d` from the head's middle,
/// and its normal.
fn qbox(d: Vec3) -> (Vec3, Vec3) {
    let a = d.to_array();
    let sum: f32 = (0..3).map(|k| (a[k] / QA[k]).abs().powf(QN)).sum();
    let s = sum.powf(-1.0 / QN);
    let q = d * s;
    let n = Vec3::from_array(std::array::from_fn(|k| {
        q[k].signum() * (q[k] / QA[k]).abs().powf(QN - 1.0) / QA[k]
    }));
    (
        Vec3::new(q.x, CY + q.y, q.z),
        n.try_normalize().unwrap_or(Vec3::Y),
    )
}

/// How a strand-, curl- or plait-painted cell is shaded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Paint {
    Strands,
    Curls,
}

/// A style's shell (the mockup's `st`): its hairline at the front, the
/// sides and the back (heights on the head, 0 its bottom, 0.6 its top),
/// how low it hangs below the head at the sides and back, its thickness,
/// and its hem's noise and softness.
#[derive(Clone, Copy)]
struct Shell {
    front: f32,
    side: f32,
    back: f32,
    hang: f32,
    flare: f32,
    drift: f32,
    jag: f32,
    hem_soft: f32,
    paint: Paint,
    /// The hairline moved (`lineFn`): `(y, n, front, p)`.
    line: fn(f32, Vec3, f32, Vec3) -> f32,
    /// The thickness: `(n, p, th, over the hairline)`.
    thick: fn(Vec3, Vec3, f32, f32) -> f32,
}

const fn shell(front: f32, side: f32, back: f32, thick: fn(Vec3, Vec3, f32, f32) -> f32) -> Shell {
    Shell {
        front,
        side,
        back,
        hang: 1.0,
        flare: 0.35,
        drift: 0.0,
        jag: 0.012,
        hem_soft: 0.03,
        paint: Paint::Strands,
        line: |y, _, _, _| y,
        thick,
    }
}

fn top(n: Vec3) -> f32 {
    sstep(0.3, 0.95, n.y)
}
fn front(n: Vec3) -> f32 {
    sstep(0.5, 0.95, n.z)
}
/// A parting's groove down the middle, on the top and front.
fn part_groove(n: Vec3, p: Vec3, w: f32) -> f32 {
    top(n) * (-(p.x / w).powi(2)).exp()
}
fn tied(n: Vec3, p: Vec3, _: f32, _: f32) -> f32 {
    0.02 + 0.006 * top(n) - 0.014 * part_groove(n, p, 0.016) * if p.z > -0.1 { 1.0 } else { 0.0 }
}
fn snug(n: Vec3, _: Vec3, _: f32, _: f32) -> f32 {
    0.018 + 0.006 * top(n)
}

const BUZZ: Shell = Shell {
    jag: 0.004,
    hem_soft: 0.01,
    ..shell(0.5, 0.33, 0.1, |_, _, _, _| 0.006)
};

/// A tail's control points `[x, y, z, r]` and how it is swept.
struct Tail {
    ctrl: &'static [[f32; 4]],
    samples: usize,
    seg: usize,
    braid: bool,
}

const PONYTAIL: [[f32; 4]; 5] = [
    [0.0, 0.42, -0.2, 0.05],
    [0.0, 0.4, -0.3, 0.065],
    [0.0, 0.22, -0.36, 0.072],
    [0.0, -0.02, -0.33, 0.06],
    [0.0, -0.22, -0.29, 0.02],
];
const PIGTAIL_L: [[f32; 4]; 5] = [
    [-0.2, 0.46, -0.13, 0.045],
    [-0.29, 0.42, -0.14, 0.058],
    [-0.35, 0.3, -0.13, 0.062],
    [-0.37, 0.12, -0.11, 0.05],
    [-0.36, -0.04, -0.1, 0.02],
];
const PIGTAIL_R: [[f32; 4]; 5] = [
    [0.2, 0.46, -0.13, 0.045],
    [0.29, 0.42, -0.14, 0.058],
    [0.35, 0.3, -0.13, 0.062],
    [0.37, 0.12, -0.11, 0.05],
    [0.36, -0.04, -0.1, 0.02],
];
const TOP_KNOT: [[f32; 4]; 5] = [
    [0.0, 0.58, -0.04, 0.06],
    [0.0, 0.66, -0.05, 0.085],
    [0.0, 0.73, -0.05, 0.08],
    [0.0, 0.78, -0.05, 0.04],
    [0.0, 0.8, -0.05, 0.004],
];
const LONG_BRAID: [[f32; 4]; 6] = [
    [0.0, 0.24, -0.2, 0.06],
    [0.0, 0.12, -0.27, 0.06],
    [0.0, -0.1, -0.29, 0.052],
    [0.0, -0.34, -0.27, 0.044],
    [0.0, -0.52, -0.25, 0.03],
    [0.0, -0.6, -0.245, 0.006],
];

/// A style's parts: whether it lies on a buzz cut, its shell, its tails.
fn style(h: Hair) -> (bool, Option<Shell>, Vec<Tail>) {
    let tail = |ctrl: &'static [[f32; 4]]| Tail {
        ctrl,
        samples: 28,
        seg: 12,
        braid: false,
    };
    match h {
        Hair::Long => (
            false,
            Some(Shell {
                // To the shoulder blades, narrowing as it falls: to the hips, as wide
                // as the head, it read from behind as a slab over the back (2026-12-03).
                hang: -0.26,
                flare: -0.35,
                drift: -0.1,
                jag: 0.03,
                ..shell(0.47, -0.3, -0.42, |n, p, _, _| {
                    0.026 + 0.012 * top(n) - 0.018 * part_groove(n, p, 0.018) * front(n)
                })
            }),
            vec![],
        ),
        Hair::Ponytail => (
            false,
            Some(shell(0.5, 0.37, 0.12, snug)),
            vec![tail(&PONYTAIL)],
        ),
        Hair::Bob => (
            false,
            Some(shell(0.46, 0.03, 0.04, |n, p, _, _| {
                0.03 + 0.012 * top(n)
                    + 0.02 * (1.0 - sstep(0.0, 0.12, p.y - 0.03)) * (1.0 - front(n))
            })),
            vec![],
        ),
        Hair::Pigtails => (
            false,
            Some(shell(0.47, 0.37, 0.14, tied)),
            vec![tail(&PIGTAIL_L), tail(&PIGTAIL_R)],
        ),
        Hair::SidePart => (
            false,
            Some(Shell {
                line: |y, n, fr, _| y - 0.03 * fr * sstep(0.0, 0.2, -n.x),
                ..shell(0.5, 0.34, 0.1, |n, p, _, _| {
                    0.024 + 0.026 * top(n) * sstep(-0.1, 0.18, p.x)
                        - 0.02 * top(n) * (-((p.x + 0.08) / 0.014).powi(2)).exp()
                })
            }),
            vec![],
        ),
        Hair::Curls => (
            false,
            Some(Shell {
                jag: 0.03,
                paint: Paint::Curls,
                ..shell(0.48, 0.06, 0.02, |n, p, th, _| {
                    0.05 + 0.012 * top(n)
                        + 0.014 * ring(th, 9, 13) * (1.0 - top(n) * 0.5)
                        + 0.01 * (p.y * 60.0 + th * 3.0).sin()
                })
            }),
            vec![],
        ),
        Hair::Afro => (
            false,
            Some(Shell {
                jag: 0.02,
                hem_soft: 0.06,
                paint: Paint::Curls,
                ..shell(0.5, 0.24, 0.08, |_, p, th, _| {
                    0.04 + 0.09 * sstep(0.1, 0.5, p.y - 0.1)
                        + 0.012 * ring(th, 11, 15)
                        + 0.008 * (p.y * 50.0 + th * 5.0).sin()
                })
            }),
            vec![],
        ),
        Hair::Mohawk => (
            true,
            Some(Shell {
                jag: 0.004,
                hem_soft: 0.01,
                line: |y, _, _, p| lerp(y, 1.0, sstep(0.035, 0.055, p.x.abs())),
                ..shell(0.5, 0.2, 0.2, |_, p, _, _| {
                    0.004
                        + 0.12
                            * (-(p.x / 0.03).powi(4)).exp()
                            * sstep(0.3, 0.58, p.y)
                            * (1.0 - 0.35 * sstep(-0.05, -0.22, p.z))
                })
            }),
            vec![],
        ),
        Hair::Buzz => (true, None, vec![]),
        Hair::TopKnot => (
            false,
            Some(shell(0.5, 0.37, 0.14, snug)),
            vec![Tail {
                seg: 14,
                ..tail(&TOP_KNOT)
            }],
        ),
        Hair::SweptBack => (
            false,
            Some(shell(0.5, 0.33, 0.08, |n, p, _, _| {
                0.02 + 0.085 * top(n) * sstep(-0.2, 0.22, p.z)
                    + 0.05 * front(n) * sstep(0.5, 0.6, p.y)
            })),
            vec![],
        ),
        Hair::LongBraid => (
            false,
            Some(shell(0.48, 0.37, 0.12, tied)),
            vec![Tail {
                samples: 44,
                braid: true,
                ..tail(&LONG_BRAID)
            }],
        ),
        Hair::Bun | Hair::Crop | Hair::Braid | Hair::Bald | Hair::Hat => (false, None, vec![]),
    }
}

/// The shell of `st` on the head, in the head's space, in `colour` with
/// its painted shade.
fn shell_part(st: &Shell, colour: u32, painted: bool) -> Part {
    let line_at = |n: Vec3, th: f32, p: Vec3| {
        let fr = sstep(0.55, 0.93, n.z);
        let bk = sstep(0.4, 0.9, -n.z);
        let y = st.side + (st.front - st.side) * fr + (st.back - st.side) * bk;
        let y = (st.line)(y, n, fr, p);
        y + ring(th, 3, 11) * st.jag * (1.0 - fr * 0.6)
    };
    let dir = |phi: f32, c: f32, s: f32| Vec3::new(phi.cos() * c, phi.sin(), phi.cos() * s);
    let cols: Vec<(f32, f32, f32, f32)> = (0..=NC)
        .map(|i| {
            let th = i as f32 / NC as f32 * TAU;
            let (c, s) = (th.cos(), th.sin());
            let (mut lo, mut hi) = (-1.3f32, 1.5f32);
            for _ in 0..30 {
                let m = (lo + hi) / 2.0;
                if qbox(dir(m, c, s)).0.y > DOME_END {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            (th, c, s, hi)
        })
        .collect();
    let sunk = -MARGIN - 0.008;
    let mut g: Vec<Vec<Vec3>> = Vec::new();
    let mut cov: Vec<Vec<bool>> = Vec::new();
    for j in 0..=ND {
        let (mut row, mut crow) = (Vec::new(), Vec::new());
        for &(th, c, s, phi0) in &cols {
            let phi = lerp(PI / 2.0 - 1e-4, phi0, j as f32 / ND as f32);
            let (p, n) = qbox(dir(phi, c, s));
            let cv = p.y - line_at(n, th, p);
            let t = if cv < 0.0 {
                sunk
            } else {
                (st.thick)(n, p, th, cv).max(0.003) * lerp(0.25, 1.0, sstep(0.0, st.hem_soft, cv))
            };
            row.push(p + n * t);
            crow.push(cv >= 0.0);
        }
        g.push(row);
        cov.push(crow);
    }
    if st.hang < DOME_END - 0.01 {
        for j in 1..=NH {
            let y_row = lerp(DOME_END, st.hang - 0.04, j as f32 / NH as f32);
            let (mut row, mut crow) = (Vec::new(), Vec::new());
            for (i, &(th, c, s, phi0)) in cols.iter().enumerate() {
                let (p, n) = qbox(dir(phi0, c, s));
                let line = line_at(n, th, p);
                // An uneven hem, deeper for a rougher style.
                let end = line.max(st.hang + ring(th, 5, 9) * (0.03 + 2.0 * st.jag));
                let y = y_row.max(end);
                let below = DOME_END - y;
                let covered = cov[ND][i] && end < DOME_END;
                let t0 = if covered {
                    (st.thick)(n, Vec3::new(p.x, y, p.z), th, 1.0).max(0.003)
                } else {
                    sunk
                };
                let taper = if covered {
                    sstep(0.0, 0.08, y - end)
                } else {
                    1.0
                };
                let flare = 1.0 + st.flare * below;
                let base = Vec3::new(p.x * flare, y, p.z * flare + st.drift * below);
                row.push(base + n * t0 * lerp(0.35, 1.0, taper));
                crow.push(covered && y > end + 1e-4);
            }
            g.push(row);
            cov.push(crow);
        }
    }
    let keep =
        |i: usize, j: usize| cov[j][i] || cov[j][i + 1] || cov[j + 1][i] || cov[j + 1][i + 1];
    let dark = shade(colour, 0.84);
    let paint = st.paint;
    let colour_of = |i: usize, j: usize| {
        let lit = match paint {
            // Strands run down the head: a column's own shade.
            Paint::Strands => hash(i as i32, 21) > 0.3,
            // Curls: little patches across it.
            Paint::Curls => hash((i / 2) as i32 * 31 + (j / 2) as i32, 23) > 0.35,
        };
        if lit || !painted { colour } else { dark }
    };
    grid(
        &g,
        keep,
        colour_of,
        |c, _| c - Vec3::new(0.0, c.y.clamp(0.15, CY), 0.0),
        true,
    )
}

/// A centripetal-free (uniform) Catmull-Rom point along `ctrl` at `t` in
/// 0..1, its ends extrapolated.
fn catmull(ctrl: &[Vec3], t: f32) -> Vec3 {
    let n = ctrl.len();
    let f = t * (n - 1) as f32;
    let i = (f.floor() as usize).min(n - 2);
    let u = f - i as f32;
    let p1 = ctrl[i];
    let p2 = ctrl[i + 1];
    let p0 = if i == 0 { p1 * 2.0 - p2 } else { ctrl[i - 1] };
    let p3 = if i + 2 < n {
        ctrl[i + 2]
    } else {
        p2 * 2.0 - p1
    };
    let (u2, u3) = (u * u, u * u * u);
    0.5 * ((2.0 * p1)
        + (p2 - p0) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u3)
}

/// A tail swept along its spine (the mockup's `sweepMesh`): a ring of
/// `seg` round each of `samples` points, closed to a point at both ends; a
/// braid's plaits are lobes of the same form, every other one in the
/// shade.
fn tail_part(tl: &Tail, colour: u32) -> Part {
    let ctrl: Vec<Vec3> = tl
        .ctrl
        .iter()
        .map(|c| Vec3::new(c[0], c[1], c[2]))
        .collect();
    let radii: Vec<f32> = tl.ctrl.iter().map(|c| c[3]).collect();
    let r_at = |t: f32| {
        let f = t * (radii.len() - 1) as f32;
        let i = (f.floor() as usize).min(radii.len() - 2);
        let u = f - i as f32;
        lerp(radii[i], radii[i + 1], u * u * (3.0 - 2.0 * u))
    };
    let (lobes, lobe_k, sway) = if tl.braid {
        (0.16, 70.0, 0.006)
    } else {
        (0.0, 0.0, 0.0)
    };
    let n = tl.samples;
    let mut g = Vec::new();
    let mut spine = Vec::new();
    let mut lens = Vec::new();
    let mut prev_n: Option<Vec3> = None;
    let mut len = 0.0f32;
    let mut last: Option<Vec3> = None;
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let p = catmull(&ctrl, t);
        let d = 1e-3;
        let tan = (catmull(&ctrl, (t + d).min(1.0)) - catmull(&ctrl, (t - d).max(0.0)))
            .try_normalize()
            .unwrap_or(Vec3::NEG_Y);
        if let Some(l) = last {
            len += p.distance(l);
        }
        last = Some(p);
        let mut nn = prev_n.unwrap_or(if tan.y.abs() < 0.9 { Vec3::Y } else { Vec3::X });
        nn = (nn - tan * nn.dot(tan)).try_normalize().unwrap_or(Vec3::X);
        prev_n = Some(nn);
        let bn = tan.cross(nn);
        let r = if k == 0 || k == n { 0.0005 } else { r_at(t) };
        let wob = 1.0 + lobes * (len * lobe_k).sin().abs();
        let row: Vec<Vec3> = (0..=tl.seg)
            .map(|i| {
                let a = i as f32 / tl.seg as f32 * TAU;
                let mut q = p + nn * a.cos() * r * wob + bn * a.sin() * r * wob;
                q.x += sway * (len * lobe_k).sin();
                q
            })
            .collect();
        g.push(row);
        spine.push(p);
        lens.push(len);
    }
    let dark = shade(colour, if tl.braid { 0.78 } else { 0.84 });
    let braid = tl.braid;
    let colour_of = |i: usize, j: usize| {
        let lit = if braid {
            // The plaits: each lobe its own, the seam between in the shade.
            ((lens[j] * lobe_k / PI).floor() as i32).rem_euclid(2) == 0
        } else {
            hash(i as i32, 27) > 0.3
        };
        if lit { colour } else { dark }
    };
    grid(
        &g,
        |_, _| true,
        colour_of,
        |c, j| c - (spine[j] + spine[j + 1]) / 2.0,
        true,
    )
}

/// A design 10 hairstyle on the head, in the head's space: its buzz cut,
/// its shell and its tails, in `hair` (the buzz in [`buzz`]'s colour).
/// Empty for M5's own styles, which the figure draws itself.
pub fn hair_shell(h: Hair, hair: u32, skin: u32) -> Part {
    let (buzzed, shell, tails) = style(h);
    let mut p = Part::default();
    if buzzed {
        p.extend(shell_part(&BUZZ, buzz(hair, skin), false));
    }
    if let Some(st) = shell {
        p.extend(shell_part(&st, hair, true));
    }
    for t in &tails {
        p.extend(tail_part(t, hair));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::super::super::look::{self, Body, Wear};
    use super::super::{Figure, HA, prof_at};
    use super::*;

    /// 5.2: every build's woman's profile is inside the man's at the
    /// shoulders and outside it at the hips.
    #[test]
    fn a_womans_torso_is_narrower_at_the_shoulders_and_wider_at_the_hips() {
        for b in Build::ALL {
            let (man, woman) = (b.profile(), woman_profile(b));
            let at = |p: &[[f32; 2]], t: f32, w: f32| prof_at(p, t) * w;
            let (wm, ww) = (b.width(), b.width() * WOMAN_WIDTH);
            assert!(at(&woman, 0.86, ww) < at(man, 0.86, wm), "{b:?} shoulders");
            assert!(at(&woman, 0.14, ww) > at(man, 0.14, wm), "{b:?} hips");
        }
    }

    /// 5.3: no style's shell comes below the fringe line at the front (0.46
    /// of the head, within the hem's 5 mm of noise), and every new style
    /// draws something.
    #[test]
    fn no_new_style_covers_the_face() {
        for h in Hair::NEW {
            let p = hair_shell(h, 0x3b2a1e, 0xe2ac80);
            assert!(p.triangles() > 100, "{h:?}");
            for (i, q) in p.positions.iter().enumerate() {
                let q = Vec3::from(*q);
                assert!(q.is_finite(), "{h:?}");
                let n = Vec3::from(p.normals[i]);
                assert!(
                    n.is_finite() && (n.length() - 1.0).abs() < 1e-3,
                    "{h:?} normal"
                );
                if q.z > HA + 0.002 && q.x.abs() < 0.15 {
                    assert!(q.y >= 0.455, "{h:?}: {q:?} over the face");
                }
            }
        }
    }

    /// Every colour a woman, a skirt or a new style wears is in the atlas.
    #[test]
    fn every_new_colour_has_a_swatch() {
        let atlas = look::swatches([0xa04a3a]);
        for (k, h) in Hair::NEW.iter().enumerate() {
            let mut l = look::generate(look::FIELDS, 3, k as u32, 0xa04a3a);
            l.hair = *h;
            l.body = Body::Woman;
            l.wear = [Wear::Skirt, Wear::Dress, Wear::Trousers][k % 3];
            for c in Figure::of(&l).colours() {
                assert!(atlas.contains(&c), "{h:?}: {c:06x}");
            }
        }
    }

    /// A covering style hides the ears; a skirt puts the legs in stockings.
    #[test]
    fn covering_styles_hide_the_ears_and_skirts_take_stockings() {
        let mut l = look::generate(look::FIELDS, 5, 1, 0xa04a3a);
        l.ears = true;
        l.hair = Hair::Ponytail;
        let with =
            Figure::of(&l).head.triangles() - hair_shell(l.hair, l.hair_colour, l.skin).triangles();
        l.hair = Hair::Bob;
        let without =
            Figure::of(&l).head.triangles() - hair_shell(l.hair, l.hair_colour, l.skin).triangles();
        assert!(with > without);
        l.wear = Wear::Skirt;
        let f = Figure::of(&l);
        assert!(f.legs[0].colours.contains(&super::super::STOCKING));
        assert!(f.body.colours.contains(&l.trousers));
    }
}
