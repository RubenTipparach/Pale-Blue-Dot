//! A townsperson's figure (`townsfolk` decision 21): M5 version 9's
//! `friend()`, ported piece for piece. Every piece is flat shaded but the
//! beard and the ears, which are soft shaded (decision 38), and every piece
//! carries its colour per vertex (sRGB `0xRRGGBB`), which the game turns
//! into a swatch of its atlas; a part is in its pivot's own space, the
//! figure facing +z with y up.

use super::look::{Beard, Body, Hair, Look, Nose, Wear, shade};
use glam::Vec3;

mod hair;
pub use hair::{
    BUZZ_MIX, DRESS_HEM, SKIRT_HEM, WOMAN_BROW, WOMAN_K, WOMAN_LASH, WOMAN_LEGS, WOMAN_WIDTH, buzz,
    hair_shell, skirt, woman_profile,
};

/// The head block, wide by tall by deep, and its bevel (`HW`, `HH`, `HD`,
/// `HC`), metres at head scale 1.
pub const HW: f32 = 0.5;
pub const HH: f32 = 0.6;
pub const HD: f32 = 0.45;
pub const HC: f32 = 0.035;
/// The head's flat front, where the face sits.
pub const HA: f32 = HD / 2.0;
/// The face's heights on the head: the eyes, the mouth, the brows, and the
/// lowest any hair or hat comes at the front.
pub const EYE_Y: f32 = 0.285;
pub const MOUTH_Y: f32 = 0.108;
pub const BROW_Y: f32 = 0.38;
pub const HAIR_Y: f32 = 0.48;
/// The face's pieces: the eye white, the pupil, its catch-light.
pub const WR: f32 = super::face::WR;
pub const PR: f32 = super::face::PR;
pub const GR: f32 = 0.016;
/// The mouth's quad, wide by high.
pub const MOUTH_WH: [f32; 2] = [0.24, 0.12];

/// The face's own colours: the eye white, the pupil, the catch-light, the
/// lash line.
pub const WHITE: u32 = 0xf6f3ea;
pub const PUPIL: u32 = 0x23203a;
pub const GLINT: u32 = 0xffffff;
pub const LASH: u32 = 0x3a2a26;
/// The rim round each eye's white (`townsfolk` design "Eyes with a rim";
/// owner 2026-12-05: "the aliens' eyes could use a border around them? ...
/// NPC eyes could use border too in general"): the lash line's ink, in a
/// band from [`EYE_RIM_IN`] inside the white's edge to [`EYE_RIM_OUT`]
/// outside it, m at eye scale 1. Part of the eye's own shape
/// ([`eye_white`]), not a ring laid on it.
pub const EYE_RIM: u32 = LASH;
pub const EYE_RIM_IN: f32 = 0.004;
pub const EYE_RIM_OUT: f32 = 0.007;
/// The eye's outer edge, the rim's: what the lid covers.
pub const EYE_OUTER: f32 = WR + EYE_RIM_OUT;
/// The lid's width and its top, over the rim as well as the white.
pub const LID_W: f32 = 2.19 * EYE_OUTER;
pub const LID_TOP: f32 = 0.913 * EYE_OUTER;
// The lid reaches the rim's corners and over its top (a six-sided outline's
// top is sqrt(3)/2 of its radius), and two rims never meet at the nose: the
// whites keep 8 mm off the face's middle at the largest eye scale, 1.08.
const _: () = {
    assert!(LID_W / 2.0 >= EYE_OUTER);
    assert!(LID_TOP >= 0.8661 * EYE_OUTER);
    assert!(EYE_RIM_OUT * 1.08 < 0.008);
};
/// A guard's spear shaft: the towns mockup's timber.
pub const SPEAR: u32 = 0x6b4a2e;
/// The stockings under a skirt or a dress (`player-character` design 9).
pub const STOCKING: u32 = 0x3e3430;
/// The colours every figure may wear whatever its look: the face's, the
/// spear's and the stockings'.
pub const FACE_COLOURS: [u32; 6] = [WHITE, PUPIL, GLINT, LASH, SPEAR, STOCKING];

/// Triangles with a colour each corner, and flat normals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colours: Vec<u32>,
}

impl Part {
    pub fn triangles(&self) -> usize {
        self.positions.len() / 3
    }

