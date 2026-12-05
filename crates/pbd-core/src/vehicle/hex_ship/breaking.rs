//! Changing a laid ship's cells (`vehicle-yards` design 14; the owner,
//! 2026-12-03: "yes you can modify blocks on the ship ANYTIME it is in
//! DOCK", "A ship can be broken, but it takes much longer to do than a
//! regular wooden block", and "blocks on ships should be aboutg 10x
//! stronger , which means an axe would take 10x more effort to break it
//! than wood planks").
//!
//! In a shipyard's dock a ship's cells are placed and broken as blocks
//! are: a block's good from the pack into an empty cell beside the ship,
//! kept valid by the builder's checks, and a cell broken in a wooden
//! block's time. Out of the dock nothing is placed, and a cell breaks in
//! [`BreakingSpec::time_factor`] times a wooden block's time with the same
//! tool. Every change is noted in the record with its author. What is left
//! floats by the builder's own solve (`hydro::solve`), so a hole under the
//! waterline floods its compartment.

use super::checks::{Check, check};
use super::float::reference;
use super::hydro::solve;
use super::{Block, CELL_R, CELL_W, ShipCell, ShipConfig, ShipDesign};
use crate::dig::{Class, DigSettings, Digger, Refusal};
use crate::goods::Good;
use crate::records::Author;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// How a ship's block breaks out of the dock, in `ships.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BreakingSpec {
    /// A ship block's break time out of the dock over a wooden block's
    /// with the same tool: a factor, no unit.
    pub time_factor: f64,
}

impl Default for BreakingSpec {
    fn default() -> Self {
        Self { time_factor: 10.0 }
    }
}

impl BreakingSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.time_factor.is_finite() && (1.0..=100.0).contains(&self.time_factor)) {
            return Err(format!(
                "ships.ron: breaking.time_factor must be in [1, 100], got {}",
                self.time_factor
            ));
        }
        Ok(())
    }
}

/// What a change did to a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Placed,
    Broken,
}

/// A change to a laid ship's cell: where, which block, what was done and
/// who did it (the author's journal token, `records::Author::token`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipEdit {
    pub cell: ShipCell,
    pub block: Block,
    pub change: Change,
    pub by: String,
}

/// How long a ship's block takes to break for `digger`, s, or why it does
/// not: a wooden block's time in the dock, and the factor times it out of
/// the dock. Every block breaks alike, timber or iron.
pub fn secs(
    config: &ShipConfig,
    dig: &DigSettings,
    digger: Digger,
    in_dock: bool,
) -> Result<f32, Refusal> {
    let factor = if in_dock {
        1.0
    } else {
        config.breaking.time_factor as f32
    };
    dig.secs_of_class(Class::Wood, 0, digger)
        .map(|s| s * factor)
}

/// Why a block is not placed on a ship.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceRefused {
    /// Only in a shipyard's dock.
    NotInDock,
    /// The cell already holds a block.
    Taken,
    /// Not beside any of the ship's cells.
    Loose,
    /// It would fail a check the ship passed: the first such.
    Fails(Check),
    /// It would take the ship past the yard's basin.
    TooBig,
}

impl PlaceRefused {
    pub fn text(&self) -> crate::locale::Localized {
        use crate::locale::tr;
        match self {
            PlaceRefused::NotInDock => tr("ship.fixed"),
            PlaceRefused::Taken => tr("ship.taken"),
            PlaceRefused::Loose => tr("ship.loose"),
            PlaceRefused::Fails(c) => super::lay::check_text(c),
            PlaceRefused::TooBig => tr("ship.lay.too-big"),
        }
    }
}

/// Whether `block` may go into `cell` of a laid `design`: in the dock, an
/// empty cell beside one of its cells, and no check failing afterwards that
/// passed before (a damaged ship can still be mended a block at a time).
pub fn may_place(
    config: &ShipConfig,
    design: &ShipDesign,
    cell: ShipCell,
    block: Block,
    in_dock: bool,
) -> Result<(), PlaceRefused> {
    if !in_dock {
        return Err(PlaceRefused::NotInDock);
    }
    if design.at(cell).is_some() {
        return Err(PlaceRefused::Taken);
    }
    let beside = cell
        .around()
        .into_iter()
        .chain([cell.up(1), cell.up(-1)])
        .any(|n| design.at(n).is_some());
    if !beside {
        return Err(PlaceRefused::Loose);
    }
    let checked = |d: &ShipDesign| check(config, d, &solve(config, d));
    let before = checked(design);
    let mut after = design.clone();
    after.cells.insert(cell, block);
    let after = checked(&after);
    let was: Vec<&Check> = before.failing().collect();
    if let Some(c) = after.failing().find(|c| !was.contains(c)) {
        return Err(PlaceRefused::Fails(c.clone()));
    }
    // A ship fits its yard's basin (the owner: "that would require a bigger
    // yard").
    let big = |r: &super::checks::Checks| r.results.iter().any(|(_, c)| *c == Check::TooBigForDock);
    if big(&after) && !big(&before) {
        return Err(PlaceRefused::TooBig);
    }
    Ok(())
}

