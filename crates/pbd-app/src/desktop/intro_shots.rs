//! The intro cutscene's opening shots before the voyage (`intro-cutscene`
//! design 3, 6, 7 and 13; design 23k): Asleep, The beam and Aboard, as M41
//! plays them (`SHOTS` in `docs/mockups/intro-cutscene.html`). Pure
//! functions of the cutscene's time, in the camp's own frame (metres, y up
//! from the sleeper's feet), carried into the planet's frame in f64.

use bevy::math::{DQuat, DVec3};
use pbd_core::intro::looking;

/// The shots' lengths, s (M41's).
pub const ASLEEP_S: f64 = 8.0;
pub const BEAM_S: f64 = 11.0;
pub const ABOARD_S: f64 = 14.0;
/// When the beam and the cabin begin, and the voyage.
pub const BEAM_AT: f64 = ASLEEP_S;
pub const ABOARD_AT: f64 = ASLEEP_S + BEAM_S;
pub const VOYAGE_AT: f64 = ASLEEP_S + BEAM_S + ABOARD_S;

/// Where the saucer hovers over the camp, camp frame: 13 m over the walker
/// (its centre is 0.9 m over its feet), where the voyage takes it from.
pub const HOVER: DVec3 = DVec3::new(0.0, 13.9, 0.0);

/// The cabin's floor, camp frame: in the saucer, a little under its middle.
pub const CABIN: DVec3 = DVec3::new(0.0, 13.3, 0.0);

/// The aliens in the cabin, cabin frame: Zib (0) left, Quo (1) right, a
/// little turned toward the player at the well (M41's).
pub const ALIENS: [(DVec3, f64); 2] = [
    (DVec3::new(-0.85, 0.0, -1.2), 0.29),
    (DVec3::new(0.85, 0.0, -1.2), -0.29),
];

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The camp's frame: the sleeper's feet and its axes on the planet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camp {
    /// The walker's feet, planet frame, m.
    pub origin: DVec3,
    pub x: DVec3,
    pub up: DVec3,
    pub z: DVec3,
    /// Where the sleeper lies: the head's point (planet frame) and the way
    /// the body lies from it.
    pub pillow: DVec3,
    pub lying: DVec3,
    /// Where the beam's wide shot stands, camp frame: M41's 17 m off, on the
    /// side where the ground is lowest and a little over it.
    pub third: DVec3,
}

impl Camp {
    /// The camp round the walker's feet, its x along `toward` laid flat.
    pub fn new(feet: DVec3, toward: DVec3, pillow: DVec3, lying: DVec3) -> Self {
        let up = feet.normalize();
        let mut x = toward - up * toward.dot(up);
        if x.length_squared() < 1e-9 {
            x = up.any_orthonormal_vector();
        }
        let x = x.normalize();
        let z = x.cross(up);
        Self {
            origin: feet,
            x,
            up,
            z,
            pillow,
            lying: (lying - up * lying.dot(up)).normalize_or(x),
            third: DVec3::new(12.0, 2.0, 12.3),
        }
    }

    /// The camp with the beam's wide shot chosen by `ground`: a planet
    /// point's ground height in the camp's frame (m over its origin).
    pub fn with_third(mut self, ground: impl Fn(DVec3) -> f64) -> Self {
        let mut best = (f64::INFINITY, self.third);
        for k in 0..12 {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0 + 0.8;
            let local = DVec3::new(a.cos() * 17.0, 0.0, a.sin() * 17.0);
            // the ground under the shot and halfway back to the beam
            let high = ground(self.at(local)).max(ground(self.at(local * 0.5)));
            if high < best.0 {
                best = (high, local + DVec3::Y * (high.max(0.0) + 2.5));
            }
        }
        self.third = best.1;
        self
    }

    /// A camp-frame point in the planet's frame.
    pub fn at(&self, p: DVec3) -> DVec3 {
        self.origin + self.x * p.x + self.up * p.y + self.z * p.z
    }

    /// A camp-frame direction in the planet's frame.
    pub fn dir(&self, d: DVec3) -> DVec3 {
        self.x * d.x + self.up * d.y + self.z * d.z
    }

    /// The camp's own turn: its x, up and z as a rotation.
    pub fn turn(&self) -> DQuat {
        DQuat::from_mat3(&bevy::math::DMat3::from_cols(self.x, self.up, self.z)).normalize()
    }

    /// The sleeper's body's middle, a little over the bedroll.
    fn body(&self) -> DVec3 {
        self.pillow + self.lying * 0.8 + self.up * 0.25
    }
}

