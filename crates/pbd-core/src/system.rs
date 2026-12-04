//! The home star system, Aubade: every body of `assets/config/aubade.ron` and
//! where it stands (`intro-cutscene` design 23a and b; `star-systems` design 3).
//!
//! The catalog is data, generated from M1's table so the game and the mockup
//! share one source. Positions are f64 metres in the system frame (the frame
//! `daylight::Clock::sun_in_system` is in), relative to Tenebris's centre: the
//! renderer turns them into the planet's frame with the sky rotation and makes
//! them render-local through the floating origin before any cast to f32.
//!
//! - The star stands where the sun is: 300 km from Tenebris along the clock's
//!   sun direction, so the light, the sun disc and the catalog agree.
//! - A planet runs round the star in the ecliptic (the plane the clock's sun
//!   moves in) on a year that scales as its orbit to the power 1.5, the home
//!   year being the clock's 100 days at 300 km (M1's `yearOf`). Its phase is
//!   M1's: the angles between the planets are the mockup's on the same day.
//! - A moon runs on a [`CircularOrbit`] round its planet, in the ecliptic, from
//!   world time.

use crate::daylight::{Clock, DAY_S, TILT, YEAR_DAYS};
use crate::orbit::CircularOrbit;
use glam::{DQuat, DVec3};
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

/// The shipped `assets/config/aubade.ron`.
pub const AUBADE_RON: &str = include_str!("../../../assets/config/aubade.ron");

/// The id of the game's own planet in the catalog. Its terrain is the game's;
/// it is never drawn from here.
pub const HOME: &str = "home";

/// The id that stands for the star as a parent.
pub const STAR: &str = "star";

/// Tenebris's orbit round the star, km: the distance at which the star is set
/// along the sun's direction.
pub const HOME_ORBIT_KM: f64 = 300.0;

/// One body of the system.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub id: String,
    pub name: String,
    /// `star`, or the id of the planet it orbits.
    pub parent: String,
    /// The orbit's radius round the parent, km.
    pub orbit_km: f64,
    /// A planet: its angle round the star on day 0, radians (M1's phase). A
    /// moon: its angle round its planet at time 0.
    pub phase: f64,
    /// A moon's period round its planet, game days. Planets have none: their
    /// year follows from their orbit.
    pub period_days: Option<f64>,
    /// Metres, on the gold-standard ladder (300 m times a power of two).
    pub radius_m: f64,
    /// `assets/textures/bodies/map_<map>.png`, a placeholder for a body
    /// with no ground of its own (one with a `generator` is drawn in a map
    /// baked from it; `intro-cutscene` design 31).
    pub map: String,
    /// The generator of a body the engine can draw up close (Sequoia's): from
    /// afar it is drawn in a map baked from that ground, not from `map`.
    #[serde(default)]
    pub generator: Option<u32>,
    /// Its air's colour as `0xRRGGBB`, or none for an airless body.
    pub air: Option<u32>,
    /// Rings from 1.35 to 2.3 radii (Amber).
    pub rings: bool,
    /// A gas giant: no ground, no landing.
    pub giant: bool,
}

impl Body {
    pub fn is_planet(&self) -> bool {
        self.parent == STAR
    }

    /// How far out it reaches from its centre, m: its rings' outer edge, or
    /// its radius.
    pub fn reach_m(&self) -> f64 {
        if self.rings {
            self.radius_m * 2.3
        } else {
            self.radius_m
        }
    }

    /// A planet's year, game days.
    pub fn year_days(&self) -> f64 {
        YEAR_DAYS * (self.orbit_km / HOME_ORBIT_KM).powf(1.5)
    }
}

/// The catalog.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    pub star_name: String,
    pub bodies: Vec<Body>,
}

/// Where one body stands, relative to Tenebris's centre, in the system frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Index into [`System::bodies`].
    pub index: usize,
    pub position_m: DVec3,
}

