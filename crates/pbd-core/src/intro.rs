//! The intro cutscene's voyage through Aubade (`intro-cutscene` design 10, 13
//! and 23d): the one take from the lift-off over the camp, the slow climbing
//! quarter orbit of Tenebris, down to Sequoia for the pee break, and out
//! of the system (design 29: no fly-bys of the ice worlds).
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
//!   above the saucer, framing the body below on the orbit)
//!   and which way is up (the near body's, or the leg's own far from every
//!   body). It chases them at a capped rate, 70 degrees a second round the
//!   saucer and 45 for its roll, worked out once in fixed steps from the
//!   start, so any time samples the same camera: it never cuts and never
//!   flips.

use crate::daylight::Clock;
use crate::system::{HOME, System};
use glam::{DMat3, DQuat, DVec3};
use serde::Deserialize;

/// Tenebris's radius, m.
pub const HOME_RADIUS_M: f64 = 4_800.0;

/// The star's radius for the route's clearances, m: M41's Aubade. The game
/// draws the star as the sun's disc; nothing is placed inside this.
pub const STAR_RADIUS_M: f64 = 20_000.0;

/// How high over the camp the saucer hovers when the voyage starts, m.
pub const HOVER_M: f64 = 13.0;

/// The rig's steps a second (M41's `RHZ`).
pub const RIG_HZ: f64 = 30.0;

/// The rig's cap on its swing round the saucer, degrees a second.
pub const SWING_DEG_S: f64 = 70.0;

/// The rig's cap on its roll about the view, degrees a second.
pub const ROLL_DEG_S: f64 = 45.0;

/// How long the rig takes to come up to its cap on a swing or a roll from
/// rest, and to come back down, s (design 34, the owner: "When the ship
/// leaves solaria there's some rotational snapping going on"): a turn eases
/// in and out, never starting or stopping at full rate in a step.
pub const RIG_EASE_S: f64 = 0.6;

/// The share of what is left of a swing or a roll the rig wants to take in
/// a second, before its cap (design 34): it closes on its target, slowing as
/// it comes, instead of running at its cap until it lands on it.
pub const RIG_CLOSE_PER_S: f64 = 2.5;

/// The saucer's cap on its own turn, degrees a second (design 34): its
/// attitude follows where it wants to point by the rig's easing, so the
/// climb away from a world (its up handed from the ground's to the
/// camera's in a second at 3 km/s) is a turn, not a snap.
pub const SAUCER_TURN_DEG_S: f64 = 60.0;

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

/// One light year, m.
pub const LIGHT_YEAR_M: f64 = 9.4607e15;

/// The worlds the voyage comes down to (`assets/config/intro_worlds.ron`).
pub const INTRO_WORLDS_RON: &str = include_str!("../../../assets/config/intro_worlds.ron");

/// Sequoia's landing (design 14 and 17): its sphere is the catalog's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SequoiaSpec {
    pub kit: String,
    /// The engine's generator for the world (`planet_gen::worlds`, design 23t).
    pub generator: u32,
    pub over_m: f64,
    pub length_m: f64,
    pub speed_m_s: f64,
    pub kit_below_m: f64,
    pub air_rgb: Option<(f32, f32, f32)>,
    pub sky_rgb: Option<(f32, f32, f32)>,
    /// The river bank where Quo stops, the kit's own frame, m.
    pub spot: (f64, f64, f64),
    pub pee_over_m: f64,
}

/// A far star system's world (design 9 and 10).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FarSpec {
    pub id: String,
    pub kit: String,
    /// The engine's generator for the world (`planet_gen::worlds`, design 23t).
    pub generator: u32,
    pub ly: f64,
    pub toward: (f64, f64, f64),
    pub next: (f64, f64, f64),
    pub radius_m: f64,
    pub star_deg: f64,
    pub star_m: f64,
    pub star_radius_m: f64,
    pub star_rgb: (f32, f32, f32),
    pub star_lux: f32,
    pub over_m: f64,
    pub length_m: f64,
    pub speed_m_s: f64,
    pub kit_below_m: f64,
    pub air_rgb: Option<(f32, f32, f32)>,
    pub sky_rgb: Option<(f32, f32, f32)>,
    pub night: bool,
    /// The way down slowed past the garden rings (design 28), if the world
    /// has them.
    #[serde(default)]
    pub rings_pass: Option<RingsPass>,
    /// Where along the run the world's sight stands (its densest ruins, its
    /// town: [`run_targets`]), m from the run's middle, if it has one: the
    /// run is brought over it and the camera looks down at it (design 29).
    #[serde(default)]
    pub sight_x_m: Option<f64>,
}

/// The way down past the garden rings (`intro-cutscene` design 28, a fly-by
/// of one station since design 34, the owner: "Can we have a flyby of one of
/// the garden rings?"). Where the way down crosses the rings' circle
/// (`garden_rings.ron`'s `orbit_m`) one station stands, and the saucer comes
/// down past it close alongside: `in_s` after the run in it is `above_m`
/// over the station's plane, `along_m` short of its hub along the way and
/// `beside_m` plus `wide_m` out from its axis; it sweeps through the plane
/// `beside_m` from the axis beside the hub, and out the same way below, at
/// `speed_m_s`; `out_s` later it is low over the kit. The camera stands
/// `cam_up_m` over the station's plane and `cam_side_m` from its axis on the
/// saucer's side, looking `look_share` of the way from the saucer to the hub.
/// Metres and seconds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingsPass {
    pub speed_m_s: f64,
    pub in_s: f64,
    pub out_s: f64,
    pub above_m: f64,
    pub along_m: f64,
    pub beside_m: f64,
    pub wide_m: f64,
    pub cam_up_m: f64,
    pub cam_side_m: f64,
    pub look_share: f64,
    /// How long the camera takes to come round to the fly-by's framing, and
    /// back, s.
    pub frame_ease_s: f64,
}

impl RingsPass {
    /// Whether its numbers can make a fly-by: positive lengths and times,
    /// the path outside the station's hull, the look's share a fraction.
    pub fn valid(&self, hull_out_m: f64) -> bool {
        [
            self.speed_m_s,
            self.in_s,
            self.out_s,
            self.above_m,
            self.along_m,
            self.wide_m,
            self.cam_up_m,
            self.frame_ease_s,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
            && self.beside_m > hull_out_m
            && self.cam_side_m >= 0.0
            && (0.0..=1.0).contains(&self.look_share)
    }
}

/// The fly-by of one garden ring as the route lays it (design 34), in the
/// landing's system frame: the station's centre, its radial out (its axis)
/// and its way round (the way the saucer goes past it), the side the
/// saucer passes on, and when it is over the plane, in it and under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingFlyby {
    pub station: DVec3,
    pub out: DVec3,
    pub along: DVec3,
    pub side: DVec3,
    pub t_over: f64,
    pub t_beside: f64,
    pub t_under: f64,
}

/// The file's whole.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct WorldsSpec {
    pub sequoia: SequoiaSpec,
    pub far: Vec<FarSpec>,
}

impl WorldsSpec {
    /// The shipped file, validated: positive sizes, radii on the ladder,
    /// distances that put a star well clear of its world.
    pub fn shipped() -> Self {
        let spec: WorldsSpec =
            ron::from_str(INTRO_WORLDS_RON).expect("assets/config/intro_worlds.ron parses");
        for f in &spec.far {
            assert!(
                crate::system::on_ladder(f.radius_m),
                "{}: radius off the ladder",
                f.id
            );
            // The world is drawn at its generator's size (design 23x).
            assert_eq!(
                crate::planet_gen::TerrainConfig::for_generator(f.generator)
                    .map(|c| f64::from(c.radius_m)),
                Some(f.radius_m),
                "{}: radius is its generator's",
                f.id
            );
            assert!(f.ly > 0.0 && f.star_m > 4.0 * f.radius_m + f.star_radius_m);
            assert!(f.over_m > 0.0 && f.length_m > 0.0 && f.speed_m_s > 0.0);
            if let Some(pass) = f.rings_pass {
                let ring = crate::garden_ring::Spec::shipped();
                let hull_out = ring.deck_radius_m() + ring.hull_m + ring.under_m;
                assert!(pass.valid(hull_out), "{}: rings_pass", f.id);
            }
        }
        for g in spec
            .far
            .iter()
            .map(|f| f.generator)
            .chain([spec.sequoia.generator])
        {
            assert!(
                crate::planet_gen::TerrainConfig::for_generator(g).is_some()
                    && crate::planet_gen::TerrainConfig::for_version(g).is_none(),
                "generator {g}: a world's own, carried"
            );
        }
        spec
    }
}

fn v3(t: (f64, f64, f64)) -> DVec3 {
    DVec3::new(t.0, t.1, t.2)
}

/// A place: which star system's frame, and where in it, m. System 0 is
/// Aubade's (Tenebris's centre at its origin); each far system's origin is
/// its world's centre. Frames differ by a translation only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub sys: usize,
    pub p: DVec3,
}

/// A body the route knows: where it stands and how big it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Sphere {
    /// The catalog's id, `home`, `star`, or a far world's id (its star
    /// `<id>_star`).
    pub id: String,
    pub sys: usize,
    pub center: DVec3,
    pub radius: f64,
    /// A star: it gives an up far out, but the saucer never flies over it.
    pub star: bool,
}

/// A world the saucer comes down to: its frame on the sphere and its kit.
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    pub id: String,
    /// The kit's name in `intro_kits.ron`.
    pub kit: String,
    /// The engine's generator the world is drawn by while the saucer visits
    /// it (design 23t).
    pub generator: u32,
    pub sys: usize,
    pub center: DVec3,
    pub radius: f64,
    /// The landing's up (the kit's y), the way along it (its x), and the
    /// third (`t` cross `u`, its z).
    pub u: DVec3,
    pub t: DVec3,
    pub z: DVec3,
    pub over_m: f64,
    pub length_m: f64,
    pub speed_m_s: f64,
    pub kit_below_m: f64,
    pub air_rgb: Option<(f32, f32, f32)>,
    pub sky_rgb: Option<(f32, f32, f32)>,
    pub night: bool,
    /// The way down slowed past the garden rings: the circle's radius, m,
    /// and the pass (design 28).
    pub rings_pass: Option<(f64, RingsPass)>,
    /// The fly-by of one station as laid (design 34).
    pub flyby: Option<RingFlyby>,
    /// Where along the run its sight stands, m from the run's middle, if
    /// it has one (design 29).
    pub sight_x_m: Option<f64>,
    /// Its star in [`Voyage::bodies`] (Aubade's for Sequoia), its colour and light.
    pub star: usize,
    pub star_rgb: (f32, f32, f32),
    pub star_lux: f32,
    /// When the saucer reaches the run in, and when it is low over the kit.
    pub t_app: f64,
    pub t_low: f64,
    /// When its low run ends and it climbs away.
    pub t_end: f64,
    /// Under the kit's height: the times it crosses, and whether below after.
    crossings: Vec<(f64, bool)>,
}

impl Landing {
    /// A point of the kit (its own x, y, z, m; the kit is bent onto the
    /// sphere as M41's `kitPoint`) in its system's frame.
    pub fn kit_point(&self, x: f64, y: f64, z: f64) -> DVec3 {
        let drop = (self.radius * self.radius - x * x - z * z).max(0.0).sqrt() - self.radius;
        self.center + self.u * (self.radius + y + drop) + self.t * x + self.z * z
    }

    /// The kit's turn: its x, y and z as the landing's t, u and z.
    pub fn kit_turn(&self) -> DQuat {
        DQuat::from_mat3(&DMat3::from_cols(self.t, self.u, self.z)).normalize()
    }

    /// The kit's weight at `t` (1 drawn, 0 not; the sphere the other way):
    /// when the saucer crosses `kit_below_m` the fade starts and runs
    /// [`KIT_FADE_S`] (design 10: a fade is a moment in time).
    pub fn kit_weight(&self, t: f64) -> f64 {
        let mut k = 0;
        while k + 1 < self.crossings.len() && self.crossings[k + 1].0 <= t {
            k += 1;
        }
        let Some(&(tc, below)) = self.crossings.get(k) else {
            return 0.0;
        };
        let f = if k == 0 {
            1.0
        } else {
            ((t - tc) / KIT_FADE_S).clamp(0.0, 1.0)
        };
        if below { f } else { 1.0 - f }
    }
}

