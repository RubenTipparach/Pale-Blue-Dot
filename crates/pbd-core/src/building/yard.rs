//! Yards (`vehicle-yards` design 8; the owner, 2026-12-02: "the exact
//! blueprint must be used for these structures"): the shipyard, the hangar
//! and the airship hangar, each one fixed blueprint set out as a site and
//! built piece by piece like a house, but never changed mid-build, and doing
//! its work only once every piece of it is built.

use super::shipyard::Part;
use super::site::{Progress, Refusal, SiteBody};
use super::{Piece, Shape};
use crate::locale::{Localized, tr};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which yard a site is. Saved in the site's record, so a variant is never
/// renamed once shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum YardKind {
    /// The drydock where ships are built (design 3, 7).
    Shipyard,
    /// Where aircraft are built (design 4).
    Hangar,
    /// A taller, longer bay where airships are built (design 7).
    AirshipHangar,
}

impl YardKind {
    pub const ALL: [YardKind; 3] = [
        YardKind::Shipyard,
        YardKind::Hangar,
        YardKind::AirshipHangar,
    ];

    pub fn name(self) -> Localized {
        tr(match self {
            YardKind::Shipyard => "yard.shipyard",
            YardKind::Hangar => "yard.hangar",
            YardKind::AirshipHangar => "yard.airship_hangar",
        })
    }

    /// Whether its site must stand beside the ocean (design 7).
    pub fn needs_ocean(self) -> bool {
        self == YardKind::Shipyard
    }
}

/// Whether a site may be changed mid-build: never a yard's.
pub fn may_change(site: &SiteBody) -> Result<(), Refusal> {
    if site.yard.is_some() {
        Err(Refusal::Fixed)
    } else {
        Ok(())
    }
}

/// How far a staged yard has come (design 10), read from its pieces: never
/// stored beside them, so it cannot disagree with them. Ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// Stage 1: a dig piece remains.
    Clear,
    /// Stage 2: a piece of the yard's structure is missing.
    Structure,
    /// Stage 3: a bay of the staging is missing.
    Scaffold,
    // A hangar's five (design 13), in the Yards tab's order.
    /// Its floor and apron.
    Floor,
    /// Its walls and the doors' header.
    Walls,
    /// Its barrel roof and gables.
    Roof,
    /// Its doors, bench and mooring mast.
    Fittings,
    /// Its lamps.
    Lamps,
    /// Every stage done.
    Done,
}

impl Stage {
    pub const BUILT: [Stage; 3] = [Stage::Clear, Stage::Structure, Stage::Scaffold];

    /// The panel's line for the stage, with `{built}` and `{total}`.
    pub fn key(self) -> &'static str {
        match self {
            Stage::Clear => "shipyard.stage.clear",
            Stage::Structure => "shipyard.stage.structure",
            Stage::Scaffold => "shipyard.stage.scaffold",
            Stage::Floor => "hangar.stage.floor",
            Stage::Walls => "hangar.stage.walls",
            Stage::Roof => "hangar.stage.roof",
            Stage::Fittings => "hangar.stage.fittings",
            Stage::Lamps => "hangar.stage.lamps",
            Stage::Done => "shipyard.stage.done",
        }
    }
}

/// A staged yard's part, if `piece` is one.
pub fn part_of(piece: &Piece) -> Option<Part> {
    match piece.shape {
        Shape::Yard { part, .. } => Some(part),
        _ => None,
    }
}

/// The stage a site is at, from its pieces and the world's built ones: the
/// first stage with a piece not built. A site with no staged pieces (a
/// house, a hangar) is done as far as stages go.
pub fn stage<'a>(
    pieces: impl IntoIterator<Item = &'a Piece>,
    built: &BTreeMap<u64, Piece>,
) -> Stage {
    pieces
        .into_iter()
        .filter(|p| !super::site::is_built(built, p))
        .filter_map(|p| part_of(p).map(Part::stage))
        .min()
        .unwrap_or(Stage::Done)
}

/// How many of a stage's pieces are built, of how many.
pub fn stage_count<'a>(
    pieces: impl IntoIterator<Item = &'a Piece>,
    built: &BTreeMap<u64, Piece>,
    stage: Stage,
) -> (usize, usize) {
    pieces
        .into_iter()
        .filter(|p| part_of(p).is_some_and(|part| part.stage() == stage))
        .fold((0, 0), |(b, t), p| {
            (b + usize::from(super::site::is_built(built, p)), t + 1)
        })
}

