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
}

/// Where the gantry stands: metres along its rails from the landward end,
/// and its trolley's metres across from the near side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub along_m: f32,
    pub across_m: f32,
}

impl Place {
    /// Parked: at the landward end, its trolley in the middle.
    pub fn parked(travel: Travel) -> Self {
        Place {
            along_m: 0.0,
            across_m: travel.across_m * 0.5,
        }
    }

    /// As the dock's record keeps it, in centimetres.
    pub fn to_cm(self) -> [i32; 2] {
        [
            (self.along_m * 100.0).round() as i32,
            (self.across_m * 100.0).round() as i32,
        ]
    }

    /// From the record, held within its travel.
    pub fn from_cm(cm: [i32; 2], travel: Travel) -> Self {
        travel.hold(Place {
            along_m: cm[0] as f32 / 100.0,
            across_m: cm[1] as f32 / 100.0,
        })
    }
}

impl Travel {
    /// The yard's: its far rail row's length, and the basin's width
    /// between its outer rows' middles.
    pub fn of(layout: &Layout) -> Self {
        let r = cell_radius_m();
        let far = layout.far_row();
        let xs: Vec<f32> = layout
            .rails()
            .into_iter()
            .flatten()
            .filter(|c| c.1 == far)
            .map(|c| middle(c).0)
            .collect();
        let span = |v: &[f32]| {
            let lo = v.iter().copied().fold(f32::MAX, f32::min);
            let hi = v.iter().copied().fold(f32::MIN, f32::max);
            if lo <= hi { hi - lo } else { 0.0 }
        };
        let zs: Vec<f32> = layout.basin.iter().map(|&c| middle(c).1).collect();
        Travel {
            along_m: span(&xs) * r,
            across_m: span(&zs) * r,
        }
    }

    /// `place` stopped at the ends of its travel.
    pub fn hold(self, place: Place) -> Place {
        let fix = |v: f32| if v.is_finite() { v } else { 0.0 };
        Place {
            along_m: fix(place.along_m).clamp(0.0, self.along_m),
            across_m: fix(place.across_m).clamp(0.0, self.across_m),
        }
    }
}

/// Which way the lever is held: along the rails (1 seaward, -1 landward)
/// and across (1 to the far side, -1 to the near), 0 still.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lever {
    pub along: i8,
    pub across: i8,
}

/// The gantry after `dt` seconds with the lever held so: each way at its
/// speed, stopped at the ends.
pub fn drive(place: Place, lever: Lever, dt: f32, preset: &YardPreset, travel: Travel) -> Place {
    let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    travel.hold(Place {
        along_m: place.along_m + f32::from(lever.along.signum()) * preset.gantry_along_m_s * dt,
        across_m: place.across_m + f32::from(lever.across.signum()) * preset.gantry_across_m_s * dt,
    })
}

/// Where the gantry stands on the plan, in cell radii: the beam's middle
/// along the rails (`x`) and the trolley across (`z`), measured from the
/// landward rail cell of the far row and the near outer row's middle.
pub fn on_plan(layout: &Layout, place: Place) -> (f32, f32) {
    let r = cell_radius_m();
    let start = middle(layout.gantry_cell()).0;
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
        let t = Travel::of(&l);
        // Ten basin cells: nine or ten rail cells, about 25 m; five rows,
        // about 10 m across.
        assert!((20.0..28.0).contains(&t.along_m), "{t:?}");
        assert!((9.0..11.0).contains(&t.across_m), "{t:?}");
        let mut at = Place::parked(t);
        assert_eq!(at.along_m, 0.0);
        let seaward = Lever {
            along: 1,
            across: 0,
        };
        at = drive(at, seaward, 2.0, &p, t);
        assert!((at.along_m - 3.0).abs() < 1e-5, "1.5 m/s along");
        let far = Lever {
            along: 0,
            across: 1,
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
        let back = Place::from_cm([100_000, -5], t);
        assert_eq!((back.along_m, back.across_m), (t.along_m, 0.0));
        let mid = Place {
            along_m: 4.25,
            across_m: 3.5,
        };
        assert_eq!(Place::from_cm(mid.to_cm(), t), mid);
        // On the plan: the landward end over the gantry's cell, the trolley
        // between the outer rows.
        let (x, z) = on_plan(&l, Place::parked(t));
        assert!((x - middle(l.gantry_cell()).0).abs() < 1e-5);
        let zs: Vec<f32> = l.basin.iter().map(|&c| middle(c).1).collect();
        let (lo, hi) = (
            zs.iter().copied().fold(f32::MAX, f32::min),
            zs.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!((z - (lo + hi) * 0.5).abs() < 1e-4);
        assert_eq!(Part::Gantry.id(), "gantry-crane");
    }
}
