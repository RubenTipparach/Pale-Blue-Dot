//! The mallet and the hammers in hand (`hammers` design 0 and 10; M36's
//! Hammer tab, version 20): while F strikes a site's piece, the tool that
//! strikes it is drawn in the approved hand, held in the axe's grip, and
//! swung in four stages, windup, anticipation, hit and recoil, whose impact
//! lands on each stroke event of the strike's rule (the first
//! `first_stroke_s` after the press, then one every `stroke_s`).
//!
//! The stroke is one fixed motion in view space (the owner, 2026-11-29:
//! "The hammer orientation shouldnt change depending on where the target
//! is. The target im talking about is the crosshair"): the flat face points
//! at the crosshair at rest, stays turned to it through the windup, and
//! drives along the view toward it at the hit (`drive_m`). The face's turn
//! is found from the model itself ([`Calibration`]), as the mockup's
//! `calibrateHammer` finds it.
//!
//! Drawn only: it reads the strike's clock (`construction::SiteStrike`) and
//! never feeds it. Letting go eases the hand back to rest over `recover_s`.

use super::HeldPose;
use super::stroke::Motion;
use crate::construction::SiteStrike;
use bevy::prelude::*;
use pbd_core::building::hammer::Striker;
use serde::{Deserialize, Serialize};

/// `held.ron`'s `hammer` block: the stroke's stages, the fade-in's two
/// times and each tool's weight. Times s, angles rad, lengths m.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HammerSettings {
    /// Windup: the forearm lifts on the elbow's arc, the wrist cocks back.
    pub windup_s: f32,
    pub raise_rad: f32,
    pub windup_rad: f32,
    /// Anticipation: a little further back, held.
    pub anticipate_s: f32,
    pub anticipate_rad: f32,
    /// The hit: the head drives onto the piece, t cubed, the arm dropping
    /// and stretching, and holds on contact.
    pub strike_s: f32,
    pub strike_rad: f32,
    pub reach_rad: f32,
    pub extend_m: f32,
    pub impact_hold_s: f32,
    /// The share of the head's turn the forearm follows: it is swung from
    /// the wrist.
    pub arm_follow: f32,
    /// The recoil: the head bounces back off the work, then eases to rest
    /// (or straight into the next windup).
    pub recoil_s: f32,
    pub bounce_rad: f32,
    pub recover_s: f32,
    /// The head trails the fist, s, and overshoots it at the hit, rad.
    pub lag_s: f32,
    pub overlap_rad: f32,
    /// Raise, bounce and kick together.
    pub exaggerate: f32,
    /// A camera kick on impact: 0, as the stroke's (the game never kicks
    /// the walking camera).
    pub camera_kick_rad: f32,
    /// The struck piece's fade-in eases up over `fade_s` from each impact,
    /// and runs back to its ghost over `revert_s` when it is let go.
    pub fade_s: f32,
    pub revert_s: f32,
    /// How far the hit drives the head forward along the view, toward the
    /// crosshair.
    pub drive_m: f32,
    /// Heavier heads wind up slower and hold longer within the beat.
    pub mallet_weight: f32,
    pub stone_weight: f32,
    pub bronze_weight: f32,
    pub iron_weight: f32,
}

impl Default for HammerSettings {
    fn default() -> Self {
        Self {
            windup_s: 0.12,
            raise_rad: 0.12,
            windup_rad: 0.42,
            anticipate_s: 0.06,
            anticipate_rad: 0.08,
            strike_s: 0.05,
            strike_rad: 0.5,
            reach_rad: 0.05,
            extend_m: 0.04,
            impact_hold_s: 0.03,
            arm_follow: 0.45,
            recoil_s: 0.07,
            bounce_rad: 0.22,
            recover_s: 0.14,
            lag_s: 0.02,
            overlap_rad: 0.05,
            exaggerate: 1.0,
            camera_kick_rad: 0.0,
            fade_s: 0.15,
            revert_s: 0.3,
            drive_m: 0.1,
            mallet_weight: 1.3,
            stone_weight: 1.15,
            bronze_weight: 1.0,
            iron_weight: 0.95,
        }
    }
}

