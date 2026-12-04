//! A laid-down hex ship in the world (`vehicle-yards` 11.2 and 11.4): its
//! rigid body and what it floats on, steps and is steered by. Positions are
//! the body's frame (the planet's centre the origin) in f64, as every
//! craft's; the app moves it into local space to draw it and walk on it.
//!
//! Each step: gravity, the buoyancy of every sample on the water under it
//! ([`float::float_on`]: the sea, a flooded dock, a river or a lake, or
//! none), the hull's resistance along its way and its keel's against way
//! across it, the drive and the rudder, and the shared grounding
//! ([`crate::vehicle::ground`]), the same step every made boat takes.

use super::float::{self, Sample, Surface};
use super::hydro::{Hydro, solve};
use super::record::ShipPose;
use super::{ShipConfig, ShipDesign};
use crate::vehicle::body::RigidBody;
use crate::vehicle::ground::{Aground, Foot, Grounding, ground};
use glam::DVec3;

/// What is round a ship this step.
pub struct Env<'a> {
    /// Gravity's pull toward the planet's centre, m/s^2.
    pub gravity: f64,
    /// The water's density, kg/m^3.
    pub density: f64,
    /// The water's surface over a point, or none.
    pub water: &'a dyn Fn(DVec3) -> Option<Surface>,
    /// The radius of the solid ground under a point.
    pub ground: &'a dyn Fn(DVec3) -> f64,
    /// It stands in a dock, whose shores prop it upright while the water
    /// does not hold it: a ship on its keel blocks bears on one row and
    /// would roll off them.
    pub shored: bool,
}

/// The shores' hold, rad/s: how stiffly they keep a docked ship upright.
const SHORE_HZ: f64 = 0.5;

/// The orders: the engine telegraph (-astern to 1, full ahead) and the
/// rudder (-1 to 1, to port positive).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Helm {
    pub telegraph: f64,
    pub rudder: f64,
}

impl Helm {
    /// The telegraph a step up (`up`) or down, held to its range.
    pub fn step(&mut self, config: &ShipConfig, up: bool) {
        let s = config.helm.telegraph_step;
        let t = self.telegraph + if up { s } else { -s };
        // Rounded to whole steps, so stepping never drifts off them.
        self.telegraph = ((t / s).round() * s).clamp(-config.helm.astern, 1.0);
    }
}

/// What the step did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stepped {
    /// Water displaced, m^3.
    pub displaced: f64,
    pub aground: Aground,
}

/// A ship in the world.
#[derive(Clone, Debug)]
pub struct Afloat {
    pub body: RigidBody,
    pub samples: Vec<Sample>,
    pub feet: Vec<Foot>,
    /// The centre of mass in the reference frame.
    pub com: DVec3,
    pub hydro: Hydro,
    config: ShipConfig,
    /// The water it displaces floating at its draft, m^3.
    rest_volume: f64,
}

/// A design's mass, centre of mass (reference frame) and principal
/// moments, from its cells: each block's mass at its cell's middle, and a
/// half metre's radius of gyration about each axis besides.
pub fn mass_of(config: &ShipConfig, design: &ShipDesign) -> (f64, DVec3, DVec3) {
    let mut com = DVec3::ZERO;
    let mut mass = 0.0;
    for (&cell, &b) in &design.cells {
        let m = config.spec(b).mass_t * 1000.0;
        com += (float::cell_foot(cell) + DVec3::Y * 0.5) * m;
        mass += m;
    }
    let mass = f64::max(mass, 1.0);
    com /= mass;
    let mut inertia = DVec3::ZERO;
    for (&cell, &b) in &design.cells {
        let m = config.spec(b).mass_t * 1000.0;
        let p = float::cell_foot(cell) + DVec3::Y * 0.5 - com;
        inertia += DVec3::new(
            p.y * p.y + p.z * p.z,
            p.x * p.x + p.z * p.z,
            p.x * p.x + p.y * p.y,
        ) * m;
    }
    inertia += DVec3::splat(mass * 0.5);
    (mass, com, inertia)
}

