//! A hex ship afloat (`vehicle-yards` design 6): each buoyant cell is
//! fourteen samples, seven sub-columns (its centre and six at half the
//! circumradius toward its corners) each split into two half-layers. A sample
//! is about 1.07 m across and 0.5 m tall, which keeps the lofted hulls' rule of
//! a buoyancy cell at most a third of the beam for any ship two rows wide,
//! and fourteen of them hold the cell's 6.95 m^3 exactly.
//!
//! The lofted hulls' [`super::super::hull::float`] counts cubes; this counts
//! the samples, with the same buoyancy and heave damping.

use super::{CELL_AREA, CELL_R, ShipCell};
use crate::vehicle::body::RigidBody;
use crate::vehicle::hull::Water;
use glam::DVec3;

/// One buoyancy sample, in the ship's reference frame: x right (starboard),
/// y up from layer 0's foot, z aft. The bow is -z, as every craft's is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub at: DVec3,
    pub volume: f64,
    pub height: f64,
}

/// The reference frame's point for a cell's along (x), across (z) and
/// height: bow forward along -z, starboard along +x.
pub fn reference(along: f64, across: f64, up: f64) -> DVec3 {
    DVec3::new(across, up, -along)
}

/// A cell's centre at its foot, in the reference frame.
pub fn cell_foot(c: ShipCell) -> DVec3 {
    reference(c.x(), c.z(), c.layer as f64)
}

/// The samples for a set of buoyant cells.
pub fn samples(cells: impl IntoIterator<Item = ShipCell>) -> Vec<Sample> {
    let volume = CELL_AREA / 14.0;
    let mut out = Vec::new();
    for c in cells {
        let foot = cell_foot(c);
        let mut columns = vec![DVec3::ZERO];
        for i in 0..6 {
            // Toward the corners of a pointy-topped cell (the rows run along
            // the ship), at half the circumradius.
            let a = std::f64::consts::FRAC_PI_6 + i as f64 * std::f64::consts::FRAC_PI_3;
            columns.push(reference(a.cos(), a.sin(), 0.0) * (CELL_R / 2.0));
        }
        for col in columns {
            for half in [0.25, 0.75] {
                out.push(Sample {
                    at: foot + col + DVec3::Y * half,
                    volume,
                    height: 0.5,
                });
            }
        }
    }
    out
}

/// The samples' feet, each its share of the hull by volume: where the hull
/// meets the ground (`vehicle::ground`).
pub fn feet(samples: &[Sample]) -> Vec<crate::vehicle::ground::Foot> {
    let total: f64 = samples.iter().map(|s| s.volume).sum::<f64>().max(1e-9);
    samples
        .iter()
        .map(|s| crate::vehicle::ground::Foot {
            at: s.at - DVec3::Y * (s.height / 2.0),
            share: s.volume / total,
        })
        .collect()
}

/// Where a design meets the ground: the lower half-layer samples of each
/// column's lowest cell, each an equal share of the hull.
pub fn bottom_feet(cells: impl IntoIterator<Item = ShipCell>) -> Vec<crate::vehicle::ground::Foot> {
    let mut lowest: std::collections::BTreeMap<(i32, i32), ShipCell> = Default::default();
    for c in cells {
        let e = lowest.entry((c.q, c.r)).or_insert(c);
        if c.layer < e.layer {
            *e = c;
        }
    }
    let bottoms: Vec<Sample> = samples(lowest.into_values())
        .into_iter()
        .filter(|s| s.at.y - s.at.y.floor() < 0.5)
        .collect();
    let share = 1.0 / bottoms.len().max(1) as f64;
    bottoms
        .iter()
        .map(|s| crate::vehicle::ground::Foot {
            at: s.at - DVec3::Y * (s.height / 2.0),
            share,
        })
        .collect()
}

/// The ground under a hex ship, for one step: the shared grounding
/// (`vehicle::ground`, `vehicle-yards` design 12), the same step every made
/// boat takes. `feet` are [`feet`] of its samples.
pub fn ground(
    body: &mut RigidBody,
    feet: &[crate::vehicle::ground::Foot],
    com: DVec3,
    ground: &dyn Fn(DVec3) -> f64,
    gravity: f64,
) -> crate::vehicle::ground::Aground {
    crate::vehicle::ground::ground(
        body,
        feet,
        com,
        ground,
        gravity,
        &crate::vehicle::ground::Grounding::get().for_ships(),
    )
}

/// The water's surface over a point: its radius from the planet's centre
/// and how the water there moves, m and m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub radius: f64,
    pub velocity: DVec3,
}

/// Buoyancy and heave damping over every sample on whatever water is under
/// it (`vehicle-yards` 11.2: the sea, a flooded dock, a river or a lake;
/// none in a dry dock); returns the displaced volume, m^3. `com` is the
/// centre of mass in the reference frame; `damping` is N s/m per m^3
/// submerged.
#[allow(clippy::too_many_arguments)]
pub fn float_on(
    body: &mut RigidBody,
    samples: &[Sample],
    com: DVec3,
    water: &dyn Fn(DVec3) -> Option<Surface>,
    density: f64,
    gravity: f64,
    damping: f64,
) -> f64 {
    let mut displaced = 0.0;
    for s in samples {
        let world = body.point(s.at - com);
        let r = world.length();
        let up = world / r;
        let Some(surface) = water(world) else {
            continue;
        };
        let depth = surface.radius - r + s.height / 2.0;
        if depth <= 0.0 {
            continue;
        }
        let submerged = s.volume * (depth / s.height).min(1.0);
        displaced += submerged;
        let relative = (body.velocity_at(world) - surface.velocity).dot(up);
        let lift = density * gravity * submerged - damping * submerged * relative;
        body.push(up * lift, world);
    }
    displaced
}

/// Buoyancy and heave damping over every sample; returns the displaced
/// volume, m^3. `com` is the centre of mass in the reference frame;
/// `damping` is N s/m per m^3 submerged.
pub fn float(
    body: &mut RigidBody,
    samples: &[Sample],
    com: DVec3,
    water: &Water,
    damping: f64,
) -> f64 {
    let reach = water.sea.reach() as f64 + 0.5;
    let mut displaced = 0.0;
    for s in samples {
        let world = body.point(s.at - com);
        let r = world.length();
        let up = world / r;
        let height = r - water.radius;
        if height - s.height / 2.0 > reach {
            continue;
        }
        let point = water.sea.at(world.as_vec3(), water.radius as f32, 0.0);
        let depth = point.height as f64 - height + s.height / 2.0;
        if depth <= 0.0 {
            continue;
        }
        let submerged = s.volume * (depth / s.height).min(1.0);
        displaced += submerged;
        let relative = (body.velocity_at(world) - point.velocity.as_dvec3()).dot(up);
        let lift = water.density * water.gravity * submerged - damping * submerged * relative;
        body.push(up * lift, world);
    }
    displaced
}