impl HammerSettings {
    pub fn validate(&self) -> Result<(), String> {
        let signed = [self.reach_rad];
        let sizes = [
            self.windup_s,
            self.raise_rad,
            self.windup_rad,
            self.anticipate_s,
            self.anticipate_rad,
            self.strike_s,
            self.strike_rad,
            self.extend_m,
            self.impact_hold_s,
            self.recoil_s,
            self.bounce_rad,
            self.recover_s,
            self.lag_s,
            self.overlap_rad,
            self.exaggerate,
            self.fade_s,
            self.revert_s,
            self.drive_m,
        ];
        if signed.iter().any(|v| !v.is_finite()) || sizes.iter().any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err(
                "held.hammer: every value is finite, every size and time non-negative".into(),
            );
        }
        if [
            self.windup_s,
            self.strike_s,
            self.recoil_s,
            self.recover_s,
            self.fade_s,
            self.revert_s,
        ]
        .iter()
        .any(|v| *v <= 0.0)
        {
            return Err(
                "held.hammer: windup_s, strike_s, recoil_s, recover_s, fade_s and revert_s are positive"
                    .into(),
            );
        }
        if !(0.0..=1.0).contains(&self.arm_follow) {
            return Err("held.hammer: arm_follow is 0..1".into());
        }
        if Striker::ALL.iter().any(|s| {
            let w = self.weight(*s);
            !(w.is_finite() && w > 0.0)
        }) {
            return Err("held.hammer: every weight is positive".into());
        }
        if self.camera_kick_rad != 0.0 {
            return Err(
                "held.hammer: camera_kick_rad is 0; the game does not kick the camera".into(),
            );
        }
        Ok(())
    }

    /// Whether the stroke fits the rule's beat (design 10): its fixed part,
    /// the strike, the hold and the recoil, at the heaviest weight, under
    /// `beat_s`, so every impact can land on its stroke event.
    pub fn fits(&self, beat_s: f32, first_s: f32) -> Result<(), String> {
        let heaviest = Striker::ALL
            .iter()
            .map(|s| self.weight(*s))
            .fold(0.0f32, f32::max);
        let fixed = self.strike_s + self.impact_hold_s * heaviest + self.recoil_s;
        if fixed >= beat_s {
            return Err(format!(
                "held.hammer: the strike, hold and recoil ({fixed:.3} s) must be under stroke_s ({beat_s} s)"
            ));
        }
        if self.strike_s >= first_s {
            return Err(format!(
                "held.hammer: strike_s must be under first_stroke_s ({first_s} s)"
            ));
        }
        Ok(())
    }

    pub fn weight(&self, striker: Striker) -> f32 {
        match striker {
            Striker::Mallet => self.mallet_weight,
            Striker::Stone => self.stone_weight,
            Striker::Bronze => self.bronze_weight,
            Striker::Iron => self.iron_weight,
        }
    }
}

/// A pose of the stroke: the head's forward pitch about the fist `a`, the
/// forearm's lift on its arc about the shoulder `phi`, its stretch `ext`
/// (m), the head's overshoot `ov`, the swing's turn across `yaw`, and the
/// drive along the view `dz` (m, ahead negative).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HammerPose {
    pub a: f32,
    pub phi: f32,
    pub ext: f32,
    pub ov: f32,
    pub yaw: f32,
    pub dz: f32,
}

impl HammerPose {
    fn lerp(self, to: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            a: l(self.a, to.a),
            phi: l(self.phi, to.phi),
            ext: l(self.ext, to.ext),
            ov: l(self.ov, to.ov),
            yaw: l(self.yaw, to.yaw),
            dz: l(self.dz, to.dz),
        }
    }
}

/// Where a stroke is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Rest,
    Windup,
    Anticipation,
    Hit,
    Recoil,
}

/// The face's turn toward the crosshair at rest and at the hit: a pitch
/// added to `a` and a yaw, found from the tool's own model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Calibration {
    pub rest: (f32, f32),
    pub hit: (f32, f32),
}

/// The point on the view's ray the face turns to, eye space, m.
pub const AIM_AT: Vec3 = Vec3::new(0.0, 0.0, -2.5);

/// The rest pose, turned toward the crosshair.
pub fn rest(cal: &Calibration) -> HammerPose {
    HammerPose {
        a: cal.rest.0,
        yaw: cal.rest.1,
        ..default()
    }
}

/// The keyed poses: the top of the windup, the coil, the hit and the
/// recoil (the mockup's `hammerKeys`).
#[derive(Clone, Copy, Debug)]
pub struct Keys {
    pub top: HammerPose,
    pub coil: HammerPose,
    pub hit: HammerPose,
    pub recoil: HammerPose,
}

