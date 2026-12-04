//! The moons' light on the night side (`moonlight`; the owner, 2026-12-03:
//! "tenebris should have a moon, moon light?", "it just seems kinda flat
//! shaded at night").
//!
//! Each moon of the planet is placed by [`System::placed`] at the clock's
//! time (on rails, f64, the system frame relative to the planet's centre) and
//! turned into the planet's frame by the sky's one rotation. Its way and its
//! light are taken from the OBSERVER, not the centre: Lantern is 26 km out
//! over a 4.8 km world, so parallax moves it by up to eleven degrees and
//! brings it half again as bright overhead.
//!
//! How bright: a Lambert sphere's phase law at the moon's phase angle (the
//! angle at the moon between the star and the observer), times its albedo
//! and its solid angle, against a full Lantern at its orbit's distance; times
//! the share of the star the planet leaves it (an eclipse). The game's unit
//! for that reference is `lighting.ron`'s `moon_light`.
//!
//! All lengths metres. The frame of every position passed in is named: the
//! planet's frame (its axes), with any origin, so long as the planet's
//! centre and the observer are given in the same one.

use crate::daylight::Clock;
use crate::system::{HOME, System, sunlight_past};
use glam::DVec3;
use std::f64::consts::PI;

/// The moon the others are measured against.
pub const REFERENCE: &str = "lantern";

/// A moon's albedo: Lantern a pale moon worth its name, any other a grey
/// one's. Only their ratio is seen (`moon_light` sets the scale).
pub fn albedo(id: &str) -> f64 {
    match id {
        "lantern" => 0.14,
        _ => 0.12,
    }
}

/// One moon as the observer sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonSeen {
    /// Index into [`System::bodies`].
    pub index: usize,
    /// The way to it from the observer, unit, the planet's frame.
    pub direction: DVec3,
    /// The sine of its elevation over the observer's horizon.
    pub elevation: f64,
    /// Its apparent radius, radians.
    pub angular_radius: f64,
    /// Its phase angle, radians: 0 full, pi new.
    pub phase_angle: f64,
    /// The share of its disc that is lit, 0..1.
    pub lit_fraction: f64,
    /// The light it sends, against a full Lantern at its orbit's distance:
    /// phase, albedo, size and eclipse, before the air and the horizon.
    pub strength: f64,
}

/// The Lambert sphere's phase law: the light a sphere sends at phase angle
/// `a` against at full. One at full, `1 / pi` at half, none at new.
pub fn lambert_phase(a: f64) -> f64 {
    let a = a.clamp(0.0, PI);
    ((a.sin() + (PI - a) * a.cos()) / PI).max(0.0)
}

/// Every moon of the planet seen from `observer`, at `clock`: the planet's
/// centre `centre` and the observer in the same frame (the planet's axes),
/// metres. `planet_radius` is the world's, for the eclipse.
pub fn moons_seen(
    system: &System,
    clock: Clock,
    centre: DVec3,
    observer: DVec3,
    planet_radius: f64,
) -> Vec<MoonSeen> {
    let turn = clock.sky_from_system().as_dquat();
    let star_sys = System::star_from_home(clock);
    let star = turn * star_sys;
    let at = observer - centre;
    let up = at.normalize_or(DVec3::Y);
    let reference = system
        .get(REFERENCE)
        .map(|b| (albedo(&b.id) * (b.radius_m / (b.orbit_km * 1000.0)).powi(2)).max(1e-12))
        .unwrap_or(1.0);
    let mut out = Vec::new();
    for placed in system.placed(clock) {
        let body = &system.bodies[placed.index];
        if body.parent != HOME {
            continue;
        }
        let moon = turn * placed.position_m;
        let to_moon = moon - at;
        let d = to_moon.length();
        if d <= body.radius_m {
            continue;
        }
        let direction = to_moon / d;
        // From the centre itself (a test's way to stand under a moon) there
        // is no horizon: up is the way to it.
        let up = if at.length_squared() > 0.0 {
            up
        } else {
            direction
        };
        let phase_angle = (star - moon).angle_between(at - moon);
        let eclipse = sunlight_past(placed.position_m, DVec3::ZERO, planet_radius, star_sys);
        let size = (body.radius_m / d).powi(2);
        out.push(MoonSeen {
            index: placed.index,
            direction,
            elevation: direction.dot(up),
            angular_radius: (body.radius_m / d).asin(),
            phase_angle,
            lit_fraction: (1.0 + phase_angle.cos()) / 2.0,
            strength: lambert_phase(phase_angle) * albedo(&body.id) * size * eclipse / reference,
        });
    }
    out
}