impl Landing {
    /// How this landing's system frame goes into the frame of the engine's
    /// planet while it is this world (design 23t): a point `p` is at
    /// `turn * (p - center) + turn * u * lift`. The turn puts its star (up
    /// to 30 degrees off where its circle has no land for the run),
    /// seen from its centre, onto `sun` (the planet frame's way to the sun,
    /// so the terrain's light, the sky and the time of day are the
    /// landing's), twisted about it so the run comes down on the best
    /// ground `cfg` has on that circle: land the whole length, low under
    /// the flight height, and for the pee break a river just past the bank.
    /// The lift raises the whole frame so the kit's ground (its y of 0, or
    /// `spot`'s y at the spot) is the planet's ground there, so the
    /// flight's heights are over the ground it comes down to. `star` is the
    /// star's centre in the landing's system frame.
    pub fn planet_frame(
        &self,
        star: DVec3,
        sun: DVec3,
        cfg: &crate::planet_gen::TerrainConfig,
        spot: Option<DVec3>,
    ) -> (DQuat, f64) {
        let river = spot.is_some();
        let a = (star - self.center).normalize();
        let b = sun.normalize();
        let base = DQuat::from_rotation_arc(a, b);
        let score = |turn: DQuat| -> f64 {
            let alt = |x: f64, z: f64| {
                let p = turn * (self.kit_point(x, 0.0, z) - self.center);
                f64::from(crate::planet_gen::surface_altitude(
                    cfg,
                    p.normalize().as_vec3(),
                ))
            };
            let half = self.length_m * 0.5 + 40.0;
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            let n = 24;
            for i in 0..=n {
                let x = -half + 2.0 * half * f64::from(i) / f64::from(n);
                for z in [-12.0, 0.0, 12.0] {
                    let h = alt(x, z);
                    low = low.min(h);
                    high = high.max(h);
                }
            }
            // land under the whole run, a little over the sea, before all else
            if low < 0.5 {
                return -1_000.0 + low;
            }
            let mut s = 0.0;
            // low ground, well under the flight
            s -= (high - (self.over_m - 18.0)).max(0.0) * 10.0;
            s -= high * 0.2;
            if let Some(at) = spot {
                // the bank Quo stands on, and the ground round it, dry: no
                // flooded river or swamp pool under him or the run
                let dry = |x: f64, z: f64| {
                    let p = turn * (self.kit_point(x, 0.0, z) - self.center);
                    !crate::planet_gen::fresh_water_at(cfg, p.normalize().as_vec3())
                };
                let mut wet = 0;
                for x in [-8.0, -4.0, 0.0, 4.0, 8.0] {
                    for z in [at.z - 6.0, at.z - 3.0, at.z, at.z + 1.0] {
                        if !dry(at.x + x, z) {
                            wet += 1;
                        }
                    }
                }
                s -= f64::from(wet) * 30.0;
                // and open, where the groves leave room to stand: a beach,
                // with the water in front of him (the ripples' side)
                let mut sand = 0;
                for x in [-6.0, 0.0, 6.0] {
                    for z in [at.z - 8.0, at.z - 4.0, at.z] {
                        let p = turn * (self.kit_point(at.x + x, 0.0, z) - self.center);
                        let d = p.normalize().as_vec3();
                        let h = crate::planet_gen::surface_altitude(cfg, d);
                        let biome = crate::planet_gen::biome_at(cfg, d, h);
                        if biome == crate::planet_gen::Biome::Beach {
                            sand += 1;
                        }
                        // the groves' trees stand where he would, and the camera behind him
                        s -= f64::from(cfg.trees.density[biome as usize]) / 256.0 * 60.0;
                    }
                }
                s += f64::from(sand) * 12.0;
                let ahead = (4..=20).step_by(4).any(|k| {
                    let p = turn * (self.kit_point(at.x, 0.0, at.z - f64::from(k)) - self.center);
                    let d = p.normalize().as_vec3();
                    crate::planet_gen::surface_altitude(cfg, d) < 0.0
                        || crate::planet_gen::fresh_water_at(cfg, d)
                });
                if ahead {
                    s += 40.0;
                }
            }
            if river {
                let wet = (16..=40).step_by(2).any(|z| {
                    let p = turn * (self.kit_point(0.0, 0.0, f64::from(z)) - self.center);
                    crate::planet_gen::in_river(cfg, p.normalize().as_vec3())
                });
                if wet {
                    s += 50.0;
                }
            }
            s
        };
        // Every turn about the sun, and the landing's time of day moved up to
        // 30 degrees (Sequoia is four fifths sea, and its circle may have no
        // land for the run), each degree moved costing the ground's score.
        let side = b.any_orthonormal_vector();
        let mut best = (f64::MIN, base);
        for tilt in [
            0.0_f64, 6.0, -6.0, 12.0, -12.0, 18.0, -18.0, 24.0, -24.0, 30.0, -30.0,
        ] {
            let tilted = DQuat::from_axis_angle(side, tilt.to_radians()) * base;
            for k in 0..360 {
                let turn = DQuat::from_axis_angle(b, f64::from(k).to_radians()) * tilted;
                // the time of day kept where it can be
                let sc = score(turn) - tilt.abs() * 1.5;
                if sc > best.0 {
                    best = (sc, turn);
                }
            }
        }
        self.lifted(best.1, cfg, spot)
    }

    /// [`Self::planet_frame`] brought over one of `targets` (unit directions
    /// on the planet): a city world's run passes over a city (`intro-cutscene`
    /// design 23y). Every turn about the sun is tried, the time of day moved
    /// as little as the search there allows; the one whose run's middle lies
    /// nearest a target, with land under the whole run, wins. `None` when
    /// none lies within `within_m` with land under it.
    pub fn planet_frame_over(
        &self,
        star: DVec3,
        sun: DVec3,
        cfg: &crate::planet_gen::TerrainConfig,
        targets: &[glam::Vec3],
        within_m: f64,
    ) -> Option<(DQuat, f64)> {
        let a = (star - self.center).normalize();
        let b = sun.normalize();
        let base = DQuat::from_rotation_arc(a, b);
        let side = b.any_orthonormal_vector();
        let land = |turn: DQuat| {
            let half = self.length_m * 0.5 + 40.0;
            (0..=24).all(|i| {
                let x = -half + 2.0 * half * f64::from(i) / 24.0;
                let p = turn * (self.kit_point(x, 0.0, 0.0) - self.center);
                crate::planet_gen::surface_altitude(cfg, p.normalize().as_vec3()) >= 0.5
            })
        };
        let mut found: Vec<(f64, DQuat)> = Vec::new();
        for tilt in [
            0.0_f64, 6.0, -6.0, 12.0, -12.0, 18.0, -18.0, 24.0, -24.0, 30.0, -30.0,
        ] {
            let tilted = DQuat::from_axis_angle(side, tilt.to_radians()) * base;
            for k in 0..3600 {
                let turn = DQuat::from_axis_angle(b, f64::from(k).to_radians() / 10.0) * tilted;
                let d = (turn * (self.kit_point(0.0, 0.0, 0.0) - self.center))
                    .normalize()
                    .as_vec3();
                let near = targets
                    .iter()
                    .map(|&t| f64::from(crate::sites::arc_m(t, d, cfg.radius_m)))
                    .fold(f64::MAX, f64::min);
                if near <= within_m {
                    // the time of day kept where it can be: a degree of tilt
                    // costs as much as 20 m off the city
                    found.push((near + tilt.abs() * 20.0, turn));
                }
            }
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        let turn = found.into_iter().map(|f| f.1).find(|&t| land(t))?;
        Some(self.lifted(turn, cfg, None))
    }

    /// Sequoia's pee break at the water's edge (design 29, design 42): the
    /// turn that stands Quo's spot (`spot`, the kit's frame) on a bank of
    /// one of the world's real rivers (`crate::rivers`) or on a sea beach,
    /// with the kit's ahead (its -z, the way the camera looks past him)
    /// out over the water, square to its edge or up to 40 degrees off it.
    /// Every candidate is checked on what the game draws there
    /// ([`drawn_at`]: the finest cell each point falls in, its ground's top
    /// and the river's or the sea's water over it): Quo's cell dry land,
    /// the cells behind him dry, the cell his trickle lands in
    /// ([`PEE_SPLASH_M`] ahead) water at his feet or up to [`PEE_DROP_M`] under them, and water
    /// across the frame in front of him. Of those whose turn puts the star
    /// within [`PEE_TILT_DEG`] of `sun`, the best: the time of day moved
    /// least, the most water in front, few trees on the bank and under the
    /// camera, low ground under the saucer. `None` only for a world with no
    /// water in reach. The lift stands his feet on his cell's drawn top.
    pub fn pee_frame(
        &self,
        star: DVec3,
        sun: DVec3,
        cfg: &crate::planet_gen::TerrainConfig,
        spot: DVec3,
    ) -> Option<(DQuat, f64)> {
        use crate::planet_gen::{Biome, biome_at, surface_altitude};
        let r = f64::from(cfg.radius_m);
        let a = (star - self.center).normalize();
        let b = sun.normalize();
        let s0 = (self.kit_point(spot.x, 0.0, spot.z) - self.center).normalize();
        let ahead0 = (-self.z - s0 * (-self.z).dot(s0)).normalize();
        let frame = |u: DVec3, f: DVec3| DMat3::from_cols(u, f, u.cross(f));
        let sys_t = frame(s0, ahead0).transpose();
        let star_from_spot = a.angle_between(s0);
        let step = |d: DVec3, t: DVec3, m: f64| (d * r + t * m).normalize();
        let tangent = |d: DVec3, t: DVec3| (t - d * t.dot(d)).normalize_or_zero();
        let alt = |d: DVec3| f64::from(surface_altitude(cfg, d.as_vec3()));
        let drawn = |d: DVec3| {
            let (g, w) = drawn_at(cfg, d.as_vec3());
            (f64::from(g), w.map(f64::from))
        };
        let turn_at = |bank: DVec3, out: DVec3, yaw: f64| {
            let ahead = DQuat::from_axis_angle(bank, yaw) * tangent(bank, -out);
            DQuat::from_mat3(&(frame(bank, ahead) * sys_t)).normalize()
        };
        // The candidates: a point at the water's edge, the way out over the
        // water, the yaw that puts the star nearest the sun and its cost.
        // (the cost, the edge's point, the way out, the yaw, a river's half width)
        let mut found: Vec<(f64, DVec3, DVec3, f64, Option<f32>)> = Vec::new();
        let mut push = |line: DVec3, out: DVec3, hw: Option<f32>| {
            let best = [0.0_f64, 10.0, -10.0, 20.0, -20.0, 30.0, -30.0, 40.0, -40.0]
                .into_iter()
                .map(|y| {
                    let err = (turn_at(line, out, y.to_radians()) * a)
                        .angle_between(b)
                        .to_degrees();
                    (err + y.abs() * 0.25, err, y)
                })
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((cost, err, yaw)) = best
                && err <= PEE_TILT_DEG
            {
                found.push((cost, line, out, yaw.to_radians(), hw));
            }
        };
        let within =
            |p: DVec3| (star_from_spot - b.angle_between(p)).abs() <= PEE_TILT_DEG.to_radians();
        // A river's reaches, every 10 m along each: its line, out to either bank.
        if let Some(settings) = cfg.rivers.as_ref() {
            let map = crate::rivers::map(cfg, settings);
            let across = |d: DVec3| crate::rivers::at(cfg, d.as_vec3()).map(|h| h.across_m);
            for k in map.rivers() {
                let Some(down) = map.down(k) else {
                    continue;
                };
                let hw = map.half_width(k);
                if !(1.0..=6.0).contains(&hw) {
                    continue;
                }
                let (c0, ..) = map.describe(k);
                let (c1, ..) = map.describe(down);
                let (c0, c1) = (c0.as_dvec3(), c1.as_dvec3());
                let n = ((c0.angle_between(c1) * r / 10.0).ceil() as usize).max(1);
                for i in 0..n {
                    let p = c0.lerp(c1, (i as f64 + 0.5) / n as f64).normalize();
                    if !within(p) {
                        continue;
                    }
                    let Some(here) = crate::rivers::at(cfg, p.as_vec3()) else {
                        continue;
                    };
                    let flow = tangent(p, here.upstream.as_dvec3());
                    if flow == DVec3::ZERO {
                        continue;
                    }
                    let side = flow.cross(p).normalize();
                    let m = f64::from(here.across_m);
                    let line = [step(p, side, m), step(p, side, -m)]
                        .into_iter()
                        .filter_map(|q| across(q).map(|x| (x, q)))
                        .min_by(|x, y| x.0.total_cmp(&y.0));
                    let Some((miss, line)) = line else {
                        continue;
                    };
                    if miss > 1.0 || !crate::rivers::floods(cfg, line.as_vec3()) {
                        continue;
                    }
                    for sgn in [1.0, -1.0] {
                        push(line, tangent(line, side * sgn), Some(here.half_width_m));
                    }
                }
            }
        }
        // The sea's shore: round circles about the sun where the star keeps
        // its angle to the spot, nearest first, every 25 m, wherever the
        // ground crosses the sea's level; out is down the ground's slope.
        let sea = f64::from(cfg.sea_level_m);
        let e1 = b.any_orthonormal_vector();
        let e2 = b.cross(e1);
        let slope_out = |p: DVec3| {
            let u = p.any_orthonormal_vector();
            let v = p.cross(u);
            let down = (0..8)
                .map(|k| {
                    let t = f64::from(k) * std::f64::consts::TAU / 8.0;
                    let dir = u * t.cos() + v * t.sin();
                    dir * -(alt(step(p, dir, 8.0)) - sea)
                })
                .sum::<DVec3>();
            tangent(p, down)
        };
        let mut shores = 0;
        for o in [
            0.0, 4.0, -4.0, 8.0, -8.0, 12.0, -12.0, 16.0, -16.0, 20.0, -20.0,
        ] {
            let th = star_from_spot + f64::to_radians(o);
            if !(0.01..std::f64::consts::PI - 0.01).contains(&th) {
                continue;
            }
            let n = ((std::f64::consts::TAU * r * th.sin()) / 25.0).ceil() as usize;
            let at = |i: usize| {
                let f = std::f64::consts::TAU * i as f64 / n as f64;
                (b * th.cos() + (e1 * f.cos() + e2 * f.sin()) * th.sin()).normalize()
            };
            let mut last = alt(at(0)) >= sea;
            for i in 1..=n {
                let p = at(i % n);
                let land = alt(p) >= sea;
                if land != last {
                    // out from the water to the land, as a river's line to its bank
                    let out = -slope_out(p);
                    if out != DVec3::ZERO {
                        push(p, out, None);
                        shores += 1;
                    }
                }
                last = land;
            }
            if shores >= 200 {
                break;
            }
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut best: Option<(f64, DQuat, f64)> = None;
        for (err, line, out, yaw, hw) in found.into_iter().take(1200) {
            // Quo out along the way out from the edge's point to the last
            // dry cell, with his trickle in the water's cell
            let start = if hw.is_some() { 0.0 } else { -6.0 };
            let Some((turn, ground, top)) = (0..96).find_map(|i| {
                let bank = step(line, out, start + 0.25 * f64::from(i));
                let turn = turn_at(bank, out, yaw);
                let at = |x: f64, z: f64| {
                    (turn * (self.kit_point(spot.x + x, 0.0, spot.z + z) - self.center)).normalize()
                };
                let (ground, wet) = drawn(at(0.0, 0.0));
                let (_, top) = drawn(at(0.0, -PEE_SPLASH_M));
                (wet.is_none() && ground >= sea).then_some((turn, ground, top?))
            }) else {
                continue;
            };
            let at = |x: f64, z: f64| {
                (turn * (self.kit_point(spot.x + x, 0.0, spot.z + z) - self.center)).normalize()
            };
            if crate::settlement::ground::top(cfg, at(0.0, 0.0).as_vec3()).is_some() {
                continue;
            }
            // the water at his feet or a little under them, where the
            // trickle ends
            let drop = ground - top;
            if !(-0.01..=PEE_DROP_M).contains(&drop) {
                continue;
            }
            // dry behind him
            let dry = [-1.5, 0.0, 1.5]
                .into_iter()
                .flat_map(|x| [1.5, 3.0].map(|z| at(x, z)))
                .all(|d| drawn(d).1.is_none());
            if !dry {
                continue;
            }
            // water across the frame in front of him
            let ahead = [
                (0.0, -3.0),
                (-1.5, -3.0),
                (1.5, -3.0),
                (0.0, -4.5),
                (0.0, -6.0),
            ]
            .into_iter()
            .filter(|&(x, z)| drawn(at(x, z)).1.is_some())
            .count();
            if ahead < 2 {
                continue;
            }
            // the camera's ground under it, 6.5 m behind him and 8 m up
            if drawn(at(1.5, 6.5)).0 > ground + 5.0 {
                continue;
            }
            // the ground under the saucer's run, low under the flight
            let half = self.length_m * 0.5 + 40.0;
            let high = (0..=24)
                .map(|i| {
                    alt(at(
                        -spot.x - half + 2.0 * half * f64::from(i) / 24.0,
                        -spot.z,
                    ))
                    .max(sea)
                })
                .fold(f64::MIN, f64::max)
                - ground;
            let trees = [at(0.0, 0.0), at(0.0, 3.0), at(1.5, 6.5)]
                .into_iter()
                .map(|d| {
                    let h = surface_altitude(cfg, d.as_vec3());
                    let biome = biome_at(cfg, d.as_vec3(), h);
                    if biome == Biome::Ocean {
                        0.0
                    } else {
                        f64::from(cfg.trees.density[biome as usize])
                    }
                })
                .sum::<f64>();
            let score = -err * 1.5 + ahead as f64 * 4.0
                - trees / 256.0 * 40.0
                - hw.map_or(0.0, |hw| (f64::from(hw) - 2.5).abs() * 2.0)
                - (drop - 1.0).abs() * 3.0
                - (high - (self.over_m - 18.0)).max(0.0) * 10.0;
            if best.is_some_and(|(s, ..)| score <= s) {
                continue;
            }
            // design 49: no tree's crown round the camera or between it and
            // him (each tree there costs more than any other term gains);
            // counted only for a frame that could still win
            let score = score - pee_view_trees(self, turn, cfg, spot) as f64 * 60.0;
            if best.is_none_or(|(s, ..)| score > s) {
                best = Some((score, turn, ground));
            }
        }
        best.map(|(_, turn, ground)| (turn, ground - spot.y))
    }

    /// The run brought over a sight (design 29): the turn that puts the
    /// run's point `sight_x_m` along it exactly on one of `targets` (unit
    /// directions on the planet, best first), twisted about it so the star
    /// lands nearest `sun`, with land under the whole run. The first target
    /// that takes it within 30 degrees of the sun, with the sun at least 8
    /// degrees over its horizon, wins. `None` if none does.
    pub fn planet_frame_at(
        &self,
        star: DVec3,
        sun: DVec3,
        cfg: &crate::planet_gen::TerrainConfig,
        targets: &[glam::Vec3],
    ) -> Option<(DQuat, f64)> {
        let a = (star - self.center).normalize();
        let b = sun.normalize();
        let m0 =
            (self.kit_point(self.sight_x_m.unwrap_or(0.0), 0.0, 0.0) - self.center).normalize();
        let land = |turn: DQuat| {
            let half = self.length_m * 0.5 + 40.0;
            (0..=24).all(|i| {
                let x = -half + 2.0 * half * f64::from(i) / 24.0;
                let p = turn * (self.kit_point(x, 0.0, 0.0) - self.center);
                crate::planet_gen::surface_altitude(cfg, p.normalize().as_vec3()) >= 0.5
            })
        };
        // the star stays over the sight's horizon by this much, whatever the
        // time of day moved (a dusk world's 12 degrees, moved 30, would set)
        let least_sun = 8f64.to_radians().sin();
        for t in targets {
            let t = t.as_dvec3().normalize();
            if b.dot(t) < least_sun {
                continue;
            }
            let onto = DQuat::from_rotation_arc(m0, t);
            let best = (0..360)
                .map(|k| {
                    let turn = DQuat::from_axis_angle(t, f64::from(k).to_radians()) * onto;
                    ((turn * a).angle_between(b), turn)
                })
                .filter(|(err, _)| *err <= 30f64.to_radians())
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, turn)) = best
                && land(turn)
            {
                return Some(self.lifted(turn, cfg, None));
            }
        }
        None
    }