pub fn keys(s: &HammerSettings, cal: &Calibration) -> Keys {
    let ex = s.exaggerate;
    let (r0, h1) = (cal.rest, cal.hit);
    Keys {
        top: HammerPose {
            a: -s.windup_rad * ex + r0.0,
            phi: s.raise_rad * ex,
            ext: -0.02,
            ov: 0.0,
            yaw: -0.04 * ex + r0.1,
            dz: s.drive_m * 0.3,
        },
        coil: HammerPose {
            a: -(s.windup_rad + s.anticipate_rad) * ex + r0.0,
            phi: (s.raise_rad + s.anticipate_rad * 0.4) * ex,
            ext: -0.025,
            ov: 0.0,
            yaw: -0.05 * ex + r0.1,
            dz: s.drive_m * 0.4,
        },
        hit: HammerPose {
            a: s.strike_rad + h1.0,
            phi: -s.reach_rad,
            ext: s.extend_m,
            ov: s.overlap_rad,
            yaw: h1.1,
            dz: -s.drive_m,
        },
        recoil: HammerPose {
            a: s.strike_rad - s.bounce_rad * ex + h1.0,
            phi: -s.reach_rad * 0.4,
            ext: s.extend_m * 0.6,
            ov: 0.0,
            yaw: h1.1,
            dz: -s.drive_m * 0.4,
        },
    }
}

/// A stroke's stage times, s, at a weight, fitted to the beat (and the
/// first stroke of a press to `first_s`): the hit is never shortened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timings {
    pub wu: f32,
    pub an: f32,
    pub st: f32,
    pub ho: f32,
    pub rc: f32,
    pub rv: f32,
}

impl Timings {
    pub fn new(s: &HammerSettings, w: f32, beat_s: f32, first_s: Option<f32>) -> Self {
        let (mut wu, mut an, mut rv) = (s.windup_s * w, s.anticipate_s * w, s.recover_s);
        let (st, ho, rc) = (s.strike_s, s.impact_hold_s * w, s.recoil_s);
        let (fixed, soft) = (st + ho + rc, wu + an + rv);
        if fixed + soft > beat_s {
            let k = ((beat_s - fixed) / soft).max(0.1);
            wu *= k;
            an *= k;
            rv *= k;
        }
        if let Some(first) = first_s
            && wu + an + st > first
        {
            let k = ((first - st) / (wu + an)).max(0.05);
            wu *= k;
            an *= k;
        }
        Self {
            wu,
            an,
            st,
            ho,
            rc,
            rv,
        }
    }

    /// From the stroke's start to the impact.
    pub fn impact(&self) -> f32 {
        self.wu + self.an + self.st
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

fn back_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (c1, c3) = (1.4, 2.4);
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// The pose `e` seconds into a stroke that began from `from` (the
/// mockup's `hammerAt`).
pub fn at(
    k: &Keys,
    rest: HammerPose,
    e: f32,
    from: HammerPose,
    t: &Timings,
) -> (HammerPose, Stage) {
    if e < 0.0 {
        return (from, Stage::Rest);
    }
    let mut e = e;
    if e < t.wu {
        return (from.lerp(k.top, ease_out(e / t.wu)), Stage::Windup);
    }
    e -= t.wu;
    if e < t.an {
        return (
            k.top.lerp(k.coil, smooth(e / (t.an * 0.7).max(1e-4))),
            Stage::Anticipation,
        );
    }
    e -= t.an;
    if e < t.st {
        let u = e / t.st;
        let mut p = k.coil.lerp(k.hit, u * u * u);
        p.ov = k.hit.ov * u * u * u;
        return (p, Stage::Hit);
    }
    e -= t.st;
    if e < t.ho {
        return (k.hit, Stage::Hit);
    }
    e -= t.ho;
    if e < t.rc {
        let u = e / t.rc;
        let mut p = k.hit.lerp(k.recoil, back_out(u));
        p.ov = k.hit.ov * (1.0 - ease_out(u));
        return (p, Stage::Recoil);
    }
    e -= t.rc;
    if e < t.rv {
        return (k.recoil.lerp(rest, smooth(e / t.rv)), Stage::Recoil);
    }
    (rest, Stage::Rest)
}

/// What the rule says for one press, as the stroke reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub first_s: f32,
    pub beat_s: f32,
    pub weight: f32,
}

impl Beat {
    /// When the `k`th stroke event of the press is: the rule's own.
    pub fn event(&self, k: u32) -> f32 {
        pbd_core::building::hammer::stroke_at(k, self.first_s, self.beat_s) as f32
    }

