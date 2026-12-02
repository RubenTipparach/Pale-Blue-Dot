//! A world town's first plots, and the player's plan edits (`town-growth`
//! design 3 and 10).
//!
//! - **The growth layout rule, version 1** ([`first_plots`]): laid once,
//!   when growth first meets a town, on its own footprint cells (the yard
//!   rings round what the template built). House plots along its lanes
//!   nearest its middle, a market and a civic plot where it has none, and
//!   fields on the lanes farthest out. Never on a lane, under a building or
//!   on a cell the player has touched. Its numbers are part of the rule and
//!   are not config: a later rule is a new version, so a world that has
//!   plots never sees them move (as `settlement::record::LAYOUT_VERSION`).
//! - **Plan edits** ([`edit_plan`]) are the player's: a plot painted with a
//!   brush, a plot taken off (only its painter's), a street marked or
//!   unmarked. Each is checked by `plot_check` and written as the player.

use super::{Grid, Plot, PlotKind, PlotRefused, TownPlan, Tunables, plot_check};
use crate::economy::jobs::mix;
use crate::settlement::{axial, neighbour};
use std::collections::{BTreeMap, BTreeSet};

/// House plots the rule lays, and their cells each.
pub const HOUSE_PLOTS: usize = 4;
pub const HOUSE_CELLS: usize = 2;
/// Field plots, and their cells each at most.
pub const FIELD_PLOTS: usize = 2;
pub const FIELD_CELLS: usize = 6;
/// A market's cells, a civic plot's.
pub const MARKET_CELLS: usize = 2;
pub const CIVIC_CELLS: usize = 1;

/// One of a town's footprint cells as the rule reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutCell {
    /// Its layout cell `(c, r)`.
    pub at: (i32, i32),
    /// Its exact cell key.
    pub key: u64,
    /// A lane or a road: plots front it, none is laid on it.
    pub street: bool,
    /// Under one of the template's buildings.
    pub built: bool,
    /// A cell the player has dug, placed or built on.
    pub touched: bool,
}

/// What a town has already, so the rule lays none of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    pub market: bool,
    pub civic: bool,
}

fn hex_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (aq, ar) = axial(a.0, a.1);
    let (bq, br) = axial(b.0, b.1);
    let (dq, dr) = (aq - bq, ar - br);
    (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
}

/// The first plots of a world town (design 10), version 1 of the rule.
/// `anchor` is the town's layout anchor, `seed` the town's: it breaks ties
/// between cells as far from the anchor, so towns of one template differ.
pub fn first_plots(cells: &[LayoutCell], anchor: (i32, i32), has: Has, seed: u64) -> Vec<Plot> {
    let by_at: BTreeMap<(i32, i32), &LayoutCell> = cells.iter().map(|c| (c.at, c)).collect();
    let mut used: BTreeSet<(i32, i32)> = BTreeSet::new();
    let free = |at: (i32, i32), used: &BTreeSet<(i32, i32)>| {
        by_at
            .get(&at)
            .is_some_and(|c| !c.street && !c.built && !c.touched && !used.contains(&at))
    };
    let fronts = |at: (i32, i32)| {
        (0..6).any(|d| {
            by_at
                .get(&neighbour(at.0, at.1, d))
                .is_some_and(|c| c.street)
        })
    };
    let rank = |c: &LayoutCell| (hex_distance(c.at, anchor), mix(seed ^ c.key));
    // The cells a plot may start on: free and fronting a lane, nearest the
    // middle first.
    let mut starts: Vec<&LayoutCell> = cells
        .iter()
        .filter(|c| free(c.at, &BTreeSet::new()) && fronts(c.at))
        .collect();
    starts.sort_by_key(|c| rank(c));
    // Grow a plot from `start` over free cells to `size`, taking the
    // neighbour `pick` likes best each time; always contiguous.
    let grow = |start: (i32, i32),
                size: usize,
                used: &mut BTreeSet<(i32, i32)>,
                outward: bool|
     -> Vec<(i32, i32)> {
        let mut plot = vec![start];
        used.insert(start);
        while plot.len() < size {
            let mut next: Vec<(i32, i32)> = plot
                .iter()
                .flat_map(|&(c, r)| (0..6).map(move |d| neighbour(c, r, d)))
                .filter(|&n| free(n, used))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if next.is_empty() {
                break;
            }
            next.sort_by_key(|&n| {
                let (d, tie) = rank(by_at[&n]);
                (if outward { -d } else { d }, tie)
            });
            used.insert(next[0]);
            plot.push(next[0]);
        }
        plot
    };
    let mut out = Vec::new();
    let mut lay = |kind: PlotKind, cells: Vec<(i32, i32)>| {
        let mut keys: Vec<u64> = cells.iter().map(|at| by_at[at].key).collect();
        keys.sort_unstable();
        out.push(Plot {
            cells: keys,
            kind,
            by: None,
        });
    };
    let mut wanted: Vec<(PlotKind, usize)> = vec![(PlotKind::House, HOUSE_CELLS); HOUSE_PLOTS];
    if !has.market {
        wanted.push((PlotKind::Market, MARKET_CELLS));
    }
    if !has.civic {
        wanted.push((PlotKind::Civic, CIVIC_CELLS));
    }
    let mut near = starts.iter();
    for (kind, size) in wanted {
        let Some(start) = near.by_ref().find(|c| free(c.at, &used)) else {
            break;
        };
        let cells = grow(start.at, size, &mut used, false);
        lay(kind, cells);
    }
    // Fields on the lanes farthest out.
    let mut far = starts.iter().rev();
    for _ in 0..FIELD_PLOTS {
        let Some(start) = far.by_ref().find(|c| free(c.at, &used)) else {
            break;
        };
        let cells = grow(start.at, FIELD_CELLS, &mut used, true);
        lay(PlotKind::Field, cells);
    }
    out
}