    /// A turn and the lift that puts the kit's ground on the planet's.
    fn lifted(
        &self,
        turn: DQuat,
        cfg: &crate::planet_gen::TerrainConfig,
        spot: Option<DVec3>,
    ) -> (DQuat, f64) {
        let (at, y) = spot.map_or((DVec3::ZERO, 0.0), |s| (s, s.y));
        let ground = turn * (self.kit_point(at.x, 0.0, at.z) - self.center);
        let lift = f64::from(crate::planet_gen::surface_altitude(
            cfg,
            ground.normalize().as_vec3(),
        ))
        .max(0.0)
            - y;
        (turn, lift)
    }
}

/// The sights a world's run is brought over (design 29), best first, of
/// those `reach` lets through (the directions a turn can bring the run to):
/// a dead world's densest ruins (the sites with most ruined houses and
/// sites round them within 250 m, `crate::ruins`), a garden world's farms
/// whose hamlet has an aqueduct and a windmill (`crate::farms`, its yard's
/// middle). Empty for any other world. The lists the game draws.
pub fn run_targets(
    generator: u32,
    cfg: &crate::planet_gen::TerrainConfig,
    reach: impl Fn(glam::Vec3) -> bool,
) -> Vec<glam::Vec3> {
    let ruins = crate::ruins::RuinsData::shipped();
    if ruins.on(generator) {
        let sites: Vec<_> = crate::ruins::sites(generator, cfg, &ruins)
            .into_iter()
            .filter(|s| reach(s.direction))
            .collect();
        let near = |a: glam::Vec3, b: glam::Vec3| crate::sites::arc_m(a, b, cfg.radius_m) < 250.0;
        // first by the sites round each, then by what is laid on them
        let mut by: Vec<(usize, usize)> = (0..sites.len())
            .map(|i| {
                let n = sites
                    .iter()
                    .filter(|o| near(o.direction, sites[i].direction))
                    .count();
                (n, i)
            })
            .collect();
        by.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        let mut scored: Vec<(usize, usize)> = by
            .into_iter()
            .take(24)
            .map(|(_, i)| {
                let houses: usize = sites
                    .iter()
                    .filter(|o| near(o.direction, sites[i].direction))
                    .map(|o| {
                        crate::ruins::lay(o, cfg, &ruins)
                            .iter()
                            .filter(|it| matches!(it.kind, crate::ruins::Kind::House { .. }))
                            .count()
                    })
                    .sum();
                (houses, i)
            })
            .collect();
        scored.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        return scored
            .into_iter()
            .map(|(_, i)| sites[i].direction)
            .collect();
    }
    if let Some(farms) = cfg.farms {
        let data = crate::farms::FarmsData::shipped();
        let mut found: Vec<(usize, glam::Vec3)> = farms
            .all(cfg)
            .into_iter()
            .filter(|f| reach(f.centre))
            .filter_map(|f| {
                let items = crate::farms::lay(&f, &farms, cfg, &data);
                let has = |k: fn(&crate::farms::Kind) -> bool| items.iter().any(|i| k(&i.kind));
                let houses = items
                    .iter()
                    .filter(|i| matches!(i.kind, crate::farms::Kind::House { .. }))
                    .count();
                (has(|k| matches!(k, crate::farms::Kind::Aqueduct { .. }))
                    && has(|k| matches!(k, crate::farms::Kind::Windmill)))
                .then_some((houses, f.centre))
            })
            .collect();
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        return found.into_iter().map(|f| f.1).collect();
    }
    Vec::new()
}

/// How near a world the camera is, in its radii, for the engine's planet to
/// be that world (design 23t). The way in starts at 3.5.
pub const VISIT_RADII: f64 = 6.0;

/// How long a kit takes to fade in or out, s (M41's `FADE`).
pub const KIT_FADE_S: f64 = 1.0;

/// A sight's framing (design 29): the camera this far behind the saucer
/// and over it, m, looking down at the sight.
pub const SIGHT_BACK_M: f64 = 40.0;
pub const SIGHT_UP_M: f64 = 16.0;

/// How far the pee break may move Sequoia's time of day to find a stream
/// bank, degrees (design 29): rivers are few on an archipelago.
pub const PEE_TILT_DEG: f64 = 45.0;

/// How far ahead of Quo's spot his trickle lands, m (`intro_worlds`'s drops
/// and rings, the kit's -z): the point [`Landing::pee_frame`] holds in water.
pub const PEE_SPLASH_M: f64 = 1.55;

/// The most the water may lie under Quo's feet at the pee break, m (design
/// 42): his cell's top over the water's surface where the trickle lands, 0
/// on a beach level with the sea, 1 on a bank a layer over the water.
pub const PEE_DROP_M: f64 = 2.0;

/// How far round the pee break's camera no tree may stand, m (design 49):
/// Sequoia's redwoods spread their tiers several metres from the bole.
pub const PEE_CLEAR_M: f64 = 9.0;

/// Whether a tree may stand in the finest cell `d` falls in (design 49):
/// the foliage pass's roll (`flora::TreeTable::grows`) on that cell's id
/// (`cell_key::old_hash` of its finest address, the records' tree lane),
/// its biome (a beach's back the beach's) and its density, on drawn dry
/// ground outside a town. The ground's material is not read, so this says
/// yes on some cells the pass leaves bare: a cautious count, for keeping a
/// camera out of the trees.
pub fn tree_may_stand(cfg: &crate::planet_gen::TerrainConfig, d: glam::Vec3) -> bool {
    use crate::planet_gen::{Biome, beach_back, biome_at, surface_altitude};
    let address = crate::cell_key::nearest(d, cfg.finest_level);
    let cell = crate::cell_key::direction(address);
    if drawn_at(cfg, cell).1.is_some() || crate::settlement::ground::cleared(cfg, cell) {
        return false;
    }
    let h = surface_altitude(cfg, cell);
    let biome = biome_at(cfg, cell, h);
    let biome = if beach_back(cfg, cell, h, biome) {
        Biome::Beach
    } else {
        biome
    };
    let density = cfg.trees.density.get(biome as usize).copied().unwrap_or(0);
    crate::flora::shader_hash(crate::cell_key::old_hash(address)) & 0xff < density
}

/// The cells round the pee break's camera where a tree may stand (design
/// 44): within [`PEE_CLEAR_M`] of the camera's ground point (the kit's
/// `(1.5, 6.5)` from Quo, `Track::target`'s pee shot) or of the line from it
/// to Quo. A tree there stands its crown in the shot; the owner's take had
/// one (`flora-v2`'s near model then never drew, so it was not seen).
pub fn pee_view_trees(
    landing: &Landing,
    turn: DQuat,
    cfg: &crate::planet_gen::TerrainConfig,
    spot: DVec3,
) -> usize {
    let at = |x: f64, z: f64| {
        (turn * (landing.kit_point(spot.x + x, 0.0, spot.z + z) - landing.center))
            .normalize()
            .as_vec3()
    };
    let (cam, quo) = (glam::DVec2::new(1.5, 6.5), glam::DVec2::ZERO);
    let near = |p: glam::DVec2| {
        let seg = quo - cam;
        let t = ((p - cam).dot(seg) / seg.length_squared()).clamp(0.0, 1.0);
        p.distance(cam + seg * t) <= PEE_CLEAR_M
    };
    let mut seen = std::collections::BTreeSet::new();
    let step = 1.0;
    let n = (PEE_CLEAR_M / step).ceil() as i32;
    for i in -n..=n + 2 {
        for k in -n..=n + 7 {
            let p = glam::DVec2::new(f64::from(i) * step, f64::from(k) * step);
            if !near(p) {
                continue;
            }
            seen.insert(crate::cell_key::nearest(at(p.x, p.y), cfg.finest_level));
        }
    }
    seen.into_iter()
        .filter(|a| tree_may_stand(cfg, crate::cell_key::direction(*a)))
        .count()
}

/// How far the water lies under Quo's feet at the pee break, m (design 42):
/// his cell's drawn top less the water's surface in his trickle's cell,
/// for the frame `turn` [`Landing::pee_frame`] gave. What the trickle
/// falls and its rings float at; `None` if no water is drawn there.
pub fn pee_drop(
    landing: &Landing,
    turn: DQuat,
    cfg: &crate::planet_gen::TerrainConfig,
    spot: DVec3,
) -> Option<f64> {
    let at = |z: f64| {
        (turn * (landing.kit_point(spot.x, 0.0, spot.z + z) - landing.center))
            .normalize()
            .as_vec3()
    };
    let (ground, _) = drawn_at(cfg, at(0.0));
    let (_, top) = drawn_at(cfg, at(-PEE_SPLASH_M));
    top.map(|t| f64::from(ground - t))
}

