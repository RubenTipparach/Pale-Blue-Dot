//! Aircraft and airships built at a hangar bench (`vehicle-yards` design 4,
//! 7 and 9), ported from the M24 page (`docs/mockups/hangar.html`), whose
//! numbers are the reference: the part table and presets are
//! `assets/config/aircraft.ron`, the plane's numbers and checks are
//! [`plane`], the airship's [`airship`], and what the save keeps is
//! [`record`].
//!
//! A design is a top-view grid: x along the craft (the nose toward +x), y
//! across it, the centre line at row `mid`. A plane's cells are 1 m, an
//! airship's 2 m. Every part on the grid is a good the bench made.

pub mod airship;
pub mod plane;
pub mod record;
pub mod roll;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const AIRCRAFT_RON: &str = include_str!("../../../../../assets/config/aircraft.ron");

/// A plane's, helicopter's or VTOL's part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum PlanePart {
    Cockpit,
    Fuselage,
    PropEngine,
    Jet,
    Wing,
    Tailplane,
    Fin,
    RotorMast,
    TailRotor,
    TiltNacelle,
    LandingGear,
    Float,
    FuelTank,
    CargoPod,
    UtilityPod,
}

impl PlanePart {
    pub const ALL: [PlanePart; 15] = [
        PlanePart::Cockpit,
        PlanePart::Fuselage,
        PlanePart::PropEngine,
        PlanePart::Jet,
        PlanePart::Wing,
        PlanePart::Tailplane,
        PlanePart::Fin,
        PlanePart::RotorMast,
        PlanePart::TailRotor,
        PlanePart::TiltNacelle,
        PlanePart::LandingGear,
        PlanePart::Float,
        PlanePart::FuelTank,
        PlanePart::CargoPod,
        PlanePart::UtilityPod,
    ];

    /// The body: cockpit, fuselage, engines, masts, fins.
    pub fn core(self) -> bool {
        use PlanePart::*;
        matches!(
            self,
            Cockpit | Fuselage | PropEngine | Jet | RotorMast | Fin | TailRotor
        )
    }

    /// What hangs on the body or a wing: gear, floats, tanks, pods.
    pub fn fill(self) -> bool {
        use PlanePart::*;
        matches!(self, LandingGear | Float | FuelTank | CargoPod | UtilityPod)
    }

    /// A flat lifting surface: a wing or a tailplane.
    pub fn slab(self) -> bool {
        matches!(self, PlanePart::Wing | PlanePart::Tailplane)
    }
}

/// An airship's part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum AirshipPart {
    GasCell,
    Gondola,
    EnginePod,
    AirshipFin,
    BallastTank,
    MooringCone,
}

