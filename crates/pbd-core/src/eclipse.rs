//! How much of its star a point above a world sees past the world and its
//! air (`intro-cutscene` design 31, owner 2026-12-03: "factor in umbra and
//! penumbra of the planet ... This special sun light case will need to be
//! factored in for orbital rockets in the future").
//!
//! The star is a disc on the sky of its angular radius; the world a disc of
//! `asin(R / d)` round the way to its centre. The share of the star's disc
//! the world's disc hides is the umbra and the penumbra (two discs, their
//! overlap exact). Round the world's disc is its air: the sky between the
//! world's limb and its shell's limb (the whole sky round a point inside the
//! shell) is cut into bands by angle from the world's centre, each band's
//! overlap with the star's disc taken exactly, and each band's light is the
//! transmittance of a ray at its middle through the air, per colour channel.
//! So the star comes out from behind a world red and dim and whitens as it
//! clears the air.
//!
//! The air is the sky's own (`sky_atmosphere.wgsl`'s `air_density`): its
//! density `exp(-h / (0.22 shell))`, tapered over the shell's outer band, and
//! its optical depth at the zenith from the ground the lighting model's
//! (`sky_light::TAU + TAU_M`). A ray's depth is the zenith depth times its
//! column over the vertical column from the ground.
//!
//! All lengths in metres, in one frame whose origin is the world's centre.
//! The ground does not use this: the terrain and everything lit like it keep
//! the local horizon's cut (`sun-shadows` decision 5) and `sun_air`.

use glam::DVec3;
use std::f64::consts::PI;

/// The scale height as a share of the shell (`sky.rs`'s `atmosphere.y`).
pub const SCALE_SHARE: f64 = 0.22;
/// Where in the shell (a share of its height) its density starts to taper
/// to nothing at its top (`air_density`'s `outer_taper`).
pub const TAPER_FROM: f64 = 0.72;
/// How many bands of the sky round the world's limb the star's disc is cut
/// into, and how many steps each band's ray is integrated in.
const BANDS: usize = 24;
const STEPS: usize = 64;

/// A world's air, as the light past it sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// The shell's height over the ground, m.
    pub shell_m: f64,
    /// The optical depth straight up from the ground, red, green, blue.
    pub tau: [f64; 3],
    /// The column straight up from the ground, m of ground density.
    vertical: f64,
}

impl Air {
    /// The air of a world of radius `radius_m` whose shell is `share` of its
    /// radius (Tenebris's 0.2), as the sky draws it, with the lighting
    /// model's zenith depths.
    pub fn of_shell(radius_m: f64, share: f64) -> Self {
        let tau = crate::sky_light::TAU.map(|t| f64::from(t + crate::sky_light::TAU_M));
        Self::new(radius_m * share.max(0.0), tau)
    }

    /// An air `shell_m` high with zenith depths `tau`.
    pub fn new(shell_m: f64, tau: [f64; 3]) -> Self {
        let mut air = Self {
            shell_m: shell_m.max(1.0),
            tau,
            vertical: 1.0,
        };
        let n = 512;
        let dh = air.shell_m / n as f64;
        air.vertical = (0..n)
            .map(|i| air.density((i as f64 + 0.5) * dh) * dh)
            .sum::<f64>()
            .max(1e-9);
        air
    }

    /// The air's density at a height over the ground, the ground's 1.
    pub fn density(&self, h_m: f64) -> f64 {
        let a = (h_m / self.shell_m).max(0.0);
        if a >= 1.0 {
            return 0.0;
        }
        let t = ((a - TAPER_FROM) / (1.0 - TAPER_FROM)).clamp(0.0, 1.0);
        (-a / SCALE_SHARE).exp() * (1.0 - t * t * (3.0 - 2.0 * t))
    }

    /// The light let through along a ray from `point` (its distance `d`
    /// from the centre of a world of radius `r`) at `theta` from the way to
    /// the centre, per channel. The ray is taken to miss the ground.
    fn through(&self, d: f64, r: f64, theta: f64) -> [f64; 3] {
        let top = r + self.shell_m;
        let b = d * theta.cos();
        let c = d * d - top * top;
        let disc = b * b - c;
        if disc <= 0.0 {
            return [1.0; 3];
        }
        let root = disc.sqrt();
        let (t0, t1) = if d < top {
            (0.0, b + root)
        } else {
            (b - root, b + root)
        };
        if t1 <= 0.0 {
            return [1.0; 3];
        }
        let t0 = t0.max(0.0);
        let dt = (t1 - t0) / STEPS as f64;
        let mut column = 0.0;
        for i in 0..STEPS {
            let t = t0 + (i as f64 + 0.5) * dt;
            let rr = (d * d + t * t - 2.0 * d * t * theta.cos()).max(0.0).sqrt();
            column += self.density(rr - r) * dt;
        }
        let k = column / self.vertical;
        self.tau.map(|tau| (-tau * k).exp())
    }
}

