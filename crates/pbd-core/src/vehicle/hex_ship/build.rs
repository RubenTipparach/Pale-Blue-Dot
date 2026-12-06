//! A ship built in the dry dock layer by layer (`vehicle-yards` design 18;
//! the owner, 2026-12-05: "player still has to go hammer the boat
//! together", "hammering boat: 1 layer at a time", and "only when the
//! lowest layer is complete does the game allow you to hammer the next
//! one").
//!
//! Confirming a design in the builder sets it out as a [`ShipSite`] on the
//! yard's keel blocks: every layer of the design is one piece, a ghost
//! until it is struck. The layers are struck from the keel up, the lowest
//! unbuilt layer only ([`may_strike`]), each with the tool its material
//! takes ([`layer_tool`]); F on any layer works the lowest unbuilt one
//! (the owner: "just build it bro"); its strokes from its size ([`BuildSpec`]) and its
//! blocks as its bill ([`layer_bill`]). When the last layer is struck the
//! site becomes a ship ([`ShipSite::complete`]); until then it is no ship:
//! it neither floats nor is boarded.
//!
//! A site is kept in the ships file beside the ships (`ShipFile::sites`),
//! absent from every file written before, which reads unchanged.

use super::lay::BLOCK_RECIPES;
use super::record::{ShipPose, ShipRecord};
use super::{Block, ShipCell, ShipConfig, ShipDesign};
use crate::building::hammer::SiteTool;
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How long a layer takes to strike (`ships.ron`, `build`): `layer_strokes`
/// for any layer and one more for each `cells_per_stroke` cells in it,
/// before the tool's share (`building_planner.ron`'s `hammer_strokes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BuildSpec {
    pub layer_strokes: u32,
    pub cells_per_stroke: u32,
}

impl Default for BuildSpec {
    fn default() -> Self {
        Self {
            layer_strokes: 2,
            cells_per_stroke: 6,
        }
    }
}

impl BuildSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.cells_per_stroke == 0 {
            return Err("ships.ron: build.cells_per_stroke must be 1 or more".into());
        }
        Ok(())
    }

    /// A layer of `cells` cells' strokes, before the tool's share.
    pub fn strokes(&self, cells: usize) -> u32 {
        self.layer_strokes + (cells as u32).div_ceil(self.cells_per_stroke)
    }
}

/// A ship being built in a yard's dock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipSite {
    /// The shipyard's site id.
    pub yard: u64,
    /// The block set its cells are named in.
    pub blocks_version: u32,
    /// Every cell of the design and its block, built or not, in key order.
    pub cells: Vec<(ShipCell, Block)>,
    /// How many of its layers, from the lowest, are built.
    pub built: u32,
    /// Where it stands on the keel blocks, the body's frame.
    pub position: [f64; 3],
    pub orientation: [f64; 4],
}

/// Why F does not strike a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStruck {
    /// A layer below it is not finished.
    LayerBelow,
    /// It is built already.
    Built,
    /// The design has no such layer.
    NoLayer,
}

impl NotStruck {
    /// Its words, as F says them.
    pub fn text(self) -> crate::locale::Localized {
        // F works the lowest unbuilt layer, so a layer above it is never
        // offered to the rule from the game; only a stale strike lands here.
        let _ = self;
        crate::locale::tr("ship.site.built")
    }
}

impl ShipSite {
    pub fn new(yard: u64, config: &ShipConfig, design: &ShipDesign, pose: ShipPose) -> Self {
        Self {
            yard,
            blocks_version: config.version,
            cells: design.cells.iter().map(|(c, b)| (*c, *b)).collect(),
            built: 0,
            position: pose.position.to_array(),
            orientation: pose.orientation.to_array(),
        }
    }

    pub fn design(&self) -> ShipDesign {
        ShipDesign {
            cells: self.cells.iter().copied().collect(),
        }
    }

    pub fn pose(&self) -> ShipPose {
        ShipPose {
            position: DVec3::from(self.position),
            orientation: DQuat::from_array(self.orientation).normalize(),
            velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        }
    }

    /// Its pieces: the design's layers, lowest first.
    pub fn layers(&self) -> Vec<i32> {
        layers(&self.design())
    }