/// Where the sleeper is in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sleeper {
    /// Lying on the bedroll.
    Lying,
    /// Lifted up the beam: where they are driven (planet frame: the
    /// pillow's point while lying, the feet once upright), the way they
    /// face, and how far they still lie (1 lying, 0 upright; design 44).
    Lifted {
        feet: DVec3,
        forward: DVec3,
        lie: f64,
    },
    /// Not drawn: in first person, or aboard.
    Gone,
}

/// One frame of the opening: the camera, the saucer and what is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub eye: DVec3,
    pub look: DQuat,
    /// The saucer's place and turn, when it is shown.
    pub saucer: Option<(DVec3, DQuat)>,
    /// The beam's strength (0 off) and its length from the belly, m.
    pub beam: (f64, f64),
    pub sleeper: Sleeper,
    /// Whether the cabin (and the aliens) is shown.
    pub cabin: bool,
    /// The white flash over the screen, 0..1.
    pub flash: f64,
}

/// `from` turned about `up` toward `to` by `k` (0..1), the short way.
fn turned(from: DVec3, to: DVec3, up: DVec3, k: f64) -> DVec3 {
    let flat = |v: DVec3| (v - up * v.dot(up)).normalize_or(from);
    let (a, b) = (flat(from), flat(to));
    let angle = a.cross(b).dot(up).atan2(a.dot(b));
    DQuat::from_axis_angle(up, angle * k) * a
}

/// The opening at time `t` (s from the cutscene's start, under
/// [`VOYAGE_AT`]).
pub fn frame(camp: &Camp, t: f64) -> Frame {
    let up = camp.up;
    let hover = camp.at(HOVER);
    if t < BEAM_AT {
        // Asleep: night over the camp, the sleeper on the bedroll; the saucer
        // comes down out of the sky over the last quarter.
        let s = t / ASLEEP_S;
        let ufo = ((s - 0.72) / 0.28).clamp(0.0, 1.0);
        let body = camp.body();
        let eye = body + camp.dir(DVec3::new(2.2, 1.25, 2.4));
        let target = body + up * (0.05 + 3.0 * ufo);
        let high = camp.at(DVec3::new(0.0, mix(70.0, 28.0, ufo), 0.0));
        return Frame {
            eye,
            look: looking(target - eye, up),
            saucer: (ufo > 0.0).then_some((high, camp.turn())),
            beam: (0.0, 0.0),
            sleeper: Sleeper::Lying,
            cabin: false,
            flash: 0.0,
        };
    }
    if t < ABOARD_AT {
        // The beam: the belly light on, the cone to the ground; the sleeper
        // drawn up out of the roll, stood upright and lifted up the beam,
        // turning; then into their eyes, looking up into the lit well.
        let s = (t - BEAM_AT) / BEAM_S;
        let on = ease(s / 0.08);
        // Floated up off the roll still lying, swung upright about the
        // middle, then turned and lifted (design 44: no snap upright).
        let slip = ease((s - 0.08) / 0.22);
        let tip = ease((s - 0.22) / 0.22);
        let turn = ease((s - 0.2) / 0.22);
        let lift = ease((s - 0.34) / 0.58);
        let under = camp.at(DVec3::new(0.0, 0.0, 0.0));
        let start = camp.pillow + camp.lying * 0.8;
        let ground = start.lerp(under, turn);
        let rise = slip * 0.9 + lift * (HOVER.y - 1.0 - 0.9);
        let standing = ground + up * rise;
        let floating = camp.pillow + up * (slip * 0.9);
        let feet = floating.lerp(standing, tip);
        // facing down the roll while they tip (the swing is about their
        // side), then turned to the lift's spin
        let spin = ((s - 0.44) / 0.48).clamp(0.0, 1.0);
        let face = DQuat::from_axis_angle(up, lift * 2.2) * camp.x;
        let forward = turned(camp.lying, face, up, ease(spin));
        let third = camp.at(camp.third);
        let look3 = camp.at(DVec3::new(0.0, 6.2 + lift * 3.0, 0.0));
        let head = feet + up * 1.5;
        let look1 = camp.at(HOVER + DVec3::new(0.15, 2.0, -0.1));
        let k = ease((s - 0.4) / 0.2);
        // Two orientations, each with an up square to its view, turned between
        // by slerp (design 13, no gimbal lock): the world's up for the level
        // shot; back along the level shot's line for the look straight up.
        let qa = looking(look3 - third, up);
        let back = {
            let b = third - look3;
            (b - up * b.dot(up)).normalize_or(camp.z)
        };
        let qb = looking(look1 - head, back);
        return Frame {
            eye: third.lerp(head, k),
            look: qa.slerp(qb, k),
            saucer: Some((hover, camp.turn())),
            beam: (on, HOVER.y - 0.7),
            sleeper: if k < 0.9 {
                if s < 0.08 {
                    Sleeper::Lying
                } else {
                    Sleeper::Lifted {
                        feet,
                        forward,
                        lie: 1.0 - tip,
                    }
                }
            } else {
                Sleeper::Gone
            },
            cabin: false,
            // white as the eye turns up into the well, whole before it can
            // see into the saucer, and held to the cut (design 38)
            flash: ease((s - 0.5) / 0.1),
        };
    }
    // Aboard: first person in the cabin, facing the aliens across it from the
    // first frame; the head settles; the flash fades.
    let s = ((t - ABOARD_AT) / ABOARD_S).clamp(0.0, 1.0);
    let cabin = CABIN;
    let eye = camp.at(cabin + DVec3::new(0.0, 1.5, 1.6));
    let a = mix(0.25, 0.0, ease(s));
    let target = camp.at(cabin + DVec3::new(a.sin() * -1.5, 1.35 + 0.15 * (1.0 - ease(s)), -1.2));
    Frame {
        eye,
        look: looking(target - eye, up),
        saucer: None,
        beam: (0.0, 0.0),
        sleeper: Sleeper::Gone,
        cabin: true,
        flash: (1.0 - s * 5.0).clamp(0.0, 1.0),
    }
}

