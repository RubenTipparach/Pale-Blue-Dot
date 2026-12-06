//! What is saved of a hex ship (`vehicle-yards` design 3, "Saves", and
//! design 6 step 2): its stable id, its cells with their blocks in its own
//! frame, the block set's version it was built with, its pose in a named
//! frame and its flooding. A player's ship never changes shape on its own.
//!
//! The ships of a world are their own file beside the craft's
//! (`vehicle::record`). A save from before ships has none, which reads as no
//! ships, so every older save opens as it did.

use super::{Block, ShipCell, ShipConfig, ShipDesign};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// The layout's version; a reader refuses one it does not know.
pub const SHIP_RECORD_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipRecord {
    pub id: u64,
    /// The block set (`ships.ron`'s `version`) its cells were built with.
    pub blocks_version: u32,
    /// Every cell and its block, in the ship's frame, in key order.
    pub cells: Vec<(ShipCell, Block)>,
    /// The frame its pose is in, named: `planet:0`, or a dock's.
    pub frame: String,
    /// Where its reference point (layer 0's foot at cell 0, 0) is, and how
    /// it is turned.
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    /// Compartments open to the sea, by their lowest cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flooded: Vec<ShipCell>,
    /// Who it belongs to; nobody yet, in a world with one player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Its cells placed and broken since it was laid, each with its block
    /// and who changed it (design 14); none on an older record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<super::breaking::ShipEdit>,
}

/// Every ship in a world, as the save holds them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipFile {
    pub version: u32,
    pub next_id: u64,
    pub ships: Vec<ShipRecord>,
    /// Ships being built in a dock, layer by layer (design 18): absent
    /// from every file written before, which reads unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<super::build::ShipSite>,
}

/// A ship's pose in its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipPose {
    pub position: DVec3,
    pub orientation: DQuat,
    pub velocity: DVec3,
    pub angular_velocity: DVec3,
}

impl ShipRecord {
    pub fn new(
        id: u64,
        config: &ShipConfig,
        design: &ShipDesign,
        frame: &str,
        pose: ShipPose,
    ) -> Self {
        Self {
            id,
            blocks_version: config.version,
            cells: design.cells.iter().map(|(c, b)| (*c, *b)).collect(),
            frame: frame.into(),
            position: pose.position.to_array(),
            orientation: pose.orientation.to_array(),
            velocity: pose.velocity.to_array(),
            angular_velocity: pose.angular_velocity.to_array(),
            flooded: Vec::new(),
            owner: None,
            edits: Vec::new(),
        }
    }

    /// The design and pose back, or why they cannot be.
    pub fn open(&self, config: &ShipConfig) -> Result<(ShipDesign, ShipPose), String> {
        if self.blocks_version != config.version {
            // Only one block set has shipped; a later one adds its
            // migration here, and never retunes a ship already built.
            return Err(format!(
                "ship {} was built with block set {}, not {}",
                self.id, self.blocks_version, config.version
            ));
        }
        let finite = self
            .position
            .iter()
            .chain(&self.orientation)
            .chain(&self.velocity)
            .chain(&self.angular_velocity)
            .all(|v| v.is_finite());
        if !finite {
            return Err(format!("ship {} holds a non-finite value", self.id));
        }
        let mut design = ShipDesign::default();
        for (c, b) in &self.cells {
            if design.cells.insert(*c, *b).is_some() {
                return Err(format!("ship {} names cell {c:?} twice", self.id));
            }
        }
        if design.is_empty() {
            return Err(format!("ship {} has no cells", self.id));
        }
        let orientation = DQuat::from_array(self.orientation);
        if orientation.length() < 1e-9 {
            return Err(format!("ship {} has no orientation", self.id));
        }
        Ok((
            design,
            ShipPose {
                position: DVec3::from(self.position),
                orientation: orientation.normalize(),
                velocity: DVec3::from(self.velocity),
                angular_velocity: DVec3::from(self.angular_velocity),
            },
        ))
    }
}

/// A file as read: its layout's version must be one this build knows.
pub fn read(text: &str) -> Result<ShipFile, String> {
    let file: ShipFile = ron::from_str(text).map_err(|e| format!("ships: {e}"))?;
    if file.version != SHIP_RECORD_VERSION {
        return Err(format!("ships: unknown layout {}", file.version));
    }
    if file.ships.iter().any(|s| s.id >= file.next_id) {
        return Err("ships: an id at or past next_id".into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose() -> ShipPose {
        ShipPose {
            position: DVec3::new(12.5, 4799.6, -30.25),
            orientation: DQuat::from_rotation_y(0.8),
            velocity: DVec3::new(0.5, 0.0, -2.0),
            angular_velocity: DVec3::new(0.0, 0.01, 0.0),
        }
    }

    #[test]
    fn a_ship_comes_back_from_its_record_cell_for_cell() {
        let config = ShipConfig::shipped().unwrap();
        let design = config.preset("threemaster").unwrap();
        let record = ShipRecord::new(7, &config, &design, "planet:0", pose());
        let text = ron::to_string(&ShipFile {
            version: SHIP_RECORD_VERSION,
            next_id: 8,
            ships: vec![record],
            sites: Vec::new(),
        })
        .unwrap();
        let file = read(&text).unwrap();
        let (back, p) = file.ships[0].open(&config).unwrap();
        assert_eq!(back, design);
        assert_eq!(p, pose());
        assert_eq!(file.ships[0].frame, "planet:0");
        assert!(
            !text.contains("flooded") && !text.contains("owner"),
            "{text}"
        );
    }

    #[test]
    fn a_record_that_cannot_be_is_refused() {
        let config = ShipConfig::shipped().unwrap();
        let design = config.preset("sloop").unwrap();
        let good = ShipRecord::new(1, &config, &design, "planet:0", pose());
        let mut bad = good.clone();
        bad.blocks_version = 99;
        assert!(bad.open(&config).is_err());
        let mut bad = good.clone();
        bad.position[1] = f64::NAN;
        assert!(bad.open(&config).is_err());
        let mut bad = good.clone();
        bad.cells.push(bad.cells[0]);
        assert!(bad.open(&config).is_err());
        let mut bad = good.clone();
        bad.cells.clear();
        assert!(bad.open(&config).is_err());
        let file = ShipFile {
            version: SHIP_RECORD_VERSION,
            next_id: 1,
            ships: vec![good.clone()],
            sites: Vec::new(),
        };
        assert!(
            read(&ron::to_string(&file).unwrap()).is_err(),
            "id past next_id"
        );
        let file = ShipFile {
            version: 2,
            next_id: 2,
            ships: vec![good],
            sites: Vec::new(),
        };
        assert!(
            read(&ron::to_string(&file).unwrap()).is_err(),
            "unknown layout"
        );
        // A block this build does not know is refused by name.
        assert!(read("(version: 1, next_id: 2, ships: [(id: 1, blocks_version: 1, cells: [((q: 0, r: 0, layer: 0), Submarine)], frame: \"planet:0\", position: (0, 0, 0), orientation: (0, 0, 0, 1), velocity: (0, 0, 0), angular_velocity: (0, 0, 0))])").is_err());
    }
}
