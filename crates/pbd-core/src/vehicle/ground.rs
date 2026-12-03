//! A hull on the ground (`vehicle-yards` design 12, points 3 and 4; the
//! owner, 2026-12-03: "the ships actual float on water and don't flip when
//! they hit the shore", "Make sure the physics fixes rafts and tubes too").
//! One step for every hull that floats: the hex ship's samples and a made
//! boat's hull cells alike, with the same caps and damping.
//!
//! A sample whose foot is below the ground under it is pushed out along the
//! planet's up at that sample, never along the slope's normal, by a stiff,
//! heavily damped spring capped at the hull's weight; friction takes the
//! hull's speed over the ground; and while it is aground its turning is
//! damped hard, so a hull driven onto a beach or a ledge stops and settles
//! on its keel or bilge instead of pitching up or rolling over.

use super::body::RigidBody;
use glam::DVec3;
use serde::{Deserialize, Serialize};

const GROUNDING_RON: &str = include_str!("../../../../assets/config/grounding.ron");

/// The grounding's numbers (`assets/config/grounding.ron`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Grounding {
    /// The contact's natural frequency against one sample's share of the
    /// hull's mass, Hz.
    pub stiffness_hz: f64,
    /// The same for a hex ship (`vehicle-yards` 11.2), whose feet are its
    /// columns' bottoms: stiffer, since a ship in a dry dock bears on its
    /// keel's row alone, and must stand on the keel blocks, not in them.
    pub ship_stiffness_hz: f64,
    /// Its damping ratio: 1 is critical, more is damped hard.
    pub damping_ratio: f64,
    /// The most one sample may push, in the whole hull's weights.
    pub max_push_weights: f64,
    /// Coulomb friction against the ground.
    pub friction: f64,
    /// How fast a grounded hull's turning is taken out, 1/s.
    pub angular_damping_per_s: f64,
    /// How far a hull may heel or pitch aground, degrees: what the tests
    /// hold every hull to.
    pub grounding_max_heel_deg: f64,
}

impl Grounding {
    /// The shipped file, validated.
    pub fn shipped() -> Self {
        let g: Self = ron::from_str(GROUNDING_RON).expect("grounding.ron parses");
        g.validate().expect("grounding.ron is valid");
        g
    }

    /// The shipped numbers, read once: what every float steps with.
    pub fn get() -> &'static Self {
        static SHIPPED: std::sync::OnceLock<Grounding> = std::sync::OnceLock::new();
        SHIPPED.get_or_init(Self::shipped)
    }

    /// The numbers a hex ship steps with: its own stiffness.
    pub fn for_ships(&self) -> Self {
        Self {
            stiffness_hz: self.ship_stiffness_hz,
            ..*self
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let all = [
            self.stiffness_hz,
            self.ship_stiffness_hz,
            self.damping_ratio,
            self.max_push_weights,
            self.friction,
            self.angular_damping_per_s,
            self.grounding_max_heel_deg,
        ];
        if all.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
            return Err("grounding.ron: every number above zero".into());
        }
        if self.grounding_max_heel_deg >= 90.0 {
            return Err("grounding.ron: grounding_max_heel_deg under 90".into());
        }
        Ok(())
    }
}

/// A point of the hull that can touch the ground: its foot, in the
/// reference frame, and its share of the hull (they sum to one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub at: DVec3,
    pub share: f64,
}

/// What the ground did this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aground {
    /// Samples touching.
    pub touching: usize,
    /// The ground's whole push, N.
    pub push: f64,
}

/// Feet with equal shares, one at each point.
pub fn feet(points: impl IntoIterator<Item = DVec3>) -> Vec<Foot> {
    let points: Vec<DVec3> = points.into_iter().collect();
    let share = 1.0 / points.len().max(1) as f64;
    points.into_iter().map(|at| Foot { at, share }).collect()
}

/// The ground under every foot, for one step: `com` is the centre of mass
/// in the reference frame, `ground` the radius of the solid ground under a
/// body-local point, `gravity` the acceleration there, m/s^2.
pub fn ground(
    body: &mut RigidBody,
    feet: &[Foot],
    com: DVec3,
    ground: &dyn Fn(DVec3) -> f64,
    gravity: f64,
    g: &Grounding,
) -> Aground {
    let omega = std::f64::consts::TAU * g.stiffness_hz;
    let cap = g.max_push_weights * body.mass * gravity;
    let mut out = Aground::default();
    // The push at each foot under the ground, first: the friction's share
    // of the whole hull is shared among them.
    let mut touching: Vec<(DVec3, DVec3, f64, DVec3)> = Vec::new();
    for foot in feet {
        let world = body.point(foot.at - com);
        let r = world.length();
        if r <= 0.0 {
            continue;
        }
        let depth = ground(world) - r;
        if depth <= 0.0 {
            continue;
        }
        let up = world / r;
        let mass = body.mass * foot.share;
        let k = omega * omega * mass;
        let c = 2.0 * g.damping_ratio * omega * mass;
        let v = body.velocity_at(world);
        let vn = v.dot(up);
        let push = (k * depth - c * vn).clamp(0.0, cap);
        touching.push((world, up, push, v - up * vn));
    }
    // Friction: Coulomb at each foot, and no more in all than the whole
    // hull's critical damper would take, so it stops without chattering.
    let stick = 2.0 * g.damping_ratio * omega * body.mass / touching.len().max(1) as f64;
    for (world, up, push, tangent) in touching {
        let speed = tangent.length();
        let mut force = up * push;
        if speed > 1e-6 {
            force -= tangent / speed * (g.friction * push).min(stick * speed);
        }
        body.push(force, world);
        out.touching += 1;
        out.push += push;
    }
    if out.touching > 0 {
        // Aground: the turning taken out about the hull's own axes.
        let local = body.orientation.inverse() * body.angular_velocity;
        let torque = -(local * body.inertia) * g.angular_damping_per_s;
        body.twist(body.orientation * torque);
    }
    out
}

/// How far a hull heels or pitches: the angle between its up and the
/// planet's up where it is, degrees.
pub fn tilt_deg(body: &RigidBody) -> f64 {
    body.axis(DVec3::Y)
        .angle_between(body.position.normalize())
        .to_degrees()
}

#[cfg(test)]
mod tests;
