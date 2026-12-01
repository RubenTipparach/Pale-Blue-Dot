//! Falls (`survival-mode` design 3): damage from the downward speed at
//! impact, along the body's own up, in its own gravity. Water deep enough to
//! swim in cancels it.

use glam::Vec3;

use super::config::FallConfig;

/// What the body landed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Ground, or water shallower than `water_depth_layers`.
    Ground,
    /// Water this many layers deep at the landing.
    Water { depth_layers: u32 },
}

/// The downward speed at impact along `up`, m/s, from the walker's local
/// velocity and the up the origin gives for its position (never a local
/// position's own direction). Rising or level is 0.
pub fn impact_speed(velocity: Vec3, up: Vec3) -> f32 {
    (-velocity.dot(up)).max(0.0)
}

/// The speed below which a landing never hurts on a body whose surface
/// gravity is `gravity_mps2`: `sqrt(2 g h_safe)`.
pub fn safe_speed(cfg: &FallConfig, gravity_mps2: f32) -> f32 {
    (2.0 * gravity_mps2.max(0.0) * cfg.safe_height_m).sqrt()
}

/// The impact speed a landing is judged at: the fastest downward speed seen
/// while airborne, but never more than a fall of `dropped_m` (the highest
/// point reached minus the landing) could reach under `gravity_mps2`, with
/// 10% and 0.5 m/s over it for a frame's sampling. A physics push that
/// spikes one frame's velocity is not a fall.
pub fn bounded_impact(peak_mps: f32, dropped_m: f32, gravity_mps2: f32) -> f32 {
    let free = (2.0 * gravity_mps2.max(0.0) * dropped_m.max(0.0)).sqrt();
    peak_mps.min(1.1 * free + 0.5)
}

/// The drop a landing is judged on, m. A plain fall is judged from the
/// highest point reached (`top`). A jump (the feet rose more than
/// [`JUMP_RISE_M`] above `takeoff`) is judged only on how far below the
/// takeoff it lands: the jump's own height is the walker's, not a fall
/// (run 6, 2026-11-30: a jump landing a few tenths of a metre lower than
/// it left still hurt in low gravity).
pub fn judged_drop(top: f64, takeoff: f64, landing: f64) -> f32 {
    if top - takeoff > JUMP_RISE_M {
        (takeoff - landing).max(0.0) as f32
    } else {
        (top - landing).max(0.0) as f32
    }
}

/// Whether the feet's radius moved this frame by more than the body's own
/// speed along up could carry them (with a metre to spare): the game moved
/// the walker (a wake-up at the spawn, a lift out of the ground), and no
/// fall is carried across it (run 7, 2026-11-30: woken at a spawn whose
/// ground had not loaded, lifted out and judged a 7 m fall).
pub fn moved_not_fell(was: Option<f64>, now: f64, vertical_mps: f32, dt: f32) -> bool {
    was.is_some_and(|was| (now - was).abs() > 1.0 + 2.0 * f64::from(vertical_mps.abs() * dt))
}

/// Contact held this long ends a fall, s. A shorter touch followed by more
/// falling (a ledge's corner brushed, a bank's lip clipped) is not a
/// landing: the fall goes on from its own top and is judged once, where it
/// ends (run 12, 2026-11-30: a 3.6 m step-off logged no landing; an 8.7 m
/// drop was judged on its first 5.0 m).
pub const SETTLE_S: f32 = 0.1;

/// Leaving a touch rising faster than this is a jump off it, m/s: the touch
/// was a landing.
pub const JUMP_OFF_MPS: f32 = 0.5;

/// A fall in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Airborne {
    top: f64,
    takeoff: f64,
    peak_mps: f32,
    /// The radius and the seconds of a touch not yet settled.
    touch: Option<(f64, f32)>,
}

/// A fall that has ended, to be judged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ended {
    /// The whole drop, from the highest point reached to the landing, m.
    pub drop_m: f32,
    /// How far the walker's own jump lifted it above its takeoff, m (0 for
    /// a plain step-off): that height comes back as the jump's own speed,
    /// and is not a fall.
    pub rise_m: f32,
    /// The drop below the takeoff ([`judged_drop`]), m.
    pub below_takeoff_m: f32,
    /// The fastest downward speed along up seen while airborne, m/s.
    pub peak_mps: f32,
    /// It ended in water (the body wet), not on the ground.
    pub in_water: bool,
}

