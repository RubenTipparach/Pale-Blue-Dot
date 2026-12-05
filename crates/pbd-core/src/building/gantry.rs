//! The shipyard's gantry crane (`vehicle-yards` design 11, point 3): a
//! stage 2 piece built after its rails, which in a finished yard runs
//! along the rails, and its trolley across the dock, when the player works
//! its lever. Where it can go is the yard's rails and basin; how fast is
//! the preset's (`gantry_along_m_s`, `gantry_across_m_s`). One rule for
//! single player and the server; the app only draws it where it stands.

use super::plan::middle;
use super::shipyard::{Layout, YardPreset, cell_radius_m};

/// How far the gantry can go, metres: along its rails from the landward
/// rail cell's middle to the seaward one's, and its trolley across the
/// dock from the near outer row's middle (beside the office) to the far
/// one's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Travel {
    pub along_m: f32,
    pub across_m: f32,
    /// The hook's highest, above the basin's floor; its lowest is the
    /// floor itself.
    pub hook_m: f32,
}

/// Where the gantry stands: metres along its rails from the landward end,
/// and its trolley's metres across from the near side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub along_m: f32,
    pub across_m: f32,
    /// The hook's platform above the basin's floor, metres (design 21).
    pub hook_m: f32,
}

impl Place {
    /// Parked: at the landward end, its trolley in the middle.
    pub fn parked(travel: Travel) -> Self {
        Place {
            along_m: 0.0,
            across_m: travel.across_m * 0.5,
            hook_m: travel.hook_m,
        }
    }

    /// The hook's height as the dock's record keeps it, in centimetres.
    pub fn hook_cm(self) -> i32 {
        (self.hook_m * 100.0).round() as i32
    }

    /// As the dock's record keeps it, in centimetres.
    pub fn to_cm(self) -> [i32; 2] {
        [
            (self.along_m * 100.0).round() as i32,
            (self.across_m * 100.0).round() as i32,
        ]
    }

    /// From the record, held within its travel. A record from before the
    /// hook moved (no `hook_cm`) has it at the top, where it hung.
    pub fn from_cm(cm: [i32; 2], hook_cm: Option<i32>, travel: Travel) -> Self {
        travel.hold(Place {
            along_m: cm[0] as f32 / 100.0,
            across_m: cm[1] as f32 / 100.0,
            hook_m: hook_cm.map_or(travel.hook_m, |h| h as f32 / 100.0),
        })
    }
}

impl Travel {
    /// The yard's: its far rail row's length, and the basin's width
    /// between its outer rows' middles.
    pub fn of(layout: &Layout, preset: &YardPreset) -> Self {
        let r = cell_radius_m();
        let (lo, hi) = layout.rail_span();
        let span = |v: &[f32]| {
            let lo = v.iter().copied().fold(f32::MAX, f32::min);
            let hi = v.iter().copied().fold(f32::MIN, f32::max);
            if lo <= hi { hi - lo } else { 0.0 }
        };
        let zs: Vec<f32> = layout.basin.iter().map(|&c| middle(c).1).collect();
        Travel {
            along_m: (hi - lo) * r,
            across_m: span(&zs) * r,
            hook_m: preset.gantry_hook_top_m.max(0.0),
        }
    }

    /// `place` stopped at the ends of its travel.
    pub fn hold(self, place: Place) -> Place {
        let fix = |v: f32| if v.is_finite() { v } else { 0.0 };
        Place {
            along_m: fix(place.along_m).clamp(0.0, self.along_m),
            across_m: fix(place.across_m).clamp(0.0, self.across_m),
            hook_m: fix(place.hook_m).clamp(0.0, self.hook_m),
        }
    }
}

/// Which way the lever is held: along the rails (1 seaward, -1 landward)
/// and across (1 to the far side, -1 to the near), and the hook (1 up,
/// -1 down), 0 still.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lever {
    pub along: i8,
    pub across: i8,
    pub lift: i8,
}

