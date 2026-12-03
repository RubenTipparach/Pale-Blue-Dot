//! `vehicle-yards` task 11.3: a hex ship driven at its top speed onto a
//! sloping beach and onto a rock shelf stops, never heels or pitches past
//! the limit, and once floated off comes upright within 2 degrees. The
//! raft's and the tube's are with the boats' (`vehicle::tests`).

use super::*;
use crate::sea::{COMPONENTS, Component, LocalSea};
use crate::vehicle::hex_ship::float::{self, Sample};
use crate::vehicle::hex_ship::hydro::solve;
use crate::vehicle::hex_ship::{ShipConfig, ShipDesign};
use crate::vehicle::hull::Water;
use glam::{DQuat, Vec3};

const RADIUS: f64 = 1200.0;

fn calm() -> LocalSea {
    LocalSea {
        normal: Vec3::Y,
        count: 0,
        components: [Component::default(); COMPONENTS],
    }
}

/// The shore ahead: what is under a point, by how far ahead (-z) of the
/// pole it is.
#[derive(Clone, Copy, Debug)]
pub enum Shore {
    /// Deep water everywhere.
    Deep,
    /// A beach rising one in `1/slope` from `from_m` ahead, out of the sea.
    Beach { from_m: f64, slope: f64 },
    /// A rock shelf from `from_m` ahead, its top `under_m` under the sea.
    Shelf { from_m: f64, under_m: f64 },
}

impl Shore {
    pub fn radius(self, p: DVec3, sea: f64) -> f64 {
        let ahead = -p.z;
        match self {
            Shore::Deep => sea - 40.0,
            Shore::Beach { from_m, slope } => {
                (sea - 12.0 + (ahead - from_m).max(0.0) * slope).min(sea + 4.0)
            }
            Shore::Shelf { from_m, under_m } => {
                if ahead < from_m {
                    sea - 40.0
                } else {
                    sea - under_m
                }
            }
        }
    }
}

struct Ship {
    body: RigidBody,
    samples: Vec<Sample>,
    feet: Vec<Foot>,
    com: DVec3,
    top_speed: f64,
    drag: Box<dyn Fn(f64) -> f64>,
    length: f64,
    damping: f64,
}

fn ship(id: &str) -> Ship {
    let c = ShipConfig::shipped().unwrap();
    let d: ShipDesign = c.preset(id).unwrap();
    let h = solve(&c, &d);
    let samples = float::samples(h.buoyant.iter().copied());
    let mut com = DVec3::ZERO;
    let mut mass = 0.0;
    for (&cell, &b) in &d.cells {
        let m = c.spec(b).mass_t * 1000.0;
        com += (float::cell_foot(cell) + DVec3::Y * 0.5) * m;
        mass += m;
    }
    com /= mass;
    let mut inertia = DVec3::ZERO;
    for (&cell, &b) in &d.cells {
        let m = c.spec(b).mass_t * 1000.0;
        let p = float::cell_foot(cell) + DVec3::Y * 0.5 - com;
        inertia += DVec3::new(
            p.y * p.y + p.z * p.z,
            p.x * p.x + p.z * p.z,
            p.x * p.x + p.y * p.y,
        ) * m;
    }
    inertia += DVec3::splat(mass * 0.5);
    let mut body = RigidBody::new(mass, inertia);
    body.orientation = DQuat::IDENTITY;
    body.position = DVec3::Y * (RADIUS + h.kg - h.waterline);
    let feet = float::bottom_feet(d.cells.keys().copied());
    let hh = h.clone();
    Ship {
        body,
        samples,
        feet,
        com,
        // Under sail a sloop makes its reach speed; under power, its top.
        top_speed: h.top_speed.max(h.reach_speed),
        drag: Box::new(move |v| hh.resistance(&c, v)),
        length: h.length_m,
        damping: ShipConfig::shipped().unwrap().heave_damping,
    }
}

