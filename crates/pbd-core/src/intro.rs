//! The intro cutscene's voyage through Aubade (`intro-cutscene` design 10, 13
//! and 23d): the one take from the lift-off over the camp, the slow climbing
//! quarter orbit of Tenebris, the fly-bys of Sequoia, Chloe and Frostbite,
//! and out of the system.
//!
//! A port of M41's route and camera rig (`docs/mockups/intro-cutscene.html`,
//! version 24: `PLAN`, `wp`, `legAt`, `shipAt`, `fwdAt`, `envAt`, `camTarget`,
//! the `RIG` and `camAt`), as pure functions of the voyage's own time. Every
//! position is f64 metres in the system frame relative to Tenebris's centre
//! (the frame [`crate::system::System::placed`] answers in), taken at the
//! clock the cutscene starts on: the clock is held while it plays, so the
//! bodies stand still under it. The renderer carries these into the planet's
//! frame with the sky rotation and makes them render-local through the
//! floating origin before any cast to f32.
//!
//! - **The route** is waypoints, each a place and a speed. Between two the
//!   saucer's distance from where it left grows by a factor each second and
//!   its distance to where it is going shrinks by one ("speed by a factor,
//!   not a step"), and near a waypoint the legs before and after are blended,
//!   so there is no corner.
//! - **The camera is a rig.** Rules say where it wants to be (behind and
//!   above the saucer, framing the body below on the orbit and the fly-bys)
//!   and which way is up (the near body's, or the leg's own far from every
//!   body). It chases them at a capped rate, 70 degrees a second round the
//!   saucer and 45 for its roll, worked out once in fixed steps from the
//!   start, so any time samples the same camera: it never cuts and never
//!   flips.

use crate::daylight::Clock;
use crate::system::{HOME, System};
use glam::{DMat3, DQuat, DVec3};

/// Tenebris's radius, m.
pub const HOME_RADIUS_M: f64 = 4_800.0;

/// The star's radius for the route's clearances, m: M41's Aubade. The game
/// draws the star as the sun's disc; nothing is placed inside this.
pub const STAR_RADIUS_M: f64 = 20_000.0;

/// How high over the camp the saucer hovers when the voyage starts, m.
pub const HOVER_M: f64 = 13.0;

/// How far from Tenebris the voyage ends, m: out of the system, before the
/// far stars of a later step.
pub const EXIT_M: f64 = 2.0e7;

/// The rig's steps a second (M41's `RHZ`).
pub const RIG_HZ: f64 = 30.0;

/// The rig's cap on its swing round the saucer, degrees a second.
pub const SWING_DEG_S: f64 = 70.0;

/// The rig's cap on its roll about the view, degrees a second.
pub const ROLL_DEG_S: f64 = 45.0;

/// M41's home planet, m: its orbit's time is the pacing the game's keeps.
const MOCKUP_HOME_RADIUS_M: f64 = 1_200.0;

fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// A direction square to `a`.
fn perp(a: DVec3) -> DVec3 {
    let other = if a.y.abs() < 0.9 { DVec3::Y } else { DVec3::X };
    a.cross(other).normalize()
}

/// Rotate `v` about the unit `axis` by `angle` radians.
fn about(v: DVec3, axis: DVec3, angle: f64) -> DVec3 {
    DQuat::from_axis_angle(axis, angle) * v
}

/// Turn `a` toward `b` by at most `max` radians.
fn turn_toward(a: DVec3, b: DVec3, max: f64) -> DVec3 {
    let angle = a.angle_between(b);
    if angle < 1e-7 {
        return b;
    }
    let mut axis = a.cross(b);
    if axis.length_squared() < 1e-14 {
        axis = perp(a);
    }
    about(a, axis.normalize(), angle.min(max)).normalize()
}

/// The camera's orientation looking along `forward` with `up` (Bevy's: the
/// view down its -Z, up its +Y).
pub fn looking(forward: DVec3, up: DVec3) -> DQuat {
    let back = -forward.normalize();
    let right = up.cross(back).normalize();
    let up = back.cross(right);
    DQuat::from_mat3(&DMat3::from_cols(right, up, back)).normalize()
}