impl Afloat {
    /// A design standing where `pose` puts its reference point.
    pub fn new(config: &ShipConfig, design: &ShipDesign, pose: ShipPose) -> Self {
        let hydro = solve(config, design);
        let samples = float::samples(hydro.buoyant.iter().copied());
        // What meets the ground is the hull's underside: every column's
        // lowest cell, the keel's row among them.
        let feet = float::bottom_feet(design.cells.keys().copied());
        let (mass, com, inertia) = mass_of(config, design);
        let mut body = RigidBody::new(mass, inertia);
        body.orientation = pose.orientation;
        body.position = pose.position + pose.orientation * com;
        body.velocity = pose.velocity;
        body.angular_velocity = pose.angular_velocity;
        Self {
            body,
            samples,
            feet,
            com,
            hydro,
            config: config.clone(),
            rest_volume: mass / crate::vehicle::SEA_DENSITY,
        }
    }

    /// Where its reference point (layer 0's foot at cell 0, 0) is, as its
    /// record keeps it.
    pub fn pose(&self) -> ShipPose {
        ShipPose {
            position: self.reference(),
            orientation: self.body.orientation,
            velocity: self.body.velocity,
            angular_velocity: self.body.angular_velocity,
        }
    }

    /// The reference point, the body's frame.
    pub fn reference(&self) -> DVec3 {
        self.body.point(-self.com)
    }

    /// A reference-frame point, the body's frame.
    pub fn world(&self, reference: DVec3) -> DVec3 {
        self.body.point(reference - self.com)
    }

    /// The speed full ahead makes: its top speed under power, or its reach
    /// speed under sail (`vehicle-yards` design 12; the wind comes to the
    /// sails with steer-and-sail).
    pub fn full_speed(&self) -> f64 {
        self.hydro.top_speed.max(self.hydro.reach_speed)
    }

    /// One step of `dt` seconds.
    pub fn step(&mut self, dt: f64, env: &Env, helm: Helm) -> Stepped {
        let g = env.gravity;
        let at = self.body.position;
        let up = at.normalize();
        let mass = self.body.mass;
        self.body.push_centre(-up * mass * g);
        let displaced = float::float_on(
            &mut self.body,
            &self.samples,
            self.com,
            env.water,
            env.density,
            g,
            self.config.heave_damping,
        );
        if displaced > 0.0 {
            self.drive(up, displaced, env, helm);
        }
        if env.shored && displaced < 0.5 * self.rest_volume {
            self.shore(up);
        }
        let aground = ground(
            &mut self.body,
            &self.feet,
            self.com,
            env.ground,
            g,
            &Grounding::get().for_ships(),
        );
        self.body.integrate(dt);
        Stepped { displaced, aground }
    }