    /// A polygon, fanned, its normal turned to `want` (the mockup's
    /// `Geo.face`, with Newell's normal).
    fn face(&mut self, pts: &[Vec3], want: Vec3, colour: u32) {
        let mut n = Vec3::ZERO;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            n += Vec3::new(
                (a.y - b.y) * (a.z + b.z),
                (a.z - b.z) * (a.x + b.x),
                (a.x - b.x) * (a.y + b.y),
            );
        }
        if n.length() < 1e-7 {
            return;
        }
        let mut n = n.normalize();
        let flip = want != Vec3::ZERO && n.dot(want) < 0.0;
        if flip {
            n = -n;
        }
        let at = |k: usize| if flip { pts[pts.len() - 1 - k] } else { pts[k] };
        for i in 1..pts.len() - 1 {
            for k in [0, i, i + 1] {
                self.positions.push(at(k).to_array());
                self.normals.push(n.to_array());
                self.colours.push(colour);
            }
        }
    }

    /// Soft shading (decision 38): from corner `from` on, each corner's
    /// normal becomes the mean of the face normals of the corners at its
    /// exact point whose face is within the crease of its own (`crease_cos`,
    /// the cosine of the widest angle smoothed). Faces meeting at a sharper
    /// angle keep a crisp edge. Called once, on a part's flat normals.
    pub fn smooth_from(&mut self, from: usize, crease_cos: f32) {
        let n = self.positions.len();
        let face: Vec<Vec3> = self.normals[from..n]
            .iter()
            .map(|v| Vec3::from(*v))
            .collect();
        let key = |p: [f32; 3]| p.map(f32::to_bits);
        let mut at: std::collections::BTreeMap<[u32; 3], Vec<usize>> = Default::default();
        for i in from..n {
            at.entry(key(self.positions[i])).or_default().push(i - from);
        }
        for i in from..n {
            let own = face[i - from];
            let mut sum = Vec3::ZERO;
            for &j in &at[&key(self.positions[i])] {
                if own.dot(face[j]) >= crease_cos {
                    sum += face[j];
                }
            }
            self.normals[i] = sum.try_normalize().unwrap_or(own).to_array();
        }
    }

    /// One triangle with its own normals, all in one colour.
    fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3], colour: u32) {
        for k in 0..3 {
            self.positions.push(p[k].to_array());
            self.normals.push(n[k].to_array());
            self.colours.push(colour);
        }
    }

    fn extend(&mut self, other: Part) {
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colours.extend(other.colours);
    }
}

/// The mockup's `lathe` options.
#[derive(Clone, Copy, Debug)]
struct LatheOpts {
    sx: f32,
    sz: f32,
    cz: f32,
    open0: bool,
    open1: bool,
}

impl Default for LatheOpts {
    fn default() -> Self {
        Self {
            sx: 1.0,
            sz: 1.0,
            cz: 0.0,
            open0: false,
            open1: false,
        }
    }
}

/// A six-sided lathe: `[y, r]` rings bottom to top, `r` the circumradius.
fn lathe(profile: &[[f32; 2]], o: LatheOpts, colour: u32) -> Part {
    let mut g = Part::default();
    let six = |k: usize| k as f32 * std::f32::consts::PI / 3.0;
    let ring = |[y, r]: [f32; 2]| -> [Vec3; 6] {
        std::array::from_fn(|k| {
            let a = six(k);
            Vec3::new(r * a.cos() * o.sx, y, r * a.sin() * o.sz + o.cz)
        })
    };
    for i in 0..profile.len() - 1 {
        let (a, b) = (ring(profile[i]), ring(profile[i + 1]));
        for k in 0..6 {
            let m = (k as f32 + 0.5) * std::f32::consts::PI / 3.0;
            let want = Vec3::new(m.cos(), 0.0, m.sin());
            let (a0, a1, b0, b1) = (a[k], a[(k + 1) % 6], b[k], b[(k + 1) % 6]);
            if profile[i][1] == 0.0 {
                g.face(&[a0, b1, b0], want, colour);
            } else if profile[i + 1][1] == 0.0 {
                g.face(&[a0, a1, b0], want, colour);
            } else {
                g.face(&[a0, a1, b1, b0], want, colour);
            }
        }
    }
    let (f, l) = (profile[0], profile[profile.len() - 1]);
    if f[1] > 0.0 && !o.open0 {
        g.face(&ring(f), Vec3::NEG_Y, colour);
    }
    if l[1] > 0.0 && !o.open1 {
        g.face(&ring(l), Vec3::Y, colour);
    }
    g
}

/// The mockup's `block` options: where it stands, and its top and bottom
/// bevels where they are not its upright edges'.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BlockOpts {
    pub x: f32,
    pub z: f32,
    pub c_top: Option<f32>,
    pub c_bot: Option<f32>,
}