/// The shots after the voyage, s: the question, the vortex (six eras of
/// `ERA_S` and a second, 17 s as it was with five; design 33), the morning
/// (to the picker).
pub const QUESTION_S: f64 = 16.0;
/// When in the question the dish's 11 s of choreography starts (M41's QD).
pub const DISH_AT: f64 = 5.0;
pub const DISH_S: f64 = 11.0;
pub const ERA_S: f64 = 16.0 / 6.0;
pub const VORTEX_S: f64 = ERA_S * 6.0 + 1.0;
/// The vortex's eras: tools, carts, boats, buildings, cars and trains, rockets.
pub const ERAS: usize = 6;
pub const MORNING_S: f64 = 5.0;

/// Where the vortex is, camp frame: high over the camp, out of everything.
pub const VORTEX: DVec3 = DVec3::new(0.0, 30_000.0, 0.0);

/// The dish in a frame of the question, cabin frame: where it hangs, the
/// way its emitter points, the charge (0..1) and the shot (0..1); and
/// whether the hatch shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dish {
    pub at: DVec3,
    pub aim: DVec3,
    pub charge: f64,
    pub fire: f64,
    pub hatch: f64,
    pub shown: bool,
}

/// After the voyage: what the camera sees `t` s after the voyage ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum After {
    /// In the cabin: the eye, the look, the dish, the white.
    Question {
        look: DQuat,
        eye: DVec3,
        dish: Dish,
        flash: f64,
    },
    /// In the tunnel: the era, how far through it, the time in, the white.
    Vortex {
        eye: DVec3,
        look: DQuat,
        era: usize,
        through: f64,
        t: f64,
        flash: f64,
    },
    /// By the bedroll: the eye, the look, the saucer going, the white.
    Morning {
        eye: DVec3,
        look: DQuat,
        saucer: Option<DVec3>,
        flash: f64,
    },
    Done,
}