/// The area two discs of angular radii `a` and `b` share, their centres
/// `d` apart (small discs on the sky, taken flat).
pub fn disc_overlap(a: f64, b: f64, d: f64) -> f64 {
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

/// How much of a star's disc (angular radius `a`, its centre `sep` from the
/// way to the world's centre) lies within `rho` of that way. Past a right
/// angle it is the disc less what lies within `pi - rho` of the way out.
fn within(a: f64, sep: f64, rho: f64) -> f64 {
    if rho <= 0.0 {
        return 0.0;
    }
    if rho >= PI {
        return PI * a * a;
    }
    if rho <= 0.5 * PI {
        disc_overlap(a, rho, sep)
    } else {
        PI * a * a - disc_overlap(a, PI - rho, PI - sep)
    }
}

/// The light of the star a point sees past a world, per channel, 1 for the
/// whole disc above any air: `point` from the world's centre, the world's
/// radius, its air (none for an airless world), the unit way to the star and
/// the star's angular radius, radians. Inside the world it is 0.
pub fn sun_seen(
    point: DVec3,
    radius_m: f64,
    air: Option<&Air>,
    to_sun: DVec3,
    sun_radius_rad: f64,
) -> [f64; 3] {
    let d = point.length();
    if d <= radius_m || !d.is_finite() {
        return [0.0; 3];
    }
    let a = sun_radius_rad.clamp(1e-6, 0.5);
    let area = PI * a * a;
    let nadir = -point / d;
    let sep = to_sun.normalize_or_zero().angle_between(nadir);
    let rho_ground = (radius_m / d).clamp(-1.0, 1.0).asin();
    let Some(air) = air else {
        let f = 1.0 - within(a, sep, rho_ground) / area;
        return [f.clamp(0.0, 1.0); 3];
    };
    let top = radius_m + air.shell_m;
    let rho_air = if d < top {
        PI
    } else {
        (top / d).clamp(-1.0, 1.0).asin()
    };
    let clear = area - within(a, sep, rho_air);
    let mut light = [clear; 3];
    let lo = rho_ground.max(sep - a);
    let hi = rho_air.min(sep + a);
    if hi > lo {
        let step = (hi - lo) / BANDS as f64;
        let mut below = within(a, sep, lo);
        for k in 0..BANDS {
            let r1 = lo + (k + 1) as f64 * step;
            let upto = within(a, sep, r1);
            let share = (upto - below).max(0.0);
            below = upto;
            if share <= 0.0 {
                continue;
            }
            let t = air.through(d, radius_m, lo + (k as f64 + 0.5) * step);
            for c in 0..3 {
                light[c] += share * t[c];
            }
        }
    }
    light.map(|l| (l / area).clamp(0.0, 1.0))
}

/// [`sun_seen`] for a point and a world's centre in any one frame.
pub fn sun_seen_from(
    point: DVec3,
    centre: DVec3,
    radius_m: f64,
    air: Option<&Air>,
    to_sun: DVec3,
    sun_radius_rad: f64,
) -> [f64; 3] {
    sun_seen(point - centre, radius_m, air, to_sun, sun_radius_rad)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 4_800.0;
    /// Tenebris's star from Tenebris: 20 km at 300 km.
    const SUN: f64 = 20_000.0 / 300_000.0;

    fn air() -> Air {
        Air::of_shell(R, 0.2)
    }

    /// A point `h` over the world on the line across the shadow's edge:
    /// the sun along +X, the point at `x` along it and `h` off the axis.
    fn across(x: f64, off: f64) -> DVec3 {
        DVec3::new(x, off, 0.0)
    }

    #[test]
    fn in_full_sun_on_the_day_side() {
        let p = DVec3::new(3.0 * R, 0.0, 0.0);
        assert_eq!(sun_seen(p, R, None, DVec3::X, SUN), [1.0; 3]);
        let lit = sun_seen(p, R, Some(&air()), DVec3::X, SUN);
        assert!(lit.iter().all(|c| (*c - 1.0).abs() < 1e-9), "{lit:?}");
        // and over the night side but well off the shadow: a station past
        // the terminator
        let station = DVec3::new(-0.5 * R, 1.6 * R, 0.0);
        let lit = sun_seen(station, R, Some(&air()), DVec3::X, SUN);
        assert!(lit.iter().all(|c| *c > 0.999), "{lit:?}");
    }

    #[test]
    fn dark_in_the_umbra() {
        let p = DVec3::new(-2.0 * R, 0.0, 0.0);
        assert_eq!(sun_seen(p, R, None, DVec3::X, SUN), [0.0; 3]);
        let lit = sun_seen(p, R, Some(&air()), DVec3::X, SUN);
        assert!(lit.iter().all(|c| *c < 1e-3), "{lit:?}");
        assert_eq!(
            sun_seen(DVec3::X * 0.5 * R, R, None, DVec3::X, SUN),
            [0.0; 3]
        );
    }

    /// Out of the shadow across its edge: the light rises smoothly, never
    /// backwards, red first, through a penumbra the air widens.
    #[test]
    fn the_penumbra_is_smooth_monotonic_and_reddened() {
        let x = -1.5 * R;
        let steps = 2000;
        let path = |i: usize| across(x, 0.6 * R + 0.8 * R * i as f64 / steps as f64);
        let bare: Vec<f64> = (0..=steps)
            .map(|i| sun_seen(path(i), R, None, DVec3::X, SUN)[0])
            .collect();
        let aired: Vec<[f64; 3]> = (0..=steps)
            .map(|i| sun_seen(path(i), R, Some(&air()), DVec3::X, SUN))
            .collect();
        assert!(bare[0] < 1e-9 && bare[steps] > 1.0 - 1e-9);
        assert!(aired[0][0] < 1e-6 && aired[steps].iter().all(|c| *c > 0.999));
        for w in bare.windows(2) {
            assert!(w[1] >= w[0] - 1e-9, "the bare penumbra goes back");
            assert!(w[1] - w[0] < 0.01, "a step in the bare penumbra");
        }
        for w in aired.windows(2) {
            for (c, (now, was)) in w[1].iter().zip(&w[0]).enumerate() {
                assert!(now >= &(was - 1e-6), "channel {c} goes back");
                assert!(now - was < 0.01, "a step in channel {c}");
            }
        }
        // the air widens it: the bare disc is whole before the aired one
        let whole = |s: &[f64]| s.iter().position(|l| *l > 0.99).unwrap();
        let first = |s: &[f64]| s.iter().position(|l| *l > 0.01).unwrap();
        let red: Vec<f64> = aired.iter().map(|c| c[0]).collect();
        let blue: Vec<f64> = aired.iter().map(|c| c[2]).collect();
        assert!(whole(&red) > whole(&bare), "the air widens the penumbra");
        assert!(
            whole(&blue) - first(&red) > whole(&bare) - first(&bare),
            "the change takes longer with the air"
        );
        // red before blue: somewhere in it the light is plainly red
        assert!(
            aired.iter().any(|c| c[0] > 0.2 && c[2] < 0.5 * c[0]),
            "the edge of the shadow is red"
        );
        for c in &aired {
            assert!(c[0] >= c[2] - 1e-9, "blue is never ahead of red");
        }
    }

    /// Climbing straight up from a world's night side into the sun that
    /// stands under its local horizon: the light comes before the local
    /// horizon would let it, and rises without a step.
    #[test]
    fn a_climb_sees_the_sun_under_its_local_horizon() {
        // the sun 15 degrees under the local horizon of a point on the ground
        let up = DVec3::Y;
        let sun = DVec3::new(
            (-15f64).to_radians().cos(),
            (-15f64).to_radians().sin(),
            0.0,
        )
        .normalize();
        let lit = |h: f64| sun_seen(up * (R + h), R, Some(&air()), sun, SUN);
        assert!(lit(1.0)[0] < 1e-6);
        assert!(lit(600.0).iter().all(|c| *c > 0.3), "{:?}", lit(600.0));
        let mut last = [0.0; 3];
        for i in 0..=600 {
            let now = lit(i as f64);
            for c in 0..3 {
                assert!(now[c] >= last[c] - 1e-6);
                assert!(now[c] - last[c] < 0.05, "a step at {i} m");
            }
            last = now;
        }
    }

    #[test]
    fn the_same_round_a_world_off_the_origin() {
        let centre = DVec3::new(1.0e9, -3.0e8, 7.0e7);
        let p = across(-1.5 * R, 0.95 * R);
        let here = sun_seen(p, R, Some(&air()), DVec3::X, SUN);
        let there = sun_seen_from(centre + p, centre, R, Some(&air()), DVec3::X, SUN);
        for c in 0..3 {
            assert!((here[c] - there[c]).abs() < 1e-9);
            assert!(here[c] > 0.0 && here[c] < 1.0, "in the penumbra: {here:?}");
        }
    }

    /// With no air it is `system::sunlight_past`'s share.
    #[test]
    fn airless_is_the_bare_discs() {
        let star = DVec3::X * 300_000.0;
        for i in 0..50 {
            let p = across(-1.5 * R, 0.8 * R + 0.01 * R * i as f64);
            let a = crate::system::sunlight_past(p, DVec3::ZERO, R, star);
            let rs = (crate::system::STAR_RADIUS_M / (star - p).length()).asin();
            let b = sun_seen(p, R, None, (star - p).normalize(), rs)[0];
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
    }
}