/// A `w` x `h` x `d` box standing on `y0`, its upright edges cut by `c`
/// and its top and bottom edges by its own bevels.
pub(crate) fn block(w: f32, h: f32, d: f32, c: f32, y0: f32, o: BlockOpts, colour: u32) -> Part {
    let mut g = Part::default();
    let (ct, cb) = (o.c_top.unwrap_or(c), o.c_bot.unwrap_or(c));
    let ring = |y: f32, i: f32| -> Vec<Vec3> {
        let (a, b) = (w / 2.0 - i, d / 2.0 - i);
        let k = c.min(a * 0.9).min(b * 0.9);
        let p: Vec<[f32; 2]> = if k > 1e-6 {
            vec![
                [a, b - k],
                [a - k, b],
                [-a + k, b],
                [-a, b - k],
                [-a, -b + k],
                [-a + k, -b],
                [a - k, -b],
                [a, -b + k],
            ]
        } else {
            vec![[a, b], [-a, b], [-a, -b], [a, -b]]
        };
        p.into_iter()
            .map(|[x, z]| Vec3::new(x + o.x, y, z + o.z))
            .collect()
    };
    let mut prof = Vec::new();
    if cb > 0.0 {
        prof.push([y0, cb]);
    }
    prof.push([y0 + cb, 0.0]);
    prof.push([y0 + h - ct, 0.0]);
    if ct > 0.0 {
        prof.push([y0 + h, ct]);
    }
    let rings: Vec<Vec<Vec3>> = prof.iter().map(|&[y, i]| ring(y, i)).collect();
    for i in 0..rings.len() - 1 {
        let (a, b) = (&rings[i], &rings[i + 1]);
        let n = a.len();
        for k in 0..n {
            let (a0, a1, b0, b1) = (a[k], a[(k + 1) % n], b[k], b[(k + 1) % n]);
            let want = Vec3::new((a0.x + a1.x) / 2.0 - o.x, 0.0, (a0.z + a1.z) / 2.0 - o.z);
            g.face(&[a0, a1, b1, b0], want, colour);
        }
    }
    g.face(&rings[0], Vec3::NEG_Y, colour);
    g.face(&rings[rings.len() - 1], Vec3::Y, colour);
    g
}

/// A six-sided disc of radius `r` facing +z, at `z` (the mockup's
/// `CircleGeometry(r, 6)`: six triangles round its middle).
pub fn disc(r: f32, colour: u32) -> Part {
    let mut g = Part::default();
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::PI / 3.0;
        let b = (k + 1) as f32 * std::f32::consts::PI / 3.0;
        g.face(
            &[
                Vec3::ZERO,
                Vec3::new(r * a.cos(), r * a.sin(), 0.0),
                Vec3::new(r * b.cos(), r * b.sin(), 0.0),
            ],
            Vec3::Z,
            colour,
        );
    }
    g
}

/// An eye's white with its rim, one six-sided piece of two colours facing
/// +z: [`WHITE`] out to `WR - EYE_RIM_IN`, then [`EYE_RIM`] out to
/// [`EYE_OUTER`], the band six quads sharing the white's corners.
pub fn eye_white() -> Part {
    let mut g = disc(WR - EYE_RIM_IN, WHITE);
    let corner = |r: f32, k: usize| {
        let a = k as f32 * std::f32::consts::PI / 3.0;
        Vec3::new(r * a.cos(), r * a.sin(), 0.0)
    };
    for k in 0..6 {
        g.face(
            &[
                corner(WR - EYE_RIM_IN, k),
                corner(EYE_OUTER, k),
                corner(EYE_OUTER, k + 1),
                corner(WR - EYE_RIM_IN, k + 1),
            ],
            Vec3::Z,
            EYE_RIM,
        );
    }
    g
}

/// A quad `w` by `h` facing +z, from `y0` to `y0 + h`, centred across.
pub fn quad(w: f32, h: f32, y0: f32, colour: u32) -> Part {
    let mut g = Part::default();
    let (x0, x1) = (-w / 2.0, w / 2.0);
    g.face(
        &[
            Vec3::new(x0, y0, 0.0),
            Vec3::new(x1, y0, 0.0),
            Vec3::new(x1, y0 + h, 0.0),
            Vec3::new(x0, y0 + h, 0.0),
        ],
        Vec3::Z,
        colour,
    );
    g
}

fn prof_at(prof: &[[f32; 2]], t: f32) -> f32 {
    for i in 0..prof.len() - 1 {
        let ([a, ra], [b, rb]) = (prof[i], prof[i + 1]);
        if t <= b {
            return ra + (rb - ra) * (t - a) / (b - a);
        }
    }
    prof[prof.len() - 1][1]
}

fn cut_prof(prof: &[[f32; 2]], t0: f32, t1: f32, h: f32, w: f32) -> Vec<[f32; 2]> {
    let mut out = vec![[t0, prof_at(prof, t0)]];
    out.extend(prof.iter().filter(|p| p[0] > t0 && p[0] < t1).copied());
    out.push([t1, prof_at(prof, t1)]);
    out.into_iter().map(|[t, r]| [t * h, r * w]).collect()
}

