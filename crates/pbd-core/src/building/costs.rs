//! What a piece costs to build (`building-planner` design 8):
//! `assets/config/building_costs.ron`, goods per piece class and kit
//! family, the roof per cell it covers, all scaled by `cost_scale`. A kit
//! whose material the game does not make is locked, with its own reason.
//!
//! Goods are named as `recipes.ron` names items (`planks`,
//! `block:street lantern`), read by `station::item_named`.

use super::hammer::SiteTool;
use super::{Opening, Piece, Shape};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A list of `(item, count)`.
pub type Goods = Vec<(String, u32)>;

/// One piece's row: the tool it is struck with, by its material (`hammers`
/// design 0: the mallet for stone, a hammer for wood), and its goods.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Row(pub SiteTool, pub Goods);

/// One family's costs.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyCosts {
    pub wall: Row,
    /// A wall with a doorway, and the door hung in it.
    pub door: Row,
    pub window: Row,
    pub floor: Row,
    pub stair: Row,
    pub post: Row,
    pub lantern: Row,
    /// A roof, per cell it covers.
    pub roof: Row,
}

/// What a town wall's and a well's pieces cost (design 17, 18).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WallCosts {
    /// A stone run's course.
    pub rampart: Row,
    /// A palisade's earth bank.
    pub bank: Row,
    /// A palisade's course of logs.
    pub palisade: Row,
    pub tower: Row,
    /// A well's shaft, dug and paid for with nothing: its row names the
    /// tool only.
    pub well_shaft: Row,
    pub well_lining: Row,
    pub well_parapet: Row,
    /// The posts, windlass and bucket.
    pub windlass: Row,
    pub well_roof: Row,
}

/// What an aqueduct's pieces cost (`early-automation` design 16.2): a
/// wooden run a cell and its trestle; a stone run a cell, its pier and an
/// arch.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AqueductCosts {
    pub wood_run: Row,
    pub trestle: Row,
    pub stone_run: Row,
    pub pier: Row,
    pub arch: Row,
}

impl Default for AqueductCosts {
    fn default() -> Self {
        let goods = |list: &[(&str, u32)]| -> Goods {
            list.iter().map(|&(g, n)| (g.to_string(), n)).collect()
        };
        Self {
            wood_run: Row(SiteTool::Hammer, goods(&[("planks", 3)])),
            trestle: Row(SiteTool::Hammer, goods(&[("planks", 4), ("log", 2)])),
            stone_run: Row(SiteTool::Mallet, goods(&[("stone", 6), ("gravel", 1)])),
            pier: Row(SiteTool::Mallet, goods(&[("stone", 10), ("gravel", 2)])),
            arch: Row(SiteTool::Mallet, goods(&[("stone", 8)])),
        }
    }
}

impl AqueductCosts {
    /// The row an aqueduct piece pays from.
    pub fn row(&self, wood: bool, part: crate::automation::aqueduct::Part) -> &Row {
        use crate::automation::aqueduct::Part;
        match (wood, part) {
            (true, Part::Pier) => &self.trestle,
            (true, _) => &self.wood_run,
            (false, Part::Run) => &self.stone_run,
            (false, Part::Pier) => &self.pier,
            (false, Part::Arch) => &self.arch,
        }
    }
}

