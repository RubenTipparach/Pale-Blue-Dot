//! The rail yard (`land-transport` design 38; the owner, 2026-12-05:
//! "boats can only be constructed on rail yard buildings (which are just a
//! house with a rail road sticking out)", read as the trains).
//!
//! A rail yard is the building planner's `rail-yard` preset, built piece
//! by piece as any house is. Once every piece stands it lays its own track
//! out of its door (the spur) and builds cars onto it. The rules here are
//! pure: which cells the spur takes, the spur laid by the track's own
//! rules, and whether a car may be built. The app writes what they decide
//! through the save's durable path; a joined game asks the host.

use super::RailSettings;
use super::track::{self, Track};
use crate::building::plan::Charted;
use crate::building::{Piece, Shape, site};
use crate::inventory::{Item, Slots};
use crate::locale::{Localized, tr};
use crate::station::Recipe;
use std::collections::BTreeMap;

/// The planner preset a rail yard is: saved in a site's record, never
/// renamed.
pub const PRESET: &str = "rail-yard";
/// Its plan recipe: the Rail branch's `track` mission unlocks it.
pub const PLAN_RECIPE: &str = "bp-rail-yard";

/// Whether a site is a rail yard.
pub fn is_rail_yard(body: &site::SiteBody) -> bool {
    body.preset.as_ref().is_some_and(|(p, _)| p == PRESET)
}

/// A rail yard's door on its ground storey: the cell inside the hall and
/// the cell across the door's wall, outside it. The first door by the
/// pieces' order, so the same site always gives the same door.
pub fn door(charted: &Charted) -> Option<(u32, u32)> {
    let floors: Vec<u32> = charted
        .iter()
        .filter_map(|(_, p)| match p.shape {
            Shape::Floor { cell, .. } => Some(cell),
            _ => None,
        })
        .collect();
    charted
        .iter()
        .filter_map(|(_, p)| match p.shape {
            Shape::Door { a, b, layer } => Some((layer, a, b)),
            _ => None,
        })
        .min()
        .and_then(
            |(_, a, b)| match (floors.contains(&a), floors.contains(&b)) {
                (true, false) => Some((a, b)),
                (false, true) => Some((b, a)),
                _ => None,
            },
        )
}

/// The cells the spur would take, out from the door: the cell outside it,
/// then straight on (`track::straight_on`), up to `n`. It stops short at a
/// pentagon, where no cell is straight on.
pub fn spur_cells(inside: u32, outside: u32, n: u32) -> Vec<u32> {
    let mut cells = vec![outside];
    let (mut prev, mut at) = (inside, outside);
    while cells.len() < n as usize {
        let Some(next) = track::straight_on(prev, at) else {
            break;
        };
        cells.push(next);
        (prev, at) = (at, next);
    }
    cells
}

/// The spur as laid: track `id` over `cells` in order, each laid by the
/// track's own rules while `top_of` reads its ground and `free` allows it
/// (dry, no plant, no track there). It stops at the first cell refused; at
/// least one cell or none at all.
pub fn lay_spur(
    s: &RailSettings,
    id: u64,
    cells: &[u32],
    top_of: &dyn Fn(u32) -> Option<f32>,
    free: &dyn Fn(u32) -> bool,
) -> Option<Track> {
    let mut laid: Option<Track> = None;
    for &cell in cells {
        let Some(top) = top_of(cell).filter(|_| free(cell)) else {
            break;
        };
        let next = match &laid {
            None => Track::start(id, cell, top),
            Some(t) => t.extended(s, cell, top, true),
        };
        match next {
            Ok(t) => laid = Some(t),
            Err(_) => break,
        }
    }
    laid
}

/// Why a car is not built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A piece of the yard is still to build.
    Unfinished,
    /// No track runs from the yard's door.
    NoTrack,
    /// The recipe is locked; the mission that opens it.
    Locked(String),
    /// Not a car this yard makes.
    NotACar,
    /// The pack is short of the recipe's goods.
    Short(Localized),
}

impl Refused {
    /// The line the player reads.
    pub fn text(&self) -> Localized {
        match self {
            Refused::Unfinished => tr("rail.yard.unfinished"),
            Refused::NoTrack => tr("rail.yard.no_track"),
            Refused::Locked(mission) => {
                crate::locale::tr_with("craft.opens_with", &[("mission", mission)])
            }
            Refused::NotACar => tr("rail.yard.not_a_car"),
            Refused::Short(name) => crate::locale::tr_with("craft.not_enough", &[("recipe", name)]),
        }
    }
}

/// Whether every piece of a rail-yard site stands (`site::progress`).
pub fn finished(charted: &Charted, marked: usize, built: &BTreeMap<u64, Piece>) -> bool {
    site::progress(charted, marked, built).finished
}

/// Build a car of `recipe` at a yard (design 38): the pack after its
/// goods are taken, or why not. `working` is the yard finished, `track` a
/// track running from its door, `locked` the lock rule's mission when the
/// recipe is shut. The car's good is never put in the pack: it is set on
/// the track in the same stored line.
pub fn build(
    recipe: &Recipe,
    working: bool,
    track: bool,
    locked: Option<&str>,
    carried: &Slots,
) -> Result<Slots, Refused> {
    if recipe.station.code != crate::station::RAIL_YARD {
        return Err(Refused::NotACar);
    }
    if !working {
        return Err(Refused::Unfinished);
    }
    if let Some(mission) = locked {
        return Err(Refused::Locked(mission.to_string()));
    }
    if !track {
        return Err(Refused::NoTrack);
    }
    let mut after = carried.clone();
    for &(item, n) in &recipe.inputs {
        if !after.take_item(item, n) {
            return Err(Refused::Short(recipe.name()));
        }
    }
    Ok(after)
}

/// The car a rail-yard recipe makes: its first output, a good.
pub fn car_of(recipe: &Recipe) -> Option<super::train::CarKind> {
    recipe.outputs.iter().find_map(|&(item, _)| match item {
        Item::Good(g) => super::train::CarKind::of_code(g.code()),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