/// A person's body as pivots and the parts on them (the mockup's groups):
/// the body pivot over the root at `leg_len`, the legs and arms on it, the
/// head on it (scaled by `head_scale`), and the face's places on the head.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub leg_len: f32,
    pub torso_h: f32,
    pub body: Part,
    pub legs: [Part; 2],
    /// Each leg's and arm's pivot in the body's space; left first.
    pub leg_at: [Vec3; 2],
    pub arms: [Part; 2],
    pub arm_at: [Vec3; 2],
    /// Shoulder to wrist, m.
    pub arm_len: f32,
    /// The head's pivot in the body's space, and its scale.
    pub head_at: Vec3,
    pub head_scale: f32,
    pub head: Part,
    /// The face's colours of this person: the lids' skin, the brows' and
    /// the blush at each of [`super::look::BLUSH_LEVELS`].
    pub skin: u32,
    pub brow: u32,
    pub blush: [u32; 3],
}

impl Figure {
    pub fn of(look: &Look) -> Self {
        let (b, hs) = (look.build, look.head);
        let woman = look.body == Body::Woman;
        let prof_v = if woman {
            woman_profile(b)
        } else {
            b.profile().to_vec()
        };
        let prof = prof_v.as_slice();
        let head_h = HH * hs;
        let rest = look.height_m - head_h + 0.03;
        let leg_len = rest * (b.legs() + if woman { WOMAN_LEGS } else { 0.0 });
        let torso_h = rest - leg_len;
        let w = b.width() * if woman { WOMAN_WIDTH } else { 1.0 };
        let dress = look.wear == Wear::Dress;
        // A dress is the shirt's colour from the collar to the hem, the
        // torso's trouser band too (design 9).
        let band = if dress { look.shirt } else { look.trousers };
        let skin_s = shade(look.skin, 0.84);
        let shirt_s = shade(look.shirt, 0.74);
        let pants_s = if dress {
            shirt_s
        } else {
            shade(look.trousers, 0.72)
        };
        let lo = LatheOpts::default();
        let mut body = lathe(&cut_prof(prof, 0.0, 0.22, torso_h, w), lo, band);
        body.extend(lathe(
            &cut_prof(prof, 0.22, 1.0, torso_h, w),
            lo,
            look.shirt,
        ));
        body.extend(lathe(
            &cut_prof(prof, 0.19, 0.26, torso_h, w * 1.045),
            LatheOpts {
                open0: true,
                open1: true,
                ..lo
            },
            pants_s,
        ));
        body.extend(lathe(
            &cut_prof(prof, 0.9, 1.0, torso_h, w * 1.06),
            LatheOpts { open0: true, ..lo },
            shirt_s,
        ));
        if look.wear != Wear::Trousers {
            let hip_r = prof_at(prof, 0.14) * w * 1.03;
            let hem = -leg_len * if dress { DRESS_HEM } else { SKIRT_HEM };
            body.extend(skirt(
                prof_at(prof, 0.3) * w * 0.98,
                torso_h * 0.3,
                (hip_r * 1.32).max(0.22),
                hem,
                band,
            ));
        }
        let leg_colour = if look.wear == Wear::Trousers {
            look.trousers
        } else {
            STOCKING
        };
        let leg = || {
            let mut p = lathe(&[[-(leg_len - 0.05), 0.068], [0.0, 0.068]], lo, leg_colour);
            p.extend(lathe(
                &[[-leg_len - 0.03, 0.085], [-leg_len + 0.06, 0.085]],
                LatheOpts {
                    sz: 1.3,
                    cz: 0.03,
                    ..lo
                },
                look.shoe,
            ));
            p
        };
        let sh_y = torso_h * 0.84;
        let sh_x = prof_at(prof, 0.84) * w + 0.035;
        let arm_l = (torso_h * 0.56).max(0.24);
        let arm = || {
            let mut p = lathe(
                &[[-arm_l + 0.03, 0.05], [-0.02, 0.055], [0.03, 0.045]],
                lo,
                look.shirt,
            );
            p.extend(lathe(
                &[[-arm_l, 0.057], [-arm_l + 0.05, 0.057]],
                lo,
                shirt_s,
            ));
            p.extend(lathe(
                &[
                    [-arm_l - 0.1, 0.0],
                    [-arm_l - 0.075, 0.056],
                    [-arm_l - 0.02, 0.056],
                    [-arm_l + 0.005, 0.03],
                ],
                lo,
                look.skin,
            ));
            p
        };
        let mut head = block(HW, HH, HD, HC, 0.0, BlockOpts::default(), look.skin);
        if look.ears && !look.hair.covers_ears() {
            for s in [-1.0, 1.0] {
                head.extend(ear(s, look.skin, skin_s));
            }
        }
        match look.nose {
            Nose::Button => head.extend(lathe(
                &[[0.14, 0.0], [0.152, 0.032], [0.188, 0.032], [0.2, 0.0]],
                LatheOpts {
                    cz: HA + 0.012,
                    ..lo
                },
                skin_s,
            )),
            Nose::Long => head.extend(lathe(
                &[[0.138, 0.0], [0.152, 0.028], [0.192, 0.028], [0.206, 0.0]],
                LatheOpts {
                    sz: 2.6,
                    cz: HA + 0.046,
                    ..lo
                },
                skin_s,
            )),
            Nose::None => {}
        }
        let hair = look.hair_colour;
        let hair_s = shade(hair, 0.78);
        let at = |x: f32, z: f32| BlockOpts {
            x,
            z,
            ..default_block()
        };
        let back = || {
            block(
                HW + 0.03,
                0.4,
                0.07,
                0.02,
                0.12,
                at(0.0, -HD / 2.0 - 0.012),
                hair,
            )
        };
        let crop = |head: &mut Part| {
            head.extend(block(
                HW + 0.03,
                HH + 0.04 - HAIR_Y,
                HD + 0.03,
                0.04,
                HAIR_Y,
                BlockOpts {
                    c_bot: Some(0.0),
                    ..default_block()
                },
                hair,
            ));
            head.extend(back());
            for s in [-1.0, 1.0] {
                head.extend(block(
                    0.025,
                    0.16,
                    0.2,
                    0.0,
                    0.34,
                    at(s * (HW / 2.0 + 0.01), -0.08),
                    hair,
                ));
            }
        };
        match look.hair {
            Hair::Crop => crop(&mut head),
            Hair::Bun => {
                crop(&mut head);
                head.extend(block(
                    0.18,
                    0.13,
                    0.16,
                    0.035,
                    HH + 0.02,
                    at(0.0, -0.07),
                    hair_s,
                ));
            }
            Hair::Braid => {
                crop(&mut head);
                for i in 0..3 {
                    head.extend(block(
                        0.085,
                        0.1,
                        0.075,
                        0.02,
                        0.1 - i as f32 * 0.1,
                        at(0.0, -HD / 2.0 - 0.04 - i as f32 * 0.008),
                        if i % 2 == 1 { hair_s } else { hair },
                    ));
                }
            }
            Hair::Bald => {
                for s in [-1.0, 1.0] {
                    head.extend(block(
                        0.03,
                        0.12,
                        0.17,
                        0.01,
                        0.35,
                        at(s * (HW / 2.0 + 0.01), -0.1),
                        hair,
                    ));
                }
            }
            Hair::Hat => {
                let (hc, hcs) = (look.hat, shade(look.hat, 0.74));
                let flat = BlockOpts {
                    c_top: Some(0.0),
                    c_bot: Some(0.0),
                    ..default_block()
                };
                head.extend(block(
                    HW + 0.24,
                    0.03,
                    HD + 0.24,
                    0.08,
                    HAIR_Y + 0.03,
                    flat,
                    hcs,
                ));
                head.extend(block(
                    HW + 0.05,
                    0.045,
                    HD + 0.05,
                    0.05,
                    HAIR_Y + 0.06,
                    flat,
                    hcs,
                ));
                head.extend(block(
                    HW + 0.03,
                    0.2,
                    HD + 0.03,
                    0.05,
                    HAIR_Y + 0.06,
                    BlockOpts {
                        c_bot: Some(0.0),
                        ..default_block()
                    },
                    hc,
                ));
                head.extend(back());
            }
            style => head.extend(hair_shell(style, hair, look.skin)),
        }
        head.extend(beard_shell(look.beard, hair, look.skin));
        Figure {
            leg_len,
            torso_h,
            body,
            legs: [leg(), leg()],
            leg_at: [-1.0f32, 1.0].map(|s| Vec3::new(s * 0.085 * w, 0.03, 0.0)),
            arms: [arm(), arm()],
            arm_at: [-1.0f32, 1.0].map(|s| Vec3::new(s * sh_x, sh_y, 0.0)),
            arm_len: arm_l,
            head_at: Vec3::new(0.0, torso_h - 0.035, 0.0),
            head_scale: hs,
            head,
            skin: look.skin,
            brow: shade(hair, 0.62),
            blush: super::look::BLUSH_LEVELS.map(|b| super::look::blush(look.skin, b)),
        }
    }