/// A stable digest of a plan's plots, for the rule's pinning test.
pub fn digest(plots: &[Plot]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u64| {
        for b in v.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for p in plots {
        eat(p.kind as u64);
        eat(p.cells.len() as u64);
        for &c in &p.cells {
            eat(c);
        }
    }
    h
}

/// One edit of a town's plan by a player (design 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanEdit {
    /// A plot painted with a brush.
    Paint { cells: Vec<u64>, kind: PlotKind },
    /// The plot on a cell taken off: only its painter's.
    Erase { cell: u64 },
    /// A cell marked for paving as a street.
    Street { cell: u64 },
    /// A street mark taken off.
    Unstreet { cell: u64 },
}

/// Why a plan edit was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditRefused {
    Plot(PlotRefused),
    /// No plot there, or one laid by the world or another player.
    NotYours,
    OutsideClaim,
    /// Already as asked.
    Unchanged,
}

/// `plan` with `edit` by `player`, or why not.
pub fn edit_plan(
    plan: &TownPlan,
    edit: &PlanEdit,
    player: u32,
    grid: &impl Grid,
    t: &Tunables,
) -> Result<TownPlan, EditRefused> {
    let mut out = plan.clone();
    match edit {
        PlanEdit::Paint { cells, kind } => {
            let mut cells = cells.clone();
            cells.sort_unstable();
            cells.dedup();
            plot_check(&cells, plan, grid, t).map_err(EditRefused::Plot)?;
            out.plots.push(Plot {
                cells,
                kind: *kind,
                by: Some(player),
            });
        }
        PlanEdit::Erase { cell } => {
            let at = out
                .plots
                .iter()
                .position(|p| p.cells.contains(cell))
                .ok_or(EditRefused::NotYours)?;
            if out.plots[at].by != Some(player) {
                return Err(EditRefused::NotYours);
            }
            out.plots.remove(at);
        }
        PlanEdit::Street { cell } => {
            if grid.distance(plan.centre, *cell) > plan.radius {
                return Err(EditRefused::OutsideClaim);
            }
            if out.streets.contains(cell) || out.plots.iter().any(|p| p.cells.contains(cell)) {
                return Err(EditRefused::Unchanged);
            }
            out.streets.push(*cell);
            out.streets.sort_unstable();
        }
        PlanEdit::Unstreet { cell } => {
            let before = out.streets.len();
            out.streets.retain(|c| c != cell);
            if out.streets.len() == before {
                return Err(EditRefused::Unchanged);
            }
        }
    }
    Ok(out)
}