impl AirshipPart {
    pub const ALL: [AirshipPart; 6] = [
        AirshipPart::GasCell,
        AirshipPart::Gondola,
        AirshipPart::EnginePod,
        AirshipPart::AirshipFin,
        AirshipPart::BallastTank,
        AirshipPart::MooringCone,
    ];
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlanePartSpec {
    pub part: PlanePart,
    pub glyph: char,
    /// The good the bench makes it as.
    pub good: String,
    pub kg: f64,
    #[serde(default)]
    pub seats: u32,
    #[serde(default)]
    pub power_kw: f64,
    #[serde(default)]
    pub efficiency: f64,
    #[serde(default)]
    pub fuel_kg_per_kwh: f64,
    #[serde(default)]
    pub rotor_m: f64,
    #[serde(default)]
    pub wing_m2: f64,
    #[serde(default)]
    pub tail: u32,
    #[serde(default)]
    pub gear: u32,
    #[serde(default)]
    pub float: u32,
    #[serde(default)]
    pub fuel_kg: f64,
    #[serde(default)]
    pub hold_kg: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AirshipPartSpec {
    pub part: AirshipPart,
    pub glyph: char,
    pub good: String,
    pub kg: f64,
    /// Part of the envelope's footprint.
    #[serde(default)]
    pub envelope: bool,
    /// Hangs under the envelope.
    #[serde(default)]
    pub under: bool,
    #[serde(default)]
    pub power_kw: f64,
    #[serde(default)]
    pub water_kg: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PresetRows {
    pub id: String,
    pub rows: Vec<String>,
    /// The page's livery for it.
    #[serde(default)]
    pub livery: Option<record::Livery>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlaneConfig {
    pub air_kg_m3: f64,
    pub cl_max: f64,
    pub wing_cell_m2: f64,
    pub runway_stall_m_s: f64,
    pub door_m: f64,
    pub cols: i32,
    pub rows: i32,
    pub mid: i32,
    pub parts: Vec<PlanePartSpec>,
    pub presets: Vec<PresetRows>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AirshipConfig {
    pub air_kg_m3: f64,
    pub helium_kg_m3: f64,
    pub hydrogen_kg_m3: f64,
    pub gas_fill: f64,
    pub scale_height_m: f64,
    pub door_width_m: f64,
    pub door_height_m: f64,
    pub cell_m: f64,
    pub cols: i32,
    pub rows: i32,
    pub mid: i32,
    pub parts: Vec<AirshipPartSpec>,
    pub presets: Vec<PresetRows>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AircraftConfig {
    /// The part set's version: an aircraft records the one it was built with.
    pub version: u32,
    pub plane: PlaneConfig,
    pub airship: AirshipConfig,
}

/// A grid of parts, keyed `(x, y)`: ordered, so everything solved from it
/// comes out the same every time.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Grid<P: Ord> {
    pub cells: BTreeMap<(i32, i32), P>,
}

impl<P: Ord> Default for Grid<P> {
    fn default() -> Self {
        Self {
            cells: BTreeMap::new(),
        }
    }
}

impl<P: Ord + Copy> Grid<P> {
    pub fn at(&self, x: i32, y: i32) -> Option<P> {
        self.cells.get(&(x, y)).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// How many of each part the grid holds.
    pub fn counts(&self) -> BTreeMap<P, u32> {
        let mut out = BTreeMap::new();
        for p in self.cells.values() {
            *out.entry(*p).or_insert(0) += 1;
        }
        out
    }

    /// Every cell joined to the first through its four sides; the ones that
    /// are not.
    pub fn loose(&self) -> Vec<(i32, i32)> {
        let Some(&first) = self.cells.keys().next() else {
            return Vec::new();
        };
        let mut seen = std::collections::BTreeSet::from([first]);
        let mut stack = vec![first];
        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (x + dx, y + dy);
                if self.cells.contains_key(&n) && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
        self.cells
            .keys()
            .copied()
            .filter(|c| !seen.contains(c))
            .collect()
    }
}

pub type PlaneDesign = Grid<PlanePart>;
pub type AirshipDesign = Grid<AirshipPart>;

/// The lifting gas an airship is filled with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Gas {
    #[default]
    Helium,
    Hydrogen,
}

fn parse_rows<P: Ord + Copy>(
    rows: &[String],
    cols: i32,
    height: i32,
    glyph: impl Fn(char) -> Option<P>,
    what: &str,
) -> Result<Grid<P>, String> {
    if rows.len() as i32 != height {
        return Err(format!(
            "aircraft.ron: {what} has {} rows, not {height}",
            rows.len()
        ));
    }
    let mut grid = Grid::default();
    for (y, row) in rows.iter().enumerate() {
        if row.chars().count() as i32 != cols {
            return Err(format!("aircraft.ron: {what} row {y} is not {cols} cells"));
        }
        for (x, c) in row.chars().enumerate() {
            if c == '.' {
                continue;
            }
            let p =
                glyph(c).ok_or_else(|| format!("aircraft.ron: {what} has unknown glyph {c:?}"))?;
            grid.cells.insert((x as i32, y as i32), p);
        }
    }
    Ok(grid)
}

impl AircraftConfig {
    pub fn shipped() -> Result<Self, String> {
        let config: Self = ron::from_str(AIRCRAFT_RON).map_err(|e| format!("aircraft.ron: {e}"))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        let p = &self.plane;
        for part in PlanePart::ALL {
            let n = p.parts.iter().filter(|s| s.part == part).count();
            if n != 1 {
                return Err(format!(
                    "aircraft.ron: {part:?} is named {n} times, not once"
                ));
            }
        }
        let a = &self.airship;
        for part in AirshipPart::ALL {
            let n = a.parts.iter().filter(|s| s.part == part).count();
            if n != 1 {
                return Err(format!(
                    "aircraft.ron: {part:?} is named {n} times, not once"
                ));
            }
        }
        let mut goods: Vec<&str> = p.parts.iter().map(|s| s.good.as_str()).collect();
        goods.extend(a.parts.iter().map(|s| s.good.as_str()));
        let n = goods.len();
        goods.sort_unstable();
        goods.dedup();
        if goods.len() != n {
            return Err("aircraft.ron: a good names two parts".into());
        }
        for (i, s) in p.parts.iter().enumerate() {
            let v = [
                s.kg,
                s.power_kw,
                s.efficiency,
                s.fuel_kg_per_kwh,
                s.rotor_m,
                s.wing_m2,
                s.fuel_kg,
                s.hold_kg,
            ];
            if v.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
                return Err(format!(
                    "aircraft.ron: {:?} has a negative or non-finite number",
                    s.part
                ));
            }
            if s.glyph == '.' || p.parts[..i].iter().any(|o| o.glyph == s.glyph) {
                return Err(format!(
                    "aircraft.ron: plane glyph {:?} is '.' or used twice",
                    s.glyph
                ));
            }
        }
        for (i, s) in a.parts.iter().enumerate() {
            if ![s.kg, s.power_kw, s.water_kg]
                .iter()
                .all(|x| x.is_finite() && *x >= 0.0)
            {
                return Err(format!(
                    "aircraft.ron: {:?} has a negative or non-finite number",
                    s.part
                ));
            }
            if s.glyph == '.' || a.parts[..i].iter().any(|o| o.glyph == s.glyph) {
                return Err(format!(
                    "aircraft.ron: airship glyph {:?} is '.' or used twice",
                    s.glyph
                ));
            }
        }
        let positive = [
            p.air_kg_m3,
            p.cl_max,
            p.wing_cell_m2,
            p.runway_stall_m_s,
            p.door_m,
            a.air_kg_m3,
            a.helium_kg_m3,
            a.hydrogen_kg_m3,
            a.scale_height_m,
            a.door_width_m,
            a.door_height_m,
            a.cell_m,
        ];
        if positive.iter().any(|x| !(x.is_finite() && *x > 0.0))
            || !(a.gas_fill > 0.0 && a.gas_fill < 1.0)
        {
            return Err("aircraft.ron: every size and density must be above zero".into());
        }
        if p.mid < 0 || p.mid >= p.rows || a.mid < 0 || a.mid >= a.rows {
            return Err("aircraft.ron: the centre line is off the grid".into());
        }
        for preset in &p.presets {
            self.plane_preset_of(preset)?;
            if let Some(l) = &preset.livery {
                l.validate()
                    .map_err(|e| format!("aircraft.ron: {}: {e}", preset.id))?;
            }
        }
        for preset in &a.presets {
            self.airship_preset_of(preset)?;
        }
        Ok(())
    }

    pub fn plane_spec(&self, part: PlanePart) -> &PlanePartSpec {
        self.plane
            .parts
            .iter()
            .find(|s| s.part == part)
            .expect("validated: every plane part is named")
    }

    pub fn airship_spec(&self, part: AirshipPart) -> &AirshipPartSpec {
        self.airship
            .parts
            .iter()
            .find(|s| s.part == part)
            .expect("validated: every airship part is named")
    }

    /// The plane part a good is, if any.
    pub fn plane_part_of_good(&self, good: &str) -> Option<PlanePart> {
        self.plane
            .parts
            .iter()
            .find(|s| s.good == good)
            .map(|s| s.part)
    }

    pub fn airship_part_of_good(&self, good: &str) -> Option<AirshipPart> {
        self.airship
            .parts
            .iter()
            .find(|s| s.good == good)
            .map(|s| s.part)
    }

    pub fn plane_preset(&self, id: &str) -> Option<PlaneDesign> {
        let p = self.plane.presets.iter().find(|p| p.id == id)?;
        self.plane_preset_of(p).ok()
    }

    /// A plane preset's livery as the page paints it, else the default.
    pub fn plane_livery(&self, id: &str) -> record::Livery {
        self.plane
            .presets
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.livery.clone())
            .unwrap_or_default()
    }

    pub fn airship_preset(&self, id: &str) -> Option<AirshipDesign> {
        let p = self.airship.presets.iter().find(|p| p.id == id)?;
        self.airship_preset_of(p).ok()
    }

    fn plane_preset_of(&self, p: &PresetRows) -> Result<PlaneDesign, String> {
        let parts = &self.plane.parts;
        parse_rows(
            &p.rows,
            self.plane.cols,
            self.plane.rows,
            |c| parts.iter().find(|s| s.glyph == c).map(|s| s.part),
            &p.id,
        )
    }

    fn airship_preset_of(&self, p: &PresetRows) -> Result<AirshipDesign, String> {
        let parts = &self.airship.parts;
        parse_rows(
            &p.rows,
            self.airship.cols,
            self.airship.rows,
            |c| parts.iter().find(|s| s.glyph == c).map(|s| s.part),
            &p.id,
        )
    }
}

/// How a check came out. The builder's panel gives each its words from the
/// locale file; nothing here is text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Ok,
    Warn,
    No,
}