/// The shots after the voyage at `t` s past its end (M41's "The
/// question", "The vortex" and "Morning").
pub fn after(camp: &Camp, t: f64) -> After {
    let up = camp.up;
    if t < QUESTION_S {
        let s = ((t - DISH_AT) / DISH_S).clamp(0.0, 1.0);
        let drop = ease((s - 0.28) / 0.22);
        let aim = ease((s - 0.5) / 0.12);
        let charge = ((s - 0.62) / 0.22).clamp(0.0, 1.0);
        let fire = ((s - 0.84) / 0.16).clamp(0.0, 1.0);
        let at = DVec3::new(0.0, mix(6.6, 2.3, drop), -0.55);
        let eye_l = DVec3::new(0.0, 1.5, 1.6);
        let aim_dir = DVec3::NEG_Y.lerp((eye_l - at).normalize(), aim).normalize();
        let look_l = DVec3::new(0.0, 1.4, -1.2).lerp(DVec3::new(0.0, 1.72, -0.9), drop);
        let eye = camp.at(CABIN + eye_l);
        return After::Question {
            eye,
            look: looking(camp.at(CABIN + look_l) - eye, up),
            dish: Dish {
                at,
                aim: aim_dir,
                charge,
                fire,
                hatch: ((s - 0.22) / 0.08).clamp(0.0, 1.0),
                shown: s > 0.22,
            },
            flash: if fire > 0.0 {
                (0.3 + fire * 1.2).min(1.0)
            } else {
                charge * 0.12
            },
        };
    }
    let t = t - QUESTION_S;
    if t < VORTEX_S {
        let era = ((t / ERA_S).floor() as usize).min(ERAS - 1);
        let eye = camp.at(VORTEX + DVec3::new(0.0, 0.0, 10.0));
        return After::Vortex {
            eye,
            look: looking(camp.dir(DVec3::NEG_Z), up),
            era,
            through: (t / ERA_S - era as f64).clamp(0.0, 1.0),
            t,
            flash: (0.9 - t / VORTEX_S * 8.0).max(0.0),
        };
    }
    let t = t - VORTEX_S;
    if t < MORNING_S {
        // M41's morning over ten seconds, its first half: the saucer climbs
        // away over the camp while Quo calls down; then the picker.
        let s = t / 10.0;
        let body = camp.pillow + camp.lying * 0.8;
        let cam = body + camp.dir(DVec3::new(4.4, 1.9, 4.7));
        let toward = (body + up * 0.9 - cam).normalize();
        // it climbs as it goes, steeper than it travels, so from the camera
        // it only ever rises: never into the hills behind the camp (design
        // 38; it flew level into one at 60 m over 170 m)
        let go = ease(s / 0.42);
        let saucer =
            (s < 0.45).then(|| cam + toward * mix(28.0, 120.0, go) + up * mix(9.0, 140.0, go));
        let look_up = 2.0 * (1.0 - ease((s - 0.32) / 0.14));
        return After::Morning {
            eye: cam,
            look: looking(body + up * (0.9 + look_up) - cam, up),
            saucer,
            flash: (1.0 - s * 5.0).max(0.0),
        };
    }
    After::Done
}

/// Where a flyer of the vortex is: era `era`, its `k`-th of `n`, fitted to
/// `size` m, at `t` s into the vortex, tunnel frame (z down the tunnel
/// toward the eye), and its tumble (Euler XYZ, rad); none while it is not
/// in flight (M41's `flying`). It flies broadside on a ring wide enough for
/// its size, turning a quarter turn at most over its flight (design 33).
pub fn flyer(era: usize, k: usize, n: usize, size: f64, t: f64) -> Option<(DVec3, DVec3)> {
    let t0 = era as f64 * ERA_S + k as f64 * (ERA_S * 0.75 / n.max(1) as f64) - 0.8;
    let life = 3.6 / (1.0 + era as f64 * 0.25).sqrt();
    let u = (t - t0) / life;
    if !(0.0..1.0).contains(&u) {
        return None;
    }
    let a = k as f64 * 2.1 + era as f64 * 0.9 + u * 1.2;
    let r = 1.0 + 0.55 * size + (k % 2) as f64 * 0.5;
    // out of the core, lingering where it can be named (10 to 25 m off),
    // then past the eye (at z 10) and out of sight
    let at = DVec3::new(
        a.sin() * r,
        a.cos() * r * 0.7,
        -44.0 + 60.0 * (0.62 * u + 0.38 * u * u * u),
    );
    let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
    let spin = DVec3::new(
        0.15 * (u * 3.0 + k as f64).sin(),
        side * (u - 0.5) * 0.8,
        0.12 * (u * 2.0 + era as f64).sin(),
    );
    Some((at, spin))
}

/// MEASUREMENT (design 57): an eye `deg` degrees round a point of the
/// cabin's console at (x, z), cabin frame (0 degrees is toward +z, the
/// player's side), 2.4 m off and a little over the hood, looking at it:
/// planet frame.
pub fn console_orbit(camp: &Camp, deg: f64, x: f64, z: f64) -> (DVec3, DQuat) {
    let centre = DVec3::new(x, 1.1, z);
    let a = deg.to_radians();
    let eye_l = centre + DVec3::new(a.sin() * 2.4, 0.75, a.cos() * 2.4);
    let eye = camp.at(CABIN + eye_l);
    (eye, looking(camp.at(CABIN + centre) - eye, camp.up))
}