/// Why a staged yard's piece is not built yet (design 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A stage 2 or 3 piece while a dig piece remains.
    Clearing,
    /// A stage 3 piece while the yard's structure is unfinished.
    Yard,
    /// The seaward bank, before the gate stands: the basin is never open to
    /// the sea without it.
    Gate,
    /// A floor or a wall in a cell of the seaward bank still to dig.
    DigFirst,
    /// A keel block on a floor not laid.
    FloorFirst,
    /// The gantry crane before every rail stands (design 11).
    RailsFirst,
    /// A hangar's piece of a later stage while its floor, walls, roof or
    /// fittings are unfinished (design 13).
    HangarFloor,
    HangarWalls,
    HangarRoof,
    HangarFittings,
}

impl Refused {
    /// Its words' key in the locale file.
    pub fn key(self) -> &'static str {
        match self {
            Refused::Clearing => "shipyard.refused.finish_clearing",
            Refused::Yard => "shipyard.refused.finish_yard",
            Refused::Gate => "shipyard.refused.gate_first",
            Refused::DigFirst => "shipyard.refused.dig_first",
            Refused::FloorFirst => "shipyard.refused.floor_first",
            Refused::RailsFirst => "shipyard.refused.rails_first",
            Refused::HangarFloor => "hangar.refused.floor_first",
            Refused::HangarWalls => "hangar.refused.walls_first",
            Refused::HangarRoof => "hangar.refused.roof_first",
            Refused::HangarFittings => "hangar.refused.fittings_first",
        }
    }

    pub fn text(self) -> Localized {
        tr(self.key())
    }

    /// Whether `part` is what this refusal asks for first: the gate, the
    /// rails, the floor, a dig piece, or a part of the stage still open.
    pub fn wants(self, part: Part) -> bool {
        match self {
            Refused::Gate => part == Part::Gate,
            Refused::RailsFirst => part == Part::CraneRail,
            Refused::FloorFirst => part == Part::DockFloor,
            Refused::DigFirst | Refused::Clearing => part.dug(),
            Refused::Yard => part.stage() == Stage::Structure,
            Refused::HangarFloor => part.stage() == Stage::Floor,
            Refused::HangarWalls => part.stage() == Stage::Walls,
            Refused::HangarRoof => part.stage() == Stage::Roof,
            Refused::HangarFittings => part.stage() == Stage::Fittings,
        }
    }
}

/// Whether `piece` of a site whose pieces are `pieces` may be built now
/// (design 10): each stage finished before the next starts, the gate before
/// the seaward bank, the bank dug before the floor and walls in its cells,
/// a keel block on its floor. A piece that is no staged yard's is never
/// refused here. One rule for single player and the server.
pub fn may_build<'a>(
    pieces: impl IntoIterator<Item = &'a Piece> + Clone,
    built: &BTreeMap<u64, Piece>,
    piece: &Piece,
) -> Result<(), Refused> {
    if part_of(piece).is_none() {
        return Ok(());
    }
    may_build_in(stage(pieces.clone(), built), pieces, built, piece)
}

/// [`may_build`] with the site's stage already read, for a caller asking
/// of many pieces at once.
pub fn may_build_in<'a>(
    now: Stage,
    pieces: impl IntoIterator<Item = &'a Piece> + Clone,
    built: &BTreeMap<u64, Piece>,
    piece: &Piece,
) -> Result<(), Refused> {
    let Shape::Yard { cell, part, .. } = piece.shape else {
        return Ok(());
    };
    // A hangar's stages, each finished before the next (design 13).
    if part.stage() >= Stage::Floor {
        return match now {
            Stage::Floor if part.stage() > now => Err(Refused::HangarFloor),
            Stage::Walls if part.stage() > now => Err(Refused::HangarWalls),
            Stage::Roof if part.stage() > now => Err(Refused::HangarRoof),
            Stage::Fittings if part.stage() > now => Err(Refused::HangarFittings),
            _ => Ok(()),
        };
    }
    match (part.stage(), now) {
        (Stage::Clear, _) => return Ok(()),
        (_, Stage::Clear) => return Err(Refused::Clearing),
        (Stage::Scaffold, Stage::Structure) => return Err(Refused::Yard),
        _ => {}
    }
    let standing = |want: Part, c: u32| {
        pieces.clone().into_iter().any(|p| {
            matches!(p.shape, Shape::Yard { cell: pc, part: pp, .. } if pp == want && pc == c)
                && super::site::is_built(built, p)
        })
    };
    let missing = |want: Part, c: Option<u32>| {
        pieces.clone().into_iter().any(|p| {
            matches!(p.shape, Shape::Yard { cell: pc, part: pp, .. }
                if pp == want && c.is_none_or(|c| c == pc))
                && !super::site::is_built(built, p)
        })
    };
    match part {
        Part::SeaCut if missing(Part::Gate, None) => Err(Refused::Gate),
        Part::DockFloor | Part::DockWall if missing(Part::SeaCut, Some(cell)) => {
            Err(Refused::DigFirst)
        }
        Part::KeelBlock if !standing(Part::DockFloor, cell) => Err(Refused::FloorFirst),
        Part::Gantry if missing(Part::CraneRail, None) => Err(Refused::RailsFirst),
        _ => Ok(()),
    }
}