    fn timings(&self, s: &HammerSettings, k: u32) -> Timings {
        Timings::new(
            s,
            self.weight,
            self.beat_s,
            (k == 0).then_some(self.first_s),
        )
    }

    fn start(&self, s: &HammerSettings, k: u32) -> f32 {
        self.event(k) - self.timings(s, k).impact()
    }
}

/// The pose `tc` seconds into a press (the mockup's `poseAt`): each stroke
/// starts so its impact lands on its event, from wherever the one before
/// had got to.
pub fn pose_at(s: &HammerSettings, cal: &Calibration, beat: &Beat, tc: f32) -> (HammerPose, Stage) {
    let k = keys(s, cal);
    let rest = rest(cal);
    // The last stroke started by now.
    let mut last = None;
    for j in 0..100_000u32 {
        if beat.start(s, j) <= tc {
            last = Some(j);
        } else {
            break;
        }
    }
    let Some(j) = last else {
        return (rest, Stage::Rest);
    };
    let from = if j == 0 {
        rest
    } else {
        let prev_from = if j >= 2 {
            at(
                &k,
                rest,
                beat.start(s, j - 1) - beat.start(s, j - 2),
                rest,
                &beat.timings(s, j - 2),
            )
            .0
        } else {
            rest
        };
        at(
            &k,
            rest,
            beat.start(s, j) - beat.start(s, j - 1),
            prev_from,
            &beat.timings(s, j - 1),
        )
        .0
    };
    at(&k, rest, tc - beat.start(s, j), from, &beat.timings(s, j))
}

/// The pose as drawn (the mockup's `strokePose`): the fist on its arc about
/// the shoulder, the head's pitch from the lagged arm less its own forward
/// pitch and overshoot, the swing across, and the drive along the view.
pub fn drawn(m: &Motion, fist0: Vec3, now: HammerPose, lag: HammerPose) -> HeldPose {
    let shoulder = Vec3::from(m.stroke.shoulder);
    let arm = fist0 - shoulder;
    let reach = arm.length().max(1e-4);
    let fist = Quat::from_rotation_y(now.yaw)
        * (Quat::from_rotation_x(now.phi) * (arm * ((reach + now.ext) / reach)))
        + shoulder;
    HeldPose {
        pitch: lag.phi - now.a - now.ov,
        roll: 0.0,
        yaw: lag.yaw,
        shift: fist - fist0 + Vec3::Z * now.dz,
    }
}

/// The model's face and its centre in eye space with the tool posed `pose`:
/// `face` is the striking face's centre in tool units (x along the handle,
/// y across it), from `held_tools.ron`.
fn face_at(model: &super::HeldModel, face: [f32; 2], pose: HeldPose) -> (Vec3, Vec3) {
    let t = pose.apply(model.rest(), model.fist.into());
    let f = t.transform_point(Vec3::new(face[0], face[1], 0.0));
    let c = t.transform_point(Vec3::new(face[0], 0.0, 0.0));
    (c, (f - c).normalize_or(Vec3::NEG_Z))
}

/// The face's turn onto the crosshair at rest and at the hit, for a model
/// (the mockup's `calibrateHammer`): a few rounds, since the turn moves the
/// head.
pub fn calibrate(s: &HammerSettings, m: &Motion, model: &super::HeldModel) -> Calibration {
    let Some(face) = model.face else {
        return Calibration::default();
    };
    let fist0: Vec3 = model.fist.into();
    let mut cal = Calibration::default();
    for hit in [false, true] {
        for _ in 0..6 {
            let key = if hit { keys(s, &cal).hit } else { rest(&cal) };
            let (c, d) = face_at(model, face, drawn(m, fist0, key, key));
            let want = (AIM_AT - c).normalize_or(Vec3::NEG_Z);
            let pitch = |v: Vec3| v.y.atan2(v.x.hypot(v.z));
            let yaw = |v: Vec3| (-v.x).atan2(-v.z);
            let turn = if hit { &mut cal.hit } else { &mut cal.rest };
            turn.0 -= pitch(want) - pitch(d);
            turn.1 += yaw(want) - yaw(d);
        }
    }
    cal
}

/// The hammer's motion as drawn: the press it follows, and the ease back to
/// rest after it.
#[derive(Clone, Copy, Debug, Default)]
pub struct HammerClock {
    /// The tool last shown, and its pose and lagged pose.
    last: Option<(Striker, HammerPose, HammerPose)>,
    /// Easing back to rest after a let-go: from, its lag, and how long.
    release: Option<(Striker, HammerPose, HammerPose, f32)>,
}

/// What the clock shows this frame: which tool, its pose and lagged pose,
/// and the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub striker: Striker,
    pub pose: HammerPose,
    pub lag: HammerPose,
    pub stage: Stage,
}