/// Place `block` into `cell` for `author`, once [`may_place`] said yes.
pub fn place_cell(
    design: &mut ShipDesign,
    cell: ShipCell,
    block: Block,
    author: &Author,
) -> ShipEdit {
    design.cells.insert(cell, block);
    ShipEdit {
        cell,
        block,
        change: Change::Placed,
        by: author.token(),
    }
}

/// The cell holding a point of the ship's reference frame (x starboard, y
/// up from layer 0's foot, z aft), cell or not.
pub fn cell_at(p: DVec3) -> ShipCell {
    // `reference(along, across, up)` is (across, up, -along).
    let (along, across) = (-p.z, p.x);
    let r = across / (1.5 * CELL_R);
    let q = along / CELL_W - r / 2.0;
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    ShipCell::new(rq as i32, rr as i32, p.y.floor() as i32)
}

/// The march's step along a ray, m: far less than a layer or a cell.
pub const STEP_M: f64 = 0.1;

/// What a ray meets on a ship: the first of its cells, how far along, and
/// the empty cell just before it (where a block would go), if the ray
/// crossed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipAim {
    pub cell: ShipCell,
    pub distance: f64,
    pub place: Option<ShipCell>,
}

/// The first of a design's cells a ray meets within `reach` m: the ray in
/// the ship's reference frame.
pub fn aim(design: &ShipDesign, from: DVec3, dir: DVec3, reach: f64) -> Option<ShipAim> {
    let dir = dir.try_normalize()?;
    let steps = (reach / STEP_M).ceil() as usize;
    let mut before = None;
    for i in 0..=steps {
        let d = (i as f64 * STEP_M).min(reach);
        let cell = cell_at(from + dir * d);
        if design.cells.contains_key(&cell) {
            return Some(ShipAim {
                cell,
                distance: d,
                place: before,
            });
        }
        before = Some(cell);
    }
    None
}

/// A cell's middle in the reference frame.
pub fn middle(c: ShipCell) -> DVec3 {
    reference(c.x(), c.z(), c.layer as f64 + 0.5)
}

/// What breaking a cell did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub edit: ShipEdit,
    /// What goes to the pack: the block's own good, one.
    pub good: Good,
    /// It was the ship's last cell: the ship is gone.
    pub gone: bool,
}