/// `seconds` of the float and the ground, the engine at full ahead or
/// stopped. The highest tilt seen, degrees, and how far ahead the ship
/// stood when it first touched the ground.
fn run(s: &mut Ship, shore: Shore, seconds: f64, engine: bool) -> (f64, Option<f64>) {
    let g = crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
    let sea = calm();
    let water = Water {
        sea: &sea,
        radius: RADIUS,
        density: crate::vehicle::SEA_DENSITY,
        gravity: g,
    };
    let ground_at = move |p: DVec3| shore.radius(p, RADIUS);
    let grounding = Grounding::shipped().for_ships();
    let dt = 1.0 / 240.0;
    let mut worst: f64 = 0.0;
    let mut touched = None;
    for _ in 0..(seconds / dt) as usize {
        let body = &mut s.body;
        let up = body.position.normalize();
        body.push_centre(-up * body.mass * g);
        let displaced = float::float(body, &s.samples, s.com, &water, s.damping);
        let forward = body.axis(DVec3::NEG_Z);
        let forward = (forward - up * forward.dot(up)).normalize_or_zero();
        let flat = body.velocity - up * body.velocity.dot(up);
        if displaced > 0.0 {
            let v = flat.length();
            if v > 1e-6 {
                body.push_centre(-flat / v * (s.drag)(v));
            }
            // Full ahead until it strikes; the way taken off then, as a
            // ship's master would.
            if engine && touched.is_none() {
                body.push_centre(forward * (s.drag)(s.top_speed));
            }
        }
        let aground = ground(body, &s.feet, s.com, &ground_at, g, &grounding);
        if aground.touching > 0 && touched.is_none() {
            touched = Some(-body.position.z);
        }
        body.integrate(dt);
        assert!(body.is_finite());
        worst = worst.max(tilt_deg(body));
    }
    (worst, touched)
}

#[test]
fn a_ship_driven_ashore_stops_upright_and_floats_off_upright() {
    let limit = Grounding::shipped().grounding_max_heel_deg;
    assert_eq!(limit, 25.0);
    for id in ["sloop", "steam"] {
        for (what, shore) in [
            (
                "beach",
                Shore::Beach {
                    from_m: 30.0,
                    slope: 0.12,
                },
            ),
            (
                "ledge",
                Shore::Shelf {
                    from_m: 40.0,
                    under_m: 0.0,
                },
            ),
        ] {
            let mut s = ship(id);
            // A rock ledge standing half a metre out of the sea: the bow
            // runs into its face.
            let shore = match shore {
                Shore::Shelf { from_m, .. } => Shore::Shelf {
                    from_m,
                    under_m: -0.5,
                },
                other => other,
            };
            run(&mut s, Shore::Deep, 10.0, false);
            // Under way at its top speed, the bow toward the shore.
            s.body.velocity = s.body.axis(DVec3::NEG_Z) * s.top_speed;
            assert!(s.top_speed > 1.0, "{id} makes way");
            let (worst, touched) = run(&mut s, shore, 60.0, true);
            let touched = touched.unwrap_or_else(|| panic!("{id} reaches the {what}"));
            let went = -s.body.position.z - touched;
            let speed = s.body.velocity.length();
            println!(
                "{id} onto the {what} at {:.1} m/s: {went:.1} m on from first touching, worst \
                 tilt {worst:.1} deg, now {speed:.2} m/s",
                s.top_speed
            );
            assert!(worst < limit, "{id} on the {what}: tilted {worst:.1} deg");
            assert!(speed < 0.3, "{id} on the {what}: still {speed:.2} m/s");
            // It ploughs on no further than its own length.
            assert!(
                went < s.length,
                "{id} on the {what}: ran {went:.1} m aground, {:.1} m long",
                s.length
            );
            // Floated off: the ground falls away, as a rising tide or a tow
            // into deep water does, and it rights itself.
            run(&mut s, Shore::Deep, 40.0, false);
            let tilt = tilt_deg(&s.body);
            assert!(tilt < 2.0, "{id} off the {what}: {tilt:.2} deg");
        }
    }
}

#[test]
fn the_shipped_grounding_is_valid_and_a_bad_one_is_refused() {
    let g = Grounding::shipped();
    assert_eq!(g.validate(), Ok(()));
    let mut bad = g;
    bad.friction = -1.0;
    assert!(bad.validate().is_err());
    bad = g;
    bad.grounding_max_heel_deg = 95.0;
    assert!(bad.validate().is_err());
}