/// What a shipyard's pieces cost (`vehicle-yards` design 10): its dug
/// cells nothing (the pick and the cell's own goods), each structure piece
/// and bay of staging its row.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct YardCosts {
    /// A cell dug from the basin, the coping or the seaward bank: names
    /// the tool only, and costs nothing.
    pub dig: Row,
    /// A cell of the dock's floor.
    pub dock_floor: Row,
    /// A dock wall on one edge, floor to coping.
    pub dock_wall: Row,
    pub caisson_gate: Row,
    pub keel_block: Row,
    /// A cell's length of rail.
    pub crane_rail: Row,
    pub pump_house: Row,
    pub yard_office: Row,
    /// A bay of staging, floor to coping.
    pub scaffold_bay: Row,
    /// The gantry crane on its rails (design 11); a table written before
    /// it reads the code's row.
    #[serde(default = "gantry_row")]
    pub gantry_crane: Row,
    /// A flag on a hangar's floor or apron. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_floor_row")]
    pub hangar_floor: Row,
    /// A bay of hangar wall: stone base, boards, a timber post. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_wall_row")]
    pub hangar_wall: Row,
    /// The timber header over the doors. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_header_row")]
    pub hangar_header: Row,
    /// An iron rib of the barrel roof. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "roof_rib_row")]
    pub roof_rib: Row,
    /// The roof's sheeting between two ribs, one side. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "roof_sheet_row")]
    pub roof_sheet: Row,
    /// A boarded gable. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "gable_row")]
    pub gable: Row,
    /// A sliding door leaf. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_door_row")]
    pub hangar_door: Row,
    /// The workbench. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_bench_row")]
    pub hangar_bench: Row,
    /// The airship hangar's mooring mast. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "mooring_mast_row")]
    pub mooring_mast: Row,
    /// A lamp. (design 13); a table written before hangars reads the
    /// code's row.
    #[serde(default = "hangar_lamp_row")]
    pub hangar_lamp: Row,
}

