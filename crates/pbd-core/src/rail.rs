//! Track and steam trains (`land-transport` design 15 to 24):
//! `assets/config/rail.ron`, the track ([`track`]), the train on it
//! ([`train`]) and the track's span as drawn ([`span`]).
//!
//! One rule for single player and a host: every function here is pure, and
//! every change is a record written on the save's durable path.

pub mod span;
pub mod track;
pub mod train;
pub mod yard;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The shipped `assets/config/rail.ron`.
pub const RAIL_RON: &str = include_str!("../../../assets/config/rail.ron");

/// One kind of car's size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarSpec {
    /// Over its buffers, m.
    pub length_m: f32,
    /// Between its two axles, m.
    pub axles_m: f32,
    /// Its wheels' radius, m.
    pub wheel_m: f32,
    /// Slots in its hold; none for a car that carries no goods.
    pub hold: usize,
}

/// `assets/config/rail.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailSettings {
    pub grade_cells: f32,
    pub max_bank_m: f32,
    pub bend_gap: u32,
    pub max_fillet: u32,
    pub rail_over_m: f32,
    pub gauge_m: f32,
    pub bed_m: f32,
    pub sleeper_m: f32,
    pub sleeper_every_m: f32,
    pub platform_low_m: f32,
    pub platform_high_m: f32,
    pub platform_edge_m: f32,
    pub top_mps: f32,
    pub reverse_share: f32,
    pub accel_mps2: f32,
    pub brake_mps2: f32,
    pub coast_mps2: f32,
    pub car_drag: f32,
    pub min_share: f32,
    pub grade_share: f32,
    pub engine: CarSpec,
    pub coach: CarSpec,
    pub wagon: CarSpec,
    pub coupling_m: f32,
    pub couple_reach_m: f32,
    pub buffer_m: f32,
    /// Seconds between shovel strokes while the button is held (design 27).
    pub shovel_every_s: f32,
    /// The most cells of track a finished rail yard lays out of its door
    /// (design 38); at least 2.
    #[serde(default = "spur_cells")]
    pub spur_cells: u32,
}

fn spur_cells() -> u32 {
    8
}

impl Default for RailSettings {
    /// The values `rail.ron` ships.
    fn default() -> Self {
        Self {
            grade_cells: 8.0,
            max_bank_m: 3.0,
            bend_gap: 4,
            max_fillet: 3,
            rail_over_m: 0.3,
            gauge_m: 1.0,
            bed_m: 2.2,
            sleeper_m: 1.8,
            sleeper_every_m: 0.7,
            platform_low_m: 0.6,
            platform_high_m: 1.4,
            platform_edge_m: 1.1,
            top_mps: 12.0,
            reverse_share: 0.5,
            accel_mps2: 0.8,
            brake_mps2: 2.0,
            coast_mps2: 0.5,
            car_drag: 0.04,
            min_share: 0.5,
            grade_share: 0.6,
            engine: CarSpec {
                length_m: 5.1,
                axles_m: 2.6,
                wheel_m: 0.42,
                hold: 0,
            },
            coach: CarSpec {
                length_m: 4.6,
                axles_m: 2.8,
                wheel_m: 0.3,
                hold: 0,
            },
            wagon: CarSpec {
                length_m: 4.0,
                axles_m: 2.2,
                wheel_m: 0.3,
                hold: 24,
            },
            coupling_m: 0.3,
            couple_reach_m: 2.5,
            buffer_m: 0.6,
            shovel_every_s: 0.7,
            spur_cells: spur_cells(),
        }
    }
}

impl RailSettings {
    /// The shipped file, parsed and checked.
    pub fn shipped() -> &'static RailSettings {
        static SHIPPED: OnceLock<RailSettings> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            let s: RailSettings = ron::from_str(RAIL_RON).expect("rail.ron parses");
            s.validate().expect("rail.ron is valid");
            s
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        let positive = [
            ("grade_cells", self.grade_cells),
            ("max_bank_m", self.max_bank_m),
            ("rail_over_m", self.rail_over_m),
            ("gauge_m", self.gauge_m),
            ("bed_m", self.bed_m),
            ("sleeper_m", self.sleeper_m),
            ("sleeper_every_m", self.sleeper_every_m),
            ("platform_low_m", self.platform_low_m),
            ("platform_high_m", self.platform_high_m),
            ("platform_edge_m", self.platform_edge_m),
            ("top_mps", self.top_mps),
            ("reverse_share", self.reverse_share),
            ("accel_mps2", self.accel_mps2),
            ("brake_mps2", self.brake_mps2),
            ("coast_mps2", self.coast_mps2),
            ("car_drag", self.car_drag),
            ("min_share", self.min_share),
            ("grade_share", self.grade_share),
            ("coupling_m", self.coupling_m),
            ("couple_reach_m", self.couple_reach_m),
            ("buffer_m", self.buffer_m),
            ("shovel_every_s", self.shovel_every_s),
        ];
        for (name, v) in positive {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} must be positive"));
            }
        }
        for (name, v) in [
            ("reverse_share", self.reverse_share),
            ("car_drag", self.car_drag),
            ("min_share", self.min_share),
            ("grade_share", self.grade_share),
        ] {
            if v > 1.0 {
                return Err(format!("{name} is a share, at most 1"));
            }
        }
        if self.spur_cells < 2 {
            return Err("spur_cells must be at least 2".into());
        }
        if !(2..=3).contains(&self.max_fillet) {
            return Err("max_fillet is 2 or 3".into());
        }
        if self.bend_gap < 4 {
            return Err("bend_gap is at least 4, twice the least arc".into());
        }
        if self.platform_high_m <= self.platform_low_m {
            return Err("platform_high_m is over platform_low_m".into());
        }
        for (name, c) in [
            ("engine", self.engine),
            ("coach", self.coach),
            ("wagon", self.wagon),
        ] {
            let sized = [c.length_m, c.axles_m, c.wheel_m]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0);
            if !sized || c.axles_m >= c.length_m {
                return Err(format!("{name}: its axles stand inside its length"));
            }
            if c.hold > crate::vehicle::hold::HOLD_MAX {
                return Err(format!(
                    "{name}: a hold has at most {} slots",
                    crate::vehicle::hold::HOLD_MAX
                ));
            }
        }
        Ok(())
    }
}