/// What the game draws where `d` falls (design 42): the finest cell it falls
/// in ([`crate::cell_key::nearest`], the point that column is generated
/// at), its ground's top (`column::surface_m`, a town's terrace included)
/// and the water's surface over it, if any: a river's
/// ([`crate::rivers::flood_top`], the sources the column tier is filled
/// with) or the sea's, which stands in every layer from the ground's top up
/// to sea level. Metres over the radius.
pub fn drawn_at(cfg: &crate::planet_gen::TerrainConfig, d: glam::Vec3) -> (f32, Option<f32>) {
    let cell = crate::cell_key::direction(crate::cell_key::nearest(d, cfg.finest_level));
    let ground = crate::column::surface_m(cfg, cell);
    if crate::settlement::ground::top(cfg, cell).is_some() {
        return (ground, None);
    }
    let water = crate::rivers::flood_top(cfg, cell)
        .or((ground < cfg.sea_level_m).then_some(cfg.sea_level_m));
    (ground, water)
}

/// The landing frame (M41's `frameOf`): up faces the way in (`din` is the
/// way the saucer travels in), leaning a little sideways; `t` leans the way
/// it leaves.
fn frame_of(din: DVec3, dn: DVec3, normal: DVec3) -> (DVec3, DVec3, DVec3) {
    let side = normal.cross(din).normalize_or(perp(din));
    let u = (-din + side * 0.35).normalize();
    frame_from_up(u, dn, normal)
}

fn frame_from_up(u: DVec3, dn: DVec3, normal: DVec3) -> (DVec3, DVec3, DVec3) {
    let mut t = dn - u * dn.dot(u);
    if t.length() < 0.2 {
        t = normal.cross(u);
    }
    let t = t.normalize();
    (u, t, t.cross(u).normalize())
}

/// The least radius along a low leg over home (design 34): the ground's
/// (the sea's where it is under), the highest within [`FLOOR_REACH_M`]
/// either way, plus [`CLEARANCE_M`], averaged over [`FLOOR_SMOOTH_M`]. At
/// the camp, where the saucer hovers lower over its own ground, the floor
/// is sunk [`CAMP_SINK_M`] and rises to whole by [`CLEARANCE_FROM_CAMP_M`]
/// out, so the path leaves the hover as laid. In the system frame; `turn`
/// takes a direction to the planet's own frame, where its ground is.
fn home_floor(
    round: &Around,
    cfg: &crate::planet_gen::TerrainConfig,
    turn: DQuat,
    camp: DVec3,
) -> Vec<f64> {
    let radius = f64::from(cfg.radius_m);
    let arc = round.from.angle_between(round.to) * radius;
    let n = ((arc / FLOOR_STEP_M).ceil() as usize).clamp(2, 4096);
    let step = arc / n as f64;
    let dirs: Vec<DVec3> = (0..=n)
        .map(|i| slerp_dir(round.from, round.to, i as f64 / n as f64))
        .collect();
    let ground: Vec<f64> = dirs
        .iter()
        .map(|d| {
            let alt = crate::planet_gen::surface_altitude(cfg, (turn * *d).as_vec3());
            radius + f64::from(alt.max(0.0))
        })
        .collect();
    let reach = (FLOOR_REACH_M / step.max(1e-6)).ceil() as usize;
    let highest: Vec<f64> = (0..=n)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(reach), (i + reach).min(n));
            ground[lo..=hi].iter().copied().fold(f64::MIN, f64::max) + CLEARANCE_M
        })
        .collect();
    let smooth = (FLOOR_SMOOTH_M / step.max(1e-6)).ceil() as usize;
    (0..=n)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(smooth), (i + smooth).min(n));
            let floor = highest[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
            let from_camp = dirs[i].angle_between(camp) * radius;
            let near = ease((from_camp / CLEARANCE_FROM_CAMP_M).clamp(0.0, 1.0));
            floor - (1.0 - near) * CAMP_SINK_M
        })
        .collect()
}

/// [`home_floor`] at one direction: the highest ground within
/// [`FLOOR_REACH_M`] round it, plus the clearance, sunk at the camp.
fn home_floor_at(
    dir: DVec3,
    cfg: &crate::planet_gen::TerrainConfig,
    turn: DQuat,
    camp: DVec3,
) -> f64 {
    let radius = f64::from(cfg.radius_m);
    let (a, b) = (perp(dir), dir.cross(perp(dir)));
    let reach = FLOOR_REACH_M / radius;
    let highest = std::iter::once(DVec3::ZERO)
        .chain((0..8).map(|k| {
            let t = f64::from(k) * std::f64::consts::TAU / 8.0;
            a * t.cos() + b * t.sin()
        }))
        .map(|o| {
            let d = (dir + o * reach).normalize();
            let alt = crate::planet_gen::surface_altitude(cfg, (turn * d).as_vec3());
            radius + f64::from(alt.max(0.0))
        })
        .fold(f64::MIN, f64::max);
    let near = ease((dir.angle_between(camp) * radius / CLEARANCE_FROM_CAMP_M).clamp(0.0, 1.0));
    highest + CLEARANCE_M - (1.0 - near) * CAMP_SINK_M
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
    /// The home world's generator version, when the route is to keep its
    /// low legs clear of its real ground (design 34); `None` flies them by
    /// their waypoints alone.
    pub home_generator: Option<u32>,
}

/// One waypoint: reached at `t`, at `p` in system `sys`'s frame, at speed `v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub t: f64,
    pub sys: usize,
    pub p: DVec3,
    pub v: f64,
}

/// One leg between two waypoints, speed by a factor (M41's `LEGS`).
#[derive(Clone, Debug)]
struct Leg {
    t0: f64,
    t1: f64,
    sa: usize,
    sb: usize,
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
    /// Near a world (design 34, the owner: "slerp around planet center not
    /// lerp two points"): flown round its centre, not along the chord.
    around: Option<Around>,
}

/// A low leg flown round a world's centre (design 34), body-relative f64:
/// the direction from the centre slerped and the radius taken apart, at
/// the share of the way the leg's own pacing has come; never under the
/// floor, the ground's radius plus the clearance, sampled along the way.
#[derive(Clone, Debug)]
struct Around {
    center: DVec3,
    from: DVec3,
    to: DVec3,
    r0: f64,
    r1: f64,
    /// The least radius at evenly spaced shares of the way, smoothed; empty
    /// where the ground is not known.
    floor: Vec<f64>,
}

impl Around {
    fn at(&self, f: f64) -> DVec3 {
        let f = f.clamp(0.0, 1.0);
        let dir = slerp_dir(self.from, self.to, f);
        let mut r = mix(self.r0, self.r1, f);
        if self.floor.len() > 1 {
            let x = f * (self.floor.len() - 1) as f64;
            let i = (x.floor() as usize).min(self.floor.len() - 2);
            let low = mix(self.floor[i], self.floor[i + 1], x - i as f64);
            r = smooth_max(r, low, FLOOR_BLEND_M);
        }
        self.center + dir * r
    }
}

/// The unit direction `f` of the way from `a` to `b` round their great
/// circle.
fn slerp_dir(a: DVec3, b: DVec3, f: f64) -> DVec3 {
    let angle = a.angle_between(b);
    if angle < 1e-9 {
        return a;
    }
    let s = angle.sin();
    (a * ((1.0 - f) * angle).sin() / s + b * (f * angle).sin() / s).normalize()
}

/// The greater of `a` and `b`, rounded over `k` where they meet, so a path
/// lifted over its floor turns up smoothly.
fn smooth_max(a: f64, b: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    mix(a, b, h) + k * h * (1.0 - h)
}

/// A leg is flown round a world when both its ends are within this many of
/// the world's radii over its ground (design 34).
const LOW_LEG_RADII: f64 = 1.0;
/// The least height over the ground (or the sea) along a low leg, m: over
/// the trees and props (design 34, the owner: "needs to maintain altitiude
/// from ground").
pub const CLEARANCE_M: f64 = 35.0;
/// How far from the camp the floor takes to rise to its whole, m along
/// the ground.
const CLEARANCE_FROM_CAMP_M: f64 = 80.0;
/// How far under its whole the floor is at the camp, m.
const CAMP_SINK_M: f64 = 60.0;
/// The floor's samples, at most this far apart along the ground, m.
const FLOOR_STEP_M: f64 = 8.0;
/// How far either way the ground's highest is taken, m along the way (the
/// saucer's width and its lean), and then averaged, so the floor is smooth.
const FLOOR_REACH_M: f64 = 48.0;
const FLOOR_SMOOTH_M: f64 = 24.0;
/// Where the path meets its floor it is rounded over this, m.
const FLOOR_BLEND_M: f64 = 12.0;