/// The ecliptic's two axes in the system frame: the clock's sun is
/// `cos(l) * U1 + sin(l) * U2` at ecliptic longitude `l`.
fn ecliptic() -> (DVec3, DVec3) {
    let (s, c) = (TILT as f64).sin_cos();
    (DVec3::X, DVec3::new(0.0, s, c))
}

/// The rotation that lays an orbit's own plane (its normal +Y) into the
/// ecliptic.
fn ecliptic_plane() -> DQuat {
    let (u1, u2) = ecliptic();
    DQuat::from_rotation_arc(DVec3::Y, u1.cross(u2).normalize())
}

/// Whether a body's radius is on the gold-standard ladder, `300 m * 2^k`
/// (CLAUDE.md, the hex size), or half a rung up from one, `1.5 * 300 m *
/// 2^k`: the owner's exception for a world drawn with 2.12 m cells, a
/// quarter narrower than the standard's 2.833 m (`intro-cutscene` design
/// 23x: Sequoia at 7,200 m and Necromoria at 3,600 m).
pub fn on_ladder(radius_m: f64) -> bool {
    [1.0, 1.5].iter().any(|share| {
        let rung = (radius_m / (300.0 * share)).log2();
        (rung - rung.round()).abs() < 1e-9 && rung >= 0.0
    })
}

impl System {
    /// The shipped catalog, validated.
    pub fn shipped() -> Self {
        let system: System = ron::from_str(AUBADE_RON).expect("assets/config/aubade.ron parses");
        system
            .validate()
            .expect("assets/config/aubade.ron is valid");
        system
    }

    pub fn get(&self, id: &str) -> Option<&Body> {
        self.bodies.iter().find(|b| b.id == id)
    }