    /// A guard's spear (the towns mockup's 2.3 m shaft) through the right
    /// hand, its foot just off the ground.
    pub fn with_spear(&mut self) {
        let hand = -self.arm_len - 0.05;
        self.arms[1].extend(lathe(
            &[[hand - 0.5, 0.024], [hand + 1.8, 0.024]],
            LatheOpts::default(),
            SPEAR,
        ));
    }

    /// Feet to the top of the head at rest, m.
    pub fn height_m(&self) -> f32 {
        self.leg_len + self.head_at.y + HH * self.head_scale
    }

    /// Triangles in the body, limbs and head (the face's pieces apart).
    pub fn triangles(&self) -> usize {
        self.body.triangles()
            + self.legs.iter().map(Part::triangles).sum::<usize>()
            + self.arms.iter().map(Part::triangles).sum::<usize>()
            + self.head.triangles()
    }

    /// Every colour its parts wear.
    pub fn colours(&self) -> Vec<u32> {
        let mut out: Vec<u32> = std::iter::once(&self.body)
            .chain(&self.legs)
            .chain(&self.arms)
            .chain(std::iter::once(&self.head))
            .flat_map(|p| p.colours.iter().copied())
            .chain([self.skin, self.brow])
            .chain(self.blush)
            .chain(FACE_COLOURS)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// A beard is one shell laid over the head's front and its two front
/// bevels, never boxes (decision 36a, the mockup's `beardShell`). The grid's
/// column edges either side of the middle: 0.215 m is the bevel's start and
/// the last its end at the side, the bevel unrolled so a column past 0.215
/// wraps round the front corner.
pub const BEARD_U: [f32; 9] = [
    0.0,
    0.035,
    0.07,
    0.108,
    0.14,
    0.175,
    0.215,
    0.24,
    0.215 + 0.035 * std::f32::consts::SQRT_2,
];
/// The grid's row edges, bottom to top: 0 is the head's bottom, 0.035 the
/// bottom bevel's top, 0.058 and 0.148 the mouth's lowest and highest pixel.
pub const BEARD_Y: [f32; 13] = [
    -0.11, -0.075, -0.04, 0.0, 0.035, 0.058, 0.103, 0.148, 0.163, 0.178, 0.208, 0.238, 0.268,
];
/// Each style's stencil, top row first and middle column first, mirrored
/// about the middle: `#` beard, `+` stubble lying flush.
pub const GOATEE: [&str; 12] = [
    "........", "........", "........", "+##.....", "+####...", "...##...", "...#....", "+###+...",
    "###+....", "##......", "#.......", "........",
];
pub const FULL_FRONT: [&str; 12] = [
    "......+#", "......##", "......##", "+###.###", "+#######", "...#####", "...#####", "+#######",
    "#######+", "#####...", "###.....", "#.......",
];
/// How far the shell's back sinks into the head; its thickness where it
/// meets the face, and the stubble's; and how far the stubble's colour is
/// from the hair's to the skin's.
pub const BEARD_SINK: f32 = 0.005;
pub const BEARD_EDGE: f32 = 0.004;
pub const BEARD_STUBBLE: f32 = 0.0015;
pub const BEARD_STUBBLE_MIX: f32 = 0.45;
/// The mouth's opening, as low, high and half wide as any mouth cell draws
/// (with the thinking face's shift): a beard keeps out of it.
pub const MOUTH_CLEAR: [f32; 3] = [0.058, 0.148, 0.105];

/// A beard's stencil, or none.
pub fn beard_stencil(b: Beard) -> Option<&'static [&'static str; 12]> {
    match b {
        Beard::None => None,
        Beard::Goatee => Some(&GOATEE),
        Beard::FullFront => Some(&FULL_FRONT),
    }
}

/// The stubble's colour for this hair on this skin.
pub fn stubble(hair: u32, skin: u32) -> u32 {
    super::look::mix(hair, skin, BEARD_STUBBLE_MIX)
}

/// The full thickness at a height: chin, beside the mouth, moustache, cheeks.
fn beard_core(y: f32) -> f32 {
    if y < 0.058 {
        0.034
    } else if y < 0.148 {
        0.026
    } else if y < 0.178 {
        0.03
    } else {
        0.018
    }
}

/// The grid's cells as `(x0, x1, y0, y1, stubble)` on the unrolled front,
/// for the tests.
pub fn beard_cells(b: Beard) -> Vec<(f32, f32, f32, f32, bool)> {
    let g = BeardGrid::of(b);
    let mut out = Vec::new();
    if let Some(g) = g {
        for c in 0..BeardGrid::NC {
            for r in 0..BeardGrid::NR {
                if g.filled(c as i32, r as i32) {
                    out.push((
                        g.u[c],
                        g.u[c + 1],
                        BEARD_Y[r],
                        BEARD_Y[r + 1],
                        !g.beard(c as i32, r as i32),
                    ));
                }
            }
        }
    }
    out
}

struct BeardGrid {
    m: &'static [&'static str; 12],
    u: [f32; 17],
}

