//! Ocean ships built of the world's own hex cells (`vehicle-yards` design 3
//! and 6): 2.833 m flat to flat and 1 m a layer, keyed `(q, r, layer)` on a
//! flat axial grid in the ship's own frame with the bow along `+q`.
//!
//! The M23 page (`docs/mockups/drydock.html`) is the reference this is ported
//! from: its block set is `assets/config/ships.ron`, its builder's numbers are
//! [`hydro::solve`], its walk test is [`walk::walk`] and its checks are
//! [`checks::check`]. The dynamic ship floats by [`float::float`].
//!
//! A ship's grid is flat because a ship is a body that moves, not a patch of
//! the planet: the no-flat-grid rule is about faking a sphere.

pub mod afloat;
pub mod breaking;
pub mod build;
pub mod checks;
pub mod deck;
pub mod float;
pub mod hydro;
pub mod lay;
pub mod record;
pub mod site;
#[cfg(test)]
mod tests;
pub mod walk;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SHIPS_RON: &str = include_str!("../../../../../assets/config/ships.ron");

/// The cell, flat to flat, m (CLAUDE.md, "Hex size is fixed").
pub const CELL_W: f64 = 2.833;
/// The cell's circumradius, m.
pub const CELL_R: f64 = CELL_W / 1.732_050_807_568_877_2;
/// The cell's plan area, m^2: a full cell is this many m^3.
pub const CELL_AREA: f64 = 0.866_025_403_784_438_6 * CELL_W * CELL_W;
/// Sea water, t/m^3.
pub const SEA_T_PER_M3: f64 = 1.025;
/// A hexagon's own second moment of area about a line through its centre,
/// m^4: `5 sqrt 3 / 16 R^4`.
pub const HEX_SECOND_MOMENT: f64 = 0.541_265_877_365_274 * CELL_R * CELL_R * CELL_R * CELL_R;

/// One cell of a ship, in its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub struct ShipCell {
    pub q: i32,
    pub r: i32,
    pub layer: i32,
}

impl ShipCell {
    pub const fn new(q: i32, r: i32, layer: i32) -> Self {
        Self { q, r, layer }
    }

    /// Along the ship, bow positive, m.
    pub fn x(self) -> f64 {
        CELL_W * (self.q as f64 + self.r as f64 / 2.0)
    }

    /// Across the ship, starboard positive, m.
    pub fn z(self) -> f64 {
        1.5 * CELL_R * self.r as f64
    }

    /// The six cells round this one on its layer.
    pub fn around(self) -> [ShipCell; 6] {
        let Self { q, r, layer } = self;
        [
            Self::new(q + 1, r, layer),
            Self::new(q - 1, r, layer),
            Self::new(q, r - 1, layer),
            Self::new(q + 1, r - 1, layer),
            Self::new(q - 1, r + 1, layer),
            Self::new(q, r + 1, layer),
        ]
    }

    pub fn up(self, n: i32) -> Self {
        Self::new(self.q, self.r, self.layer + n)
    }

    /// The next cell toward the bow on the same row.
    pub fn forward(self) -> Self {
        Self::new(self.q + 1, self.r, self.layer)
    }
}

/// What a block is. Its mass, kind and level are data (`ships.ron`); what
/// it does is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Block {
    Keel,
    Hull,
    Ballast,
    Bulkhead,
    Deck,
    Hold,
    Cabin,
    Hatch,
    Mast,
    Sail,
    Rudder,
    Helm,
    Capstan,
    Rail,
    Lantern,
    OarBench,
    Boiler,
    Turbine,
    CoalBunker,
    Funnel,
    Diesel,
    OilTank,
    Reactor,
    Shielding,
    Battery,
    Motor,
    Propeller,
    Gangway,
}