impl Leg {
    /// `b_in_a`: the far end in the near end's frame.
    fn new(a: Waypoint, b: Waypoint, b_in_a: DVec3) -> Self {
        let delta = b_in_a - a.p;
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
            sa: a.sys,
            sb: b.sys,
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
            around: None,
        }
    }

    /// How hard the leg's speeds are to keep (M41 refuses under 1.5): the
    /// distance against what the end speeds alone would cover in its time.
    fn slack(&self) -> f64 {
        self.d * (1.0 / self.va + 1.0 / self.vb) / (self.t1 - self.t0)
    }

    /// Where it is: the first half in the near end's frame, the second in
    /// the far end's, so the arrival is exact however far apart they are.
    fn at(&self, t: f64) -> Place {
        let near = |p| Place { sys: self.sa, p };
        let far = |p| Place { sys: self.sb, p };
        if t <= self.t0 {
            return near(self.a + self.dir * self.va * (t - self.t0));
        }
        if t >= self.t1 {
            return far(self.b + self.dir * self.vb * (t - self.t1));
        }
        let d = self.d;
        let g = -self.gb + (self.ga + self.gb) * (t - self.t0) / (self.t1 - self.t0);
        let gx = |x: f64| (x / self.aa).ln_1p() - ((d - x) / self.ab).ln_1p();
        let (mut lo, mut hi) = (0.0, d / 2.0);
        if g <= gx(d / 2.0) {
            for _ in 0..90 {
                let m = (lo + hi) / 2.0;
                if gx(m) < g {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            let x = (lo + hi) / 2.0;
            if let Some(round) = &self.around {
                return near(round.at(x / d));
            }
            return near(self.a + self.dir * x);
        }
        let hy = |y: f64| ((d - y) / self.aa).ln_1p() - (y / self.ab).ln_1p();
        for _ in 0..90 {
            let m = (lo + hi) / 2.0;
            if hy(m) > g {
                lo = m;
            } else {
                hi = m;
            }
        }
        let y = (lo + hi) / 2.0;
        if let Some(round) = &self.around {
            return far(round.at(1.0 - y / d));
        }
        far(self.b - self.dir * y)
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
    /// Down to a world, along its kit and up (the pee break at Sequoia).
    Land { world: usize, dt_in: f64, pee: bool },
}

/// What the camera sees at a time: the saucer's place, the camera's offset
/// from it (exact however far out, so the saucer never shakes), the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub ship: Place,
    pub eye_from_ship: DVec3,
    pub look: DQuat,
}

impl View {
    pub fn eye(&self) -> Place {
        Place {
            sys: self.ship.sys,
            p: self.ship.p + self.eye_from_ship,
        }
    }
}

/// The voyage: its route and its camera, worked out once.
pub struct Voyage {
    /// Each system's origin in the galaxy's frame, m (Aubade's is zero).
    pub systems: Vec<DVec3>,
    /// Tenebris first, then the star, then every body of the catalog, then
    /// each far system's star and world.
    pub bodies: Vec<Sphere>,
    /// Sequoia first, then the far worlds.
    pub landings: Vec<Landing>,
    pub waypoints: Vec<Waypoint>,
    /// Each stop's id (`home` for the orbit, then the bodies' and the
    /// worlds') and when it begins.
    pub chapters: Vec<(String, f64)>,
    /// The voyage's length, s.
    pub duration: f64,
    /// The pee break's hold over the river, s: from and to.
    pub pee: (f64, f64),
    /// Where Quo stands at the river, Sequoia's kit frame, m.
    pub spot: DVec3,
    /// How high the saucer hangs over him, m.
    pub pee_over_m: f64,
    legs: Vec<Leg>,
    orbit: (f64, f64),
    rig: Vec<RigKey>,
    /// The saucer's turn at each of the rig's steps, eased (design 34).
    saucer_rig: Vec<DQuat>,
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
    /// The voyage from `start` through the shipped catalog's bodies and the
    /// shipped worlds.
    pub fn new(system: &System, start: Start) -> Self {
        Self::with_worlds(system, &WorldsSpec::shipped(), start)
    }

    /// The voyage through `system` and `worlds`.
    pub fn with_worlds(system: &System, worlds: &WorldsSpec, start: Start) -> Self {
        let normal = ecliptic_normal();
        let mut bodies = vec![
            Sphere {
                id: HOME.into(),
                sys: 0,
                center: DVec3::ZERO,
                radius: HOME_RADIUS_M,
                star: false,
            },
            Sphere {
                id: "star".into(),
                sys: 0,
                center: System::star_from_home(start.clock),
                radius: STAR_RADIUS_M,
                star: true,
            },
        ];
        for placed in system.placed(start.clock) {
            let body = &system.bodies[placed.index];
            bodies.push(Sphere {
                id: body.id.clone(),
                sys: 0,
                center: placed.position_m,
                radius: body.reach_m(),
                star: false,
            });
        }
        let find = |bodies: &[Sphere], id: &str| {
            bodies.iter().position(|b| b.id == id).expect("in catalog")
        };
        // Chloe is no longer flown by (design 29), but Sequoia's landing still
        // leans the way it lies, so nothing on Sequoia moves.
        let (sequoia, chloe) = (find(&bodies, "sequoia"), find(&bodies, "chloe"));
        // Sequoia's landing: up toward the way in, turned toward the star (M41's faceSun)
        let seq = &bodies[sequoia];
        let din = (seq.center - DVec3::ZERO).normalize();
        let dn = (bodies[chloe].center - seq.center).normalize();
        let (u, _, _) = frame_of(din, dn, normal);
        let to_sun = (bodies[1].center - seq.center).normalize();
        let (u, t, z) = frame_from_up((u * 0.5 + to_sun * 0.8).normalize(), dn, normal);
        let sq = &worlds.sequoia;
        let mut landings = vec![Landing {
            id: "sequoia".into(),
            kit: sq.kit.clone(),
            generator: sq.generator,
            sys: 0,
            center: seq.center,
            radius: seq.radius,
            u,
            t,
            z,
            over_m: sq.over_m,
            length_m: sq.length_m,
            speed_m_s: sq.speed_m_s,
            kit_below_m: sq.kit_below_m,
            air_rgb: sq.air_rgb,
            sky_rgb: sq.sky_rgb,
            night: false,
            rings_pass: None,
            flyby: None,
            sight_x_m: None,
            star: 1,
            star_rgb: (1.0, 0.95, 0.82),
            star_lux: 15_000.0,
            t_app: 0.0,
            t_low: 0.0,
            t_end: 0.0,
            crossings: Vec::new(),
        }];
        // The far systems: each star's system a light-year hop from the last, its world at the
        // origin, its star at the time of day M41 gives it.
        let mut systems = vec![DVec3::ZERO];
        for (i, f) in worlds.far.iter().enumerate() {
            let sys = i + 1;
            let toward = v3(f.toward).normalize();
            systems.push(systems[sys - 1] + toward * (f.ly * LIGHT_YEAR_M));
            let (u, t, z) = frame_of(toward, v3(f.next).normalize(), normal);
            let a = f.star_deg.to_radians();
            let star_at = (u * a.cos() + z * a.sin()) * f.star_m;
            bodies.push(Sphere {
                id: f.id.clone(),
                sys,
                center: DVec3::ZERO,
                radius: f.radius_m,
                star: false,
            });
            bodies.push(Sphere {
                id: format!("{}_star", f.id),
                sys,
                center: star_at,
                radius: f.star_radius_m,
                star: true,
            });
            landings.push(Landing {
                id: f.id.clone(),
                kit: f.kit.clone(),
                generator: f.generator,
                sys,
                center: DVec3::ZERO,
                radius: f.radius_m,
                u,
                t,
                z,
                over_m: f.over_m,
                length_m: f.length_m,
                speed_m_s: f.speed_m_s,
                kit_below_m: f.kit_below_m,
                air_rgb: f.air_rgb,
                sky_rgb: f.sky_rgb,
                night: f.night,
                rings_pass: f
                    .rings_pass
                    .map(|p| (crate::garden_ring::Spec::shipped().orbit_m, p)),
                flyby: None,
                sight_x_m: f.sight_x_m,
                star: bodies.len() - 1,
                star_rgb: f.star_rgb,
                star_lux: f.star_lux,
                t_app: 0.0,
                t_low: 0.0,
                t_end: 0.0,
                crossings: Vec::new(),
            });
        }
        let mut plan = vec![
            Plan::Orbit {
                a1: 75.0,
                r0: HOVER_M,
                r1: 2_100.0,
                v0: 16.0,
                v1: 620.0,
            },
            Plan::Land {
                world: 0,
                dt_in: 12.0,
                pee: true,
            },
        ];
        for world in 1..landings.len() {
            plan.push(Plan::Land {
                world,
                dt_in: 12.0,
                pee: false,
            });
        }
        let to_sys = |systems: &[DVec3], from: usize, p: DVec3, to: usize| {
            if from == to {
                p
            } else {
                p + (systems[from] - systems[to])
            }
        };
        // M41's `landing`: in from 3.5 radii, leaning back along the kit, and out the same
        let run = |l: &Landing, k: f64| l.center + (l.u + l.t * k).normalize() * (l.radius * 3.5);
        let up = start.camp_up.normalize();
        let hover = up * (start.ground_m + HOVER_M);
        let mut waypoints = vec![Waypoint {
            t: 0.0,
            sys: 0,
            p: hover,
            v: 1.0,
        }];
        let mut chapters = vec![(HOME.to_string(), 0.0)];
        let (mut orbit, mut pee) = ((0.0, 0.0), (0.0, 0.0));
        let spot = v3(sq.spot);
        let mut tt = 0.0;
        let anchor = |item: &Plan, landings: &[Landing]| match item {
            Plan::Orbit { .. } => Place {
                sys: 0,
                p: DVec3::ZERO,
            },
            Plan::Land { world, .. } => Place {
                sys: landings[*world].sys,
                p: run(&landings[*world], -0.7),
            },
        };
        for i in 0..plan.len() {
            let last = *waypoints.last().expect("one");
            let mut push = |tt: &mut f64, dt: f64, sys: usize, p: DVec3, v: f64| {
                *tt += dt;
                waypoints.push(Waypoint { t: *tt, sys, p, v });
            };
            match plan[i] {
                Plan::Orbit { a1, r0, r1, v0, v1 } => {
                    let next = anchor(&plan[i + 1], &landings);
                    let toward = to_sys(&systems, next.sys, next.p, 0) - hover;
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
                        last.p,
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
                        push(&mut tt, dt / scale, 0, p, v * scale);
                    }
                    orbit.1 = tt;
                }
                Plan::Land {
                    world,
                    dt_in,
                    pee: stop,
                } => {
                    let w = landings[world].clone();
                    chapters.push((w.id.clone(), tt));
                    let top = w.center + w.u * (w.radius + w.over_m);
                    let slow = 0.15 * w.radius;
                    push(&mut tt, dt_in, w.sys, run(&w, -0.7), slow);
                    landings[world].t_app = tt;
                    let low = top - w.t * (w.length_m / 2.0);
                    let mut down = 8.0;
                    if let Some((r, pass)) = w.rings_pass {
                        // design 34: a station where the line down crosses the
                        // rings' circle, and the way down past it close alongside
                        let a = run(&w, -0.7) - w.center;
                        let d = low - w.center - a;
                        // |a + d s| = r, the nearer root in 0..1
                        let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - r * r);
                        let disc = qb * qb - 4.0 * qa * qc;
                        if disc > 0.0 {
                            let s = (-qb - disc.sqrt()) / (2.0 * qa);
                            if s > 0.0 && s < 1.0 {
                                let out = (a + d * s).normalize();
                                let along = (d - out * d.dot(out))
                                    .normalize_or(out.any_orthonormal_vector());
                                // the station's +Z (`garden_ring::Spec::stations`)
                                let side = along.cross(out);
                                let station = w.center + out * r;
                                let wide = side * (pass.beside_m + pass.wide_m);
                                let over =
                                    station + out * pass.above_m - along * pass.along_m + wide;
                                let beside = station + side * pass.beside_m;
                                let under =
                                    station - out * pass.above_m + along * pass.along_m + wide;
                                let leg = over.distance(beside) / pass.speed_m_s;
                                push(&mut tt, pass.in_s, w.sys, over, pass.speed_m_s);
                                let t_over = tt;
                                push(&mut tt, leg, w.sys, beside, pass.speed_m_s);
                                let t_beside = tt;
                                push(&mut tt, leg, w.sys, under, pass.speed_m_s);
                                landings[world].flyby = Some(RingFlyby {
                                    station,
                                    out,
                                    along,
                                    side,
                                    t_over,
                                    t_beside,
                                    t_under: tt,
                                });
                                down = pass.out_s;
                            }
                        }
                    }
                    push(&mut tt, down, w.sys, low, w.speed_m_s);
                    landings[world].t_low = tt;
                    if stop {
                        // design 17: it stops over the river bank and hangs there
                        let h = sq.pee_over_m;
                        let a = w.kit_point(spot.x - 1.2, spot.y + h, spot.z);
                        let b = w.kit_point(spot.x + 1.2, spot.y + h, spot.z);
                        push(&mut tt, 6.0, w.sys, a, 0.3);
                        pee.0 = tt;
                        push(&mut tt, 9.0, w.sys, b, 0.3);
                        pee.1 = tt;
                        push(
                            &mut tt,
                            6.0,
                            w.sys,
                            top + w.t * (w.length_m / 2.0),
                            w.speed_m_s,
                        );
                    } else {
                        let dt = w.length_m / w.speed_m_s;
                        push(
                            &mut tt,
                            dt,
                            w.sys,
                            top + w.t * (w.length_m / 2.0),
                            w.speed_m_s,
                        );
                    }
                    landings[world].t_end = tt;
                    let last_world = world + 1 == landings.len();
                    push(
                        &mut tt,
                        if last_world { 4.0 } else { 6.0 },
                        w.sys,
                        run(&w, 0.7),
                        slow,
                    );
                    if last_world {
                        // up and away (M41's last leg)
                        let away = w.center + (w.u + w.t * 0.7).normalize() * (w.radius * 14.0);
                        push(&mut tt, 3.0, w.sys, away, 3_000.0);
                    }
                }
            }
        }
        // design 34: every waypoint low over home lifted over its ground first,
        // so the legs between are laid between points that clear it
        let home_ground = start
            .home_generator
            .and_then(crate::planet_gen::TerrainConfig::for_version)
            .map(|cfg| (cfg, start.clock.sky_from_system().as_dquat()));
        let camp = start.camp_up.normalize();
        if let Some((cfg, turn)) = &home_ground {
            let home = &bodies[0];
            for w in waypoints.iter_mut().skip(1).filter(|w| w.sys == home.sys) {
                let r = w.p - home.center;
                if r.length() - home.radius > LOW_LEG_RADII * home.radius {
                    continue;
                }
                let floor = home_floor_at(r.normalize(), cfg, *turn, camp);
                w.p = home.center + r.normalize() * r.length().max(floor);
            }
        }
        let mut legs: Vec<Leg> = waypoints
            .windows(2)
            .map(|w| Leg::new(w[0], w[1], to_sys(&systems, w[1].sys, w[1].p, w[0].sys)))
            .collect();
        // design 34: low legs round their world's centre, over its ground
        for leg in legs.iter_mut().filter(|l| l.sa == l.sb) {
            let low = |p: DVec3| {
                bodies
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| !b.star && b.sys == leg.sa)
                    .map(|(i, b)| (i, (p - b.center).length() - b.radius))
                    .min_by(|x, y| x.1.total_cmp(&y.1))
            };
            let (Some((ia, alt_a)), Some((ib, alt_b))) = (low(leg.a), low(leg.b)) else {
                continue;
            };
            let body = &bodies[ia];
            if ia != ib || alt_a.max(alt_b) > LOW_LEG_RADII * body.radius {
                continue;
            }
            let (ra, rb) = (leg.a - body.center, leg.b - body.center);
            let mut round = Around {
                center: body.center,
                from: ra.normalize(),
                to: rb.normalize(),
                r0: ra.length(),
                r1: rb.length(),
                floor: Vec::new(),
            };
            if ia == 0
                && let Some((cfg, turn)) = &home_ground
            {
                round.floor = home_floor(&round, cfg, *turn, camp);
            }
            leg.around = Some(round);
        }
        let mut voyage = Self {
            systems,
            bodies,
            landings,
            legs,
            waypoints,
            chapters,
            duration: tt,
            pee,
            spot,
            pee_over_m: sq.pee_over_m,
            orbit,
            rig: Vec::new(),
            saucer_rig: Vec::new(),
        };
        // the kits' hand-overs by height, as M41's `watch`, every 0.04 s
        for k in 0..voyage.landings.len() {
            let (sys, c, r, below_m) = {
                let l = &voyage.landings[k];
                (l.sys, l.center, l.radius, l.kit_below_m)
            };
            let mut crossings = Vec::new();
            let mut prev: Option<bool> = None;
            let mut t = 0.0;
            while t <= voyage.duration {
                let s = voyage.ship_at(t);
                let below = s.sys == sys && s.p.distance(c) - r < below_m;
                if prev != Some(below) {
                    crossings.push((t, below));
                }
                prev = Some(below);
                t += 0.04;
            }
            voyage.landings[k].crossings = crossings;
        }
        // The leg's own up, for far from every body (design 10, "The camera never flips"):
        // square to the line, turning about it from the up it left with to the one it
        // arrives with.
        let ups: Vec<(DVec3, DVec3)> = voyage
            .legs
            .iter()
            .map(|l| {
                let a = Place { sys: l.sa, p: l.a };
                let b = Place { sys: l.sb, p: l.b };
                (voyage.env(a).0, voyage.env(b).0)
            })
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

    /// A place in another system's frame.
    pub fn to_sys(&self, at: Place, sys: usize) -> DVec3 {
        if at.sys == sys {
            at.p
        } else {
            at.p + (self.systems[at.sys] - self.systems[sys])
        }
    }

    /// When the saucer leaves one star system for the next, s (M41's
    /// `star_jump` moments: the start of each leg between two systems).
    pub fn jumps(&self) -> Vec<f64> {
        self.legs
            .iter()
            .filter(|l| l.sa != l.sb)
            .map(|l| l.t0)
            .collect()
    }

    /// The legs' speeds, checked as M41 does: none needs less than 1.5.
    pub fn slack(&self) -> f64 {
        self.legs
            .iter()
            .map(Leg::slack)
            .fold(f64::INFINITY, f64::min)
    }

    /// The chapter's start, s, by id.
    pub fn chapter(&self, id: &str) -> Option<f64> {
        self.chapters.iter().find(|c| c.0 == id).map(|c| c.1)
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

    /// The saucer's place at time `t`.
    pub fn ship_at(&self, t: f64) -> Place {
        let t = t.clamp(0.0, self.duration);
        let i = self.leg_index(t);
        let blend = |j: usize, tw: f64| {
            let w = self.window(j);
            if w == 0.0 || (t - tw).abs() >= w {
                return None;
            }
            let sys = self.waypoints[j].sys;
            let a = self.to_sys(self.legs[j - 1].at(t), sys);
            let b = self.to_sys(self.legs[j].at(t), sys);
            Some(Place {
                sys,
                p: a.lerp(b, ease((t - tw + w) / (2.0 * w))),
            })
        };
        let leg = &self.legs[i];
        blend(i, leg.t0)
            .or_else(|| blend(i + 1, leg.t1))
            .unwrap_or_else(|| leg.at(t))
    }

    /// The heading: the direction of travel averaged over the seconds round
    /// `t`, so the camera turns smoothly.
    pub fn forward_at(&self, t: f64) -> DVec3 {
        let sys = self.ship_at(t).sys;
        let mut f = DVec3::ZERO;
        for k in -4_i32..=4 {
            let s = t + f64::from(k) * 0.2;
            let d =
                self.to_sys(self.ship_at(s + 0.02), sys) - self.to_sys(self.ship_at(s - 0.02), sys);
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

    /// The up of the bodies near a place (weighted so it turns as one takes
    /// over), the nearest body that is not a star, and the height over it.
    fn env(&self, at: Place) -> (DVec3, Option<usize>, f64) {
        let mut up = DVec3::ZERO;
        let (mut near, mut alt) = (None, f64::INFINITY);
        for (i, b) in self
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.sys == at.sys)
        {
            let r = at.p - b.center;
            let d = r.length();
            up += r / d * (b.radius / d).powi(6);
            if !b.star && d - b.radius < alt {
                alt = d - b.radius;
                near = Some(i);
            }
        }
        let up = if up.length_squared() < 1e-60 || !up.is_finite() {
            DVec3::Y
        } else {
            up.normalize()
        };
        (up, near, alt)
    }

    /// The nearest body that is not a star, and the height over it.
    pub fn nearest(&self, at: Place) -> Option<(&Sphere, f64)> {
        let (_, near, alt) = self.env(at);
        near.map(|i| (&self.bodies[i], alt))
    }

    fn leg_up(&self, t: f64) -> DVec3 {
        let leg = &self.legs[self.leg_index(t)];
        let s = ease((((t - leg.t0) / (leg.t1 - leg.t0) - 0.2) / 0.6).clamp(0.0, 1.0));
        about(leg.u0, leg.dir, leg.roll * s)
    }

    /// How far from everything: 0 within four radii of a body or a star,
    /// 1 past twenty.
    fn deep(&self, at: Place) -> f64 {
        let m = self
            .bodies
            .iter()
            .filter(|b| b.sys == at.sys)
            .map(|b| (at.p.distance(b.center) - b.radius) / b.radius)
            .fold(f64::INFINITY, f64::min);
        ease(((m - 4.0) / 16.0).clamp(0.0, 1.0))
    }

    /// The orbit's framing, weighted in over its first seconds and out over
    /// its last 3: level behind the saucer at first, looking down as it climbs.
    fn orbit_weight(&self, t: f64) -> f64 {
        let (a, b) = self.orbit;
        ease(((t - a - 2.0) / 14.0).clamp(0.0, 1.0)) * ease(((b - t) / 3.0).clamp(0.0, 1.0))
    }

    /// The pee stop's framing (design 17): down on the bank behind Quo.
    pub fn pee_weight(&self, t: f64) -> f64 {
        let (a, b) = self.pee;
        ease(((t - a + 1.5) / 2.5).clamp(0.0, 1.0)) * ease(((b + 0.5 - t) / 2.5).clamp(0.0, 1.0))
    }

    /// A sight's framing (design 29): over a world's low run with a sight,
    /// eased in over 2.5 s from a second before the run and out over its
    /// end; the landing and its weight.
    fn sight_weight(&self, t: f64) -> Option<(&Landing, f64)> {
        self.landings
            .iter()
            .filter(|l| l.sight_x_m.is_some())
            .map(|l| {
                let w = ease(((t - l.t_low + 1.0) / 2.5).clamp(0.0, 1.0))
                    * ease(((l.t_end + 1.5 - t) / 2.5).clamp(0.0, 1.0));
                (l, w)
            })
            .find(|(_, w)| *w > 0.0)
    }

    /// A garden ring's fly-by's framing (design 34): eased in over
    /// `frame_ease_s` up to the saucer's coming over the station's plane,
    /// and out from its going under it; the landing, the fly-by and the
    /// weight.
    fn flyby_weight(&self, t: f64) -> Option<(&Landing, &RingFlyby, f64)> {
        self.landings
            .iter()
            .filter_map(|l| {
                let f = l.flyby.as_ref()?;
                let ease_s = l.rings_pass?.1.frame_ease_s;
                let w = ease(((t - f.t_over + ease_s) / ease_s).clamp(0.0, 1.0))
                    * ease(((f.t_under + ease_s - t) / ease_s).clamp(0.0, 1.0));
                Some((l, f, w))
            })
            .find(|(_, _, w)| *w > 0.0)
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
        let over = self
            .landings
            .iter()
            .filter(|l| l.sys == s.sys)
            .map(|l| l.kit_weight(t))
            .fold(0.0, f64::max);
        let mut off = -fw * back + up * 6.0;
        let mut look = fw * (6.0 + 10.0 * over) + up * (-16.0 * over);
        let ow = self.orbit_weight(t);
        if ow > 0.0 {
            off = off.lerp(up * 70.0 - fw * 45.0, ow);
            look = look.lerp(up * -260.0 + fw * 90.0, ow);
        }
        // a sight: above and behind the saucer, looking down at it below
        if let Some((l, sw)) = self.sight_weight(t)
            && s.sys == l.sys
        {
            let at = l.kit_point(l.sight_x_m.unwrap_or(0.0), 0.0, 0.0) - s.p;
            // nearer for a lower run: Solaria's 50 m at the full distance
            let k = (l.over_m / 50.0).clamp(0.4, 1.0);
            off = off.lerp((-fw * SIGHT_BACK_M + up * SIGHT_UP_M) * k, sw);
            // between the two, so the saucer stays in frame over it
            look = look.lerp(at * 0.4, sw);
        }
        // a garden ring's fly-by (design 34): the camera over the station's
        // plane on the saucer's side, looking from the saucer toward the hub,
        // the ring large with the planet behind it
        if let Some((l, f, rw)) = self.flyby_weight(t)
            && s.sys == l.sys
            && let Some((_, pass)) = l.rings_pass
        {
            let cam = f.station + f.out * pass.cam_up_m + f.side * pass.cam_side_m;
            off = off.lerp(cam - s.p, rw);
            look = look.lerp((f.station - s.p) * pass.look_share, rw);
        }
        let pw = self.pee_weight(t);
        if pw > 0.0 && s.sys == self.landings[0].sys {
            let w = &self.landings[0];
            let q = self.spot;
            off = off.lerp(w.kit_point(q.x + 1.5, q.y + 8.0, q.z + 6.5) - s.p, pw);
            look = look.lerp(w.kit_point(q.x, q.y + 0.8, q.z - 1.5) - s.p, pw);
        }
        Target { up, off, look }
    }

    /// The rig, in fixed steps from the start (M41's `RIG`).
    fn build_rig(&mut self) {
        let max_swing = SWING_DEG_S.to_radians() / RIG_HZ;
        let max_roll = ROLL_DEG_S.to_radians() / RIG_HZ;
        // design 34: each turn's rate per step, eased up to its cap and down
        let (swing_acc, roll_acc) = (
            max_swing / (RIG_EASE_S * RIG_HZ),
            max_roll / (RIG_EASE_S * RIG_HZ),
        );
        let close = RIG_CLOSE_PER_S / RIG_HZ;
        let (mut swing_w, mut roll_w) = (0.0_f64, 0.0_f64);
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
                let want = (d.angle_between(dt) * close).min(max_swing);
                swing_w += (want - swing_w).clamp(-swing_acc, swing_acc);
                d = turn_toward(d, dt, swing_w.max(0.0));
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
                let want = if q.length() > 0.3 {
                    let q = q.normalize();
                    let angle = up.cross(q).dot(v).atan2(up.dot(q));
                    (angle * close).clamp(-max_roll, max_roll)
                } else {
                    0.0
                };
                roll_w += (want - roll_w).clamp(-roll_acc, roll_acc);
                up = about(up, v, roll_w);
            }
            view = v;
            rig.push(RigKey { d, dist, look, up });
        }
        self.rig = rig;
        // design 34: the saucer's own turn, eased in and out the same way
        let max_turn = SAUCER_TURN_DEG_S.to_radians() / RIG_HZ;
        let turn_acc = max_turn / (RIG_EASE_S * RIG_HZ);
        let mut keys = Vec::with_capacity(steps + 1);
        let (mut q, mut w) = (self.saucer_wants(0.0).1, 0.0_f64);
        for n in 0..=steps {
            let want = self.saucer_wants(n as f64 / RIG_HZ).1;
            let want = if want.dot(q) < 0.0 { -want } else { want };
            let angle = q.angle_between(want);
            let rate = (angle * close).min(max_turn);
            w += (rate - w).clamp(-turn_acc, turn_acc);
            if angle > 1e-9 {
                q = q.slerp(want, (w.max(0.0) / angle).min(1.0)).normalize();
            }
            keys.push(q);
        }
        self.saucer_rig = keys;
    }

    /// The camera at time `t`: the saucer's place, the camera's offset from
    /// it, the way it looks and its up.
    fn camera_parts(&self, t: f64) -> (Place, DVec3, DVec3, DVec3) {
        let x = t.clamp(0.0, self.duration) * RIG_HZ;
        let i = (x.floor() as usize).min(self.rig.len() - 2);
        let f = x - i as f64;
        let (a, b) = (self.rig[i], self.rig[i + 1]);
        let s = self.ship_at(t);
        let d = a.d.lerp(b.d, f).normalize();
        let mut rel = d * mix(a.dist, b.dist, f);
        if let (_, Some(near), _) = self.env(s) {
            let body = &self.bodies[near];
            let cam = s.p + rel;
            let r = cam.distance(body.center);
            let least = body.radius + 8.0;
            if r < least {
                rel = body.center + (cam - body.center).normalize() * least - s.p;
            }
        }
        let look = a.look.lerp(b.look, f);
        let v = (look - rel).normalize();
        let up = a.up.lerp(b.up, f);
        let up = (up - v * up.dot(v)).normalize();
        (s, rel, v, up)
    }

    /// What the camera sees at time `t`.
    pub fn view_at(&self, t: f64) -> View {
        let (ship, rel, v, up) = self.camera_parts(t);
        View {
            ship,
            eye_from_ship: rel,
            look: looking(v, up),
        }
    }

    /// The camera at time `t`: its place and orientation (looking down its
    /// -Z with its +Y up).
    pub fn camera_at(&self, t: f64) -> (Place, DQuat) {
        let view = self.view_at(t);
        (view.eye(), view.look)
    }

    /// The saucer at time `t`: its place and orientation (its +Y its up).
    /// Its up is the ground's near a surface and turns to the camera's by
    /// orbit height (design 13), so between worlds its belly faces the
    /// bottom of the screen; the camera's up turns at a capped rate, so the
    /// saucer never flips.
    pub fn saucer_at(&self, t: f64) -> (Place, DQuat) {
        let s = self.ship_at(t);
        if self.saucer_rig.len() < 2 {
            return self.saucer_wants(t);
        }
        let x = t.clamp(0.0, self.duration) * RIG_HZ;
        let i = (x.floor() as usize).min(self.saucer_rig.len() - 2);
        let (a, b) = (self.saucer_rig[i], self.saucer_rig[i + 1]);
        (s, a.slerp(b, x - i as f64).normalize())
    }

    /// Where the saucer wants to point at `t`, before its turn is eased
    /// (design 34): its up the ground's near a surface, turning to the
    /// camera's by orbit height, its nose along the heading.
    fn saucer_wants(&self, t: f64) -> (Place, DQuat) {
        let (s, _, _, cam_up) = self.camera_parts(t);
        let (env_up, _, _) = self.env(s);
        // the least of every body's weight, so it does not jump when the nearest changes
        let k = self
            .bodies
            .iter()
            .filter(|b| !b.star && b.sys == s.sys)
            .map(|b| {
                ease(
                    (((s.p.distance(b.center) - b.radius) / b.radius - 0.08) / 1.3).clamp(0.0, 1.0),
                )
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

    /// When the camera is near each landing's world, `[from, to)` s into the
    /// voyage, landing order: within [`VISIT_RADII`] of its radius. While it
    /// is, the engine's planet is that world (design 23t).
    pub fn visits(&self) -> Vec<(f64, f64)> {
        self.landings
            .iter()
            .map(|l| {
                let near = |t: f64| {
                    let eye = self.view_at(t).eye();
                    eye.sys == l.sys && eye.p.distance(l.center) < VISIT_RADII * l.radius
                };
                let (mut from, mut to) = (l.t_low, l.t_low);
                while from > 0.0 && near(from - 0.05) {
                    from -= 0.05;
                }
                while to < self.duration && near(to) {
                    to += 0.05;
                }
                (from, to)
            })
            .collect()
    }

    /// When the camera leaves Tenebris's neighbourhood, s into the voyage
    /// (as [`Self::visits`]).
    pub fn leaves_home(&self) -> f64 {
        let home = &self.bodies[0];
        let mut t = 0.0;
        while t < self.duration {
            let eye = self.view_at(t).eye();
            if eye.sys != 0 || eye.p.distance(home.center) >= VISIT_RADII * home.radius {
                return t;
            }
            t += 0.05;
        }
        self.duration
    }

    /// The world the engine's planet should be at `t` into the voyage:
    /// `None` for Tenebris until the camera leaves it, then each landing's
    /// from the moment the camera leaves the last world, so it is built
    /// ahead during the crossing (the owner's "warm up the LOD stuff").
    pub fn world_wanted(&self, t: f64, visits: &[(f64, f64)], leaves_home: f64) -> Option<usize> {
        if t < leaves_home {
            return None;
        }
        visits
            .iter()
            .position(|&(_, to)| t < to)
            .or(Some(visits.len().saturating_sub(1)))
    }

    /// The star's light the saucer sees at `t`, per channel (design 31):
    /// past the nearest world of the system it is in and that world's air
    /// (`eclipse::sun_seen`; Tenebris's air and each landing's with air are
    /// a shell of a fifth of its radius, as the sky draws them), 1 for the
    /// whole disc above the air. From its own place on the route, in its
    /// system's frame.
    pub fn sun_on_saucer_rgb(&self, t: f64) -> [f64; 3] {
        let (at, _) = self.saucer_at(t);
        let Some(star) = self.bodies.iter().find(|b| b.star && b.sys == at.sys) else {
            return [1.0; 3];
        };
        let Some(world) = self
            .bodies
            .iter()
            .filter(|b| !b.star && b.sys == at.sys)
            .min_by(|a, b| {
                (a.center - at.p)
                    .length()
                    .total_cmp(&(b.center - at.p).length())
            })
        else {
            return [1.0; 3];
        };
        let aired = world.id == self.bodies[0].id
            || self
                .landings
                .iter()
                .any(|l| l.id == world.id && l.air_rgb.is_some());
        let air = aired.then(|| crate::eclipse::Air::of_shell(world.radius, 0.2));
        let to_star = star.center - at.p;
        let d = to_star.length();
        let disc = (star.radius / d.max(star.radius)).asin();
        crate::eclipse::sun_seen_from(
            at.p,
            world.center,
            world.radius,
            air.as_ref(),
            to_star / d.max(1e-9),
            disc,
        )
    }

    /// The share of Aubade's star the saucer sees at `t` past Tenebris
    /// (design 23l): 0 in its umbra, soft through the penumbra, 1 in full
    /// sun; 1 in another system, whose worlds cast no shadow yet. From its
    /// own place on the route, in the system frame.
    pub fn sun_on_saucer(&self, t: f64) -> f64 {
        let (at, _) = self.saucer_at(t);
        if at.sys != 0 {
            return 1.0;
        }
        let star = self.bodies.iter().find(|b| b.star && b.sys == 0);
        let home = &self.bodies[0];
        match star {
            Some(star) => crate::system::sunlight_past(at.p, home.center, home.radius, star.center),
            None => 1.0,
        }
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

    /// The home world the tests fly over: Tenebris's current generator.
    const HOME_VERSION: u32 = 16;

    /// A start at a camp on home's real ground (design 34), its up given in
    /// the planet's frame and carried into the system's.
    fn start_at(clock: Clock, up_planet: DVec3) -> Start {
        let cfg = crate::planet_gen::TerrainConfig::for_version(HOME_VERSION).unwrap();
        let alt = crate::planet_gen::surface_altitude(&cfg, up_planet.normalize().as_vec3());
        Start {
            clock,
            camp_up: clock.sky_from_system().as_dquat().inverse() * up_planet.normalize(),
            ground_m: f64::from(cfg.radius_m) + f64::from(alt.max(0.0)) + 12.0,
            home_generator: Some(HOME_VERSION),
        }
    }

    fn voyage() -> Voyage {
        // the camp: a point on the planet, its up carried into the system frame
        let up_planet = DVec3::new(0.3, 0.8, -0.2).normalize();
        Voyage::new(&System::shipped(), start_at(Clock::at(0, 22.0), up_planet))
    }

    /// The saucer climbs out of a night camp in Tenebris's shadow and
    /// comes into the sun through the penumbra (design 23l, 23u): the
    /// factor at its own route places, not at a camera's or a parked one.
    #[test]
    fn the_saucer_leaves_the_night_side_through_the_penumbra() {
        let clock = Clock::at(0, 0.5);
        // a camp under the night sky: its up a little off the anti-sun
        let anti = -System::star_from_home(clock).normalize();
        let camp_up = (anti + DVec3::new(0.1, 0.2, 0.0)).normalize();
        let v = Voyage::new(
            &System::shipped(),
            Start {
                clock,
                camp_up,
                ground_m: HOME_RADIUS_M + 12.0,
                home_generator: None,
            },
        );
        let lit: Vec<f64> = (0..=600)
            .map(|i| v.sun_on_saucer(f64::from(i) * 0.1))
            .collect();
        assert!(lit[0] < 1e-9, "dark over the night camp: {}", lit[0]);
        assert!(lit[50] < 1e-9, "still dark 5 s up: {}", lit[50]);
        let first_light = lit
            .iter()
            .position(|l| *l > 0.0)
            .expect("it reaches the sun");
        let full = lit
            .iter()
            .position(|l| *l > 0.999)
            .expect("it reaches full sun");
        assert!(
            full > first_light + 2,
            "through a penumbra: {first_light} to {full}"
        );
        assert!(
            lit[first_light..full]
                .windows(2)
                .all(|w| w[1] >= w[0] - 1e-6),
            "it brightens without flicker"
        );
        assert!(lit[600] > 0.999, "in the sun a minute out: {}", lit[600]);
    }

    /// The engine's planet is each world while the camera is near it, and
    /// the next is built during the crossing before it (design 23t): the
    /// visits come in order, never overlap, and each has a crossing ahead
    /// of it to build in.
    #[test]
    fn each_world_is_visited_in_turn_with_a_crossing_to_build_it_in() {
        let v = voyage();
        let visits = v.visits();
        let home = v.leaves_home();
        eprintln!("leaves home {home:.1}, visits {visits:.1?}");
        assert_eq!(visits.len(), v.landings.len());
        let mut last = home;
        for (k, &(from, to)) in visits.iter().enumerate() {
            assert!(from < v.landings[k].t_low && v.landings[k].t_low < to);
            assert!(
                from - last >= 2.0,
                "world {k}: {:.1} s to build",
                from - last
            );
            last = to;
            assert_eq!(v.world_wanted(from - 0.5, &visits, home), Some(k));
            assert_eq!(v.world_wanted(to - 0.5, &visits, home), Some(k));
        }
        assert_eq!(v.world_wanted(home - 0.5, &visits, home), None);
    }

    /// Each world's run comes down on land under its flight, in daylight
    /// as the landing's (the star onto the planet frame's sun).
    #[test]
    fn each_landing_comes_down_on_its_own_ground() {
        let v = voyage();
        let suns = [
            DVec3::new(0.3, 0.5, -0.8),
            DVec3::new(-0.9, 0.1, 0.2),
            DVec3::new(0.1, -0.7, 0.6),
            DVec3::new(0.0, 0.2, 1.0),
            DVec3::new(0.6, 0.6, 0.5),
        ];
        for (sun, l) in suns
            .iter()
            .flat_map(|s| v.landings.iter().map(move |l| (s.normalize(), l)))
        {
            let cfg = crate::planet_gen::TerrainConfig::for_generator(l.generator).unwrap();
            let spot = (l.id == "sequoia").then_some(v.spot);
            let (turn, lift) = l.planet_frame(v.bodies[l.star].center, sun, &cfg, spot);
            let star = (v.bodies[l.star].center - l.center).normalize();
            assert!(
                (turn * star).angle_between(sun) < 31f64.to_radians(),
                "{}: its star is the sun, give or take its time of day",
                l.id
            );
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for i in 0..=20 {
                let x = -l.length_m / 2.0 + l.length_m * f64::from(i) / 20.0;
                let p = turn * (l.kit_point(x, 0.0, 0.0) - l.center);
                let h = crate::planet_gen::surface_altitude(&cfg, p.normalize().as_vec3());
                low = low.min(h);
                high = high.max(h);
            }
            eprintln!(
                "{}: ground {low:.1} to {high:.1}, lift {lift:.1}, under {}",
                l.id, l.over_m
            );
            assert!(low > 0.0, "{}: on land", l.id);
            assert!(
                f64::from(high) - lift < l.over_m - 10.0,
                "{}: the flight over the ground",
                l.id
            );
        }
    }

    /// Sequoia's pee break is at the water's edge (design 29, design 42),
    /// checked on what the game draws (`drawn_at`, the finest cell each
    /// point falls in): his cell dry land with his feet on its top, the
    /// cells behind him dry, his trickle's cell water at most
    /// two metres under his feet, water in front of him, at every time of day. The sun the
    /// take of 2026-12-03 found no stream for (design 42) is one of them.
    #[test]
    fn the_pee_break_is_at_the_waters_edge() {
        let v = voyage();
        let l = &v.landings[0];
        let cfg = crate::planet_gen::TerrainConfig::for_generator(l.generator).unwrap();
        let star = (v.bodies[l.star].center - l.center).normalize();
        let mut suns = vec![DVec3::new(-0.764, 0.347, 0.544)];
        for i in 0..12 {
            for j in 0..6 {
                let th = f64::from(i) * 30f64.to_radians();
                let ph = (f64::from(j) * 30.0 - 75.0).to_radians();
                suns.push(DVec3::new(
                    th.cos() * ph.cos(),
                    ph.sin(),
                    th.sin() * ph.cos(),
                ));
            }
        }
        let (mut rivers, mut slowest) = (0, 0.0_f64);
        let (mut treed, mut first) = (0, true);
        for sun in suns {
            let sun = sun.normalize();
            let began = std::time::Instant::now();
            let (turn, lift) = l
                .pee_frame(v.bodies[l.star].center, sun, &cfg, v.spot)
                .unwrap_or_else(|| panic!("no water's edge for the sun at {sun:.3}"));
            slowest = slowest.max(began.elapsed().as_secs_f64());
            let at = |x: f64, z: f64| {
                (turn * (l.kit_point(v.spot.x + x, 0.0, v.spot.z + z) - l.center))
                    .normalize()
                    .as_vec3()
            };
            assert!((turn * star).angle_between(sun) <= (PEE_TILT_DEG + 0.5).to_radians());
            let (ground, wet) = drawn_at(&cfg, at(0.0, 0.0));
            assert!(wet.is_none(), "{sun:.3}: dry under him");
            assert!(ground >= cfg.sea_level_m, "{sun:.3}: over the sea");
            assert!(
                (lift + v.spot.y - f64::from(ground)).abs() < 1e-6,
                "{sun:.3}: his feet on his cell's top"
            );
            for x in [-1.5, 0.0, 1.5] {
                for z in [1.5, 3.0] {
                    assert!(drawn_at(&cfg, at(x, z)).1.is_none(), "{sun:.3}: dry behind");
                }
            }
            let splash = at(0.0, -PEE_SPLASH_M);
            let top = drawn_at(&cfg, splash)
                .1
                .unwrap_or_else(|| panic!("{sun:.3}: the trickle lands on dry ground"));
            assert!(
                (0.0..=PEE_DROP_M as f32).contains(&(ground - top))
                    && pee_drop(l, turn, &cfg, v.spot) == Some(f64::from(ground - top)),
                "{sun:.3}: the water {} m under him",
                ground - top
            );
            let ahead = [
                (0.0, -3.0),
                (-1.5, -3.0),
                (1.5, -3.0),
                (0.0, -4.5),
                (0.0, -6.0),
            ]
            .into_iter()
            .filter(|&(x, z)| drawn_at(&cfg, at(x, z)).1.is_some())
            .count();
            assert!(ahead >= 2, "{sun:.3}: water in front of him");
            let river = crate::rivers::flood_top(&cfg, splash).is_some();
            rivers += usize::from(river);
            // design 49: no tree round the camera or between it and him
            let trees = pee_view_trees(l, turn, &cfg, v.spot);
            treed += usize::from(trees > 0);
            if first {
                assert_eq!(trees, 0, "the take's sun: a tree in the pee shot");
                first = false;
            }
            eprintln!(
                "{sun:.3}: {} {:.0} m up, {ahead} of 5 ahead wet, {trees} trees by the camera, in {:.0} ms",
                if river { "river bank" } else { "beach" },
                ground,
                began.elapsed().as_secs_f64() * 1e3
            );
        }
        eprintln!(
            "{rivers} river banks of 73, {treed} with a tree by the camera, slowest {:.0} ms",
            slowest * 1e3
        );
        assert!(treed <= 3, "{treed} of 73 suns put a tree in the pee shot");
    }

    /// Necromoria's run passes over its densest ruins and Solaria's over a
    /// farm's hamlet with its aqueduct and windmill (design 29), the sight
    /// exactly at its point of the run, for any time of day.
    #[test]
    fn the_runs_pass_over_their_sights() {
        let v = voyage();
        for id in ["necromoria", "solaria"] {
            let l = v.landings.iter().find(|l| l.id == id).unwrap();
            let cfg = crate::planet_gen::TerrainConfig::for_generator(l.generator).unwrap();
            for sun in [
                DVec3::new(0.3, 0.5, -0.8),
                DVec3::new(-0.9, 0.1, 0.2),
                DVec3::new(0.0, 0.2, 1.0),
            ] {
                let began = std::time::Instant::now();
                let star = v.bodies[l.star].center;
                let a = (star - l.center).normalize();
                let m0 = (l.kit_point(l.sight_x_m.unwrap_or(0.0), 0.0, 0.0) - l.center).normalize();
                let b = sun.normalize();
                let reach = |d: glam::Vec3| {
                    (a.angle_between(m0) - b.angle_between(d.as_dvec3())).abs()
                        <= 30f64.to_radians()
                };
                let targets = run_targets(l.generator, &cfg, reach);
                assert!(!targets.is_empty(), "{id}: sights");
                let (turn, _) = l
                    .planet_frame_at(star, b, &cfg, &targets)
                    .unwrap_or_else(|| panic!("{id}: over a sight"));
                let at = (turn * m0).as_vec3();
                let near = targets
                    .iter()
                    .map(|t| crate::sites::arc_m(*t, at, cfg.radius_m))
                    .fold(f32::MAX, f32::min);
                assert!(near < 1.0, "{id}: {near} m off");
                assert!((turn * a).angle_between(b) <= 30.5f64.to_radians());
                assert!(
                    b.dot(at.as_dvec3()) >= 8f64.to_radians().sin() - 1e-6,
                    "{id}: in daylight"
                );
                eprintln!(
                    "{id}: {} sights, in {:.0} ms",
                    targets.len(),
                    began.elapsed().as_secs_f64() * 1e3
                );
            }
        }
    }

    #[test]
    fn every_leg_can_keep_its_speeds() {
        let v = voyage();
        assert!(v.slack() >= 1.5, "slack {}", v.slack());
        assert!(v.legs.len() > 20);
    }

    /// Clear of every body by a fifth of its radius, but the worlds it comes
    /// down to, over which it flies low and never under 10 m; the camp's lift
    /// off starts 13 m over the ground.
    #[test]
    fn the_route_passes_every_body_without_entering_it() {
        let v = voyage();
        let (_, orbit_end) = v.orbit;
        let landed: Vec<(usize, &str)> =
            v.landings.iter().map(|l| (l.sys, l.id.as_str())).collect();
        let mut t = 0.0;
        while t <= v.duration {
            let s = v.ship_at(t);
            assert!(s.p.is_finite(), "at {t}");
            for b in v.bodies.iter().filter(|b| b.sys == s.sys) {
                let d = s.p.distance(b.center);
                let least = if b.id == HOME {
                    if t > orbit_end + 1.0 {
                        b.radius * 1.2
                    } else {
                        b.radius + 10.0
                    }
                } else if landed.contains(&(b.sys, b.id.as_str())) {
                    b.radius + 10.0
                } else {
                    b.radius * 1.2
                };
                assert!(
                    d > least,
                    "inside {} at {t:.2}: {:.0} m over",
                    b.id,
                    d - b.radius
                );
            }
            t += 0.02;
        }
    }

    #[test]
    fn the_camera_never_turns_more_than_six_degrees_a_frame() {
        let v = voyage();
        let frames = (v.duration * 60.0).ceil() as usize;
        let (mut last_q, mut last_up) = (v.camera_at(0.0).1, v.saucer_at(0.0).1);
        let mut worst = (0.0_f64, 0.0);
        let mut flips = (0.0_f64, 0.0);
        for n in 1..=frames {
            let t = n as f64 / 60.0;
            let (p, q) = v.camera_at(t);
            let (s, sq) = v.saucer_at(t);
            assert!(p.p.is_finite() && q.is_finite() && s.p.is_finite() && sq.is_finite());
            let turn = last_q.angle_between(q).to_degrees();
            if turn > worst.0 {
                worst = (turn, t);
            }
            // the saucer never flips either (M41: at most 3.3 degrees a frame)
            let flip = (last_up * DVec3::Y)
                .angle_between(sq * DVec3::Y)
                .to_degrees();
            if flip > flips.0 {
                flips = (flip, t);
            }
            last_q = q;
            last_up = sq;
        }
        println!(
            "worst camera turn {:.2} degrees at {:.2} s; saucer {:.2} at {:.2}",
            worst.0, worst.1, flips.0, flips.1
        );
        assert!(worst.0 < 6.0, "{:.2} degrees at {:.2} s", worst.0, worst.1);
        assert!(
            flips.0 < 6.0,
            "saucer {:.2} degrees at {:.2} s",
            flips.0,
            flips.1
        );
    }

    #[test]
    fn the_camera_stays_out_of_every_body() {
        let v = voyage();
        let mut t = 0.0;
        while t <= v.duration {
            let (p, _) = v.camera_at(t);
            for b in v.bodies.iter().filter(|b| !b.star && b.sys == p.sys) {
                assert!(
                    p.p.distance(b.center) > b.radius + 5.0,
                    "{} at {t:.2}",
                    b.id
                );
            }
            t += 0.05;
        }
    }

    /// M41 version 24's route less the ice worlds (design 29): the orbit,
    /// Sequoia landed on with the pee break, then the three far worlds, each
    /// a jump between stars, and away from Solaria.
    #[test]
    fn it_visits_every_world_and_lasts_as_long_as_the_mockup() {
        let v = voyage();
        let names: Vec<&str> = v.chapters.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(
            names,
            ["home", "sequoia", "necromoria", "metropoline", "solaria"]
        );
        println!("voyage {:.1} s, chapters {:?}", v.duration, v.chapters);
        for l in &v.landings {
            println!("{}: in {:.1} s, low {:.1} s", l.id, l.t_app, l.t_low);
        }
        println!("pee {:.1?}", v.pee);
        assert!(
            (v.duration - 182.4).abs() < 0.05 * 182.4,
            "{:.1} s",
            v.duration
        );
        assert_eq!(v.jumps().len(), 3);
        // the far systems are light years apart and the saucer ends in Solaria's
        assert!(v.systems[1].length() > 4.0 * LIGHT_YEAR_M);
        assert_eq!(v.ship_at(v.duration).sys, 3);
        assert!(v.pee.1 - v.pee.0 > 8.0);
    }

    /// Low over each world's kit the saucer is at its height over the
    /// ground, in that world's own frame, exactly; the kit is drawn there
    /// and not far out.
    #[test]
    fn it_comes_down_to_each_kit() {
        let v = voyage();
        for l in &v.landings {
            let s = v.ship_at(l.t_low + 0.7);
            assert_eq!(s.sys, l.sys, "{}", l.id);
            let over = s.p.distance(l.center) - l.radius;
            assert!((over - l.over_m).abs() < 6.0, "{} at {over:.1} m", l.id);
            assert!(l.kit_weight(l.t_low + 1.0) > 0.99, "{}", l.id);
            assert!(l.kit_weight(l.t_app - 6.0) < 0.01, "{}", l.id);
        }
        // the pee break hangs over the river bank, 26 m up
        let w = &v.landings[0];
        let s = v.ship_at((v.pee.0 + v.pee.1) / 2.0);
        let q = v.spot;
        assert!(s.p.distance(w.kit_point(q.x, q.y + v.pee_over_m, q.z)) < 1.5);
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
    fn the_worlds_file_is_valid() {
        let w = WorldsSpec::shipped();
        assert_eq!(w.far.len(), 3);
        // Sequoia's sphere is the catalog's, and its ground is drawn at the
        // same size (design 23x: 7,200 m).
        let sequoia = crate::system::System::shipped();
        let sequoia = sequoia.get("sequoia").expect("Sequoia in the catalog");
        let cfg =
            crate::planet_gen::TerrainConfig::for_generator(w.sequoia.generator).expect("carried");
        assert_eq!(f64::from(cfg.radius_m), sequoia.radius_m);
        assert_eq!(sequoia.radius_m, 7_200.0);
    }

    #[test]
    fn looking_faces_forward_with_up_above() {
        let q = looking(DVec3::X, DVec3::Y);
        assert!((q * -DVec3::Z).distance(DVec3::X) < 1e-12);
        assert!((q * DVec3::Y).distance(DVec3::Y) < 1e-12);
    }

    /// Design 34 (the owner: "When the ship leaves solaria there's some
    /// rotational snapping going on. Clean this up"): nothing turns in
    /// jumps. Frame to frame at 60 Hz the camera's and the saucer's turn
    /// never changes by more than 0.12 of a degree a frame (it changed by
    /// 0.69 as the camera began its roll leaving Solaria), so every
    /// turn eases in and out, the whole route through, but for the jumps
    /// between systems, which are behind the flash.
    #[test]
    fn every_turn_eases_in_and_out() {
        let v = voyage();
        let jumping = |t: f64| {
            v.legs
                .iter()
                .any(|l| l.sa != l.sb && t >= l.t0 - 0.05 && t <= l.t1 + 0.05)
        };
        let frames = (v.duration * 60.0).floor() as usize;
        let (mut cam, mut ship) = (v.camera_at(0.0).1, v.saucer_at(0.0).1);
        let (mut cam_step, mut ship_step) = (0.0_f64, 0.0_f64);
        let (mut worst_cam, mut worst_ship) = ((0.0_f64, 0.0), (0.0_f64, 0.0));
        for n in 1..=frames {
            let t = n as f64 / 60.0;
            let (c, s) = (v.camera_at(t).1, v.saucer_at(t).1);
            let (cs, ss) = (
                cam.angle_between(c).to_degrees(),
                ship.angle_between(s).to_degrees(),
            );
            if n > 1 && !jumping(t) {
                if (cs - cam_step).abs() > worst_cam.0 {
                    worst_cam = ((cs - cam_step).abs(), t);
                }
                if (ss - ship_step).abs() > worst_ship.0 {
                    worst_ship = ((ss - ship_step).abs(), t);
                }
            }
            (cam, ship, cam_step, ship_step) = (c, s, cs, ss);
        }
        println!(
            "turn's change a frame: camera {:.3} degrees at {:.2} s, saucer {:.3} at {:.2} s",
            worst_cam.0, worst_cam.1, worst_ship.0, worst_ship.1
        );
        assert!(
            worst_cam.0 < 0.12,
            "camera {:.3} at {:.2}",
            worst_cam.0,
            worst_cam.1
        );
        assert!(
            worst_ship.0 < 0.12,
            "saucer {:.3} at {:.2}",
            worst_ship.0,
            worst_ship.1
        );
    }
    /// The low path's least height over a world's ground (or sea), m, from
    /// `t0` to `t1` s into the voyage, where the saucer is under a radius
    /// over it; `planet` takes a system place to the world's own frame (its
    /// turn and lift).
    fn least_over(
        v: &Voyage,
        l: &Landing,
        span: (f64, f64),
        planet: impl Fn(DVec3) -> DVec3,
        cfg: &crate::planet_gen::TerrainConfig,
    ) -> (f64, f64) {
        let mut least = (f64::INFINITY, 0.0);
        let mut t = span.0;
        while t < span.1 {
            let at = v.ship_at(t);
            if at.sys == l.sys {
                let q = planet(at.p);
                let over = q.length() - l.radius;
                if over < l.radius {
                    let d = q.normalize().as_vec3();
                    let g = f64::from(crate::planet_gen::surface_altitude(cfg, d).max(0.0));
                    let h = over - g;
                    if h < least.0 {
                        least = (h, t);
                    }
                }
            }
            t += 0.05;
        }
        least
    }

    /// Design 34 (the owner: "around 35-41 seconds the saucer flies under
    /// ground, needs to maintain altitiude from ground", and "slerp around
    /// planet center not lerp two points"): flown round each world's
    /// centre, the low path keeps over its real ground everywhere, sampled
    /// along the way and not only at the waypoints. Over home from camps on
    /// land, hills and all: at least [`CLEARANCE_M`] less the floor's
    /// smoothing once past the camp, and never under the hover's height
    /// near it. Over each far world as the game turns it under the route:
    /// at least 15 m over its ground (its runs are laid at 24 to 78 m).
    /// Metropoline's towers are not here: its run is brought along an
    /// avenue by the game from the towns it lays (`planet_frame_over`), and
    /// the run and its climb stay in the avenue's vertical plane.
    #[test]
    fn the_low_path_keeps_over_the_ground() {
        let cfg = crate::planet_gen::TerrainConfig::for_version(HOME_VERSION).unwrap();
        let mut camps = 0;
        for k in 0..400 {
            let a = f64::from(k) * 2.399_963;
            let z = 1.0 - 2.0 * (f64::from(k) + 0.5) / 400.0;
            let up = DVec3::new(
                a.cos() * (1.0 - z * z).sqrt(),
                z,
                a.sin() * (1.0 - z * z).sqrt(),
            );
            // camps on land, and the hillier the better
            let alt = crate::planet_gen::surface_altitude(&cfg, up.as_vec3());
            if alt < 20.0 {
                continue;
            }
            camps += 1;
            if camps > 8 {
                break;
            }
            let clock = Clock::at(0, 22.0);
            let v = Voyage::new(&System::shipped(), start_at(clock, up));
            let turn = clock.sky_from_system().as_dquat();
            let home = &v.bodies[0];
            let camp = v.ship_at(0.0).p;
            let mut least = (f64::INFINITY, 0.0);
            let mut t = 0.0;
            while t < v.leaves_home() {
                let p = v.ship_at(t).p;
                let over = p.length() - home.radius;
                if over < home.radius {
                    let d = (turn * p.normalize()).as_vec3();
                    let g = f64::from(crate::planet_gen::surface_altitude(&cfg, d).max(0.0));
                    let h = over - g;
                    let from_camp = p.normalize().angle_between(camp.normalize()) * home.radius;
                    let need = if from_camp > CLEARANCE_FROM_CAMP_M {
                        CLEARANCE_M - 3.0
                    } else {
                        HOVER_M - 3.0
                    };
                    if h - need < least.0 {
                        least = (h - need, t);
                    }
                }
                t += 0.05;
            }
            eprintln!(
                "home camp {alt:.0} m up: least margin {:.1} m at {:.2} s",
                least.0, least.1
            );
            assert!(
                least.0 >= 0.0,
                "home: {:.1} m under its clearance at {:.2} s",
                -least.0,
                least.1
            );
        }
        assert!(camps > 4, "{camps} camps on land");
        let v = voyage();
        for sun in [
            DVec3::new(0.3, 0.5, -0.8),
            DVec3::new(-0.9, 0.1, 0.2),
            DVec3::new(0.6, 0.6, 0.5),
        ] {
            let sun = sun.normalize();
            for (k, l) in v.landings.iter().enumerate() {
                let cfg = crate::planet_gen::TerrainConfig::for_generator(l.generator).unwrap();
                let star = v.bodies[l.star].center;
                let spot = (k == 0).then_some(v.spot);
                let (turn, lift) = spot
                    .and_then(|s| l.pee_frame(star, sun, &cfg, s))
                    .unwrap_or_else(|| l.planet_frame(star, sun, &cfg, spot));
                let up = turn * l.u;
                let planet = |p: DVec3| turn * (p - l.center) + up * lift;
                // from where it comes down to the run to where it climbs away
                let (least, at) = least_over(&v, l, (l.t_app, l.t_end + 6.0), planet, &cfg);
                eprintln!("{}: least {least:.1} m over the ground at {at:.2} s", l.id);
                assert!(
                    least >= 15.0,
                    "{}: {least:.1} m over the ground at {at:.2} s",
                    l.id
                );
            }
        }
    }
}