impl BeardGrid {
    const NC: usize = 16;
    const NR: usize = 12;

    fn of(b: Beard) -> Option<Self> {
        let m = beard_stencil(b)?;
        let u = std::array::from_fn(|i| {
            if i >= 8 {
                BEARD_U[i - 8]
            } else {
                -BEARD_U[8 - i]
            }
        });
        Some(Self { m, u })
    }

    fn cell(&self, c: i32, r: i32) -> u8 {
        if c < 0 || c >= Self::NC as i32 || r < 0 || r >= Self::NR as i32 {
            return b'.';
        }
        let hc = if c >= 8 { c - 8 } else { 7 - c } as usize;
        self.m[Self::NR - 1 - r as usize].as_bytes()[hc]
    }

    fn beard(&self, c: i32, r: i32) -> bool {
        self.cell(c, r) == b'#'
    }

    fn filled(&self, c: i32, r: i32) -> bool {
        self.cell(c, r) != b'.'
    }

    /// How many of a grid point's four cells are beard.
    fn around(&self, i: i32, j: i32) -> usize {
        [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)]
            .iter()
            .filter(|&&(c, r)| self.beard(c, r))
            .count()
    }
}

/// The head's surface at `u` across the unrolled front, the head drawn
/// `inset` in from its sides (its bottom bevel): its x and z, and its normal.
fn beard_base(u: f32, inset: f32) -> (f32, f32, Vec3) {
    let s2 = std::f32::consts::FRAC_1_SQRT_2;
    let fh = HW / 2.0 - HC;
    let (a, s) = (u.abs(), if u < 0.0 { -1.0 } else { 1.0 });
    let f = fh - inset;
    if a <= fh {
        let n = if (a - fh).abs() < 1e-6 {
            Vec3::new(s * s2, 0.0, 1.0 + s2).normalize()
        } else {
            Vec3::Z
        };
        (u * f / fh, HA - inset, n)
    } else {
        let q = (a - fh) * s2;
        (s * (f + q), HA - inset - q, Vec3::new(s * s2, 0.0, s2))
    }
}