/// Each alien's feet (planet frame) and the way they face, in the cabin.
pub fn aliens(camp: &Camp) -> [(DVec3, DVec3); 2] {
    ALIENS.map(|(p, turn)| {
        let feet = camp.at(CABIN + p);
        let forward = camp.dir(DVec3::new(turn.sin(), 0.0, turn.cos()));
        (feet, forward)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp() -> Camp {
        let feet = DVec3::new(0.3, 0.9, -0.2).normalize() * 4_865.0;
        let up = feet.normalize();
        let x = up.any_orthonormal_vector();
        Camp::new(feet, x, feet + x * 0.5, -x)
    }

    /// The opening never turns the camera more than 8 degrees a frame at 60
    /// fps outside its cuts (design 13), and every value is finite.
    #[test]
    fn the_opening_turns_smoothly_between_its_cuts() {
        let camp = camp();
        let mut last: Option<Frame> = None;
        let mut n = 0;
        while (n as f64) / 60.0 < VOYAGE_AT {
            let t = n as f64 / 60.0;
            let f = frame(&camp, t);
            assert!(f.eye.is_finite() && f.look.is_finite(), "at {t}");
            let cut = [BEAM_AT, ABOARD_AT]
                .iter()
                .any(|c| (t - c).abs() < 1.0 / 59.0);
            if let Some(l) = last
                && !cut
            {
                let turn = l.look.angle_between(f.look).to_degrees();
                assert!(turn < 8.0, "{turn:.2} degrees at {t:.2}");
            }
            last = Some(f);
            n += 1;
        }
    }

    /// The beam takes the sleeper up to the saucer and the cabin is where the
    /// saucer hovers; the voyage starts from the same hover.
    #[test]
    fn the_beam_lifts_the_sleeper_to_the_hover() {
        let camp = camp();
        let f = frame(&camp, ABOARD_AT - 0.05);
        assert_eq!(f.sleeper, Sleeper::Gone);
        let mid = frame(&camp, BEAM_AT + 0.55 * BEAM_S);
        let Sleeper::Lifted { feet, .. } = mid.sleeper else {
            panic!("lifted mid-beam");
        };
        assert!((feet - camp.origin).dot(camp.up) > 4.0);
        let hover = camp.at(HOVER);
        assert!((hover.length() - (camp.origin.length() + 0.9 + 13.0)).abs() < 1e-6);
        assert!(frame(&camp, ABOARD_AT + 1.0).cabin);
    }

    /// The beam takes the sleeper from the roll as they lie, tips them
    /// upright and lifts them, never stepping (design 44: no snap).
    #[test]
    fn the_beam_tips_the_sleeper_up_smoothly() {
        let camp = camp();
        let mut was: Option<(DVec3, DVec3, f64)> = None;
        let mut t = BEAM_AT;
        while t < ABOARD_AT {
            if let Sleeper::Lifted { feet, forward, lie } = frame(&camp, t).sleeper {
                match was {
                    None => {
                        assert!((feet - camp.pillow).length() < 0.02);
                        assert!(forward.dot(camp.lying) > 0.9999);
                        assert!(lie > 0.999);
                    }
                    Some((f, w, l)) => {
                        assert!((feet - f).length() < 0.1, "a step at {t}");
                        assert!(forward.dot(w) > 0.995, "a turn at {t}");
                        assert!(lie <= l && l - lie < 0.02, "the lie at {t}");
                    }
                }
                was = Some((feet, forward, lie));
            }
            t += 1.0 / 60.0;
        }
        assert_eq!(was.map(|w| w.2), Some(0.0));
    }

    /// The saucer leaving in the morning only climbs as seen from the
    /// camera, so it never flies into the land behind the camp (design 38).
    #[test]
    fn the_morning_saucer_only_climbs() {
        let camp = camp();
        let mut last = -1.0;
        let mut t = 0.0;
        while t < 4.5 {
            if let After::Morning {
                eye,
                saucer: Some(at),
                ..
            } = after(&camp, QUESTION_S + VORTEX_S + t)
            {
                let d = (at - eye).normalize();
                let rise = d.dot(camp.up).asin();
                assert!(rise >= last - 1e-9, "dips at {t:.2}");
                assert!(rise > 0.15, "{rise:.2} rad at {t:.2}");
                last = rise;
            }
            t += 1.0 / 60.0;
        }
        assert!(last > 0.0);
    }

    /// The white is whole before the eye has turned up into the well, and
    /// holds to the cut into the cabin (design 38): the saucer's inside is
    /// never seen.
    #[test]
    fn the_white_holds_through_the_well() {
        let camp = camp();
        let mut t = BEAM_AT + 0.6 * BEAM_S;
        while t < ABOARD_AT {
            assert_eq!(frame(&camp, t).flash, 1.0, "at {t:.2}");
            t += 1.0 / 60.0;
        }
        assert_eq!(frame(&camp, ABOARD_AT).flash, 1.0);
        assert!(frame(&camp, BEAM_AT + 0.4 * BEAM_S).flash == 0.0);
    }
}