/// Break `cell` out of `design` for `author`. `None` when the ship has no
/// such cell.
pub fn break_cell(design: &mut ShipDesign, cell: ShipCell, author: &Author) -> Option<Broken> {
    let block = design.cells.remove(&cell)?;
    Some(Broken {
        edit: ShipEdit {
            cell,
            block,
            change: Change::Broken,
            by: author.token(),
        },
        good: block.good(),
        gone: design.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{Tier, Tool};
    use crate::vehicle::hex_ship::afloat::Afloat;
    use crate::vehicle::hex_ship::hydro::compartments;
    use crate::vehicle::hex_ship::record::{ShipPose, ShipRecord, read};

    fn config() -> ShipConfig {
        ShipConfig::shipped().expect("ships.ron is valid")
    }

    fn pose_at() -> ShipPose {
        ShipPose {
            position: DVec3::new(0.0, 0.0, 6.4e6),
            orientation: glam::DQuat::IDENTITY,
            velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        }
    }

    /// The owner: in the dock a ship's block takes a wooden block's (wood
    /// planks') effort; out of it, an axe takes ten times as long.
    #[test]
    fn a_ship_block_is_wood_in_the_dock_and_ten_times_wood_out_of_it() {
        let c = config();
        let dig = DigSettings::default();
        assert_eq!(c.breaking.time_factor, 10.0);
        for tool in [Tool::Axe, Tool::Pickaxe, Tool::Shovel] {
            for tier in Tier::ALL {
                let digger = Digger::Tool(tool, tier);
                let wood = dig.secs_of_class(Class::Wood, 0, digger).unwrap();
                let chest = dig
                    .secs_by(crate::terrain::Material::Chest, digger)
                    .unwrap();
                assert_eq!(wood, chest, "the wood row is a wooden block's");
                let docked = secs(&c, &dig, digger, true).unwrap();
                let out = secs(&c, &dig, digger, false).unwrap();
                assert!(
                    (docked - wood).abs() < 1e-5,
                    "{tool:?} {tier:?} in the dock"
                );
                assert!(
                    (out - wood * 10.0).abs() < 1e-4,
                    "{tool:?} {tier:?} out of it"
                );
            }
        }
        // A stone axe: 0.6 s on wood, 6 s on a ship at sea.
        let axe = secs(&c, &dig, Digger::Tool(Tool::Axe, Tier::Stone), false).unwrap();
        assert!((axe - 6.0).abs() < 1e-4);
        for in_dock in [true, false] {
            assert_eq!(
                secs(&c, &dig, Digger::Hands, in_dock),
                Err(Refusal::NotByHand)
            );
            assert_eq!(
                secs(&c, &dig, Digger::Tool(Tool::Rod, Tier::Stone), in_dock),
                Err(Refusal::NotADiggingTool)
            );
        }
    }

    #[test]
    fn a_factor_out_of_range_is_refused() {
        for bad in [0.5, f64::NAN, 1000.0] {
            assert!(BreakingSpec { time_factor: bad }.validate().is_err());
        }
    }

    #[test]
    fn every_cells_middle_is_in_that_cell() {
        let design = config().preset("threemaster").unwrap();
        for &c in design.cells.keys() {
            assert_eq!(cell_at(middle(c)), c);
            for i in 0..6 {
                let a = std::f64::consts::FRAC_PI_6 + i as f64 * std::f64::consts::FRAC_PI_3;
                let p = middle(c) + reference(a.cos(), a.sin(), 0.0) * (CELL_R * 0.9);
                assert_eq!(cell_at(p), c);
            }
        }
    }

    #[test]
    fn the_ray_meets_the_nearest_cell_and_names_the_empty_one_before_it() {
        let design = config().preset("sloop").unwrap();
        let lowest = design.layers().unwrap().0;
        let target = *design
            .cells
            .keys()
            .filter(|c| c.layer == lowest + 1)
            .max_by(|a, b| a.z().total_cmp(&b.z()))
            .unwrap();
        let from = middle(target) + DVec3::X * 4.5;
        let hit = aim(&design, from, -DVec3::X, 5.0).expect("it meets the hull");
        assert_eq!(hit.cell.layer, target.layer);
        assert!(
            hit.cell.z() >= target.z() - 1e-9,
            "the outermost cell first"
        );
        assert!(hit.distance < 4.5);
        let place = hit.place.expect("an empty cell before it");
        assert!(design.at(place).is_none());
        assert!(aim(&design, from, DVec3::X, 5.0).is_none());
    }

    #[test]
    fn a_block_is_placed_only_in_the_dock_beside_the_ship_and_kept_valid() {
        let c = config();
        let design = c.preset("sloop").unwrap();
        let top = design.layers().unwrap().1;
        let on = *design.cells.keys().find(|k| k.layer == top).unwrap();
        let above = on.up(1);
        // A rail on top, in the dock: yes; out of it: refused.
        assert_eq!(may_place(&c, &design, above, Block::Rail, true), Ok(()));
        assert_eq!(
            may_place(&c, &design, above, Block::Rail, false),
            Err(PlaceRefused::NotInDock)
        );
        assert_eq!(
            may_place(&c, &design, on, Block::Rail, true),
            Err(PlaceRefused::Taken)
        );
        assert_eq!(
            may_place(&c, &design, above.up(5), Block::Rail, true),
            Err(PlaceRefused::Loose)
        );
        // Ballast piled high on the deck: it fails a check the sloop passed.
        let mut heavy = design.clone();
        let mut refused = None;
        for k in design.cells.keys().filter(|k| k.layer == top) {
            for n in 1..6 {
                let cell = k.up(n);
                match may_place(&c, &heavy, cell, Block::Ballast, true) {
                    Ok(()) => {
                        place_cell(&mut heavy, cell, Block::Ballast, &Author::Player(0));
                    }
                    Err(PlaceRefused::Fails(check)) => {
                        refused = Some(check);
                        break;
                    }
                    Err(_) => {}
                }
            }
            if refused.is_some() {
                break;
            }
        }
        assert!(
            refused.is_some(),
            "a top-heavy pile is refused with its check"
        );
        // Hull cells on past the bow: too big for the yard's basin.
        let bow = *design.cells.keys().max_by_key(|k| (k.q, k.layer)).unwrap();
        let mut long = design.clone();
        let mut at = bow;
        let mut said = None;
        for _ in 0..12 {
            at = at.forward();
            match may_place(&c, &long, at, Block::Hull, true) {
                Ok(()) => {
                    long.cells.insert(at, Block::Hull);
                }
                Err(why) => {
                    said = Some(why);
                    break;
                }
            }
        }
        assert_eq!(
            said,
            Some(PlaceRefused::TooBig),
            "the basin is ten cells long"
        );
        let edit = place_cell(&mut design.clone(), above, Block::Rail, &Author::Player(0));
        assert_eq!(edit.change, Change::Placed);
        assert_eq!(edit.by, "@p");
    }

    #[test]
    fn a_hole_under_the_waterline_floods_its_compartment() {
        let c = config();
        let mut found = false;
        for preset in &c.presets {
            let design = c.preset(&preset.id).unwrap();
            let before = solve(&c, &design);
            if before.sinks {
                continue;
            }
            let (_, of) = compartments(&c, &design);
            let hole = design.cells.iter().find(|(cell, b)| {
                c.kind(**b).solid()
                    && (cell.layer as f64) < before.waterline - 0.5
                    && cell.around().iter().any(|n| of.contains_key(n))
                    && cell.around().iter().any(|n| design.at(*n).is_none())
            });
            let Some((&hole, _)) = hole else {
                continue;
            };
            let mut broken = design.clone();
            let out = break_cell(&mut broken, hole, &Author::Player(0)).unwrap();
            assert!(!out.gone);
            let after = solve(&c, &broken);
            assert!(
                after.sinks || after.flooded > before.flooded,
                "{}: {:?} broken, flooded {} then {}",
                preset.id,
                hole,
                before.flooded,
                after.flooded
            );
            assert!(after.sinks || after.waterline > before.waterline);
            let a = Afloat::new(&c, &broken, pose_at());
            assert!((a.pose().position - pose_at().position).length() < 1e-6);
            found = true;
        }
        assert!(found, "some preset has a hull cell beside a compartment");
    }

    #[test]
    fn breaking_gives_the_blocks_good_and_the_last_cell_leaves_no_ship() {
        let mut design = ShipDesign::default();
        let (a, b) = (ShipCell::new(0, 0, 0), ShipCell::new(1, 0, 0));
        design.cells.insert(a, Block::Hull);
        design.cells.insert(b, Block::Keel);
        let one = break_cell(&mut design, a, &Author::Player(0)).unwrap();
        assert_eq!(one.good, Block::Hull.good());
        assert_eq!(one.edit.by, "@p");
        assert_eq!(one.edit.change, Change::Broken);
        assert!(!one.gone);
        assert!(break_cell(&mut design, a, &Author::Player(0)).is_none());
        let two = break_cell(&mut design, b, &Author::Player(2)).unwrap();
        assert_eq!(two.edit.by, "@p2");
        assert!(two.gone && design.is_empty());
    }

    #[test]
    fn a_record_keeps_its_edits_and_an_older_one_reads_with_none() {
        let c = config();
        let design = c.preset("launch").unwrap();
        let mut r = ShipRecord::new(1, &c, &design, "planet:0", pose_at());
        let text = ron::to_string(&r).unwrap();
        assert!(!text.contains("edits"), "none written when none");
        r.edits.push(ShipEdit {
            cell: ShipCell::new(0, 0, 0),
            block: Block::Keel,
            change: Change::Broken,
            by: "@p".into(),
        });
        let file = super::super::record::ShipFile {
            version: super::super::record::SHIP_RECORD_VERSION,
            next_id: 2,
            ships: vec![r.clone()],
            sites: Vec::new(),
        };
        let back = read(&ron::to_string(&file).unwrap()).unwrap();
        assert_eq!(back.ships[0].edits, r.edits);
    }
}