/// The gantry after `dt` seconds with the lever held so: each way at its
/// speed, stopped at the ends.
pub fn drive(place: Place, lever: Lever, dt: f32, preset: &YardPreset, travel: Travel) -> Place {
    let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    travel.hold(Place {
        along_m: place.along_m + f32::from(lever.along.signum()) * preset.gantry_along_m_s * dt,
        across_m: place.across_m + f32::from(lever.across.signum()) * preset.gantry_across_m_s * dt,
        hook_m: place.hook_m + f32::from(lever.lift.signum()) * preset.gantry_hook_m_s * dt,
    })
}

/// Whether a layer whose span is `bottom_m..top_m` above the basin's
/// floor, its middle `apart_m` across the plan from the hook, is within
/// `reach_m` of the hook's platform: the same reach as F from the eye,
/// measured from the hook (design 21).
pub fn hook_reaches(place: Place, bottom_m: f32, top_m: f32, apart_m: f32, reach_m: f32) -> bool {
    let up = if place.hook_m < bottom_m {
        bottom_m - place.hook_m
    } else if place.hook_m > top_m {
        place.hook_m - top_m
    } else {
        0.0
    };
    let d = (up * up + apart_m * apart_m).sqrt();
    d.is_finite() && d <= reach_m
}

/// Where the gantry stands on the plan, in cell radii: the beam's middle
/// along the rails (`x`) and the trolley across (`z`), measured from the
/// landward end of the rails' common span and the near outer row's middle.
pub fn on_plan(layout: &Layout, place: Place) -> (f32, f32) {
    let r = cell_radius_m();
    let start = layout.rail_span().0;
    let near = layout
        .basin
        .iter()
        .map(|&c| middle(c).1)
        .fold(f32::MAX, f32::min);
    (start + place.along_m / r, near + place.across_m / r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::presets::Presets;
    use crate::building::shipyard::{Part, layout};

    fn preset() -> YardPreset {
        Presets::shipped().yard("shipyard").unwrap().clone()
    }

    /// The gantry runs the length of its rails and its trolley the width
    /// of the dock, at the preset's speeds, and stops at each end.
    #[test]
    fn the_gantry_runs_its_rails_and_stops_at_the_ends() {
        let p = preset();
        assert_eq!((p.gantry_along_m_s, p.gantry_across_m_s), (1.5, 1.0));
        let l = layout(&p);
        let t = Travel::of(&l, &p);
        // Ten basin cells: nine or ten rail cells, about 25 m; five rows,
        // about 10 m across.
        assert!((20.0..28.0).contains(&t.along_m), "{t:?}");
        assert!((9.0..11.0).contains(&t.across_m), "{t:?}");
        let mut at = Place::parked(t);
        assert_eq!(at.along_m, 0.0);
        let seaward = Lever {
            along: 1,
            ..Lever::default()
        };
        at = drive(at, seaward, 2.0, &p, t);
        assert!((at.along_m - 3.0).abs() < 1e-5, "1.5 m/s along");
        let far = Lever {
            across: 1,
            ..Lever::default()
        };
        let was = at.across_m;
        at = drive(at, far, 1.0, &p, t);
        assert!((at.across_m - was - 1.0).abs() < 1e-5, "1 m/s across");
        // Held long: stopped at the ends, never past them.
        for _ in 0..200 {
            at = drive(
                at,
                Lever {
                    along: 1,
                    across: 1,
                    lift: 0,
                },
                0.5,
                &p,
                t,
            );
        }
        assert_eq!((at.along_m, at.across_m), (t.along_m, t.across_m));
        for _ in 0..200 {
            at = drive(
                at,
                Lever {
                    along: -1,
                    across: -1,
                    lift: 0,
                },
                0.5,
                &p,
                t,
            );
        }
        assert_eq!((at.along_m, at.across_m), (0.0, 0.0));
        // A bad step moves nothing; the record's centimetres come back
        // held within the travel.
        assert_eq!(drive(at, seaward, f32::NAN, &p, t), at);
        let back = Place::from_cm([100_000, -5], None, t);
        assert_eq!((back.along_m, back.across_m), (t.along_m, 0.0));
        let mid = Place {
            along_m: 4.25,
            across_m: 3.5,
            hook_m: 6.5,
        };
        assert_eq!(Place::from_cm(mid.to_cm(), Some(mid.hook_cm()), t), mid);
        // On the plan: parked at the landward end of the rails' common
        // span, where both its feet stand on rail, the trolley between the
        // outer rows.
        let (x, z) = on_plan(&l, Place::parked(t));
        assert!((x - l.rail_span().0).abs() < 1e-5);
        let zs: Vec<f32> = l.basin.iter().map(|&c| middle(c).1).collect();
        let (lo, hi) = (
            zs.iter().copied().fold(f32::MAX, f32::min),
            zs.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!((z - (lo + hi) * 0.5).abs() < 1e-4);
        assert_eq!(Part::Gantry.id(), "gantry-crane");
    }

    /// The crane carries the builder up (design 21): from the floor the
    /// hook cannot reach a mast's layer, raised it does, and it never
    /// rises past its top or sinks under the floor.
    #[test]
    fn the_hook_rises_to_a_masts_layer_and_stops_at_its_ends() {
        let p = preset();
        let t = Travel::of(&layout(&p), &p);
        assert!((t.hook_m - 16.0).abs() < 1e-5, "{t:?}");
        let reach = 5.0;
        // A mast layer 14 to 15 m over the floor, 1 m across the plan.
        let (lo, hi, apart) = (14.0, 15.0, 1.0);
        let mut at = Place {
            hook_m: 0.0,
            ..Place::parked(t)
        };
        assert!(
            !hook_reaches(at, lo, hi, apart, reach),
            "not from the floor"
        );
        let up = Lever {
            lift: 1,
            ..Lever::default()
        };
        let mut s = 0.0;
        while !hook_reaches(at, lo, hi, apart, reach) {
            at = drive(at, up, 0.1, &p, t);
            s += 0.1;
            assert!(s < 30.0, "the hook never got there: {at:?}");
        }
        // About (14 - 4.9) / 1.5 s up, and the gantry did not move.
        assert!((5.0..7.0).contains(&s), "{s}");
        assert_eq!(
            (at.along_m, at.across_m),
            (Place::parked(t).along_m, Place::parked(t).across_m)
        );
        for _ in 0..400 {
            at = drive(at, up, 0.1, &p, t);
        }
        assert_eq!(at.hook_m, t.hook_m, "held at the top");
        for _ in 0..400 {
            at = drive(at, Lever { lift: -1, ..up }, 0.1, &p, t);
        }
        assert_eq!(at.hook_m, 0.0, "held at the floor");
        // A record from before the hook moved hangs it at the top.
        assert_eq!(Place::from_cm([0, 0], None, t).hook_m, t.hook_m);
    }

    /// The gantry stays on its rails whatever the hook and the lever do
    /// (design 21): every place driven to is inside its travel, and a
    /// place from a bad record comes back inside it.
    #[test]
    fn the_gantry_stays_on_its_rails() {
        let p = preset();
        let t = Travel::of(&layout(&p), &p);
        let mut at = Place::parked(t);
        let levers = [-1i8, 0, 1];
        let mut n = 0u32;
        for &a in &levers {
            for &c in &levers {
                for &l in &levers {
                    for _ in 0..100 {
                        at = drive(
                            at,
                            Lever {
                                along: a,
                                across: c,
                                lift: l,
                            },
                            0.37,
                            &p,
                            t,
                        );
                        n += 1;
                        assert!((0.0..=t.along_m).contains(&at.along_m), "{at:?}");
                        assert!((0.0..=t.across_m).contains(&at.across_m), "{at:?}");
                        assert!((0.0..=t.hook_m).contains(&at.hook_m), "{at:?}");
                    }
                }
            }
        }
        assert_eq!(n, 2700);
        let wild = Place::from_cm([i32::MIN, i32::MAX], Some(i32::MAX), t);
        assert_eq!(
            wild,
            Place {
                along_m: 0.0,
                across_m: t.across_m,
                hook_m: t.hook_m
            }
        );
        // The hook does not reach through the hull from across the dock.
        assert!(!hook_reaches(Place::parked(t), 0.0, 30.0, 9.0, 5.0));
    }
}