    /// Every rule the catalog must keep: one home, known parents, finite
    /// positive numbers, radii on the ladder, periods on moons only, and round
    /// each parent no two orbits closer than the two bodies (rings included),
    /// none inside its parent.
    pub fn validate(&self) -> Result<(), String> {
        let homes = self.bodies.iter().filter(|b| b.id == HOME).count();
        if homes != 1 {
            return Err(format!(
                "{homes} bodies named `{HOME}`; one is the game's planet"
            ));
        }
        for (i, b) in self.bodies.iter().enumerate() {
            if self.bodies[..i].iter().any(|o| o.id == b.id) {
                return Err(format!("{} is listed twice", b.id));
            }
            if b.parent != STAR && self.get(&b.parent).is_none_or(|p| !p.is_planet()) {
                return Err(format!(
                    "{}'s parent {} is not a planet of the star",
                    b.id, b.parent
                ));
            }
            for (what, v) in [
                ("orbit", b.orbit_km),
                ("radius", b.radius_m),
                ("phase", b.phase),
            ] {
                if !v.is_finite() {
                    return Err(format!("{}'s {what} is not finite", b.id));
                }
            }
            if b.orbit_km <= 0.0 || b.radius_m <= 0.0 {
                return Err(format!("{}'s orbit and radius must be positive", b.id));
            }
            if !on_ladder(b.radius_m) {
                return Err(format!(
                    "{}'s radius {} m is off the ladder (300 m times 2^k, or 1.5 times a rung)",
                    b.id, b.radius_m
                ));
            }
            match (b.is_planet(), b.period_days) {
                (false, None) => return Err(format!("moon {} has no period", b.id)),
                (true, Some(_)) => {
                    return Err(format!(
                        "planet {} has a period; its year follows from its orbit",
                        b.id
                    ));
                }
                (false, Some(p)) if !(p.is_finite() && p > 0.0) => {
                    return Err(format!("{}'s period must be positive", b.id));
                }
                _ => {}
            }
        }
        let home = self.get(HOME).ok_or("no home")?;
        if !home.is_planet() || (home.orbit_km - HOME_ORBIT_KM).abs() > 1e-9 {
            return Err(format!("home must orbit the star at {HOME_ORBIT_KM} km"));
        }
        // nothing touches in orbit (owner, 2026-12-01: "make sure moons and planets dont hit eachotehr in orbit")
        let mut parents: Vec<&str> = self.bodies.iter().map(|b| b.parent.as_str()).collect();
        parents.sort_unstable();
        parents.dedup();
        for parent in parents {
            let mut kids: Vec<&Body> = self.bodies.iter().filter(|b| b.parent == parent).collect();
            kids.sort_by(|a, b| a.orbit_km.total_cmp(&b.orbit_km));
            let inner = self.get(parent).map_or(0.0, Body::reach_m);
            if let Some(first) = kids.first()
                && first.orbit_km * 1000.0 - first.reach_m() <= inner
            {
                return Err(format!("{} touches {parent}", first.id));
            }
            for pair in kids.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (ra, rb) = (self.span_m(a), self.span_m(b));
                if (b.orbit_km - a.orbit_km) * 1000.0 <= ra + rb {
                    return Err(format!(
                        "{} and {} touch in orbit round {parent}",
                        a.id, b.id
                    ));
                }
            }
        }
        Ok(())
    }

    /// How far a body's own system reaches from its centre, m: its moons'
    /// outermost orbit plus that moon, or its own reach.
    fn span_m(&self, body: &Body) -> f64 {
        self.bodies
            .iter()
            .filter(|m| m.parent == body.id)
            .map(|m| m.orbit_km * 1000.0 + m.reach_m())
            .fold(body.reach_m(), f64::max)
    }

    /// Where the star stands from Tenebris's centre, m, in the system frame:
    /// along the sun.
    pub fn star_from_home(clock: Clock) -> DVec3 {
        clock.sun_in_system().as_dvec3().normalize() * HOME_ORBIT_KM * 1000.0
    }

    /// A planet's centre from the star's, m, in the system frame, at `clock`.
    fn planet_from_star(&self, body: &Body, clock: Clock) -> DVec3 {
        let home = self.get(HOME).expect("validated");
        let (u1, u2) = ecliptic();
        // Tenebris stands opposite the sun; the clock's sun is at longitude l
        let sun = clock.sun_in_system().as_dvec3();
        let home_angle = sun.dot(u2).atan2(sun.dot(u1)) + PI;
        let days = clock.seconds / DAY_S as f64;
        let angle = home_angle
            + (body.phase - home.phase)
            + TAU * days * (1.0 / body.year_days() - 1.0 / home.year_days());
        (u1 * angle.cos() + u2 * angle.sin()) * body.orbit_km * 1000.0
    }

    /// Every body but Tenebris, placed relative to Tenebris's centre at
    /// `clock`, m, in the system frame.
    pub fn placed(&self, clock: Clock) -> Vec<Placed> {
        let home_from_star = -Self::star_from_home(clock);
        let plane = ecliptic_plane();
        let mut out = Vec::with_capacity(self.bodies.len());
        for (index, body) in self.bodies.iter().enumerate() {
            if body.id == HOME {
                continue;
            }
            let position_m = if body.is_planet() {
                self.planet_from_star(body, clock) - home_from_star
            } else {
                let parent = self.get(&body.parent).expect("validated");
                let parent_at = if parent.id == HOME {
                    DVec3::ZERO
                } else {
                    self.planet_from_star(parent, clock) - home_from_star
                };
                let orbit = CircularOrbit::new(
                    body.orbit_km * 1000.0,
                    body.period_days.expect("validated") * DAY_S as f64,
                    body.phase,
                    plane,
                )
                .expect("validated");
                parent_at + orbit.sample(clock.seconds).position
            };
            out.push(Placed { index, position_m });
        }
        out
    }
}

/// The star's radius for its disc in the sky, m: Aubade has none in the
/// catalog yet; M1 and M41 draw it at 20 km (`intro::STAR_RADIUS_M`). From
/// Tenebris, 300 km off, it is 3.8 degrees across.
pub const STAR_RADIUS_M: f64 = 20_000.0;