/// How much of the moons' light is let through by the sun at elevation `e`
/// (its sine) at the observer: none while the sun is up or within about two
/// degrees under, whole at eight under. The sun's light is nil before it
/// starts, so the cascades can change hands at its edge with nothing popping.
pub fn night_share(e: f32) -> f32 {
    let t = ((e - -0.04) / (-0.14 - -0.04)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The colour of a moon's light at elevation `e` (its sine), for
/// `strength` 1 and a `gain` (`moon_light`) and `tint` (`moon_tint`): the
/// sun's air between (reddened and dimmed low, cut under the horizon), over
/// its value at 60 degrees.
pub fn moon_rgb(e: f32, strength: f32, gain: f32, tint: [f32; 3]) -> [f32; 3] {
    let air = crate::sky_light::sun_air(e);
    let now = crate::sky_light::SUN_NOW;
    [0, 1, 2].map(|i| (air[i] / now[i]).max(0.0) * strength * gain * tint[i])
}

/// Which moon casts the shadows, given each one's light now (its luminance at
/// the observer, already cut by the night and its horizon) and which cast
/// last frame: the brightest one that gives any light, kept until another is
/// half again as bright. `None`: the sun keeps the cascades.
pub fn caster(light: &[f32], was: Option<usize>) -> Option<usize> {
    const LEAST: f32 = 1e-4;
    const KEEP: f32 = 1.5;
    let best = light
        .iter()
        .enumerate()
        .filter(|(_, l)| **l > LEAST)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)?;
    match was {
        Some(w) if w < light.len() && light[w] > LEAST && light[best] < light[w] * KEEP => Some(w),
        _ => Some(best),
    }
}

/// How much the moons light a face turned up: each one's strength times its
/// elevation, over the horizon only.
pub fn night_light(moons: &[MoonSeen]) -> f64 {
    moons
        .iter()
        .map(|m| m.strength * m.elevation.max(0.0))
        .sum()
}

/// Seconds from `clock` to the most moonlit moment of the next `days` at a
/// point on the ground (`up`, the planet's frame) while the sun stands well
/// under its horizon there (a sine under -0.15, about nine degrees): the
/// intro cutscene's night (`moonlight` design 8). Searched every 30 s; the
/// darkest moment of the first night where no moon lights any.
pub fn to_moonlit_night(
    system: &System,
    clock: Clock,
    up: glam::Vec3,
    planet_radius: f64,
    days: f32,
) -> f32 {
    let at = up.normalize_or(glam::Vec3::Y).as_dvec3() * planet_radius;
    let mut best = (0.0_f64, None);
    let mut s = 0.0_f32;
    let end = days * crate::daylight::DAY_S;
    while s <= end {
        let mut c = clock;
        c.advance(s);
        if c.elevation(up) < -0.15 {
            let light = night_light(&moons_seen(system, c, DVec3::ZERO, at, planet_radius));
            if light > best.0 {
                best = (light, Some(s));
            }
        }
        s += 30.0;
    }
    best.1.unwrap_or_else(|| clock.to_darkest(up))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight::{Clock, DAY_S};

    const R: f64 = 4800.0;

    fn lantern(system: &System) -> usize {
        system
            .bodies
            .iter()
            .position(|b| b.id == "lantern")
            .unwrap()
    }

    /// Lantern from a point on the ground at `up`, at `clock`.
    fn seen(system: &System, clock: Clock, up: DVec3) -> MoonSeen {
        let at = up.normalize() * R;
        moons_seen(system, clock, DVec3::ZERO, at, R)
            .into_iter()
            .find(|m| m.index == lantern(system))
            .unwrap()
    }

    #[test]
    fn the_phase_law_runs_from_full_to_new() {
        assert!((lambert_phase(0.0) - 1.0).abs() < 1e-12);
        assert!((lambert_phase(PI / 2.0) - 1.0 / PI).abs() < 1e-12);
        assert!(lambert_phase(PI).abs() < 1e-12);
    }

    #[test]
    fn both_moons_are_seen_and_selene_is_the_dimmer() {
        let system = System::shipped();
        let clock = Clock::at(0, 0.0);
        let moons = moons_seen(&system, clock, DVec3::ZERO, DVec3::Y * R, R);
        let ids: Vec<&str> = moons
            .iter()
            .map(|m| system.bodies[m.index].id.as_str())
            .collect();
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert!(ids.contains(&"lantern") && ids.contains(&"selene"));
        // full for full, at the same distance Selene is about a tenth
        let l = system.get("lantern").unwrap();
        let s = system.get("selene").unwrap();
        let ratio = albedo("selene") * (s.radius_m / (s.orbit_km * 1e3)).powi(2)
            / (albedo("lantern") * (l.radius_m / (l.orbit_km * 1e3)).powi(2));
        assert!(ratio < 0.1 && ratio > 0.05, "{ratio}");
    }

    /// A moon under the observer's horizon gives no light there.
    #[test]
    fn a_moon_below_the_horizon_gives_no_light() {
        let system = System::shipped();
        let clock = Clock::at(3, 0.0);
        // the way to it from the centre: stand under it, then on the far side
        let from_centre = moons_seen(&system, clock, DVec3::ZERO, DVec3::ZERO, R)
            .into_iter()
            .find(|m| m.index == lantern(&system))
            .unwrap();
        let m = from_centre;
        let over = seen(&system, clock, m.direction);
        assert!(over.elevation > 0.99);
        let under = seen(&system, clock, -m.direction);
        assert!(under.elevation < 0.0);
        let rgb = moon_rgb(
            under.elevation as f32,
            under.strength as f32,
            0.06,
            [0.7, 0.8, 1.0],
        );
        assert_eq!(rgb, [0.0; 3]);
        let rgb = moon_rgb(
            over.elevation as f32,
            over.strength as f32,
            0.06,
            [0.7, 0.8, 1.0],
        );
        assert!(over.strength > 0.0 && rgb[1] > 0.0 || over.lit_fraction < 0.01);
    }

    /// A full moon lights more than a crescent of the same moon, seen from
    /// the same height over it.
    #[test]
    fn a_full_moon_gives_more_than_a_crescent() {
        let system = System::shipped();
        // A moon in the ecliptic is in Tenebris's umbra at its very fullest
        // (an eclipse, `sunlight_past`), so "full" is the brightest seen.
        let mut full = (0.0, 0.0);
        let mut crescent = (0.0, 0.0);
        // over ten days, every 20 s, the moon from straight under it
        let mut s = 0.0;
        while s < 10.0 * f64::from(DAY_S) {
            let clock = Clock { seconds: s };
            let below = moons_seen(&system, clock, DVec3::ZERO, DVec3::ZERO, R)
                .into_iter()
                .find(|m| m.index == lantern(&system))
                .unwrap();
            let m = seen(&system, clock, below.direction);
            if m.strength > full.1 {
                full = (m.lit_fraction, m.strength);
            }
            if (m.lit_fraction - 0.2).abs() < 0.02 {
                crescent = (m.lit_fraction, m.strength);
            }
            s += 20.0;
        }
        assert!(full.0 > 0.95, "a full Lantern is reached: {full:?}");
        assert!(crescent.1 > 0.0, "a crescent is reached: {crescent:?}");
        assert!(
            full.1 > 3.0 * crescent.1,
            "full {full:?} crescent {crescent:?}"
        );
    }

    /// By day the moons light nothing: the night's share is nil while the
    /// sun is up, and whole only well under the horizon.
    #[test]
    fn moonlight_is_zero_by_day() {
        for e in [1.0, 0.5, 0.1, 0.0, -0.02, -0.04] {
            assert_eq!(night_share(e), 0.0, "{e}");
        }
        assert!(night_share(-0.08) > 0.0);
        assert_eq!(night_share(-0.14), 1.0);
        assert_eq!(night_share(-1.0), 1.0);
    }

    /// One caster at a time: none without light, the brightest otherwise,
    /// and the one that cast keeps it against a slightly brighter other.
    #[test]
    fn only_one_moon_casts_at_a_time() {
        assert_eq!(caster(&[0.0, 0.0], None), None);
        assert_eq!(caster(&[0.0, 0.0], Some(0)), None);
        assert_eq!(caster(&[0.5, 0.1], None), Some(0));
        assert_eq!(caster(&[0.1, 0.5], None), Some(1));
        assert_eq!(caster(&[0.4, 0.5], Some(0)), Some(0));
        assert_eq!(caster(&[0.3, 0.5], Some(0)), Some(1));
        assert_eq!(caster(&[0.0, 0.5], Some(0)), Some(1));
    }

    /// The planet's centre and the observer moved together by any offset
    /// see the same moons, the same way, as bright.
    #[test]
    fn an_offset_planet_sees_the_same_moons() {
        let system = System::shipped();
        let clock = Clock::at(5, 1.5);
        let at = DVec3::new(0.3, 0.8, -0.5).normalize() * (R + 12.0);
        let home = moons_seen(&system, clock, DVec3::ZERO, at, R);
        let offset = DVec3::new(3.0e9, -1.2e8, 7.5e7);
        let away = moons_seen(&system, clock, offset, offset + at, R);
        assert_eq!(home.len(), away.len());
        for (a, b) in home.iter().zip(&away) {
            assert_eq!(a.index, b.index);
            assert!(a.direction.distance(b.direction) < 1e-6);
            assert!((a.elevation - b.elevation).abs() < 1e-6);
            assert!((a.strength - b.strength).abs() < 1e-6 * a.strength.max(1e-9));
        }
    }

    /// The cutscene's night (design 8): from a moonless start the search
    /// lands on a night with Lantern up and lit, the sun well down.
    #[test]
    fn the_moonlit_night_is_dark_and_moonlit() {
        let system = System::shipped();
        let up = glam::Vec3::new(0.8776, 0.4794, 0.0).normalize();
        for day in [0, 3, 11] {
            let start = Clock::at(day, 12.0);
            let secs = to_moonlit_night(&system, start, up, R, 10.0);
            assert!((0.0..=10.0 * DAY_S).contains(&secs));
            let mut c = start;
            c.advance(secs);
            assert!(c.elevation(up) < -0.15);
            let moons = moons_seen(&system, c, DVec3::ZERO, up.as_dvec3() * R, R);
            let l = moons.iter().find(|m| m.index == lantern(&system)).unwrap();
            assert!(
                l.elevation > 0.3 && l.lit_fraction > 0.6,
                "day {day}: {l:?}"
            );
        }
    }

    /// A measurement instrument, run by hand: for each of the first twenty
    /// nights at `PBD_MOON_AT=<lat>,<lon>` (degrees; the default spawn's
    /// otherwise), the hour the moons light most while the sun is well
    /// down, and each moon then.
    #[test]
    #[ignore]
    fn print_the_moons_by_night() {
        let system = System::shipped();
        let (lat, lon) = std::env::var("PBD_MOON_AT")
            .ok()
            .and_then(|v| {
                let (a, b) = v.split_once(',')?;
                Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?))
            })
            .unwrap_or((28.64, 0.0));
        let up = crate::geo::direction(crate::geo::LatLon {
            lat: lat.to_radians(),
            lon: lon.to_radians(),
        });
        // `PBD_MOON_HOUR=<h>`: that hour of each day, not the most moonlit
        let hour = std::env::var("PBD_MOON_HOUR")
            .ok()
            .and_then(|h| h.parse::<f32>().ok());
        for day in 0..20u32 {
            let start = Clock::at(day, 0.0);
            let secs = match hour {
                Some(h) => h * DAY_S / 24.0,
                None => to_moonlit_night(&system, start, up, R, 1.0),
            };
            let mut c = start;
            c.advance(secs);
            let moons = moons_seen(&system, c, DVec3::ZERO, up.as_dvec3() * R, R);
            let line: Vec<String> = moons
                .iter()
                .map(|m| {
                    format!(
                        "{} el {:+.2} lit {:.2} str {:.3}",
                        system.bodies[m.index].id, m.elevation, m.lit_fraction, m.strength
                    )
                })
                .collect();
            println!(
                "day {day} {:.2}h sun {:+.2} light {:.3} {}",
                c.hour(),
                c.elevation(up),
                night_light(&moons),
                line.join(" | ")
            );
        }
    }
}