/// The yard a site makes, once it works: every piece of its blueprint built
/// and nothing marked, every stage done, and not given up. A part-built
/// yard does nothing.
pub fn working(site: &SiteBody, progress: &Progress, stage: Stage) -> Option<YardKind> {
    let kind = site.yard?;
    (progress.finished && stage == Stage::Done && !site.cleared).then_some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::plan::Plan;

    #[test]
    fn a_refusal_names_the_part_it_wants() {
        assert!(Refused::Gate.wants(Part::Gate));
        assert!(!Refused::Gate.wants(Part::DockWall));
        assert!(Refused::RailsFirst.wants(Part::CraneRail));
        assert!(Refused::FloorFirst.wants(Part::DockFloor));
        assert!(Refused::Clearing.wants(Part::Dig));
        assert!(Refused::DigFirst.wants(Part::SeaCut));
    }
    use crate::building::site::SiteChart;

    fn site(yard: Option<YardKind>) -> SiteBody {
        SiteBody {
            name: "yard.shipyard".into(),
            preset: None,
            plan: Plan::new("stone"),
            chart: SiteChart {
                origin: 1,
                turn: 0,
                base: 200,
            },
            marked: Default::default(),
            scaffold: Default::default(),
            cleared: false,
            wall: None,
            well: None,
            aqueduct: None,
            yard,
            shipyard: None,
            hangar: None,
            bill: 0,
        }
    }

    fn progress(built: usize, total: usize) -> Progress {
        Progress {
            built,
            total,
            finished: built == total,
        }
    }

    #[test]
    fn a_yards_blueprint_cannot_be_changed_and_a_houses_can() {
        for kind in YardKind::ALL {
            assert_eq!(may_change(&site(Some(kind))), Err(Refusal::Fixed));
        }
        assert_eq!(may_change(&site(None)), Ok(()));
        assert_eq!(Refusal::Fixed.key(), "site.refused.fixed");
    }

    #[test]
    fn a_part_built_yard_does_nothing() {
        let yard = site(Some(YardKind::Shipyard));
        assert_eq!(working(&yard, &progress(37, 38), Stage::Done), None);
        assert_eq!(
            working(&yard, &progress(38, 38), Stage::Done),
            Some(YardKind::Shipyard)
        );
        let mut given_up = yard.clone();
        given_up.cleared = true;
        assert_eq!(working(&given_up, &progress(38, 38), Stage::Done), None);
        assert_eq!(
            working(&site(None), &progress(5, 5), Stage::Done),
            None,
            "a house is no yard"
        );
    }

    #[test]
    fn a_site_from_before_yards_reads_with_none_and_writes_none() {
        let old = site(None);
        let text = ron::to_string(&old).unwrap();
        assert!(!text.contains("yard:"), "{text}");
        let back: SiteBody = ron::from_str(&text).unwrap();
        assert_eq!(back.yard, None);
        let yard = site(Some(YardKind::AirshipHangar));
        let back: SiteBody = ron::from_str(&ron::to_string(&yard).unwrap()).unwrap();
        assert_eq!(back.yard, Some(YardKind::AirshipHangar));
    }

    #[test]
    fn only_the_shipyard_needs_the_ocean() {
        assert!(YardKind::Shipyard.needs_ocean());
        assert!(!YardKind::Hangar.needs_ocean() && !YardKind::AirshipHangar.needs_ocean());
        for kind in YardKind::ALL {
            assert!(!kind.name().to_string().is_empty());
        }
    }
}