/// A body the route knows: where it stands and how big it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Sphere {
    /// The catalog's id, `home`, or `star`.
    pub id: String,
    pub center: DVec3,
    pub radius: f64,
    /// The star: it gives an up far out, but the saucer never flies over it.
    pub star: bool,
}

/// Where the cutscene starts.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    /// The world's clock when it starts; held while it plays.
    pub clock: Clock,
    /// The camp's up, in the system frame.
    pub camp_up: DVec3,
    /// The ground's radius at the camp, m (the planet's 4,800 m at the sea).
    pub ground_m: f64,
}

/// One waypoint: reached at `t`, at `p`, at speed `v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub t: f64,
    pub p: DVec3,
    pub v: f64,
}

/// One leg between two waypoints, speed by a factor (M41's `LEGS`).
#[derive(Clone, Copy, Debug)]
struct Leg {
    t0: f64,
    t1: f64,
    a: DVec3,
    b: DVec3,
    va: f64,
    vb: f64,
    d: f64,
    dir: DVec3,
    aa: f64,
    ab: f64,
    ga: f64,
    gb: f64,
    /// The leg's own up, square to its line, from the one it leaves with...
    u0: DVec3,
    /// ...turned about the line by this much to the one it arrives with.
    roll: f64,
}

impl Leg {
    fn new(a: Waypoint, b: Waypoint) -> Self {
        let delta = b.p - a.p;
        let d = delta.length();
        let dt = b.t - a.t;
        let (va, vb) = (a.v, b.v);
        // g(x) = ln(1 + x/aA) - ln(1 + (D - x)/aB) runs evenly in time
        let mut g = 50.0 / dt;
        for _ in 0..300 {
            g = ((d * g / va).ln_1p() + (d * g / vb).ln_1p()) / dt;
        }
        let (aa, ab) = (va / g, vb / g);
        Self {
            t0: a.t,
            t1: b.t,
            a: a.p,
            b: b.p,
            va,
            vb,
            d,
            dir: delta / d,
            aa,
            ab,
            ga: (d / aa).ln_1p(),
            gb: (d / ab).ln_1p(),
            u0: DVec3::Y,
            roll: 0.0,
        }
    }

    /// How hard the leg's speeds are to keep (M41 refuses under 1.5): the
    /// distance against what the end speeds alone would cover in its time.
    fn slack(&self) -> f64 {
        self.d * (1.0 / self.va + 1.0 / self.vb) / (self.t1 - self.t0)
    }