/// The gantry crane's row when a table has none: first guesses
/// (recommendation taken, ask only with screenshots).
fn gantry_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("log", 10), ("planks", 12), ("iron-ingot", 8), ("rope", 2)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_floor_row() -> Row {
    Row(
        SiteTool::Mallet,
        [("stone", 3)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_wall_row() -> Row {
    Row(
        SiteTool::Mallet,
        [("stone", 4), ("planks", 6), ("log", 1)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_header_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("log", 4), ("iron-fittings", 4)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn roof_rib_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("steel-plate", 2), ("iron-fittings", 2)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn roof_sheet_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("steel-plate", 2)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn gable_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("planks", 10)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_door_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("planks", 6), ("iron-fittings", 2), ("rope", 1)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_bench_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("planks", 6), ("iron-fittings", 2)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn mooring_mast_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("steel-bar", 8), ("steel-plate", 2), ("stone", 6)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

fn hangar_lamp_row() -> Row {
    Row(
        SiteTool::Hammer,
        [("glass", 1), ("iron-fittings", 1)]
            .iter()
            .map(|&(g, n)| (g.to_string(), n))
            .collect(),
    )
}

impl Default for YardCosts {
    fn default() -> Self {
        let goods = |list: &[(&str, u32)]| -> Goods {
            list.iter().map(|&(g, n)| (g.to_string(), n)).collect()
        };
        Self {
            dig: Row(SiteTool::Mallet, Vec::new()),
            dock_floor: Row(SiteTool::Mallet, goods(&[("stone", 4), ("gravel", 2)])),
            dock_wall: Row(SiteTool::Mallet, goods(&[("stone", 12), ("cement", 2)])),
            caisson_gate: Row(
                SiteTool::Hammer,
                goods(&[("log", 12), ("planks", 24), ("iron-ingot", 6), ("rope", 2)]),
            ),
            keel_block: Row(SiteTool::Hammer, goods(&[("log", 2), ("planks", 2)])),
            crane_rail: Row(SiteTool::Hammer, goods(&[("iron-ingot", 2), ("planks", 1)])),
            pump_house: Row(
                SiteTool::Mallet,
                goods(&[
                    ("stone", 16),
                    ("planks", 6),
                    ("iron-ingot", 2),
                    ("cement", 2),
                ]),
            ),
            yard_office: Row(
                SiteTool::Hammer,
                goods(&[("planks", 16), ("log", 6), ("stone", 6)]),
            ),
            scaffold_bay: Row(SiteTool::Hammer, goods(&[("planks", 6), ("rope", 1)])),
            gantry_crane: gantry_row(),
            hangar_floor: hangar_floor_row(),
            hangar_wall: hangar_wall_row(),
            hangar_header: hangar_header_row(),
            roof_rib: roof_rib_row(),
            roof_sheet: roof_sheet_row(),
            gable: gable_row(),
            hangar_door: hangar_door_row(),
            hangar_bench: hangar_bench_row(),
            mooring_mast: mooring_mast_row(),
            hangar_lamp: hangar_lamp_row(),
        }
    }
}

impl YardCosts {
    /// The row a shipyard piece pays from.
    pub fn row(&self, part: super::shipyard::Part) -> &Row {
        use super::shipyard::Part;
        match part {
            Part::Dig | Part::SeaCut => &self.dig,
            Part::DockFloor => &self.dock_floor,
            Part::DockWall => &self.dock_wall,
            Part::Gate => &self.caisson_gate,
            Part::KeelBlock => &self.keel_block,
            Part::CraneRail => &self.crane_rail,
            Part::PumpHouse => &self.pump_house,
            Part::Office => &self.yard_office,
            Part::Scaffold => &self.scaffold_bay,
            Part::Gantry => &self.gantry_crane,
            Part::HangarFloor => &self.hangar_floor,
            Part::HangarWall => &self.hangar_wall,
            Part::HangarHeader => &self.hangar_header,
            Part::RoofRib => &self.roof_rib,
            Part::RoofSheet => &self.roof_sheet,
            Part::Gable => &self.gable,
            Part::HangarDoor => &self.hangar_door,
            Part::HangarBench => &self.hangar_bench,
            Part::MooringMast => &self.mooring_mast,
            Part::HangarLamp => &self.hangar_lamp,
        }
    }
}

/// `assets/config/building_costs.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CostTable {
    /// Each kit's family: the column of the table it pays from.
    pub families: BTreeMap<String, String>,
    /// Kits a planned world cannot build yet, and the reason's id
    /// (`planner.locked.<id>`).
    pub locked: BTreeMap<String, String>,
    /// Each family's costs.
    pub costs: BTreeMap<String, FamilyCosts>,
    /// Town walls and wells.
    pub walls: WallCosts,
    /// Aqueducts (`early-automation`); a table written before them reads
    /// the code's rows.
    #[serde(default)]
    pub aqueducts: AqueductCosts,
    /// The shipyard (`vehicle-yards` design 10); a table written before it
    /// reads the code's rows.
    #[serde(default)]
    pub yards: YardCosts,
}

/// Why a kit cannot be built: the locale key of its reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked(pub String);

impl CostTable {
    /// The table the game ships.
    pub fn shipped() -> Self {
        ron::from_str(include_str!("../../../../assets/config/building_costs.ron"))
            .expect("building_costs.ron parses")
    }

    /// The table before cement (`townsfolk` design 41b), which the sites set
    /// out under it keep (`SiteBody::bill` 0).
    pub fn before_cement() -> Self {
        ron::from_str(include_str!(
            "../../../../assets/config/building_costs_v0.ron"
        ))
        .expect("building_costs_v0.ron parses")
    }

    /// Every family named has its costs, and every good is one the game
    /// knows.
    pub fn validate(&self) -> Result<(), String> {
        for (kit, family) in &self.families {
            if !self.costs.contains_key(family) {
                return Err(format!("kit {kit}: no costs for family {family}"));
            }
            if self.locked.contains_key(kit) {
                return Err(format!("kit {kit} is both costed and locked"));
            }
        }
        let w = &self.walls;
        if !w.well_shaft.1.is_empty() {
            return Err("walls: a well's shaft is dug, and costs nothing".into());
        }
        for Row(_, list) in [
            &w.rampart,
            &w.bank,
            &w.palisade,
            &w.tower,
            &w.well_lining,
            &w.well_parapet,
            &w.windlass,
            &w.well_roof,
        ] {
            for (item, n) in list {
                if crate::station::item_named(item).is_none() {
                    return Err(format!("walls: no such good {item}"));
                }
                if *n == 0 {
                    return Err(format!("walls: {item} costs nothing"));
                }
            }
        }
        let a = &self.aqueducts;
        for Row(_, list) in [&a.wood_run, &a.trestle, &a.stone_run, &a.pier, &a.arch] {
            for (item, n) in list {
                if crate::station::item_named(item).is_none() {
                    return Err(format!("aqueducts: no such good {item}"));
                }
                if *n == 0 {
                    return Err(format!("aqueducts: {item} costs nothing"));
                }
            }
        }
        let y = &self.yards;
        if !y.dig.1.is_empty() {
            return Err("yards: a dug cell costs nothing".into());
        }
        for Row(_, list) in [
            &y.dock_floor,
            &y.dock_wall,
            &y.caisson_gate,
            &y.keel_block,
            &y.crane_rail,
            &y.pump_house,
            &y.yard_office,
            &y.scaffold_bay,
            &y.gantry_crane,
            &y.hangar_floor,
            &y.hangar_wall,
            &y.hangar_header,
            &y.roof_rib,
            &y.roof_sheet,
            &y.gable,
            &y.hangar_door,
            &y.hangar_bench,
            &y.mooring_mast,
            &y.hangar_lamp,
        ] {
            if list.is_empty() {
                return Err("yards: every built piece costs something".into());
            }
            for (item, n) in list {
                if crate::station::item_named(item).is_none() {
                    return Err(format!("yards: no such good {item}"));
                }
                if *n == 0 {
                    return Err(format!("yards: {item} costs nothing"));
                }
            }
        }
        for (family, row) in &self.costs {
            for Row(_, list) in [
                &row.wall,
                &row.door,
                &row.window,
                &row.floor,
                &row.stair,
                &row.post,
                &row.lantern,
                &row.roof,
            ] {
                for (item, n) in list {
                    if crate::station::item_named(item).is_none() {
                        return Err(format!("{family}: no such good {item}"));
                    }
                    if *n == 0 {
                        return Err(format!("{family}: {item} costs nothing"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether a kit can be built, or the reason it cannot.
    pub fn kit(&self, kit: &str) -> Result<&FamilyCosts, Locked> {
        if let Some(why) = self.locked.get(kit) {
            return Err(Locked(format!("planner.locked.{why}")));
        }
        self.families
            .get(kit)
            .and_then(|f| self.costs.get(f))
            .ok_or_else(|| Locked("planner.locked.unknown".into()))
    }

    /// What `piece` costs at `scale`: each count times the cells it covers
    /// times the scale, rounded up, never below 1 where the table has one.
    pub fn cost_of(&self, piece: &Piece, scale: f32) -> Result<Goods, Locked> {
        use super::well::Part;
        let w = &self.walls;
        let walls = match &piece.shape {
            Shape::Yard { part, .. } => Some(self.yards.row(*part)),
            Shape::Aqueduct { part, .. } => Some(
                self.aqueducts
                    .row(piece.kit == crate::automation::aqueduct::WOOD_KIT, *part),
            ),
            Shape::Rampart { .. } => Some(match piece.kit.as_str() {
                super::wall::BANK_KIT => &w.bank,
                super::wall::PALISADE_KIT => &w.palisade,
                _ => &w.rampart,
            }),
            Shape::Tower { .. } => Some(&w.tower),
            Shape::Well { part, .. } => match part {
                // Dug, not paid for.
                Part::Shaft => return Ok(Vec::new()),
                Part::Lining => Some(&w.well_lining),
                Part::Parapet => Some(&w.well_parapet),
                Part::Windlass => Some(&w.windlass),
                Part::Roof => Some(&w.well_roof),
            },
            _ => None,
        };
        if let Some(Row(_, list)) = walls {
            return Ok(list
                .iter()
                .map(|(item, count)| (item.clone(), scaled(*count, scale)))
                .collect());
        }
        let row = self.kit(&piece.kit)?;
        let (Row(_, list), n) = match &piece.shape {
            Shape::Wall { opening, .. } => (
                match opening {
                    Opening::None => &row.wall,
                    Opening::Door => &row.door,
                    Opening::Window => &row.window,
                },
                1,
            ),
            Shape::Floor { .. } => (&row.floor, 1),
            Shape::Stair { .. } => (&row.stair, 1),
            // A beam is a post's timber laid across.
            Shape::Post { .. } | Shape::Beam { .. } => (&row.post, 1),
            Shape::Lantern { .. } => (&row.lantern, 1),
            Shape::Roof { cells, .. } => (&row.roof, cells.len().max(1) as u32),
            // Paid with its wall's door row; furniture by placing the piece.
            Shape::Door { .. } | Shape::Furniture { .. } => return Ok(Vec::new()),
            // Priced from the walls' row above.
            Shape::Rampart { .. }
            | Shape::Tower { .. }
            | Shape::Well { .. }
            | Shape::Aqueduct { .. }
            | Shape::Yard { .. } => {
                return Ok(Vec::new());
            }
        };
        Ok(list
            .iter()
            .map(|(item, count)| (item.clone(), scaled(*count * n, scale)))
            .collect())
    }

    /// The tool `piece` is struck with (`hammers` design 0), from its row;
    /// `None` for furniture, set in its slot by hand. A door hung in its
    /// doorway is wood, struck with a hammer.
    pub fn tool_of(&self, piece: &Piece) -> Result<Option<SiteTool>, Locked> {
        use super::well::Part;
        let w = &self.walls;
        let row = match &piece.shape {
            Shape::Furniture { .. } => return Ok(None),
            Shape::Door { .. } => return Ok(Some(SiteTool::Hammer)),
            // The mallet for stone, a hammer for wood (`hammers` design 0).
            Shape::Aqueduct { part, .. } => self
                .aqueducts
                .row(piece.kit == crate::automation::aqueduct::WOOD_KIT, *part),
            Shape::Yard { part, .. } => self.yards.row(*part),
            Shape::Rampart { .. } => match piece.kit.as_str() {
                super::wall::BANK_KIT => &w.bank,
                super::wall::PALISADE_KIT => &w.palisade,
                _ => &w.rampart,
            },
            Shape::Tower { .. } => &w.tower,
            Shape::Well { part, .. } => match part {
                Part::Shaft => &w.well_shaft,
                Part::Lining => &w.well_lining,
                Part::Parapet => &w.well_parapet,
                Part::Windlass => &w.windlass,
                Part::Roof => &w.well_roof,
            },
            other => {
                let row = self.kit(&piece.kit)?;
                match other {
                    Shape::Wall { opening, .. } => match opening {
                        Opening::None => &row.wall,
                        Opening::Door => &row.door,
                        Opening::Window => &row.window,
                    },
                    Shape::Floor { .. } => &row.floor,
                    Shape::Stair { .. } => &row.stair,
                    Shape::Post { .. } | Shape::Beam { .. } => &row.post,
                    Shape::Lantern { .. } => &row.lantern,
                    _ => &row.roof,
                }
            }
        };
        Ok(Some(row.0))
    }

    /// The bill of materials of `pieces`, every good summed, in name order.
    pub fn bill<'a>(
        &self,
        pieces: impl IntoIterator<Item = &'a Piece>,
        scale: f32,
    ) -> Result<BTreeMap<String, u32>, Locked> {
        let mut out = BTreeMap::new();
        for piece in pieces {
            for (item, n) in self.cost_of(piece, scale)? {
                *out.entry(item).or_insert(0) += n;
            }
        }
        Ok(out)
    }
}

/// `count` at `scale`, rounded up and never below one.
pub fn scaled(count: u32, scale: f32) -> u32 {
    ((count as f32 * scale).ceil() as u32).max(1)
}

/// `share` of each good, rounded down, the goods left at nothing dropped.
pub fn refund(goods: &Goods, share: f32) -> Goods {
    goods
        .iter()
        .map(|(g, n)| (g.clone(), (*n as f32 * share).floor() as u32))
        .filter(|(_, n)| *n > 0)
        .collect()
}