impl Block {
    pub const ALL: [Block; 28] = [
        Block::Keel,
        Block::Hull,
        Block::Ballast,
        Block::Bulkhead,
        Block::Deck,
        Block::Hold,
        Block::Cabin,
        Block::Hatch,
        Block::Mast,
        Block::Sail,
        Block::Rudder,
        Block::Helm,
        Block::Capstan,
        Block::Rail,
        Block::Lantern,
        Block::OarBench,
        Block::Boiler,
        Block::Turbine,
        Block::CoalBunker,
        Block::Funnel,
        Block::Diesel,
        Block::OilTank,
        Block::Reactor,
        Block::Shielding,
        Block::Battery,
        Block::Motor,
        Block::Propeller,
        Block::Gangway,
    ];
}

/// How a block stands in the water and in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum BlockKind {
    /// Keeps the sea out and stands: a floor for what is above it.
    Solid,
    /// Walked in; buoyant while its compartment is closed.
    Space,
    /// In its compartment but blocks walking: a mast, a funnel.
    Pole,
    /// Stands on a floor and is walked through: a helm, a rail.
    Fit,
    /// Hangs outboard below the waterline: a rudder, a propeller.
    Fin,
    /// Canvas hung from a mast.
    Sail,
    /// In its compartment like a pole.
    Machine,
}

impl BlockKind {
    pub fn solid(self) -> bool {
        self == BlockKind::Solid
    }

    /// Part of a compartment: buoyant while it is closed.
    pub fn enclosed(self) -> bool {
        matches!(
            self,
            BlockKind::Space | BlockKind::Pole | BlockKind::Machine
        )
    }