/// A beard's shell in the head's space: a front sheet, a wall round every
/// edge that meets no cell, and an underside where it hangs below the chin,
/// each cell two triangles on an alternating diagonal; beard cells in the
/// hair's colour, stubble in [`stubble`]'s.
pub fn beard_shell(b: Beard, hair: u32, skin: u32) -> Part {
    let mut p = Part::default();
    let Some(g) = BeardGrid::of(b) else {
        return p;
    };
    let (nc, nr) = (BeardGrid::NC as i32, BeardGrid::NR as i32);
    let mut edge = Vec::new();
    for i in 0..=nc {
        for j in 0..=nr {
            let k = g.around(i, j);
            if k > 0 && k < 4 {
                edge.push((g.u[i as usize], BEARD_Y[j as usize]));
            }
        }
    }
    let mut front = vec![[Vec3::ZERO; 13]; 17];
    let mut back = vec![[Vec3::ZERO; 13]; 17];
    for i in 0..=nc {
        for j in 0..=nr {
            let (u, y) = (g.u[i as usize], BEARD_Y[j as usize]);
            let (k, core) = (g.around(i, j), beard_core(y));
            let t = if k == 0 {
                BEARD_STUBBLE
            } else if k < 4 {
                BEARD_EDGE + (core - BEARD_EDGE) * (k as f32 - 1.0) / 3.0 * 0.65
            } else {
                let d = edge
                    .iter()
                    .map(|&(eu, ey)| (eu - u).hypot(ey - y))
                    .fold(1.0f32, f32::min);
                core * (0.7 + 0.3 * (d / 0.06).min(1.0))
            };
            let (x, z, n) = beard_base(u, 0.0);
            let mut fr = Vec3::new(x + n.x * t, y, z + n.z * t);
            if y < 0.0 {
                fr.z += y * 0.15;
            }
            let inset = if y >= HC {
                0.0
            } else if y >= 0.0 {
                HC - y
            } else {
                HC
            };
            let (x, z, n) = beard_base(u, inset);
            let mut bk = Vec3::new(x - n.x * BEARD_SINK, y, z - n.z * BEARD_SINK);
            if y < 0.0 {
                bk.z = (HA - HC - BEARD_SINK - y * 0.5).min(fr.z - BEARD_EDGE);
            }
            front[i as usize][j as usize] = fr;
            back[i as usize][j as usize] = bk;
        }
    }
    let stub = stubble(hair, skin);
    for c in 0..nc {
        for r in 0..nr {
            if !g.filled(c, r) {
                continue;
            }
            let colour = if g.beard(c, r) { hair } else { stub };
            let (cu, ru) = (c as usize, r as usize);
            let f = |i: usize, j: usize| front[i][j];
            let bk = |i: usize, j: usize| back[i][j];
            let (a, b2, cc, d) = (f(cu, ru), f(cu + 1, ru), f(cu + 1, ru + 1), f(cu, ru + 1));
            let out = (a + b2 + cc + d) / 4.0;
            if (c + r) % 2 == 1 {
                p.face(&[a, b2, cc], Vec3::Z, colour);
                p.face(&[a, cc, d], Vec3::Z, colour);
            } else {
                p.face(&[a, b2, d], Vec3::Z, colour);
                p.face(&[b2, cc, d], Vec3::Z, colour);
            }
            if BEARD_Y[ru] < 0.0 {
                p.face(
                    &[
                        bk(cu, ru),
                        bk(cu + 1, ru),
                        bk(cu + 1, ru + 1),
                        bk(cu, ru + 1),
                    ],
                    Vec3::new(0.0, -0.7, -1.0),
                    colour,
                );
            }
            for (dc, dr, i0, j0, i1, j1) in [
                (0, -1, cu, ru, cu + 1, ru),
                (1, 0, cu + 1, ru, cu + 1, ru + 1),
                (0, 1, cu + 1, ru + 1, cu, ru + 1),
                (-1, 0, cu, ru + 1, cu, ru),
            ] {
                if g.filled(c + dc, r + dr) {
                    continue;
                }
                let (fa, fb) = (f(i0, j0), f(i1, j1));
                p.face(
                    &[fa, fb, bk(i1, j1), bk(i0, j0)],
                    (fa + fb) / 2.0 - out,
                    colour,
                );
            }
        }
    }
    p.smooth_from(0, SMOOTH_CREASE);
    p
}

