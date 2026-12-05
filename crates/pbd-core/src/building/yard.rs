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

/// The nearest piece of a site that may be built now ("Where is the next
/// piece", `building-planner` design): not built, and allowed by the stage
/// order ([`may_build_in`]; a house's or any unstaged site's piece always
/// is). `distance` says how far a piece is, or `None` to pass it over (a
/// piece with no place, furniture). The piece and its distance; ties go to
/// the first in the site's own order. One rule for every site, the compass
/// and the bot.
pub fn nearest_open<'a>(
    pieces: impl IntoIterator<Item = &'a Piece> + Clone,
    built: &BTreeMap<u64, Piece>,
    distance: impl Fn(&Piece) -> Option<f32>,
) -> Option<(&'a Piece, f32)> {
    let now = stage(pieces.clone(), built);
    let mut best: Option<(&'a Piece, f32)> = None;
    for p in pieces.clone() {
        if super::site::is_built(built, p) {
            continue;
        }
        let Some(d) = distance(p).filter(|d| d.is_finite()) else {
            continue;
        };
        if best.is_some_and(|(_, b)| d >= b) {
            continue;
        }
        if may_build_in(now, pieces.clone(), built, p).is_ok() {
            best = Some((p, d));
        }
    }
    best
}

/// A site's pieces that may be built now, nearest first, within
/// `range_m` and at most `cap` of them ("Hammer markers: where to finish",
/// `building-planner` design). The same rule as [`nearest_open`]: not
/// built, allowed by the stage order, with a place (`distance` is `Some`).
/// Ties keep the site's own order.
pub fn open_pieces<'a>(
    pieces: impl IntoIterator<Item = &'a Piece> + Clone,
    built: &BTreeMap<u64, Piece>,
    distance: impl Fn(&Piece) -> Option<f32>,
    range_m: f32,
    cap: usize,
) -> Vec<(&'a Piece, f32)> {
    if cap == 0 {
        return Vec::new();
    }
    let now = stage(pieces.clone(), built);
    let mut out: Vec<(&'a Piece, f32)> = pieces
        .clone()
        .into_iter()
        .filter(|p| !super::site::is_built(built, p))
        .filter_map(|p| {
            distance(p)
                .filter(|d| d.is_finite() && *d <= range_m)
                .map(|d| (p, d))
        })
        .filter(|(p, _)| may_build_in(now, pieces.clone(), built, p).is_ok())
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.truncate(cap);
    out
}

/// What a finished yard's works say while pieces are left (owner,
/// 2026-12-04: "I'm not told where to go to fix it"): how many, or the
/// plain refusal when none is (a piece marked to take down).
pub fn unfinished_text(kind: YardKind, left: usize) -> Localized {
    use crate::locale::tr_with;
    let hangar = matches!(kind, YardKind::Hangar | YardKind::AirshipHangar);
    match (left, hangar) {
        (0, false) => tr("dock.refused.unfinished"),
        (0, true) => tr("hangar.unfinished"),
        (n, false) => tr_with("dock.refused.pieces_left", &[("count", &n)]),
        (n, true) => tr_with("hangar.pieces_left", &[("count", &n)]),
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

    fn yard_piece(cell: u32, part: Part) -> Piece {
        Piece::new(
            "stone",
            Shape::Yard {
                cell,
                across: 0,
                layer: 200,
                part,
            },
        )
    }

    /// A piece's distance in the tests: its cell number, in metres.
    fn by_cell(p: &Piece) -> Option<f32> {
        match p.shape {
            Shape::Yard { cell, .. } => Some(cell as f32),
            _ => None,
        }
    }

    fn built_of(pieces: &[&Piece]) -> BTreeMap<u64, Piece> {
        pieces.iter().map(|p| (p.id(), (*p).clone())).collect()
    }

    #[test]
    fn the_next_piece_is_the_nearest_the_stages_allow() {
        // A scaffold bay right beside the player, a pump house far off: the
        // structure is unfinished, so the bay waits and the pump house is
        // the next piece, however far.
        let pieces = [
            yard_piece(1, Part::Scaffold),
            yard_piece(30, Part::PumpHouse),
            yard_piece(60, Part::Office),
        ];
        let built = BTreeMap::new();
        let (p, d) = nearest_open(pieces.iter(), &built, by_cell).expect("one is open");
        assert_eq!(*p, pieces[1]);
        assert_eq!(d, 30.0);
    }

    #[test]
    fn the_next_piece_skips_the_built_and_the_placeless() {
        let pieces = [
            yard_piece(2, Part::PumpHouse),
            yard_piece(5, Part::Office),
            yard_piece(9, Part::CraneRail),
        ];
        let built = built_of(&[&pieces[0]]);
        // The office has no place (furniture, say): passed over.
        let distance = |p: &Piece| by_cell(p).filter(|d| *d != 5.0);
        let (p, _) = nearest_open(pieces.iter(), &built, distance).expect("one is open");
        assert_eq!(*p, pieces[2]);
    }

    #[test]
    fn the_next_piece_moves_to_the_next_stage_once_one_is_done() {
        let pieces = [
            yard_piece(1, Part::Scaffold),
            yard_piece(30, Part::PumpHouse),
        ];
        let built = built_of(&[&pieces[1]]);
        let (p, _) = nearest_open(pieces.iter(), &built, by_cell).expect("the bay is open");
        assert_eq!(*p, pieces[0]);
        let done = built_of(&[&pieces[0], &pieces[1]]);
        assert!(nearest_open(pieces.iter(), &done, by_cell).is_none());
    }

    #[test]
    fn a_house_piece_is_always_open() {
        let pieces = [
            Piece::new("stone", Shape::Floor { cell: 7, layer: 1 }),
            Piece::new("stone", Shape::Floor { cell: 3, layer: 1 }),
        ];
        let at = |p: &Piece| match p.shape {
            Shape::Floor { cell, .. } => Some(cell as f32),
            _ => None,
        };
        let (p, d) = nearest_open(pieces.iter(), &BTreeMap::new(), at).expect("open");
        assert_eq!(*p, pieces[1]);
        assert_eq!(d, 3.0);
    }

    #[test]
    fn markers_go_on_the_open_pieces_nearest_first() {
        // The bay waits on the structure; the built pump house has none.
        let pieces = [
            yard_piece(1, Part::Scaffold),
            yard_piece(30, Part::Office),
            yard_piece(12, Part::PumpHouse),
            yard_piece(20, Part::Gantry),
        ];
        let built = built_of(&[&pieces[2]]);
        let marked = open_pieces(pieces.iter(), &built, by_cell, 100.0, 8);
        let ids: Vec<u64> = marked.iter().map(|(p, _)| p.id()).collect();
        assert!(!ids.contains(&pieces[0].id()), "a held stage's piece");
        assert!(!ids.contains(&pieces[2].id()), "a built piece");
        assert!(!ids.is_empty());
        assert!(marked.windows(2).all(|w| w[0].1 <= w[1].1), "nearest first");
        // Each marked piece is one nearest_open would also offer.
        let (first, _) = nearest_open(pieces.iter(), &built, by_cell).expect("open");
        assert_eq!(marked[0].0, first);
    }

    #[test]
    fn markers_are_capped_and_kept_in_range() {
        let pieces: Vec<Piece> = (1..=20)
            .map(|c| Piece::new("stone", Shape::Floor { cell: c, layer: 1 }))
            .collect();
        let at = |p: &Piece| match p.shape {
            Shape::Floor { cell, .. } => Some(cell as f32),
            _ => None,
        };
        let none = BTreeMap::new();
        let marked = open_pieces(pieces.iter(), &none, at, 100.0, 5);
        let d: Vec<f32> = marked.iter().map(|m| m.1).collect();
        assert_eq!(d, vec![1.0, 2.0, 3.0, 4.0, 5.0]);
        let near = open_pieces(pieces.iter(), &none, at, 3.5, 8);
        assert_eq!(near.len(), 3);
        assert!(open_pieces(pieces.iter(), &none, at, 100.0, 0).is_empty());
        // A placeless piece gets no marker.
        let placeless = open_pieces(pieces.iter(), &none, |_| None, 100.0, 8);
        assert!(placeless.is_empty());
    }

    #[test]
    fn an_unfinished_yard_says_how_many_pieces_are_left() {
        assert_eq!(
            unfinished_text(YardKind::Shipyard, 5).to_string(),
            "5 yard pieces left"
        );
        assert_eq!(
            unfinished_text(YardKind::Shipyard, 1).to_string(),
            "1 yard piece left"
        );
        assert_eq!(
            unfinished_text(YardKind::Hangar, 3).to_string(),
            "3 hangar pieces left"
        );
        assert_eq!(
            unfinished_text(YardKind::Shipyard, 0).to_string(),
            "Finish the yard first"
        );
    }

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