    /// A walker passes through it.
    pub fn clear(self) -> bool {
        matches!(self, BlockKind::Space | BlockKind::Fit)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BlockSpec {
    pub block: Block,
    /// The builder's glyph, and the presets'.
    pub glyph: char,
    pub mass_t: f64,
    pub kind: BlockKind,
    /// The progression level it opens at.
    pub level: u8,
    #[serde(default)]
    pub berths: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PowerSpec {
    pub boiler_kw: f64,
    pub reactor_kw: f64,
    pub turbine_kw: f64,
    pub diesel_kw: f64,
    pub motor_kw: f64,
    pub propeller_kw: f64,
    pub oar_bench_kw: f64,
    pub coal_per_bunker_t: f64,
    pub coal_t_per_kwh: f64,
    pub oil_per_tank_t: f64,
    pub oil_t_per_kwh: f64,
    pub reactor_hours: f64,
    pub battery_kwh: f64,
    pub friction: f64,
    pub efficiency: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DockSpec {
    /// Cells along the dock.
    pub cells: u32,
    /// Rows across it.
    pub rows: u32,
    /// Layers of draft it floats out.
    pub draft_layers: u32,
}

/// How a ship answers its helm (`vehicle-yards` 11.4).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HelmSpec {
    /// How fast the rudder hard over turns it at its top speed, degrees a
    /// second; slower in proportion as it goes slower.
    pub turn_deg_per_s: f64,
    /// How fast its keel takes way across it off, per second.
    pub sideslip_per_s: f64,
    /// How fast its turning comes to what the rudder asks, per second.
    pub answer_per_s: f64,
    /// One step of the engine telegraph, of full ahead; astern goes to
    /// `astern` of it.
    pub telegraph_step: f64,
    pub astern: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PresetSpec {
    pub id: String,
    /// Each layer as five offset rows, bow to the right (see `ships.ron`).
    pub layers: Vec<(i32, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShipConfig {
    /// The block set's version: a ship records the one it was built with.
    pub version: u32,
    pub blocks: Vec<BlockSpec>,
    pub power: PowerSpec,
    pub full_sail_ratio: f64,
    pub dock: DockSpec,
    pub yard: site::YardSpec,
    pub heave_damping: f64,
    pub helm: HelmSpec,
    /// How a laid ship's block is broken (design 14).
    #[serde(default)]
    pub breaking: breaking::BreakingSpec,
    /// How a layer is struck in the dock (design 18).
    #[serde(default)]
    pub build: build::BuildSpec,
    pub presets: Vec<PresetSpec>,
}

impl ShipConfig {
    /// The shipped file, validated.
    pub fn shipped() -> Result<Self, String> {
        let config: Self = ron::from_str(SHIPS_RON).map_err(|e| format!("ships.ron: {e}"))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.build.validate()?;
        for b in Block::ALL {
            let n = self.blocks.iter().filter(|s| s.block == b).count();
            if n != 1 {
                return Err(format!("ships.ron: {b:?} is named {n} times, not once"));
            }
        }
        for (i, a) in self.blocks.iter().enumerate() {
            if !(a.mass_t.is_finite() && a.mass_t >= 0.0) {
                return Err(format!(
                    "ships.ron: {:?} mass must be finite and >= 0",
                    a.block
                ));
            }
            if a.glyph == '.' || self.blocks[..i].iter().any(|b| b.glyph == a.glyph) {
                return Err(format!(
                    "ships.ron: glyph {:?} is '.' or used twice",
                    a.glyph
                ));
            }
        }
        let p = &self.power;
        let powers = [
            p.boiler_kw,
            p.reactor_kw,
            p.turbine_kw,
            p.diesel_kw,
            p.motor_kw,
            p.propeller_kw,
            p.oar_bench_kw,
            p.coal_per_bunker_t,
            p.coal_t_per_kwh,
            p.oil_per_tank_t,
            p.oil_t_per_kwh,
            p.reactor_hours,
            p.battery_kwh,
            p.friction,
            p.efficiency,
            self.full_sail_ratio,
            self.heave_damping,
            self.helm.turn_deg_per_s,
            self.helm.sideslip_per_s,
            self.helm.answer_per_s,
            self.helm.telegraph_step,
            self.helm.astern,
        ];
        if powers.iter().any(|x| !(x.is_finite() && *x > 0.0)) {
            return Err("ships.ron: every power, rate and ratio must be above zero".into());
        }
        self.breaking.validate()?;
        for preset in &self.presets {
            self.preset_design(preset)?;
        }
        Ok(())
    }

    pub fn spec(&self, block: Block) -> &BlockSpec {
        self.blocks
            .iter()
            .find(|s| s.block == block)
            .expect("validated: every block is named")
    }

    pub fn kind(&self, block: Block) -> BlockKind {
        self.spec(block).kind
    }

    pub fn by_glyph(&self, glyph: char) -> Option<Block> {
        self.blocks
            .iter()
            .find(|s| s.glyph == glyph)
            .map(|s| s.block)
    }

    pub fn preset(&self, id: &str) -> Option<ShipDesign> {
        let preset = self.presets.iter().find(|p| p.id == id)?;
        self.preset_design(preset).ok()
    }

    /// A preset's rows to cells: row 2 is axial row 0, and the page's
    /// offset column `c` of row `rr` is `q = c - (rr - (rr & 1)) / 2`.
    fn preset_design(&self, preset: &PresetSpec) -> Result<ShipDesign, String> {
        let mut design = ShipDesign::default();
        for (layer, rows) in &preset.layers {
            for (row, text) in rows.iter().enumerate() {
                let rr = row as i32 - 2;
                for (c, glyph) in text.chars().enumerate() {
                    if glyph == '.' {
                        continue;
                    }
                    let block = self.by_glyph(glyph).ok_or_else(|| {
                        format!(
                            "ships.ron: preset {} has unknown glyph {glyph:?}",
                            preset.id
                        )
                    })?;
                    let q = c as i32 - (rr - (rr & 1)) / 2;
                    design.cells.insert(ShipCell::new(q, rr, *layer), block);
                }
            }
        }
        Ok(design)
    }
}

/// A ship as the builder holds it: which block is in each cell. Ordered, so
/// everything solved from it comes out the same every time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ShipDesign {
    pub cells: BTreeMap<ShipCell, Block>,
}

impl ShipDesign {
    pub fn at(&self, cell: ShipCell) -> Option<Block> {
        self.cells.get(&cell).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The lowest and highest layer with a cell in it.
    pub fn layers(&self) -> Option<(i32, i32)> {
        let lo = self.cells.keys().map(|c| c.layer).min()?;
        let hi = self.cells.keys().map(|c| c.layer).max()?;
        Some((lo, hi))
    }
}