impl Ended {
    /// The impact speed the landing is judged at, m/s: the fastest
    /// downward speed seen, never more than the whole drop could give
    /// ([`bounded_impact`]), less the speed the walker's own jump gave it
    /// (`v^2 - 2 g rise`). A jump that comes down where it left lands at
    /// its own speed, judged as nothing; a jump off a ledge lands as a fall
    /// from the takeoff (run 12: a jump from a pillar's top, drifted off
    /// its edge, fell 3.85 m from the apex and was judged only on the
    /// 2 m or less below the takeoff, so it logged no landing).
    pub fn impact_mps(&self, gravity_mps2: f32) -> f32 {
        let v = bounded_impact(self.peak_mps, self.drop_m, gravity_mps2);
        (v * v - 2.0 * gravity_mps2.max(0.0) * self.rise_m)
            .max(0.0)
            .sqrt()
    }
}

impl Airborne {
    fn ended(&self, at: f64, in_water: bool) -> Ended {
        let rise = self.top - self.takeoff;
        Ended {
            drop_m: (self.top - at).max(0.0) as f32,
            rise_m: if rise > JUMP_RISE_M { rise as f32 } else { 0.0 },
            below_takeoff_m: judged_drop(self.top, self.takeoff, at),
            peak_mps: self.peak_mps,
            in_water,
        }
    }
}

/// Reads falls off the walker's motion along up, frame by frame
/// (`survival-mode` design 3). Damage comes from the speed at impact, so a
/// fall ends where the body's downward speed is taken by what it meets:
/// water at once, the ground once contact has held [`SETTLE_S`]. A slide
/// that stays in contact is not a fall; a second drop after the body has
/// settled is a fall of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FallTracker {
    fall: Option<Airborne>,
    /// The radius the feet last stood at: the takeoff of the next fall.
    stood_at: Option<f64>,
}

impl FallTracker {
    /// Forget any fall in progress (the game moved the walker).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether a fall is in progress (airborne, or a touch not settled).
    pub fn falling(&self) -> bool {
        self.fall.is_some()
    }

    /// One frame: the feet's radius, the speed along up (m/s, rising
    /// positive), whether the walker stands on something and whether the
    /// body is in water. Returns a fall that ended this frame.
    pub fn step(
        &mut self,
        radius: f64,
        vertical_mps: f32,
        grounded: bool,
        wet: bool,
        dt: f32,
    ) -> Option<Ended> {
        if wet {
            self.stood_at = None;
            let f = self.fall.take()?;
            return Some(f.ended(f.touch.map_or(radius, |(r, _)| r), true));
        }
        if grounded {
            self.stood_at = Some(radius);
            let f = self.fall.as_mut()?;
            let (at, held) = f.touch.get_or_insert((radius, 0.0));
            *held += dt;
            if *held + 1e-6 >= SETTLE_S {
                let at = *at;
                let f = self.fall.take()?;
                return Some(f.ended(at, false));
            }
            return None;
        }
        // Airborne and dry.
        let mut ended = None;
        if let Some(f) = self.fall
            && let Some((at, _)) = f.touch
            && vertical_mps > JUMP_OFF_MPS
        {
            // Jumped off the touch: it was a landing.
            ended = Some(f.ended(at, false));
            self.fall = None;
            self.stood_at = Some(at);
        }
        let takeoff = self.stood_at.take().unwrap_or(radius);
        let f = self.fall.get_or_insert(Airborne {
            top: radius,
            takeoff,
            peak_mps: 0.0,
            touch: None,
        });
        // A brief touch with more falling after it: the fall goes on.
        f.touch = None;
        f.top = f.top.max(radius);
        f.peak_mps = f.peak_mps.max(-vertical_mps);
        ended
    }
}

/// A rise above the takeoff past this is a jump, m.
pub const JUMP_RISE_M: f64 = 0.2;