    fn at(&self, t: f64) -> DVec3 {
        if t <= self.t0 {
            return self.a + self.dir * self.va * (t - self.t0);
        }
        if t >= self.t1 {
            return self.b + self.dir * self.vb * (t - self.t1);
        }
        let d = self.d;
        let g = -self.gb + (self.ga + self.gb) * (t - self.t0) / (self.t1 - self.t0);
        let gx = |x: f64| (x / self.aa).ln_1p() - ((d - x) / self.ab).ln_1p();
        let (mut lo, mut hi) = (0.0, d / 2.0);
        if g <= gx(d / 2.0) {
            // the first half: the distance from where it left
            for _ in 0..90 {
                let m = (lo + hi) / 2.0;
                if gx(m) < g {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            return self.a + self.dir * ((lo + hi) / 2.0);
        }
        // the second half: the distance still to go, so arriving is exact
        let hy = |y: f64| ((d - y) / self.aa).ln_1p() - (y / self.ab).ln_1p();
        for _ in 0..90 {
            let m = (lo + hi) / 2.0;
            if hy(m) > g {
                lo = m;
            } else {
                hi = m;
            }
        }
        self.b - self.dir * ((lo + hi) / 2.0)
    }
}

/// One step of the rig: the camera's direction from the saucer, its
/// distance, where it looks from the saucer, and its up.
#[derive(Clone, Copy, Debug)]
struct RigKey {
    d: DVec3,
    dist: f64,
    look: DVec3,
    up: DVec3,
}

/// What the route says the camera wants at a time.
struct Target {
    up: DVec3,
    off: DVec3,
    look: DVec3,
}

/// A stop on the route (M41's `PLAN`).
enum Plan {
    /// The rising curve round Tenebris: angles in degrees, heights over the
    /// ground and speeds from start to end.
    Orbit {
        a1: f64,
        r0: f64,
        r1: f64,
        v0: f64,
        v1: f64,
    },
    /// A fly-by of a body: the seconds in to it and past it, and how far
    /// from its centre it passes, in radii.
    Fly {
        body: usize,
        dt_in: f64,
        dt: f64,
        pass: f64,
    },
    /// Out of the system: to `p`, arriving at `v`, in `dt`.
    Exit { p: DVec3, v: f64, dt: f64 },
}

/// The voyage: its route and its camera, worked out once.
pub struct Voyage {
    /// Tenebris first, then the star, then every body of the catalog.
    pub bodies: Vec<Sphere>,
    pub waypoints: Vec<Waypoint>,
    /// Each stop's body id (`home` for the orbit, `exit`) and when it begins.
    pub chapters: Vec<(String, f64)>,
    /// The voyage's length, s.
    pub duration: f64,
    legs: Vec<Leg>,
    orbit: (f64, f64),
    fly: Vec<(f64, f64)>,
    rig: Vec<RigKey>,
}

/// The rising curve round a planet (design 13), every 5 degrees, at speed
/// scale 1: each point, its speed, and the seconds to it from the last.
#[allow(clippy::too_many_arguments)]
fn orbit_points(
    center: DVec3,
    ground: f64,
    up: DVec3,
    heading: DVec3,
    start: DVec3,
    a1: f64,
    r: (f64, f64),
    v: (f64, f64),
) -> Vec<(DVec3, f64, f64)> {
    let n = (a1 / 5.0).round() as usize;
    let (mut prev, mut pv) = (start, v.0);
    let mut out = Vec::with_capacity(n);
    for k in 1..=n {
        let f = k as f64 / n as f64;
        let a = (a1 * f).to_radians();
        let radius = ground + mix(r.0, r.1, ease(f));
        let p = center + up * (a.cos() * radius) + heading * (a.sin() * radius);
        let speed = v.0 + (v.1 - v.0) * f.powf(1.5);
        out.push((p, speed, p.distance(prev) / ((pv + speed) / 2.0)));
        prev = p;
        pv = speed;
    }
    out
}

/// M41's orbit of home, timed: the pacing the game's orbit keeps.
fn mockup_orbit_s(a1: f64, r: (f64, f64), v: (f64, f64)) -> f64 {
    let up = DVec3::Y;
    let center = -up * MOCKUP_HOME_RADIUS_M;
    let heading = DVec3::new(1.0, 0.0, 0.3).normalize();
    let start = DVec3::new(2.0, HOVER_M, 0.7);
    orbit_points(center, MOCKUP_HOME_RADIUS_M, up, heading, start, a1, r, v)
        .iter()
        .map(|x| x.2)
        .sum()
}

impl Voyage {
    /// The voyage from `start` through the shipped catalog's bodies.
    pub fn new(system: &System, start: Start) -> Self {
        let mut bodies = vec![
            Sphere {
                id: HOME.into(),
                center: DVec3::ZERO,
                radius: HOME_RADIUS_M,
                star: false,
            },
            Sphere {
                id: "star".into(),
                center: System::star_from_home(start.clock),
                radius: STAR_RADIUS_M,
                star: true,
            },
        ];
        for placed in system.placed(start.clock) {
            let body = &system.bodies[placed.index];
            bodies.push(Sphere {
                id: body.id.clone(),
                center: placed.position_m,
                radius: body.reach_m(),
                star: false,
            });
        }
        let find = |id: &str| bodies.iter().position(|b| b.id == id).expect("in catalog");
        let (sequoia, chloe, frostbite) = (find("sequoia"), find("chloe"), find("frostbite"));
        // Out along the star's line through Frostbite, a little out of the ecliptic.
        let star = bodies[1].center;
        let out_dir =
            ((bodies[frostbite].center - star).normalize() + ecliptic_normal() * 0.3).normalize();
        let plan = [
            Plan::Orbit {
                a1: 75.0,
                r0: HOVER_M,
                r1: 2_100.0,
                v0: 16.0,
                v1: 620.0,
            },
            Plan::Fly {
                body: sequoia,
                dt_in: 12.0,
                dt: 6.0,
                pass: 1.45,
            },
            Plan::Fly {
                body: chloe,
                dt_in: 6.0,
                dt: 5.0,
                pass: 1.45,
            },
            Plan::Fly {
                body: frostbite,
                dt_in: 5.0,
                dt: 4.0,
                pass: 1.5,
            },
            Plan::Exit {
                p: out_dir * EXIT_M,
                v: 3.0e6,
                dt: 10.0,
            },
        ];
        let up = start.camp_up.normalize();
        let hover = up * (start.ground_m + HOVER_M);
        let mut waypoints = vec![Waypoint {
            t: 0.0,
            p: hover,
            v: 1.0,
        }];
        let mut chapters = vec![(HOME.to_string(), 0.0)];
        let mut orbit = (0.0, 0.0);
        let mut fly = Vec::new();
        let mut tt = 0.0;
        let anchor = |item: &Plan| match item {
            Plan::Orbit { .. } => DVec3::ZERO,
            Plan::Fly { body, .. } => bodies[*body].center,
            Plan::Exit { p, .. } => *p,
        };
        for (i, item) in plan.iter().enumerate() {
            let last = waypoints.last().expect("one").p;
            match *item {
                Plan::Orbit { a1, r0, r1, v0, v1 } => {
                    // a level heading toward the first fly-by, so the climb leads into it
                    let toward = anchor(&plan[i + 1]) - hover;
                    let mut heading = toward - up * toward.dot(up);
                    if heading.length_squared() < 1e-6 {
                        heading = perp(up);
                    }
                    let heading = heading.normalize();
                    let points = orbit_points(
                        DVec3::ZERO,
                        start.ground_m,
                        up,
                        heading,
                        last,
                        a1,
                        (r0, r1),
                        (v0, v1),
                    );
                    // the game's planet is four times M41's: the speeds scale so the
                    // orbit takes the mockup's time
                    let game: f64 = points.iter().map(|x| x.2).sum();
                    let scale = game / mockup_orbit_s(a1, (r0, r1), (v0, v1));
                    orbit.0 = tt;
                    for (p, v, dt) in points {
                        tt += dt / scale;
                        waypoints.push(Waypoint {
                            t: tt,
                            p,
                            v: v * scale,
                        });
                    }
                    orbit.1 = tt;
                }
                Plan::Fly {
                    body,
                    dt_in,
                    dt,
                    pass,
                } => {
                    chapters.push((bodies[body].id.clone(), tt));
                    let b = &bodies[body];
                    let next = anchor(&plan[i + 1]);
                    let along = (next - last).normalize();
                    let d = b.center - last;
                    let mut side = -(d - along * d.dot(along));
                    if side.length_squared() < 1e-12 {
                        side = along.cross(DVec3::Y);
                    }
                    let side = side.normalize();
                    let v = 2.6 * b.radius / dt;
                    let mid = b.center + side * (pass * b.radius);
                    fly.push((tt + dt_in * 0.55, tt + dt_in + dt + 0.8));
                    tt += dt_in;
                    waypoints.push(Waypoint {
                        t: tt,
                        p: mid - along * (1.3 * b.radius),
                        v,
                    });
                    tt += dt;
                    waypoints.push(Waypoint {
                        t: tt,
                        p: mid + along * (1.3 * b.radius),
                        v,
                    });
                }
                Plan::Exit { p, v, dt } => {
                    chapters.push(("exit".into(), tt));
                    tt += dt;
                    waypoints.push(Waypoint { t: tt, p, v });
                }
            }
        }
        let mut voyage = Self {
            bodies,
            legs: waypoints.windows(2).map(|w| Leg::new(w[0], w[1])).collect(),
            waypoints,
            chapters,
            duration: tt,
            orbit,
            fly,
            rig: Vec::new(),
        };
        // The leg's own up, for far from every body (design 10, "The camera never flips"):
        // square to the line, turning about it from the up it left with to the one it
        // arrives with.
        let ups: Vec<(DVec3, DVec3)> = voyage
            .legs
            .iter()
            .map(|l| (voyage.env(l.a).0, voyage.env(l.b).0))
            .collect();
        for (leg, (ua, ub)) in voyage.legs.iter_mut().zip(ups) {
            let d = leg.dir;
            let fallback = perp(d);
            let square = |u: DVec3, f: DVec3| {
                let q = u - d * u.dot(d);
                if q.length() > 0.15 { q.normalize() } else { f }
            };
            let u0 = square(ua, fallback);
            let u1 = square(ub, u0);
            leg.u0 = u0;
            leg.roll = u0.cross(u1).dot(d).atan2(u0.dot(u1));
        }
        voyage.build_rig();
        voyage
    }

    /// Each fly-by's framing window, [from, to] s into the voyage, in the
    /// route's order (Sequoia, Chloe, Frostbite).
    pub fn fly_windows(&self) -> &[(f64, f64)] {
        &self.fly
    }

    /// The legs' speeds, checked as M41 does: none needs less than 1.5.
    pub fn slack(&self) -> f64 {
        self.legs
            .iter()
            .map(Leg::slack)
            .fold(f64::INFINITY, f64::min)
    }

    fn leg_index(&self, t: f64) -> usize {
        let mut i = 0;
        while i + 1 < self.legs.len() && t >= self.legs[i].t1 {
            i += 1;
        }
        i
    }

    /// Near a waypoint the leg before and the leg after are blended over a
    /// short window: its half-width.
    fn window(&self, i: usize) -> f64 {
        if i == 0 || i >= self.legs.len() {
            return 0.0;
        }
        let (a, b) = (&self.legs[i - 1], &self.legs[i]);
        (0.25 * (a.t1 - a.t0).min(b.t1 - b.t0)).min(0.6)
    }

    /// The saucer's place at time `t`, system frame, m.
    pub fn ship_at(&self, t: f64) -> DVec3 {
        let t = t.clamp(0.0, self.duration);
        let i = self.leg_index(t);
        let blend = |j: usize, tw: f64| {
            let w = self.window(j);
            if w == 0.0 || (t - tw).abs() >= w {
                return None;
            }
            let a = self.legs[j - 1].at(t);
            let b = self.legs[j].at(t);
            Some(a.lerp(b, ease((t - tw + w) / (2.0 * w))))
        };
        let leg = &self.legs[i];
        blend(i, leg.t0)
            .or_else(|| blend(i + 1, leg.t1))
            .unwrap_or_else(|| leg.at(t))
    }

    /// The heading: the direction of travel averaged over the seconds round
    /// `t`, so the camera turns smoothly.
    pub fn forward_at(&self, t: f64) -> DVec3 {
        let mut f = DVec3::ZERO;
        for k in -4_i32..=4 {
            let s = t + f64::from(k) * 0.2;
            let d = self.ship_at(s + 0.02) - self.ship_at(s - 0.02);
            if d.length_squared() > 0.0 {
                f += d.normalize() * (1.0 - f64::from(k.abs()) / 5.0);
            }
        }
        if f.length_squared() > 0.0 {
            f.normalize()
        } else {
            DVec3::Y
        }
    }

    /// The up of the bodies near `p` (weighted so it turns as one takes
    /// over), the nearest body that is not the star, and the height over it.
    fn env(&self, p: DVec3) -> (DVec3, Option<usize>, f64) {
        let mut up = DVec3::ZERO;
        let (mut near, mut alt) = (None, f64::INFINITY);
        for (i, b) in self.bodies.iter().enumerate() {
            let r = p - b.center;
            let d = r.length();
            up += r / d * (b.radius / d).powi(6);
            if !b.star && d - b.radius < alt {
                alt = d - b.radius;
                near = Some(i);
            }
        }
        let up = if up.length_squared() < 1e-60 {
            DVec3::Y
        } else {
            up.normalize()
        };
        (up, near, alt)
    }

    fn leg_up(&self, t: f64) -> DVec3 {
        let leg = &self.legs[self.leg_index(t)];
        let s = ease((((t - leg.t0) / (leg.t1 - leg.t0) - 0.2) / 0.6).clamp(0.0, 1.0));
        about(leg.u0, leg.dir, leg.roll * s)
    }

    /// How far from everything: 0 within four radii of a body or the star,
    /// 1 past twenty.
    fn deep(&self, p: DVec3) -> f64 {
        let m = self
            .bodies
            .iter()
            .map(|b| (p.distance(b.center) - b.radius) / b.radius)
            .fold(f64::INFINITY, f64::min);
        ease(((m - 4.0) / 16.0).clamp(0.0, 1.0))
    }

    /// The orbit's framing, weighted in over its first seconds and out over
    /// its last 3: level behind the saucer at first, looking down as it climbs.
    fn orbit_weight(&self, t: f64) -> f64 {
        let (a, b) = self.orbit;
        ease(((t - a - 2.0) / 14.0).clamp(0.0, 1.0)) * ease(((b - t) / 3.0).clamp(0.0, 1.0))
    }

    /// A fly-by's framing, eased in and out over 1.5 s.
    fn fly_weight(&self, t: f64) -> f64 {
        self.fly
            .iter()
            .map(|&(a, b)| {
                ease(((t - a) / 1.5).clamp(0.0, 1.0)) * ease(((b - t) / 1.5).clamp(0.0, 1.0))
            })
            .fold(0.0, f64::max)
    }

    /// Where the camera wants to be (M41's `camTarget`).
    fn target(&self, t: f64) -> Target {
        let s = self.ship_at(t);
        let fw = self.forward_at(t);
        let (env_up, _, alt) = self.env(s);
        let wd = self.deep(s);
        let up = if wd > 0.0 {
            env_up.lerp(self.leg_up(t), wd).normalize()
        } else {
            env_up
        };
        let back = 22.0 + (alt.max(0.0) * 0.08).min(70.0);
        let mut off = -fw * back + up * 6.0;
        let mut look = fw * 6.0;
        let ow = self.orbit_weight(t).max(self.fly_weight(t));
        if ow > 0.0 {
            off = off.lerp(up * 70.0 - fw * 45.0, ow);
            look = look.lerp(up * -260.0 + fw * 90.0, ow);
        }
        Target { up, off, look }
    }

    /// The rig, in fixed steps from the start (M41's `RIG`).
    fn build_rig(&mut self) {
        let max_swing = SWING_DEG_S.to_radians() / RIG_HZ;
        let max_roll = ROLL_DEG_S.to_radians() / RIG_HZ;
        let steps = (self.duration * RIG_HZ).ceil() as usize;
        let mut rig = Vec::with_capacity(steps + 1);
        let (mut d, mut dist, mut look, mut up, mut view) =
            (DVec3::Z, 0.0, DVec3::ZERO, DVec3::Y, DVec3::Z);
        for n in 0..=steps {
            let tg = self.target(n as f64 / RIG_HZ);
            let (dt, dist_t) = (tg.off.normalize(), tg.off.length());
            if n == 0 {
                d = dt;
                dist = dist_t;
                look = tg.look;
            } else {
                d = turn_toward(d, dt, max_swing);
                dist += (dist_t - dist) * 0.15;
                look = look.lerp(tg.look, 0.15);
            }
            let v = (look - d * dist).normalize();
            if n == 0 {
                let u = tg.up - v * tg.up.dot(v);
                up = if u.length() < 0.3 {
                    perp(v)
                } else {
                    u.normalize()
                };
            } else {
                up = DQuat::from_rotation_arc(view, v) * up;
                up = (up - v * up.dot(v)).normalize();
                let q = tg.up - v * tg.up.dot(v);
                if q.length() > 0.3 {
                    let q = q.normalize();
                    let angle = up.cross(q).dot(v).atan2(up.dot(q));
                    up = about(up, v, angle.clamp(-max_roll, max_roll));
                }
            }
            view = v;
            rig.push(RigKey { d, dist, look, up });
        }
        self.rig = rig;
    }

    /// The camera at time `t`: where it is and what it looks at, and its up.
    fn camera_parts(&self, t: f64) -> (DVec3, DVec3, DVec3) {
        let x = t.clamp(0.0, self.duration) * RIG_HZ;
        let i = (x.floor() as usize).min(self.rig.len() - 2);
        let f = x - i as f64;
        let (a, b) = (self.rig[i], self.rig[i + 1]);
        let s = self.ship_at(t);
        let d = a.d.lerp(b.d, f).normalize();
        let mut cam = s + d * mix(a.dist, b.dist, f);
        if let (_, Some(near), _) = self.env(s) {
            let body = &self.bodies[near];
            let r = cam.distance(body.center);
            let least = body.radius + 8.0;
            if r < least {
                cam = body.center + (cam - body.center).normalize() * least;
            }
        }
        let look = s + a.look.lerp(b.look, f);
        let v = (look - cam).normalize();
        let up = a.up.lerp(b.up, f);
        let up = (up - v * up.dot(v)).normalize();
        (cam, v, up)
    }

    /// The camera at time `t`: its place (system frame, m) and orientation
    /// (looking down its -Z with its +Y up).
    pub fn camera_at(&self, t: f64) -> (DVec3, DQuat) {
        let (cam, v, up) = self.camera_parts(t);
        (cam, looking(v, up))
    }

    /// The saucer at time `t`: its place and orientation (its +Y its up).
    /// Its up is the ground's near a surface and turns to the camera's by
    /// orbit height (design 13), so between worlds its belly faces the
    /// bottom of the screen; the camera's up turns at a capped rate, so the
    /// saucer never flips.
    pub fn saucer_at(&self, t: f64) -> (DVec3, DQuat) {
        let s = self.ship_at(t);
        let (_, _, cam_up) = self.camera_parts(t);
        let (env_up, _, _) = self.env(s);
        // the least of every body's weight, so it does not jump when the nearest changes
        let k = self
            .bodies
            .iter()
            .filter(|b| !b.star)
            .map(|b| {
                ease((((s.distance(b.center) - b.radius) / b.radius - 0.08) / 1.3).clamp(0.0, 1.0))
            })
            .fold(1.0, f64::min);
        let axis = env_up.cross(cam_up);
        let angle = env_up.angle_between(cam_up);
        let up = if axis.length_squared() > 1e-12 {
            about(env_up, axis.normalize(), angle * k)
        } else if k > 0.5 {
            cam_up
        } else {
            env_up
        };
        // its nose along the heading, level with its own up
        let up = up.normalize();
        let fw = self.forward_at(t);
        let mut nose = fw - up * fw.dot(up);
        if nose.length_squared() < 1e-6 {
            nose = perp(up);
        }
        (s, looking(nose, up))
    }
}

/// The ecliptic's normal in the system frame (`system`'s orbits' plane).
fn ecliptic_normal() -> DVec3 {
    let (s, c) = (crate::daylight::TILT as f64).sin_cos();
    DVec3::X.cross(DVec3::new(0.0, s, c)).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voyage() -> Voyage {
        let clock = Clock::at(0, 22.0);
        // the camp: a point on the planet, its up carried into the system frame
        let up_planet = DVec3::new(0.3, 0.8, -0.2).normalize();
        let camp_up = clock.sky_from_system().as_dquat().inverse() * up_planet;
        Voyage::new(
            &System::shipped(),
            Start {
                clock,
                camp_up,
                ground_m: HOME_RADIUS_M + 12.0,
            },
        )
    }

    #[test]
    fn every_leg_can_keep_its_speeds() {
        let v = voyage();
        assert!(v.slack() >= 1.5, "slack {}", v.slack());
        assert!(v.legs.len() > 10);
    }

    #[test]
    fn the_route_passes_every_body_without_entering_it() {
        let v = voyage();
        let (_, orbit_end) = v.orbit;
        let mut t = 0.0;
        while t <= v.duration {
            let s = v.ship_at(t);
            assert!(s.is_finite(), "at {t}");
            for b in &v.bodies {
                let d = s.distance(b.center);
                if b.id == HOME {
                    // the lift-off starts over the camp; past the orbit it stays well clear
                    let least = if t > orbit_end + 1.0 {
                        b.radius * 1.2
                    } else {
                        b.radius + 10.0
                    };
                    assert!(d > least, "inside home at {t:.2}: {d:.0} m");
                } else {
                    assert!(d > b.radius * 1.2, "{} at {t:.2}: {d:.0} m", b.id);
                }
            }
            t += 0.02;
        }
        for w in &v.waypoints[1..] {
            for b in v.bodies.iter().filter(|b| b.id != HOME) {
                assert!(w.p.distance(b.center) > b.radius * 1.2, "{}", b.id);
            }
        }
    }

    #[test]
    fn the_camera_never_turns_more_than_six_degrees_a_frame() {
        let v = voyage();
        let frames = (v.duration * 60.0).ceil() as usize;
        let (mut last_q, mut last_up) = (v.camera_at(0.0).1, v.saucer_at(0.0).1);
        let mut worst = (0.0_f64, 0.0);
        for n in 1..=frames {
            let t = n as f64 / 60.0;
            let (p, q) = v.camera_at(t);
            let (s, sq) = v.saucer_at(t);
            assert!(p.is_finite() && q.is_finite() && s.is_finite() && sq.is_finite());
            let turn = last_q.angle_between(q).to_degrees();
            if turn > worst.0 {
                worst = (turn, t);
            }
            // the saucer never flips either (M41: at most 3.3 degrees a frame)
            let flip = (last_up * DVec3::Y)
                .angle_between(sq * DVec3::Y)
                .to_degrees();
            assert!(flip < 6.0, "saucer turns {flip:.2} degrees at {t:.2}");
            last_q = q;
            last_up = sq;
        }
        println!(
            "worst camera turn {:.2} degrees at {:.2} s",
            worst.0, worst.1
        );
        assert!(worst.0 < 6.0, "{:.2} degrees at {:.2} s", worst.0, worst.1);
    }

    #[test]
    fn the_camera_stays_out_of_every_body() {
        let v = voyage();
        let mut t = 0.0;
        while t <= v.duration {
            let (p, _) = v.camera_at(t);
            for b in v.bodies.iter().filter(|b| !b.star) {
                assert!(p.distance(b.center) > b.radius + 5.0, "{} at {t:.2}", b.id);
            }
            t += 0.05;
        }
    }

    #[test]
    fn it_ends_out_of_the_system_and_lasts_as_long_as_the_mockup() {
        let v = voyage();
        let end = v.ship_at(v.duration);
        assert!((end.length() - EXIT_M).abs() < 1.0);
        // M41 version 24 up to Frostbite and out: its orbit, a 12 s run in to Sequoia (its
        // landing is a later step; here a fly-by of 6 s), Chloe's 6 + 5, Frostbite's 5 + 4,
        // and a leg out of the system (a landing's 12 s run in, less a stop)
        let r = (HOVER_M, 2_100.0);
        let mockup = mockup_orbit_s(75.0, r, (16.0, 620.0)) + 12.0 + 6.0 + 11.0 + 9.0 + 10.0;
        println!(
            "voyage {:.1} s, mockup {mockup:.1} s, chapters {:?}",
            v.duration, v.chapters
        );
        assert!(
            (v.duration - mockup).abs() < 0.1 * mockup,
            "{:.1} s against {:.1} s",
            v.duration,
            mockup
        );
        let names: Vec<&str> = v.chapters.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(names, ["home", "sequoia", "chloe", "frostbite", "exit"]);
    }

    #[test]
    fn the_same_time_gives_the_same_camera() {
        let (a, b) = (voyage(), voyage());
        for t in [0.0, 3.3, 17.25, a.duration * 0.5, a.duration] {
            assert_eq!(a.camera_at(t), b.camera_at(t));
            assert_eq!(a.saucer_at(t), b.saucer_at(t));
        }
    }

    #[test]
    fn looking_faces_forward_with_up_above() {
        let q = looking(DVec3::X, DVec3::Y);
        assert!((q * -DVec3::Z).distance(DVec3::X) < 1e-12);
        assert!((q * DVec3::Y).distance(DVec3::Y) < 1e-12);
    }
}