/// Soft shading's crease (decisions 36a and 38): faces meeting within 60
/// degrees share their normals; sharper turns stay crisp.
pub const SMOOTH_CREASE: f32 = 0.5;
/// An ear's middle on the head's side face, (z, y) m in the head's space.
pub const EAR_AT: [f32; 2] = [-0.005, 0.26];
/// An ear's outline about its middle, (z, y) m: wide at the top, narrowing
/// to a lobe, front (+z) first after the top, round the loop.
pub const EAR_OUTLINE: [[f32; 2]; 8] = [
    [0.0, 0.078],
    [0.04, 0.058],
    [0.05, 0.01],
    [0.03, -0.045],
    [0.006, -0.075],
    [-0.03, -0.06],
    [-0.05, -0.005],
    [-0.042, 0.05],
];
/// The ear's rings, root to rim: the outline's scale and how far out of the
/// side face, m (the root sinks into the head).
pub const EAR_RINGS: [[f32; 2]; 3] = [[1.3, -0.002], [1.0, 0.014], [0.86, 0.042]];
/// How far the rim leans back at its top, m.
pub const EAR_LEAN: f32 = 0.01;
/// The cup's middle: how far out of the side face, and how far back, m.
pub const EAR_CUP: [f32; 2] = [0.026, -0.004];

/// An ear on the head's side `s` (-1 left, +1 right): one tapered, cupped
/// form grown from the side face (decision 38, the mockup's `earGeo`), its
/// outside in the skin, its cup in `inner`, soft shaded.
pub fn ear(s: f32, skin: u32, inner: u32) -> Part {
    let mut p = Part::default();
    let x0 = HW / 2.0;
    let ring = |k: usize| -> [Vec3; 8] {
        let [sc, out] = EAR_RINGS[k];
        std::array::from_fn(|i| {
            let [dz, dy] = EAR_OUTLINE[i];
            let lean = if k == 2 { -EAR_LEAN * dy / 0.078 } else { 0.0 };
            Vec3::new(
                s * (x0 + out),
                EAR_AT[1] + dy * sc,
                EAR_AT[0] + dz * sc + lean,
            )
        })
    };
    let rings = [ring(0), ring(1), ring(2)];
    let axis = |x: f32| Vec3::new(x, EAR_AT[1], EAR_AT[0]);
    for k in 0..2 {
        for i in 0..8 {
            let (a, b) = (rings[k][i], rings[k][(i + 1) % 8]);
            let (c, d) = (rings[k + 1][(i + 1) % 8], rings[k + 1][i]);
            let radial = (a + b) / 2.0 - axis(a.x);
            p.face(
                &[a, b, c, d],
                radial + Vec3::X * s * 0.5 * radial.length(),
                skin,
            );
        }
    }
    let cup = Vec3::new(s * (x0 + EAR_CUP[0]), EAR_AT[1], EAR_AT[0] + EAR_CUP[1]);
    for i in 0..8 {
        p.face(
            &[rings[2][i], rings[2][(i + 1) % 8], cup],
            Vec3::X * s,
            inner,
        );
    }
    p.smooth_from(0, SMOOTH_CREASE);
    p
}

/// The lash line's height scale and the brow's width and height scale for
/// this look (design 9): a woman's lash heavier, her brow finer.
pub fn lash_brow(look: &Look) -> (f32, [f32; 2]) {
    match look.body {
        Body::Woman => (WOMAN_LASH, WOMAN_BROW),
        Body::Man => (1.0, [1.0, 1.0]),
    }
}

fn default_block() -> BlockOpts {
    BlockOpts::default()
}

/// The triangles the face's pieces add while every one is shown (the
/// mockup's count: whites, pupils, catch-lights and blush six each a side,
/// lids, lash lines and brows two each, the mouth two), and each white's
/// rim twelve (design "Eyes with a rim").
pub const FACE_TRIANGLES: usize = 2 * (6 + 12 + 6 + 6 + 6 + 2 + 2 + 2) + 2;