/// Health a landing takes: `max(0, v - v_safe) * k`, or nothing into deep
/// water. `jump_mps` is the walker's own jump speed: a landing no faster
/// than a standing jump never hurts, on any body (a jump comes down at the
/// speed it went up, and on a body under about 0.82 g the 12 m/s jump is
/// faster than the safe height's speed; run 5, 2026-11-30).
pub fn fall_damage(
    cfg: &FallConfig,
    impact_mps: f32,
    gravity_mps2: f32,
    jump_mps: f32,
    landing: Landing,
) -> f32 {
    if let Landing::Water { depth_layers } = landing
        && depth_layers >= cfg.water_depth_layers
    {
        return 0.0;
    }
    if !impact_mps.is_finite() || gravity_mps2 < 0.1 {
        return 0.0;
    }
    let safe = safe_speed(cfg, gravity_mps2).max(jump_mps.max(0.0) + JUMP_MARGIN_MPS);
    (impact_mps - safe).max(0.0) * cfg.pts_per_mps
}

/// Over a standing jump's own speed, m/s: a frame's sampling of the
/// landing, so a jump onto its own level never reads a hair faster.
const JUMP_MARGIN_MPS: f32 = 0.3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_by_the_game_is_not_a_fall() {
        // Falling 20 m/s for a 60th of a second: a third of a metre.
        assert!(!moved_not_fell(Some(100.0), 99.67, -20.0, 1.0 / 60.0));
        // Lifted 15 m in a frame, or put 10 m down: moved.
        assert!(moved_not_fell(Some(100.0), 115.0, 0.0, 1.0 / 60.0));
        assert!(moved_not_fell(Some(100.0), 90.0, -1.0, 1.0 / 60.0));
        assert!(!moved_not_fell(None, 90.0, 0.0, 1.0 / 60.0));
    }
    use crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
    use crate::survival::config::SurvivalConfig;

    const G: f32 = SURFACE_GRAVITY_MPS2_PER_G as f32;

    #[test]
    fn a_spike_is_capped_by_the_height_fallen() {
        let cfg = SurvivalConfig::shipped();
        // A 1 m drop under a push that reads 40 m/s for one frame.
        let v = bounded_impact(40.0, 1.0, G);
        assert!(v < 8.5, "{v}");
        assert_eq!(fall_damage(&cfg.fall, v, G, 0.0, Landing::Ground), 0.0);
        assert_eq!(bounded_impact(40.0, 0.0, G), 0.5);
    }

    #[test]
    fn a_real_fall_is_not_cut() {
        for h in [2.0_f32, 5.0, 12.0, 30.0] {
            let v = landing_speed(h, G);
            assert_eq!(bounded_impact(v, h, G), v, "{h} m");
        }
    }

    #[test]
    fn a_jump_landing_a_little_lower_never_hurts_in_low_gravity() {
        let cfg = SurvivalConfig::shipped().fall;
        let g = 20.0;
        // 12 m/s up, 3.6 m apex, landing half a metre below the takeoff:
        // the old judging read ~12.8 m/s off the apex and hurt.
        let (takeoff, top, landing) = (100.0, 103.6, 99.5);
        let drop = judged_drop(top, takeoff, landing);
        assert!((drop - 0.5).abs() < 1e-4, "{drop}");
        let v = bounded_impact(12.8, drop, g);
        assert_eq!(fall_damage(&cfg, v, g, 12.0, Landing::Ground), 0.0);
        // Jumping off a real ledge still hurts: 8 m below the takeoff.
        let v = bounded_impact(20.0, judged_drop(103.6, 100.0, 92.0), g);
        assert!(fall_damage(&cfg, v, g, 12.0, Landing::Ground) > 0.0);
        // A plain fall is judged from its top.
        assert!((judged_drop(100.1, 100.0, 95.0) - 5.1).abs() < 1e-4);
    }

    #[test]
    fn no_gravity_no_fall_damage() {
        let cfg = SurvivalConfig::shipped();
        assert_eq!(fall_damage(&cfg.fall, 30.0, 0.0, 0.0, Landing::Ground), 0.0);
    }

    /// The speed after falling `layers` metres from rest under `g`.
    fn landing_speed(layers: f32, g: f32) -> f32 {
        (2.0 * g * layers).sqrt()
    }

    #[test]
    fn a_two_layer_step_never_hurts() {
        let cfg = SurvivalConfig::shipped().fall;
        assert_eq!(
            fall_damage(&cfg, landing_speed(2.0, G), G, 0.0, Landing::Ground),
            0.0
        );
        // Nor a standing jump's 12 m/s landing.
        assert_eq!(fall_damage(&cfg, 12.0, G, 0.0, Landing::Ground), 0.0);
    }

    /// Run 5: on a body of 0.8 g the 12 m/s standing jump came down 0.8
    /// points harder than the safe height; a landing at the jump's own speed
    /// never hurts, and a real fall past it still does.
    #[test]
    fn a_standing_jump_never_hurts_in_low_gravity() {
        let cfg = SurvivalConfig::shipped().fall;
        let g = 0.8 * G;
        assert!(safe_speed(&cfg, g) < 12.0);
        assert_eq!(fall_damage(&cfg, 12.0, g, 12.0, Landing::Ground), 0.0);
        assert!(fall_damage(&cfg, landing_speed(6.0, g), g, 12.0, Landing::Ground) > 0.0);
    }

    #[test]
    fn a_twenty_layer_fall_takes_about_80() {
        let cfg = SurvivalConfig::shipped().fall;
        let twenty = fall_damage(&cfg, landing_speed(20.0, G), G, 0.0, Landing::Ground);
        let ten = fall_damage(&cfg, landing_speed(10.0, G), G, 0.0, Landing::Ground);
        assert!((twenty - 80.0).abs() < 1.0, "{twenty}");
        assert!((ten - 40.0).abs() < 1.0, "{ten}");
        assert!(ten < twenty);
    }

    #[test]
    fn the_same_fall_hurts_less_on_a_half_gravity_body() {
        let cfg = SurvivalConfig::shipped().fall;
        let home = fall_damage(&cfg, landing_speed(20.0, G), G, 0.0, Landing::Ground);
        let half = fall_damage(
            &cfg,
            landing_speed(20.0, G / 2.0),
            G / 2.0,
            0.0,
            Landing::Ground,
        );
        assert!(half > 0.0 && half < home, "{half} against {home}");
    }

    #[test]
    fn a_fall_into_deep_water_does_not_hurt() {
        let cfg = SurvivalConfig::shipped().fall;
        let v = landing_speed(20.0, G);
        assert_eq!(
            fall_damage(&cfg, v, G, 0.0, Landing::Water { depth_layers: 2 }),
            0.0
        );
        assert!(fall_damage(&cfg, v, G, 0.0, Landing::Water { depth_layers: 1 }) > 70.0);
    }

    #[test]
    fn impact_speed_is_along_the_bodys_up() {
        let up = Vec3::new(0.0, 0.6, 0.8);
        assert!((impact_speed(-up * 20.0 + Vec3::X * 5.0, up) - 20.0).abs() < 1e-4);
        assert_eq!(impact_speed(up * 3.0, up), 0.0);
    }

    const DT: f32 = 1.0 / 60.0;

    /// Runs a scripted motion (radius, speed along up, grounded) through a
    /// tracker and collects the falls it judged.
    fn drive(script: &[(f64, f32, bool)]) -> Vec<Ended> {
        let mut t = FallTracker::default();
        script
            .iter()
            .filter_map(|&(r, v, g)| t.step(r, v, g, false, DT))
            .collect()
    }

    /// Falls from `from` to `to` under `g` from speed `v0`, at 60 Hz.
    fn free_fall(from: f64, to: f64, v0: f32, g: f32) -> Vec<(f64, f32, bool)> {
        let (mut r, mut v) = (from, v0);
        let mut out = vec![];
        loop {
            v -= g * DT;
            r = (r + f64::from(v * DT)).max(to);
            if r <= to {
                return out;
            }
            out.push((r, v, false));
        }
    }

    fn stand(r: f64, frames: usize) -> Vec<(f64, f32, bool)> {
        vec![(r, 0.0, true); frames]
    }

    #[test]
    fn a_straight_drop_is_judged_once_on_its_whole_height() {
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 91.3, 0.0, G));
        s.extend(stand(91.3, 20));
        let ended = drive(&s);
        assert_eq!(ended.len(), 1, "{ended:?}");
        assert!((ended[0].drop_m - 8.7).abs() < 0.05, "{ended:?}");
        assert!(
            (ended[0].peak_mps - landing_speed(8.7, G)).abs() < 0.6,
            "{ended:?}"
        );
    }

    #[test]
    fn a_drop_onto_a_slope_then_a_slide_in_contact_is_judged_on_the_drop() {
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 95.0, 0.0, G));
        // Slides 3.7 m down the bank, the feet on it every frame.
        for i in 0..60 {
            s.push((95.0 - 3.7 * f64::from(i + 1) / 60.0, 0.0, true));
        }
        s.extend(stand(91.3, 20));
        let ended = drive(&s);
        assert_eq!(ended.len(), 1, "{ended:?}");
        assert!((ended[0].drop_m - 5.0).abs() < 0.1, "{ended:?}");
    }

    #[test]
    fn a_second_drop_after_settling_is_a_fall_of_its_own() {
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 95.0, 0.0, G));
        s.extend(stand(95.0, 30));
        s.extend(free_fall(95.0, 91.3, 0.0, G));
        s.extend(stand(91.3, 20));
        let ended = drive(&s);
        assert_eq!(ended.len(), 2, "{ended:?}");
        assert!((ended[0].drop_m - 5.0).abs() < 0.05, "{ended:?}");
        assert!((ended[1].drop_m - 3.7).abs() < 0.05, "{ended:?}");
    }

    #[test]
    fn a_mid_fall_ledge_touch_does_not_end_the_fall() {
        // A 3.6 m step-off that brushes a ledge 1.5 m down for two frames
        // (the walker takes the speed it meets) and falls on.
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 98.5, 0.0, G));
        s.extend(stand(98.5, 2));
        s.extend(free_fall(98.5, 96.4, 0.0, G));
        s.extend(stand(96.4, 20));
        let ended = drive(&s);
        assert_eq!(ended.len(), 1, "{ended:?}");
        assert!((ended[0].drop_m - 3.6).abs() < 0.05, "{ended:?}");
        let v = ended[0].impact_mps(G);
        assert!(v <= landing_speed(3.6, G) * 1.1 + 0.5, "{v}");
    }

    #[test]
    fn a_jump_drifted_off_a_pillar_is_judged_from_its_takeoff() {
        // Run 12: a jump from a pillar's top (takeoff 100), apex 1.3 m up,
        // drifting off the edge and landing 2.6 m below the takeoff.
        let g = 25.0;
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 97.4, (2.0 * g * 1.3_f32).sqrt(), g));
        s.extend(stand(97.4, 20));
        let ended = drive(&s);
        assert_eq!(ended.len(), 1, "{ended:?}");
        let e = ended[0];
        assert!((e.drop_m - 3.9).abs() < 0.1, "{e:?}");
        assert!((e.rise_m - 1.3).abs() < 0.1, "{e:?}");
        // As fast as a fall of the 2.6 m below the takeoff, not 3.9 m.
        let v = e.impact_mps(g);
        assert!((v - landing_speed(2.6, g)).abs() < 0.8, "{v} {e:?}");
        // The same jump off a 9 m ledge hurts as a 9 m fall would.
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 91.0, (2.0 * g * 1.3_f32).sqrt(), g));
        s.extend(stand(91.0, 20));
        let e = drive(&s)[0];
        let cfg = SurvivalConfig::shipped().fall;
        let jumped = fall_damage(&cfg, e.impact_mps(g), g, 12.0, Landing::Ground);
        let fell = fall_damage(&cfg, landing_speed(9.0, g), g, 12.0, Landing::Ground);
        assert!(
            jumped > 0.0 && (jumped - fell).abs() < 4.0,
            "{jumped} {fell}"
        );
    }

    #[test]
    fn a_jump_off_a_touch_ends_the_fall_there() {
        let mut s = stand(100.0, 10);
        s.extend(free_fall(100.0, 95.0, 0.0, G));
        s.extend(stand(95.0, 2));
        s.push((95.05, 5.0, false));
        s.extend(free_fall(95.05, 95.0, 5.0, G));
        s.extend(stand(95.0, 20));
        let ended = drive(&s);
        assert!(!ended.is_empty(), "{ended:?}");
        assert!((ended[0].drop_m - 5.0).abs() < 0.05, "{ended:?}");
    }

    #[test]
    fn water_ends_a_fall_at_once() {
        let mut t = FallTracker::default();
        t.step(100.0, 0.0, true, false, DT);
        for (r, v, _) in free_fall(100.0, 90.0, 0.0, G) {
            assert_eq!(t.step(r, v, false, false, DT), None);
        }
        let e = t.step(89.9, -14.0, false, true, DT).unwrap();
        assert!(e.in_water && (e.drop_m - 10.1).abs() < 0.05, "{e:?}");
    }
}