    /// The hull's way through the water: its resistance along, its keel's
    /// across, the drive and the rudder, each as much as it is afloat.
    fn drive(&mut self, up: DVec3, displaced: f64, env: &Env, helm: Helm) {
        let h = self.config.helm;
        let wet = (displaced / self.rest_volume).clamp(0.0, 1.0);
        let flat = |v: DVec3| (v - up * v.dot(up)).normalize_or_zero();
        let forward = flat(self.body.axis(DVec3::NEG_Z));
        let side = flat(self.body.axis(DVec3::X));
        let water = (env.water)(self.body.position).map_or(DVec3::ZERO, |s| s.velocity);
        let way = self.body.velocity - water;
        let along = way.dot(forward);
        let across = way.dot(side);
        let resist = self.hydro.resistance(&self.config, along.abs());
        self.body
            .push_centre(-forward * along.signum() * resist * wet);
        self.body
            .push_centre(-side * across * self.body.mass * h.sideslip_per_s * wet);
        let full = self.full_speed();
        if full > 0.0 {
            let telegraph = helm.telegraph.clamp(-h.astern, 1.0);
            let drive = self.hydro.resistance(&self.config, full) * telegraph;
            self.body.push_centre(forward * drive * wet);
        }
        // The rudder asks a turn in proportion to the way on; the hull comes
        // to it at `answer_per_s`.
        let speed = if full > 0.0 {
            (along / full).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let want = helm.rudder.clamp(-1.0, 1.0) * h.turn_deg_per_s.to_radians() * speed;
        let turning = self.body.angular_velocity.dot(up);
        let yaw = self.body.inertia.y;
        self.body
            .twist(up * yaw * h.answer_per_s * (want - turning) * wet);
    }

    /// The dock's shores: a torque back to upright about the hull's roll
    /// and pitch, critically damped; its turn about the up is left alone.
    fn shore(&mut self, up: DVec3) {
        let omega = std::f64::consts::TAU * SHORE_HZ;
        let lean = self.body.axis(DVec3::Y).cross(up);
        let w = self.body.angular_velocity;
        let w = w - up * w.dot(up);
        let inertia = self.body.inertia.x.max(self.body.inertia.z);
        self.body
            .twist((lean * omega * omega - w * 2.0 * omega) * inertia);
    }

    pub fn is_finite(&self) -> bool {
        self.body.is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::ground::tilt_deg;
    use glam::DQuat;

    const RADIUS: f64 = 1200.0;
    const G: f64 = crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
    /// The dock: its floor's top this far under the sea, the keel blocks
    /// this tall on it, each this far either side of the keel's line.
    const FLOOR_M: f64 = 6.0;
    const KEEL_BLOCK_M: f64 = 1.1;
    const KEEL_HALF_M: f64 = 1.0;
    const DT: f64 = 1.0 / 240.0;

    fn config() -> ShipConfig {
        ShipConfig::shipped().unwrap()
    }

    /// A design standing upright at the pole, its keel's foot `keel_m` over
    /// the sea, its plan's middle over the pole.
    fn at_pole(id: &str, keel_m: f64) -> (Afloat, ShipDesign) {
        let c = config();
        let d = c.preset(id).unwrap();
        let (lo, _) = d.layers().unwrap();
        let mid = d.cells.keys().map(|k| k.x()).sum::<f64>() / d.cells.len() as f64;
        let pose = ShipPose {
            position: DVec3::new(0.0, RADIUS + keel_m - lo as f64, mid),
            orientation: DQuat::IDENTITY,
            velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        };
        (Afloat::new(&c, &d, pose), d)
    }

    /// The dry dock round the pole: the floor, and the keel blocks along
    /// the ship's line (z), within 14 m of the pole.
    fn dock_ground(p: DVec3) -> f64 {
        let floor = RADIUS - FLOOR_M;
        if p.x.abs() < KEEL_HALF_M && p.z.abs() < 14.0 {
            floor + KEEL_BLOCK_M
        } else {
            floor
        }
    }

    fn still_sea(_: DVec3) -> Option<Surface> {
        Some(Surface {
            radius: RADIUS,
            velocity: DVec3::ZERO,
        })
    }

    fn run(ship: &mut Afloat, seconds: f64, env: &Env, helm: Helm) {
        for _ in 0..(seconds / DT) as usize {
            ship.step(DT, env, helm);
            assert!(ship.is_finite());
        }
    }

    /// `vehicle-yards` 11.2: a ship laid down on the keel blocks floats off
    /// them as the dock floods, and settles at its solved draft, upright.
    #[test]
    fn a_ship_settles_at_its_draft_in_a_flooded_dock() {
        for id in ["sloop", "steam", "trader"] {
            let keel = -FLOOR_M + KEEL_BLOCK_M;
            let (mut ship, _) = at_pole(id, keel);
            let env = Env {
                gravity: G,
                density: crate::vehicle::SEA_DENSITY,
                water: &still_sea,
                ground: &dock_ground,
                shored: true,
            };
            run(&mut ship, 40.0, &env, Helm::default());
            let over = ship.body.position.length() - RADIUS;
            let want = ship.hydro.kg - ship.hydro.waterline;
            assert!((over - want).abs() < 0.1, "{id}: {over} against {want}");
            assert!(tilt_deg(&ship.body) < 2.0, "{id} heels");
            assert!(ship.body.velocity.length() < 0.05, "{id} still moving");
        }
    }

    /// `vehicle-yards` 11.2: on the dry dock's keel blocks a ship rests
    /// level and does not creep.
    #[test]
    fn a_ship_rests_level_on_dry_keel_blocks_without_creeping() {
        for id in ["sloop", "steam", "threemaster"] {
            let keel = -FLOOR_M + KEEL_BLOCK_M + 0.02;
            let (mut ship, _) = at_pole(id, keel);
            let env = Env {
                gravity: G,
                density: crate::vehicle::SEA_DENSITY,
                water: &|_| None,
                ground: &dock_ground,
                shored: true,
            };
            run(&mut ship, 10.0, &env, Helm::default());
            let settled = ship.reference();
            run(&mut ship, 30.0, &env, Helm::default());
            let moved = ship.reference().distance(settled);
            assert!(moved < 0.01, "{id} crept {moved} m");
            // Within the 2 degrees a ship afloat is held to: the blocks
            // carry it on its keel's line, and it trims on their springs.
            let u = ship.body.axis(DVec3::Y);
            assert!(
                tilt_deg(&ship.body) < 2.0,
                "{id} heels {} (up {u}, at {})",
                tilt_deg(&ship.body),
                ship.reference()
            );
            // On the blocks, not through them.
            let keel_foot = ship.reference().length() - RADIUS
                + super::super::ShipDesign::layers(&ship_design(id))
                    .unwrap()
                    .0 as f64;
            assert!(
                // The bearing's spring gives a little under the heaviest.
                (keel_foot - (-FLOOR_M + KEEL_BLOCK_M)).abs() < 0.15,
                "{id}'s keel at {keel_foot}"
            );
        }
    }

    fn ship_design(id: &str) -> ShipDesign {
        config().preset(id).unwrap()
    }

    /// `vehicle-yards` 11.4: full ahead makes its speed, the rudder hard
    /// over turns it to port without laying it over, and stopped it
    /// comes to rest.
    #[test]
    fn full_ahead_makes_its_speed_and_the_rudder_turns_it() {
        let c = config();
        for id in ["steam", "sloop"] {
            let (mut ship, _) = at_pole(id, 0.0);
            let env = Env {
                gravity: G,
                density: crate::vehicle::SEA_DENSITY,
                water: &still_sea,
                ground: &|_| RADIUS - 40.0,
                shored: false,
            };
            let mut helm = Helm::default();
            for _ in 0..4 {
                helm.step(&c, true);
            }
            assert_eq!(helm.telegraph, 1.0);
            run(&mut ship, 90.0, &env, helm);
            let full = ship.full_speed();
            let speed = ship.body.velocity.length();
            assert!(
                (speed - full).abs() < 0.1 * full,
                "{id}: {speed} m/s against {full}"
            );
            let heading = |s: &Afloat| {
                let f = s.body.axis(DVec3::NEG_Z);
                f.z.atan2(f.x)
            };
            let before = heading(&ship);
            helm.rudder = 1.0;
            let mut worst: f64 = 0.0;
            for _ in 0..(30.0 / DT) as usize {
                ship.step(DT, &env, helm);
                worst = worst.max(tilt_deg(&ship.body));
            }
            // To port: the bow swings from -z toward -x.
            let turned = (heading(&ship) - before).to_degrees();
            let turned = (turned + 540.0) % 360.0 - 180.0;
            assert!(
                turned.abs() > 45.0 && ship.body.axis(DVec3::NEG_Z).x < 0.0,
                "{id} turned {turned} degrees"
            );
            assert!(worst < 10.0, "{id} heels {worst} in the turn");
            // Stopped, it carries its way off on the hull's resistance,
            // which falls with the square of its speed: a long coast.
            run(&mut ship, 120.0, &env, Helm::default());
            assert!(
                ship.body.velocity.length() < 0.15 * full,
                "{id} still making {} m/s",
                ship.body.velocity.length()
            );
        }
    }

    #[test]
    fn the_telegraph_steps_and_holds_to_its_range() {
        let c = config();
        let mut helm = Helm::default();
        for _ in 0..9 {
            helm.step(&c, true);
        }
        assert_eq!(helm.telegraph, 1.0);
        for _ in 0..12 {
            helm.step(&c, false);
        }
        assert_eq!(helm.telegraph, -0.5);
    }
}