impl HammerClock {
    /// The tool still being drawn after a let-go, if any.
    pub fn held(&self) -> Option<Striker> {
        self.last.map(|(s, ..)| s).or(self.release.map(|(s, ..)| s))
    }

    /// Step on `dt`: while the strike works, the pose at its time; after a
    /// let-go, the ease back to rest over `recover_s`; else nothing shown.
    pub fn step(
        &mut self,
        s: &HammerSettings,
        cal: &Calibration,
        cue: &SiteStrike,
        dt: f32,
    ) -> Option<Shown> {
        if let Some(striker) = cue.striker {
            let beat = Beat {
                first_s: cue.first_s,
                beat_s: cue.beat_s,
                weight: s.weight(striker),
            };
            let (pose, stage) = pose_at(s, cal, &beat, cue.since_s);
            let (lag, _) = pose_at(s, cal, &beat, (cue.since_s - s.lag_s).max(0.0));
            self.last = Some((striker, pose, lag));
            self.release = None;
            return Some(Shown {
                striker,
                pose,
                lag,
                stage,
            });
        }
        if let Some((striker, pose, lag)) = self.last.take() {
            self.release = Some((striker, pose, lag, 0.0));
        }
        let (striker, pose, lag, t) = self.release.as_mut()?;
        *t += dt.max(0.0);
        let k = smooth(*t / s.recover_s);
        let rest = rest(cal);
        let shown = Shown {
            striker: *striker,
            pose: pose.lerp(rest, k),
            lag: lag.lerp(rest, k),
            stage: Stage::Recoil,
        };
        if k >= 1.0 {
            self.release = None;
        }
        Some(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held::{HeldSettings, models};

    fn shipped() -> HeldSettings {
        let s: HeldSettings =
            ron::from_str(include_str!("../../../../assets/config/held.ron")).unwrap();
        s.validate().unwrap();
        s
    }

    fn rule() -> pbd_core::building::planner::Tunables {
        pbd_core::building::planner::Tunables::shipped()
    }

    fn model(s: Striker) -> &'static crate::held::HeldModel {
        models().model(s.good().code()).expect("a model")
    }

    /// The shipped block reads, matches the mockup's defaults, and fits the
    /// rule's beat.
    #[test]
    fn the_shipped_block_fits_the_rule() {
        let h = shipped().hammer;
        assert_eq!(h, HammerSettings::default());
        let r = rule();
        h.fits(r.stroke_s, r.first_stroke_s).unwrap();
        assert!(
            HammerSettings { strike_s: 0.4, ..h }
                .fits(r.stroke_s, r.first_stroke_s)
                .is_err()
        );
        assert!(
            HammerSettings {
                camera_kick_rad: 0.1,
                ..h
            }
            .validate()
            .is_err()
        );
    }

    /// Every tool is a hexel model held in the axe's grip, with its face.
    #[test]
    fn the_four_tools_are_hexel_models_in_the_axes_grip() {
        let axe = models().get(pbd_core::inventory::Tool::Axe);
        for s in Striker::ALL {
            let m = model(s);
            assert!(m.hexes.len() > 100, "{s:?}");
            assert!(m.face.is_some(), "{s:?}");
            assert_eq!(m.rotation, axe.rotation);
            assert_eq!(m.fist, axe.fist);
            assert_eq!(m.bones, axe.bones);
        }
        // Bronze's head is its own warm colour, not the iron's grey.
        let warm = |s: Striker| {
            model(s)
                .hexes
                .iter()
                .filter(|h| u16::from(h.colour[0]) > u16::from(h.colour[2]) + 60)
                .count()
        };
        assert!(warm(Striker::Bronze) > warm(Striker::Iron) + 50);
    }

    /// Each impact lands on a stroke event of the rule: the pose is the hit
    /// at every event, and not just before it.
    #[test]
    fn each_impact_lands_on_a_stroke_event() {
        let s = shipped();
        let r = rule();
        for striker in Striker::ALL {
            let cal = calibrate(&s.hammer, &s.motion(), model(striker));
            let beat = Beat {
                first_s: r.first_stroke_s,
                beat_s: r.stroke_s,
                weight: s.hammer.weight(striker),
            };
            let hit = keys(&s.hammer, &cal).hit;
            for k in 0..4 {
                let t = beat.event(k);
                let (pose, stage) = pose_at(&s.hammer, &cal, &beat, t + 1e-4);
                assert_eq!(stage, Stage::Hit, "{striker:?} stroke {k}");
                assert!((pose.a - hit.a).abs() < 1e-3, "{striker:?} {k}: {pose:?}");
                let (before, stage) = pose_at(&s.hammer, &cal, &beat, t - s.hammer.strike_s * 0.5);
                assert_eq!(stage, Stage::Hit);
                assert!(before.a < hit.a - 0.05, "{striker:?} {k}: still falling");
            }
            // Before the first event it winds up; it never starts before
            // the press.
            let (_, stage) = pose_at(&s.hammer, &cal, &beat, 0.0);
            assert!(matches!(stage, Stage::Windup | Stage::Rest));
        }
    }

    /// The flat face points at the crosshair at rest and drives toward it
    /// at the hit, for every tool.
    #[test]
    fn the_face_points_at_the_crosshair() {
        let s = shipped();
        let m = s.motion();
        for striker in Striker::ALL {
            let model = model(striker);
            let cal = calibrate(&s.hammer, &m, model);
            let fist0: Vec3 = model.fist.into();
            for key in [rest(&cal), keys(&s.hammer, &cal).hit] {
                let (c, d) = face_at(model, model.face.unwrap(), drawn(&m, fist0, key, key));
                let want = (AIM_AT - c).normalize();
                assert!(d.dot(want) > 0.995, "{striker:?}: {d} against {want}");
            }
        }
    }

    /// Letting go at the top of a windup eases back to rest over
    /// `recover_s`, with no jump in any frame.
    #[test]
    fn letting_go_eases_to_rest_without_a_pop() {
        let s = shipped();
        let r = rule();
        let striker = Striker::Stone;
        let model = model(striker);
        let cal = calibrate(&s.hammer, &s.motion(), model);
        let fist0: Vec3 = model.fist.into();
        let mut clock = HammerClock::default();
        let dt = 1.0 / 120.0;
        let mut cue = SiteStrike {
            striker: Some(striker),
            since_s: 0.0,
            first_s: r.first_stroke_s,
            beat_s: r.stroke_s,
            dig_tool: None,
        };
        let mut drawn_at = Vec::new();
        // Through two strokes, then let go at the top of the next windup.
        let beat = Beat {
            first_s: cue.first_s,
            beat_s: cue.beat_s,
            weight: s.hammer.weight(striker),
        };
        let top = beat.event(2) - Timings::new(&s.hammer, beat.weight, beat.beat_s, None).impact()
            + s.hammer.windup_s * beat.weight;
        let mut t = 0.0;
        while t < top {
            cue.since_s = t;
            let shown = clock.step(&s.hammer, &cal, &cue, dt).unwrap();
            drawn_at.push(drawn(&s.motion(), fist0, shown.pose, shown.lag));
            t += dt;
        }
        cue.striker = None;
        let mut frames: usize = 0;
        while let Some(shown) = clock.step(&s.hammer, &cal, &cue, dt) {
            drawn_at.push(drawn(&s.motion(), fist0, shown.pose, shown.lag));
            frames += 1;
            assert!(frames < 1000);
        }
        let want = (s.hammer.recover_s / dt).ceil() as usize;
        assert!(frames.abs_diff(want) <= 1, "{frames} frames against {want}");
        let end = *drawn_at.last().unwrap();
        let at_rest = drawn(&s.motion(), fist0, rest(&cal), rest(&cal));
        assert!((end.pitch - at_rest.pitch).abs() < 1e-4);
        // No frame jumps: the largest step after the let-go is no larger
        // than the largest while striking.
        let step = |w: &[HeldPose]| {
            w.windows(2)
                .map(|p| (p[1].pitch - p[0].pitch).abs() + (p[1].shift - p[0].shift).length())
                .fold(0.0f32, f32::max)
        };
        let split = drawn_at.len() - frames;
        let striking = step(&drawn_at[..split]);
        let easing = step(&drawn_at[split - 1..]);
        assert!(
            easing <= striking,
            "{easing} after a let-go against {striking}"
        );
    }
}