/// How much of the star's disc a point sees past one body (`intro-cutscene`
/// design 23l): 1 in full sun, 0 in the body's umbra, between in its
/// penumbra, as the share of the star's disc the body's disc does not hide
/// (two discs on the sky, small angles; the body's disc at its true angular
/// radius however near). Inside the body is 0. Past the umbra's tip the
/// body hides at most its own disc's share, so it never darkens it whole.
/// All in one frame, m: `point`, the body's centre and the star's centre.
pub fn sunlight_past(point: DVec3, body: DVec3, body_radius: f64, star: DVec3) -> f64 {
    let to_body = body - point;
    let d = to_body.length();
    if d <= body_radius {
        return 0.0;
    }
    let to_star = star - point;
    let ds = to_star.length();
    if ds <= STAR_RADIUS_M {
        return 1.0;
    }
    let rs = (STAR_RADIUS_M / ds).asin();
    let rb = (body_radius / d).asin();
    let sep = to_star.angle_between(to_body);
    1.0 - disc_overlap(rs, rb, sep) / (PI * rs * rs)
}

/// The area two discs of radii `a` and `b` share, their centres `d` apart.
fn disc_overlap(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b {
        return 0.0;
    }
    if d <= (a - b).abs() {
        let r = a.min(b);
        return PI * r * r;
    }
    let ca = ((d * d + a * a - b * b) / (2.0 * d * a)).clamp(-1.0, 1.0);
    let cb = ((d * d + b * b - a * a) / (2.0 * d * b)).clamp(-1.0, 1.0);
    let k = (-d + a + b) * (d + a - b) * (d - a + b) * (d + a + b);
    a * a * ca.acos() + b * b * cb.acos() - 0.5 * k.max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_planet_shades_its_night_side_and_its_umbra_ends() {
        let r = 4_800.0;
        let star = DVec3::X * 300_000.0;
        let lit = |p: DVec3| sunlight_past(p, DVec3::ZERO, r, star);
        // noon over the sun's side, and high over it
        assert!((lit(DVec3::X * (r + 10.0)) - 1.0).abs() < 1e-9);
        assert!((lit(DVec3::X * 50_000.0) - 1.0).abs() < 1e-9);
        // deep on the night side, near the planet: the umbra
        assert_eq!(lit(-DVec3::X * (r + 2_000.0)), 0.0);
        // on the terminator, at the ground: half the disc behind the planet
        let half = lit(DVec3::Y * (r + 1.0) + DVec3::X * 0.0);
        assert!((half - 0.5).abs() < 0.05, "terminator {half}");
        // past the umbra's tip (95 km behind: the planet's disc smaller than the star's) the
        // planet hides only its own disc's share, and less the further out
        let past = lit(-DVec3::X * 400_000.0);
        assert!(past > 0.75 && past < 1.0, "beyond the umbra {past}");
        let far = lit(-DVec3::X * 3_000_000.0);
        assert!(far > past && far > 0.9, "far beyond {far}");
        // monotone across the penumbra, from the umbra out to full sun
        let mut last = -1.0;
        for k in 0..=40 {
            let y = r * (0.6 + 0.02 * f64::from(k));
            let v = lit(DVec3::new(-20_000.0, y, 0.0));
            assert!(v >= last - 1e-12, "at {y}: {v} after {last}");
            last = v;
        }
        assert!(last > 0.99);
    }

    fn at_day(day: u32, hour: f32) -> Clock {
        Clock::at(day, hour)
    }

    #[test]
    fn the_shipped_catalog_is_valid_and_has_every_body() {
        let s = System::shipped();
        for id in [
            "home",
            "lantern",
            "selene",
            "sequoia",
            "sprout",
            "crag",
            "quartz",
            "ochre",
            "verdance",
            "pebble",
            "amber",
            "cinder",
            "rime",
            "murk",
            "chloe",
            "hollow",
            "walter",
            "boota",
            "tidewater",
            "catsby",
            "frostbite",
            "hoar",
        ] {
            assert!(s.get(id).is_some(), "{id} is missing");
        }
        assert!(
            s.get("glaucus").is_none(),
            "Chloe took Glaucus's place (owner, 2026-12-01)"
        );
        assert_eq!(s.get("frostbite").unwrap().name, "Frostbite");
    }

    #[test]
    fn the_star_is_where_the_sun_is() {
        for (day, hour) in [(0, 12.0), (13, 3.0), (60, 18.5)] {
            let c = at_day(day, hour);
            let star = System::star_from_home(c);
            assert!((star.length() - 300_000.0).abs() < 1e-6);
            assert!(
                star.normalize()
                    .dot(c.sun_in_system().as_dvec3().normalize())
                    > 1.0 - 1e-9
            );
        }
    }

    #[test]
    fn tenebris_stands_on_its_orbit_round_the_star() {
        let s = System::shipped();
        let c = at_day(21, 9.0);
        let home = s.get(HOME).unwrap();
        // its own place from the star is the reverse of the star's from it (to the clock's f32 sun:
        // centimetres at 300 km)
        let from_star = s.planet_from_star(home, c);
        assert!((from_star + System::star_from_home(c)).length() < 1.0);
    }

    #[test]
    fn moons_keep_their_distance_from_their_planet() {
        let s = System::shipped();
        for day in [0, 7, 33, 99] {
            let c = at_day(day, 6.0);
            let placed = s.placed(c);
            let at = |id: &str| {
                placed
                    .iter()
                    .find(|p| s.bodies[p.index].id == id)
                    .unwrap()
                    .position_m
            };
            assert!((at("lantern").length() - 26_000.0).abs() < 1e-3);
            assert!(((at("catsby") - at("chloe")).length() - 120_000.0).abs() < 1e-3);
            assert!(((at("hoar") - at("frostbite")).length() - 48_000.0).abs() < 1e-3);
        }
    }

    #[test]
    fn planets_hold_their_orbits_round_the_star() {
        let s = System::shipped();
        let c = at_day(42, 12.0);
        let star = System::star_from_home(c);
        for p in s.placed(c) {
            let b = &s.bodies[p.index];
            if b.is_planet() {
                assert!(
                    ((p.position_m - star).length() - b.orbit_km * 1000.0).abs() < 1e-3,
                    "{}",
                    b.id
                );
            }
        }
    }

    #[test]
    fn nothing_meets_anything_over_a_year() {
        // validated statically; checked again by sampling, every half day of a year
        let s = System::shipped();
        for half in 0..(YEAR_DAYS as u32 * 2) {
            let c = Clock {
                seconds: half as f64 * DAY_S as f64 / 2.0,
            };
            let placed = s.placed(c);
            for (i, a) in placed.iter().enumerate() {
                let ba = &s.bodies[a.index];
                let home_gap = a.position_m.length() - ba.reach_m() - 4_800.0;
                assert!(home_gap > 0.0, "{} meets Tenebris", ba.id);
                for b in &placed[i + 1..] {
                    let bb = &s.bodies[b.index];
                    assert!(
                        (a.position_m - b.position_m).length() > ba.reach_m() + bb.reach_m(),
                        "{} meets {}",
                        ba.id,
                        bb.id
                    );
                }
            }
        }
    }

    #[test]
    fn a_catalog_with_touching_orbits_is_refused() {
        let mut s = System::shipped();
        s.bodies
            .iter_mut()
            .find(|b| b.id == "walter")
            .unwrap()
            .orbit_km = 50.5;
        assert!(s.validate().unwrap_err().contains("touch"));
        let mut s = System::shipped();
        s.bodies
            .iter_mut()
            .find(|b| b.id == "boota")
            .unwrap()
            .radius_m = 500.0;
        assert!(s.validate().unwrap_err().contains("ladder"));
    }
}
