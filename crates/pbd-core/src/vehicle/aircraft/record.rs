//! What is saved of an aircraft (`vehicle-yards` design 4, "Saves", and
//! design 15): its stable id, the part set's version, its grid of parts,
//! the gas of an airship, its livery, its pose in a named frame, its fuel
//! and damage, and its owner.
//!
//! The world's aircraft are their own file beside the ships'. A save from
//! before aircraft has none, which reads as none.

use super::{AircraftConfig, AirshipDesign, AirshipPart, Gas, PlaneDesign, PlanePart};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// The layout's version; a reader refuses one it does not know.
pub const AIRCRAFT_RECORD_VERSION: u32 = 1;

/// The page's nine paints, by name.
pub const PAINTS: [&str; 9] = [
    "red", "orange", "sunny", "green", "teal", "blue", "white", "violet", "tan",
];

/// The page's roundels.
pub const ROUNDELS: [&str; 3] = ["dot", "sun", "chevron"];

/// The player's livery (design 4): base and trim paint, a shark mouth, a
/// nose number and a roundel of the player's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Livery {
    pub base: String,
    pub trim: String,
    #[serde(default)]
    pub shark: bool,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub roundel: Option<String>,
}

impl Default for Livery {
    /// The page's default: teal and sunny.
    fn default() -> Self {
        Self {
            base: "teal".into(),
            trim: "sunny".into(),
            shark: false,
            number: String::new(),
            roundel: None,
        }
    }
}

impl Livery {
    pub fn validate(&self) -> Result<(), String> {
        if !PAINTS.contains(&self.base.as_str()) || !PAINTS.contains(&self.trim.as_str()) {
            return Err(format!(
                "a livery's paints must be the page's: {} and {}",
                self.base, self.trim
            ));
        }
        if self
            .roundel
            .as_deref()
            .is_some_and(|r| !ROUNDELS.contains(&r))
        {
            return Err("a livery's roundel must be the page's".into());
        }
        if self.number.chars().count() > 3 || !self.number.chars().all(|c| c.is_ascii_digit()) {
            return Err("a nose number is up to three digits".into());
        }
        Ok(())
    }
}

/// What it is, with its grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    Plane {
        cells: Vec<(i32, i32, PlanePart)>,
    },
    Airship {
        cells: Vec<(i32, i32, AirshipPart)>,
        gas: Gas,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AircraftRecord {
    pub id: u64,
    /// The part set (`aircraft.ron`'s `version`) it was built with.
    pub parts_version: u32,
    pub body: Body,
    pub livery: Livery,
    /// A piece painted over the livery: its cell and paint. None yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paint: Vec<(i32, i32, String)>,
    /// The frame its pose is in, named: `planet:0`.
    pub frame: String,
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    #[serde(default)]
    pub velocity: [f64; 3],
    #[serde(default)]
    pub angular_velocity: [f64; 3],
    /// Fuel aboard, kg.
    pub fuel_kg: f64,
    /// 0 whole, 1 wrecked.
    #[serde(default)]
    pub damage: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// Every aircraft in a world, as the save holds them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AircraftFile {
    pub version: u32,
    pub next_id: u64,
    pub aircraft: Vec<AircraftRecord>,
}

/// An opened record's design.
#[derive(Clone, Debug, PartialEq)]
pub enum Design {
    Plane(PlaneDesign),
    Airship(AirshipDesign, Gas),
}

impl AircraftRecord {
    /// A plane parked at `position`, turned by `orientation`, full of fuel.
    pub fn plane(
        id: u64,
        config: &AircraftConfig,
        design: &PlaneDesign,
        livery: Livery,
        frame: &str,
        position: DVec3,
        orientation: DQuat,
    ) -> Self {
        let fuel_kg = super::plane::stats(config, design).fuel_kg;
        Self {
            id,
            parts_version: config.version,
            body: Body::Plane {
                cells: design.cells.iter().map(|(&(x, y), &p)| (x, y, p)).collect(),
            },
            livery,
            paint: Vec::new(),
            frame: frame.into(),
            position: position.to_array(),
            orientation: orientation.to_array(),
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
            fuel_kg,
            damage: 0.0,
            owner: None,
        }
    }

    /// The design back, or why it cannot be.
    pub fn open(&self, config: &AircraftConfig) -> Result<Design, String> {
        if self.parts_version != config.version {
            return Err(format!(
                "aircraft {} was built with part set {}, not {}",
                self.id, self.parts_version, config.version
            ));
        }
        let finite = self
            .position
            .iter()
            .chain(&self.orientation)
            .chain(&self.velocity)
            .chain(&self.angular_velocity)
            .chain([&self.fuel_kg, &self.damage])
            .all(|v| v.is_finite());
        if !finite || DQuat::from_array(self.orientation).length() < 1e-9 {
            return Err(format!("aircraft {} holds a bad pose or number", self.id));
        }
        if self.fuel_kg < 0.0 || !(0.0..=1.0).contains(&self.damage) {
            return Err(format!(
                "aircraft {} holds a fuel or damage out of range",
                self.id
            ));
        }
        self.livery
            .validate()
            .map_err(|e| format!("aircraft {}: {e}", self.id))?;
        fn grid<P: Ord + Copy>(
            id: u64,
            cells: &[(i32, i32, P)],
            cols: i32,
            rows: i32,
        ) -> Result<super::Grid<P>, String> {
            let mut g = super::Grid::default();
            for &(x, y, p) in cells {
                if !(0..cols).contains(&x) || !(0..rows).contains(&y) {
                    return Err(format!("aircraft {id} has a part off its grid"));
                }
                if g.cells.insert((x, y), p).is_some() {
                    return Err(format!("aircraft {id} names a cell twice"));
                }
            }
            if g.is_empty() {
                return Err(format!("aircraft {id} has no parts"));
            }
            Ok(g)
        }
        Ok(match &self.body {
            Body::Plane { cells } => {
                Design::Plane(grid(self.id, cells, config.plane.cols, config.plane.rows)?)
            }
            Body::Airship { cells, gas } => Design::Airship(
                grid(self.id, cells, config.airship.cols, config.airship.rows)?,
                *gas,
            ),
        })
    }
}

/// A file as read: its layout's version must be one this build knows.
pub fn read(text: &str) -> Result<AircraftFile, String> {
    let file: AircraftFile = ron::from_str(text).map_err(|e| format!("aircraft file: {e}"))?;
    if file.version != AIRCRAFT_RECORD_VERSION {
        return Err(format!(
            "aircraft file version {} is not {AIRCRAFT_RECORD_VERSION}",
            file.version
        ));
    }
    Ok(file)
}