    /// The layer F strikes now: the lowest not built. `None` once all are.
    pub fn current(&self) -> Option<i32> {
        self.layers().get(self.built as usize).copied()
    }

    pub fn is_complete(&self) -> bool {
        self.current().is_none()
    }

    /// The design's built layers and its ghosts, split.
    pub fn split(&self) -> (ShipDesign, ShipDesign) {
        let layers = self.layers();
        let top = (self.built as usize)
            .checked_sub(1)
            .and_then(|i| layers.get(i).copied());
        let (mut built, mut ghost) = (ShipDesign::default(), ShipDesign::default());
        for &(c, b) in &self.cells {
            if top.is_some_and(|t| c.layer <= t) {
                built.cells.insert(c, b);
            } else {
                ghost.cells.insert(c, b);
            }
        }
        (built, ghost)
    }

    /// Strike `layer` finished: only the lowest unbuilt one.
    pub fn strike(&mut self, layer: i32) -> Result<(), NotStruck> {
        may_strike(self, layer)?;
        self.built += 1;
        Ok(())
    }

    /// The ship it becomes once every layer is struck.
    pub fn complete(&self, id: u64, config: &ShipConfig, frame: &str) -> Option<ShipRecord> {
        self.is_complete()
            .then(|| ShipRecord::new(id, config, &self.design(), frame, self.pose()))
    }

    /// The design changed in the builder mid-build: the built layers that
    /// the new design keeps cell for cell stay built, from the lowest up;
    /// the rest are ghosts again. Returns the blocks of the built layers
    /// that no longer stand, for the pack.
    pub fn redesign(&mut self, design: &ShipDesign, pose: ShipPose) -> BTreeMap<Block, u32> {
        let old = self.design();
        let old_layers = self.layers();
        let new_layers = layers(design);
        let mut kept = 0u32;
        for (i, l) in old_layers.iter().take(self.built as usize).enumerate() {
            if new_layers.get(i) == Some(l) && layer_of(&old, *l) == layer_of(design, *l) {
                kept += 1;
            } else {
                break;
            }
        }
        let mut back = BTreeMap::new();
        for l in old_layers
            .iter()
            .take(self.built as usize)
            .skip(kept as usize)
        {
            for b in layer_of(&old, *l).cells.values() {
                *back.entry(*b).or_insert(0) += 1;
            }
        }
        self.cells = design.cells.iter().map(|(c, b)| (*c, *b)).collect();
        self.built = kept;
        self.position = pose.position.to_array();
        self.orientation = pose.orientation.to_array();
        back
    }
}

/// A design's layers, lowest first.
pub fn layers(design: &ShipDesign) -> Vec<i32> {
    let mut out: Vec<i32> = design.cells.keys().map(|c| c.layer).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// One layer of a design.
pub fn layer_of(design: &ShipDesign, layer: i32) -> ShipDesign {
    ShipDesign {
        cells: design
            .cells
            .iter()
            .filter(|(c, _)| c.layer == layer)
            .map(|(c, b)| (*c, *b))
            .collect(),
    }
}

/// The order rule: only the lowest unfinished layer is struck.
pub fn may_strike(site: &ShipSite, layer: i32) -> Result<(), NotStruck> {
    let layers = site.layers();
    let Some(at) = layers.iter().position(|&l| l == layer) else {
        return Err(NotStruck::NoLayer);
    };
    match at.cmp(&(site.built as usize)) {
        std::cmp::Ordering::Less => Err(NotStruck::Built),
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(NotStruck::LayerBelow),
    }
}

/// A layer's bill: its blocks, by good code and count, as a site's goods.
pub fn layer_bill(design: &ShipDesign, layer: i32) -> Vec<(String, u32)> {
    let mut by: BTreeMap<Block, u32> = BTreeMap::new();
    for b in layer_of(design, layer).cells.values() {
        *by.entry(*b).or_insert(0) += 1;
    }
    by.into_iter()
        .map(|(b, n)| (b.good().code().to_string(), n))
        .collect()
}

/// Whether a block is stone: its recipe's largest input is stone.
pub fn stone_block(block: Block) -> bool {
    BLOCK_RECIPES
        .iter()
        .find(|r| r.0 == block)
        .and_then(|r| r.3.iter().max_by_key(|(_, n)| *n))
        .is_some_and(|(name, _)| *name == "stone")
}

/// The tool a layer is struck with, by its material (`hammers` design 0):
/// the mallet where most of its cells are stone, a hammer otherwise.
pub fn layer_tool(design: &ShipDesign, layer: i32) -> SiteTool {
    let cells = layer_of(design, layer);
    let stone = cells.cells.values().filter(|b| stone_block(**b)).count();
    if stone * 2 > cells.cells.len() {
        SiteTool::Mallet
    } else {
        SiteTool::Hammer
    }
}

#[cfg(test)]
mod build_tests {
    use super::*;

    fn site() -> (ShipConfig, ShipSite) {
        let config = ShipConfig::shipped().unwrap();
        let design = config.preset(&config.presets[0].id).unwrap();
        let pose = ShipPose {
            position: DVec3::new(0.0, 100.0, 0.0),
            orientation: DQuat::IDENTITY,
            velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        };
        let s = ShipSite::new(7, &config, &design, pose);
        (config, s)
    }

    #[test]
    fn a_confirmed_design_is_one_piece_per_layer() {
        let (_, s) = site();
        let design = s.design();
        let (lo, hi) = design.layers().unwrap();
        let want: Vec<i32> = (lo..=hi)
            .filter(|l| design.cells.keys().any(|c| c.layer == *l))
            .collect();
        assert_eq!(s.layers(), want);
        assert_eq!(s.current(), Some(lo));
        let (built, ghost) = s.split();
        assert!(built.is_empty());
        assert_eq!(ghost, design);
    }

    #[test]
    fn layers_are_struck_from_the_keel_up_and_only_the_lowest() {
        let (_, mut s) = site();
        let layers = s.layers();
        assert!(layers.len() >= 2, "the preset has more than one layer");
        assert_eq!(s.strike(layers[1]), Err(NotStruck::LayerBelow));
        assert_eq!(s.strike(layers[0]), Ok(()));
        assert_eq!(s.strike(layers[0]), Err(NotStruck::Built));
        assert_eq!(s.current(), Some(layers[1]));
        let (built, _) = s.split();
        assert!(built.cells.keys().all(|c| c.layer == layers[0]));
    }

    #[test]
    fn a_half_built_ship_is_no_ship_and_the_last_layer_makes_one() {
        let (config, mut s) = site();
        let layers = s.layers();
        for (i, l) in layers.iter().enumerate() {
            assert!(s.complete(1, &config, "planet:0").is_none(), "layer {i}");
            s.strike(*l).unwrap();
        }
        let ship = s.complete(1, &config, "planet:0").expect("complete");
        assert_eq!(ship.cells, s.cells);
        let (design, _) = ship.open(&config).unwrap();
        assert_eq!(design, s.design());
    }

    #[test]
    fn a_layers_bill_is_its_blocks_and_strokes_grow_with_it() {
        let (config, s) = site();
        let design = s.design();
        let l = s.layers()[0];
        let n: u32 = layer_bill(&design, l).iter().map(|(_, n)| n).sum();
        assert_eq!(n as usize, layer_of(&design, l).cells.len());
        let spec = config.build;
        assert!(spec.strokes(30) > spec.strokes(3));
        assert_eq!(spec.strokes(0), spec.layer_strokes);
        assert_eq!(layer_tool(&design, l), SiteTool::Hammer);
        assert!(stone_block(Block::Ballast));
        assert!(!stone_block(Block::Hull));
    }

    #[test]
    fn a_redesign_keeps_the_unchanged_layers_built() {
        let (_, mut s) = site();
        let layers = s.layers();
        s.strike(layers[0]).unwrap();
        s.strike(layers[1]).unwrap();
        let mut design = s.design();
        // Change the second layer: it is a ghost again, its blocks back.
        let cell = *design.cells.keys().find(|c| c.layer == layers[1]).unwrap();
        design.cells.remove(&cell);
        let n1 = layer_of(&s.design(), layers[1]).cells.len() as u32;
        let back = s.redesign(&design, s.pose());
        assert_eq!(s.built, 1);
        assert_eq!(back.values().sum::<u32>(), n1);
        assert_eq!(s.current(), Some(layers[1]));
    }
}
