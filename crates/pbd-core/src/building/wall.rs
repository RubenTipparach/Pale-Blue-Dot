//! Town walls (`building-planner` design 13 to 17, 19): a wall plan traced
//! with survey stakes on the hex grid, checked, turned into pieces run by
//! run, and built as a construction site like any blueprint.
//!
//! **The line.** A stake stands at each turn; the line between two stakes is
//! [`hex_line`], the road planner's own function, so a wall and a road are
//! traced the same way. Driving a stake on the first closes the ring; a wall
//! may also run open. The line's cells are re-derived from the stakes, never
//! stored ([`trace`]).
//!
//! **The pieces.** Each cell of the line stands on its own ground (kept in
//! the plan when it is set out, so a later dig never moves a built wall), its
//! walk that ground plus the preset's height, so the walk steps by whole
//! layers where the ground does. A stone run is four courses
//! ([`Shape::Rampart`]), cut by the same function as a world town's masonry
//! (`settlement::pieces::masonry_column`); a gate is two runs over a
//! passage; a tower ([`Shape::Tower`]) takes its cell's place in the line at
//! every turn and every `tower_every` cells. A palisade run is an earth bank
//! and a course of baked logs.
//!
//! One rule for single player and the server: everything here is a pure
//! function of the plan, the preset, the tunables, the cells and the ground.

use super::plan::{Charted, PlanPiece};
use super::planner::{Tunables, WallTunables};
use super::{Cells, Piece, Shape};
use crate::roads::planner::hex_line;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A stone run's kit: rubble sides under a flagstone walk, dressed stone
/// under a gate's vault (`settlement::MasonryMaterial`'s default, the walled
/// town's).
pub const RAMPART_KIT: &str = "rampart";
/// A palisade's earth bank.
pub const BANK_KIT: &str = "bank";
/// A palisade's logs (baked, `assets/models/props/wall_props.glb`).
pub const PALISADE_KIT: &str = "palisade";
/// A wall's towers and lanterns: the `tower` kit (`kits.ron`).
pub const TOWER_KIT: &str = "tower";

/// What a wall is built of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum WallKind {
    /// Logs on an earth bank, no walk.
    Palisade,
    /// Masonry with a walk and merlons.
    Stone,
}

/// A town wall preset (`blueprints.ron`, `walls`): its id is saved in a
/// site's record and never renamed; its name is `blueprint.preset.<id>`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WallPreset {
    pub id: String,
    pub kind: WallKind,
    /// Layers over each cell's ground: the walk, or a palisade's logs' top.
    pub walk: u16,
    /// Layers: the gate's passage.
    pub gate: u16,
    /// A tower at every turn and every `tower_every` cells.
    pub towers: bool,
    /// Layers: a tower's walls over its ground.
    pub tower: u16,
}

impl WallPreset {
    /// Its numbers make a wall: a passage under the walk, a tower over it.
    pub fn validate(&self) -> Result<(), String> {
        if self.walk < 2 {
            return Err(format!("{}: walk under 2 layers", self.id));
        }
        if self.gate == 0 || self.gate >= self.walk {
            return Err(format!("{}: the gate must be under the walk", self.id));
        }
        if self.towers && self.tower <= self.walk {
            return Err(format!("{}: a tower must rise over the walk", self.id));
        }
        Ok(())
    }
}

/// A wall set out on a site (the `building-site` record's `wall`, design
/// 19): its stakes in order, whether the ring is closed, the gate's run and
/// the towers the player added or took away, by cell key, and each line
/// cell's ground when it was set out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WallPlan {
    pub preset: String,
    pub stakes: Vec<u32>,
    pub closed: bool,
    /// The run the gate is set on: it takes that run and the next along the
    /// line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub towers_added: BTreeSet<u32>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub towers_removed: BTreeSet<u32>,
    /// The ground's first air layer in each line cell.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ground: BTreeMap<u32, u16>,
}

/// What driving a stake did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driven {
    /// A new turn at the end of the line.
    Added,
    /// On the first stake: the ring is closed.
    Closed,
    /// Refused: the ring is closed already, or the same cell twice.
    Refused,
}

impl WallPlan {
    pub fn new(preset: &str) -> Self {
        Self {
            preset: preset.into(),
            ..Self::default()
        }
    }

    /// Drive a stake on `cell` (design 15): on the first of three or more,
    /// it closes the ring.
    pub fn drive(&mut self, cell: u32) -> Driven {
        if self.closed || self.stakes.last() == Some(&cell) {
            return Driven::Refused;
        }
        if self.stakes.len() >= 3 && self.stakes.first() == Some(&cell) {
            self.closed = true;
            return Driven::Closed;
        }
        if self.stakes.contains(&cell) {
            return Driven::Refused;
        }
        self.stakes.push(cell);
        Driven::Added
    }

    /// Move stake `i` to `cell`.
    pub fn move_stake(&mut self, i: usize, cell: u32) -> bool {
        if i >= self.stakes.len() || self.stakes.contains(&cell) {
            return false;
        }
        self.stakes[i] = cell;
        true
    }
}

/// The wall's line, re-derived from its stakes: the hex line between each
/// two, joined, and back to the first when closed (the first cell is not
/// repeated). Each cell is a neighbour of the one before.
pub fn trace(plan: &WallPlan) -> Vec<u32> {
    trace_with(plan, &hex_line)
}

/// [`trace`] with `line` for the straight line between two cells (a test's
/// stand-in on a small patch).
pub fn trace_with(plan: &WallPlan, line: &dyn Fn(u32, u32) -> Vec<u32>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let mut ends: Vec<(u32, u32)> = plan.stakes.windows(2).map(|w| (w[0], w[1])).collect();
    if plan.closed && plan.stakes.len() >= 3 {
        ends.push((plan.stakes[plan.stakes.len() - 1], plan.stakes[0]));
    }
    if ends.is_empty() {
        return plan.stakes.clone();
    }
    for (a, b) in ends {
        for c in line(a, b) {
            if out.last() != Some(&c) {
                out.push(c);
            }
        }
    }
    if plan.closed && out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    out
}

/// The index in `line` of each stake, in order.
fn stake_indices(plan: &WallPlan, line: &[u32]) -> Vec<usize> {
    plan.stakes
        .iter()
        .filter_map(|s| line.iter().position(|c| c == s))
        .collect()
}

/// The gate's two runs: the cell it is set on and the next along the line
/// (the one before, at an open wall's end).
pub fn gate_cells(plan: &WallPlan, line: &[u32]) -> Option<[u32; 2]> {
    let g = plan.gate?;
    let i = line.iter().position(|&c| c == g)?;
    if i + 1 < line.len() {
        Some([line[i], line[i + 1]])
    } else if plan.closed && line.len() > 1 {
        Some([line[i], line[0]])
    } else if i > 0 {
        Some([line[i - 1], line[i]])
    } else {
        None
    }
}

/// Where the towers stand (design 15), for a preset with towers: at every
/// stake (every turn, and an open wall's ends), and on a straight run every
/// `tower_every` cells; then the player's added and taken away; never on the
/// gate.
pub fn towers(
    plan: &WallPlan,
    preset: &WallPreset,
    tun: &WallTunables,
    line: &[u32],
) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    if preset.towers && !line.is_empty() {
        let mut turns = stake_indices(plan, line);
        turns.sort_unstable();
        turns.dedup();
        let n = line.len();
        let spans: Vec<(usize, usize)> = if plan.closed {
            (0..turns.len())
                .map(|k| {
                    let (a, b) = (turns[k], turns[(k + 1) % turns.len()]);
                    (a, if b > a { b } else { b + n })
                })
                .collect()
        } else {
            turns.windows(2).map(|w| (w[0], w[1])).collect()
        };
        for &t in &turns {
            out.insert(line[t]);
        }
        let every = tun.tower_every.max(2);
        for (a, b) in spans {
            let mut at = a + every;
            // Never one hard by the next turn's tower.
            while at + every / 2 <= b {
                out.insert(line[at % n]);
                at += every;
            }
        }
    }
    let on_line: BTreeSet<u32> = line.iter().copied().collect();
    out.extend(plan.towers_added.iter().filter(|c| on_line.contains(c)));
    for c in &plan.towers_removed {
        out.remove(c);
    }
    if let Some(gate) = gate_cells(plan, line) {
        for c in gate {
            out.remove(&c);
        }
    }
    out
}

/// Why a wall is refused (design 15), first failure first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallRefusal {
    /// Fewer than two stakes: no line yet.
    Short,
    /// Longer than `max_wall_cells`.
    TooLong,
    /// The line crosses itself.
    Crosses,
    /// A closed wall with no gate: "No way in".
    NoWayIn,
    /// A cell of it on a pentagon or beside one.
    Pentagon,
    /// A line cell whose ground is not known (off the cells charted).
    Chart,
    /// More than `max_footing` layers between two runs: "Too steep for a
    /// wall".
    Steep,
}

impl WallRefusal {
    /// Its reason's key in the locale file.
    pub fn key(self) -> &'static str {
        match self {
            WallRefusal::Short => "wall.refused.short",
            WallRefusal::TooLong => "wall.refused.too_long",
            WallRefusal::Crosses => "wall.refused.crosses",
            WallRefusal::NoWayIn => "wall.refused.no_way_in",
            WallRefusal::Pentagon => "site.refused.pentagon",
            WallRefusal::Chart => "site.refused.pentagon",
            WallRefusal::Steep => "wall.refused.steep",
        }
    }
}

/// The wall's own checks (design 15), before the whole site is checked
/// against the world as any site is (`site::check_world`): the first
/// failure and the line cells it is on. `ground` is the ground's first air
/// layer in a cell; `pentagon` whether a cell is one.
pub fn check(
    plan: &WallPlan,
    tun: &Tunables,
    line: &[u32],
    ground: &dyn Fn(u32) -> Option<u16>,
    pentagon: &dyn Fn(u32) -> bool,
) -> Result<(), (WallRefusal, Vec<u32>)> {
    if plan.stakes.len() < 2 || line.len() < 2 {
        return Err((WallRefusal::Short, Vec::new()));
    }
    if line.len() > tun.walls.max_wall_cells {
        return Err((WallRefusal::TooLong, Vec::new()));
    }
    let mut seen = BTreeSet::new();
    let twice: Vec<u32> = line.iter().copied().filter(|c| !seen.insert(*c)).collect();
    if !twice.is_empty() {
        return Err((WallRefusal::Crosses, twice));
    }
    if plan.closed && gate_cells(plan, line).is_none() {
        return Err((WallRefusal::NoWayIn, Vec::new()));
    }
    let bad: Vec<u32> = line.iter().copied().filter(|&c| pentagon(c)).collect();
    if !bad.is_empty() {
        return Err((WallRefusal::Pentagon, bad));
    }
    let heights: Vec<Option<u16>> = line.iter().map(|&c| ground(c)).collect();
    let unknown: Vec<u32> = line
        .iter()
        .zip(&heights)
        .filter(|(_, h)| h.is_none())
        .map(|(c, _)| *c)
        .collect();
    if !unknown.is_empty() {
        return Err((WallRefusal::Chart, unknown));
    }
    let n = line.len();
    let pairs = if plan.closed { n } else { n - 1 };
    let mut steep = Vec::new();
    for i in 0..pairs {
        let j = (i + 1) % n;
        let (a, b) = (heights[i].unwrap_or(0), heights[j].unwrap_or(0));
        if a.abs_diff(b) > tun.max_footing {
            steep.push(line[if a < b { j } else { i }]);
        }
    }
    if !steep.is_empty() {
        return Err((WallRefusal::Steep, steep));
    }
    Ok(())
}

/// The plan with the ground of every line cell it does not hold yet filled
/// from `ground`, and the cells no longer on the line dropped: what is kept
/// when a wall is set out or changed.
pub fn with_ground(plan: &WallPlan, line: &[u32], ground: &dyn Fn(u32) -> Option<u16>) -> WallPlan {
    let mut out = plan.clone();
    let on: BTreeSet<u32> = line.iter().copied().collect();
    out.ground.retain(|c, _| on.contains(c));
    for &c in line {
        if !out.ground.contains_key(&c)
            && let Some(g) = ground(c)
        {
            out.ground.insert(c, g);
        }
    }
    out
}

/// The layers a run's courses stand between, over its foot `bottom` and up
/// to its walk `top` (design 16): the footing course to a layer, the wall to
/// half its height, the wall to its walk, the walk with its parapet.
fn courses(ground: u16, bottom: u16, top: u16) -> Vec<(u16, u16)> {
    let half = ground + (top - ground).div_ceil(2);
    let mut cuts = vec![bottom, bottom + 1, half, top.saturating_sub(1), top];
    cuts.retain(|&c| c >= bottom && c <= top);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2).map(|w| (w[0], w[1])).collect()
}

/// The sides of each line cell that face out of the wall (design 14), where
/// the merlons stand: for a closed ring, the sides whose neighbour is off the
/// line and outside the ring; for an open wall, those on the right hand going
/// from the first stake to the last.
fn outward(cells: &Cells, line: &[u32], closed: bool) -> BTreeMap<u32, Vec<u8>> {
    let on: BTreeSet<u32> = line.iter().copied().collect();
    let dir = |c: u32| cells.cell(c).map(|d| d.direction.normalize());
    let mean = line
        .iter()
        .filter_map(|&c| dir(c))
        .fold(Vec3::ZERO, |s, d| s + d)
        .normalize_or_zero();
    let east = mean.any_orthonormal_vector();
    let north = mean.cross(east);
    let plane = |d: Vec3| {
        let p = d / d.dot(mean).max(1e-6) - mean;
        Vec2::new(p.dot(east), p.dot(north))
    };
    let ring: Vec<Vec2> = line.iter().filter_map(|&c| dir(c)).map(plane).collect();
    let inside = |p: Vec2| {
        let mut odd = false;
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + n - 1) % n]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                odd = !odd;
            }
        }
        odd
    };
    let mut out = BTreeMap::new();
    for (i, &c) in line.iter().enumerate() {
        let Some(here) = dir(c).map(plane) else {
            continue;
        };
        let ahead = line
            .get(i + 1)
            .or(if closed { line.first() } else { None })
            .and_then(|&n| dir(n))
            .map(plane);
        let behind = if i > 0 {
            line.get(i - 1)
        } else if closed {
            line.last()
        } else {
            None
        }
        .and_then(|&n| dir(n))
        .map(plane);
        let travel = match (behind, ahead) {
            (Some(b), Some(a)) => a - b,
            (None, Some(a)) => a - here,
            (Some(b), None) => here - b,
            _ => Vec2::X,
        };
        let sides: Vec<u8> = cells
            .neighbours(c)
            .iter()
            .enumerate()
            .filter_map(|(s, n)| {
                let n = (*n)?;
                if on.contains(&n) {
                    return None;
                }
                let p = plane(dir(n)?);
                let out = if closed {
                    !inside(p)
                } else {
                    travel.perp_dot(p - here) < 0.0
                };
                out.then_some(s as u8)
            })
            .collect();
        out.insert(c, sides);
    }
    out
}

/// The wall's pieces where it stands (design 14, 16), as the site's charted
/// pieces: every course of every run, the gate's runs over their passage,
/// the towers and, on a stone wall, the gate's lanterns; in the order they
/// are built, course by course along the whole line, so a long wall rises
/// along its length. `plan.ground` holds each line cell's ground
/// ([`with_ground`]); a cell without one is left out.
pub fn chart(
    plan: &WallPlan,
    preset: &WallPreset,
    tun: &WallTunables,
    cells: &Cells,
    line: &[u32],
) -> Charted {
    let towers = towers(plan, preset, tun, line);
    let gate: BTreeSet<u32> = gate_cells(plan, line).into_iter().flatten().collect();
    let merlons = match preset.kind {
        WallKind::Stone => outward(cells, line, plan.closed),
        WallKind::Palisade => BTreeMap::new(),
    };
    // (layers its foot is over the ground, line index, piece)
    let mut out: Vec<(u16, u16, Piece)> = Vec::new();
    for (i, &c) in line.iter().enumerate() {
        let Some(&g) = plan.ground.get(&c) else {
            continue;
        };
        let at = i as u16;
        let walk = g + preset.walk;
        if towers.contains(&c) {
            out.push((
                0,
                at,
                Piece::new(
                    TOWER_KIT,
                    Shape::Tower {
                        cell: c,
                        base: g,
                        top: g + preset.tower,
                    },
                ),
            ));
            continue;
        }
        let bottom = if gate.contains(&c) {
            g + preset.gate
        } else {
            g
        };
        match preset.kind {
            WallKind::Stone => {
                let list = courses(g, bottom, walk);
                let last = list.len().saturating_sub(1);
                for (k, (b, t)) in list.into_iter().enumerate() {
                    let m = if k == last {
                        merlons.get(&c).cloned().unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    out.push((
                        b - g,
                        at,
                        Piece::new(RAMPART_KIT, Shape::rampart(c, b, t, m)),
                    ));
                }
                if gate.contains(&c) {
                    out.push((
                        u16::MAX,
                        at,
                        Piece::new(
                            TOWER_KIT,
                            Shape::Lantern {
                                cell: c,
                                layer: walk,
                            },
                        ),
                    ));
                }
            }
            WallKind::Palisade => {
                if !gate.contains(&c) {
                    out.push((
                        0,
                        at,
                        Piece::new(BANK_KIT, Shape::rampart(c, g, g + 1, Vec::new())),
                    ));
                }
                let from = if gate.contains(&c) { bottom } else { g + 1 };
                out.push((
                    from - g,
                    at,
                    Piece::new(PALISADE_KIT, Shape::rampart(c, from, walk, Vec::new())),
                ));
            }
        }
    }
    out.sort_by_key(|(k, at, _)| (*k, *at));
    out.into_iter()
        .enumerate()
        .map(|(n, (_, at, p))| (PlanPiece::Line { at, part: n as u16 }, p))
        .collect()
}

/// A wall's or a well's site's pieces where it stands (design 16, 18): the
/// wall traced and charted, or the well's parts; `None` for a house's site
/// (its plan is charted by `plan::chart_plan`) or a preset this build does
/// not know.
pub fn site_pieces(
    body: &super::site::SiteBody,
    presets: &super::presets::Presets,
    tun: &Tunables,
    cells: &Cells,
) -> Option<Charted> {
    // A shipyard's pieces, laid from its plan (`vehicle-yards` design 10),
    // and a hangar's (design 13).
    if body.shipyard.is_some() || body.hangar.is_some() {
        let pieces = if body.shipyard.is_some() {
            super::shipyard::site_pieces(body, presets, cells.patch)?
        } else {
            super::hangar::site_pieces(body, presets, cells.patch)?
        };
        return Some(
            pieces
                .into_iter()
                .enumerate()
                .map(|(n, p)| {
                    (
                        PlanPiece::Line {
                            at: 0,
                            part: n as u16,
                        },
                        p,
                    )
                })
                .collect(),
        );
    }
    if let Some(wall) = &body.wall {
        let preset = presets.wall(&wall.preset)?;
        let line = trace(wall);
        return Some(chart(wall, preset, &tun.walls, cells, &line));
    }
    // An aqueduct's pieces, from its plan's ground (`early-automation`
    // design 16.5); one that no longer checks charts nothing new.
    if let Some(aq) = &body.aqueduct {
        use crate::automation::aqueduct as a;
        let line = a::trace(aq);
        let s = crate::automation::AutomationSettings::get();
        let cuts = a::check(aq, &s.aqueduct, &line, &|c| aq.ground.get(&c).copied()).ok()?;
        return Some(
            a::pieces(aq.build, &cuts)
                .into_iter()
                .enumerate()
                .map(|(n, p)| {
                    (
                        PlanPiece::Line {
                            at: n as u16,
                            part: n as u16,
                        },
                        p,
                    )
                })
                .collect(),
        );
    }
    let well = body.well.as_ref()?;
    let preset = presets.well(&well.preset)?;
    Some(
        super::well::pieces(well, preset.roofed, &tun.walls)
            .into_iter()
            .enumerate()
            .map(|(n, p)| {
                (
                    PlanPiece::Line {
                        at: 0,
                        part: n as u16,
                    },
                    p,
                )
            })
            .collect(),
    )
}

/// A new site's record body for a wall plan whose ground is filled
/// ([`with_ground`]): its chart on its first stake.
pub fn site_body(plan: WallPlan, name: &str) -> super::site::SiteBody {
    let origin = plan.stakes.first().copied().unwrap_or(0);
    let base = plan.ground.get(&origin).copied().unwrap_or(0);
    super::site::SiteBody {
        name: name.into(),
        preset: None,
        plan: super::plan::Plan::new(TOWER_KIT),
        chart: super::site::SiteChart {
            origin,
            turn: 0,
            base,
        },
        marked: BTreeMap::new(),
        scaffold: BTreeSet::new(),
        cleared: false,
        wall: Some(plan),
        bill: super::site::BILL_CEMENT,
        well: None,
        aqueduct: None,
        yard: None,
        shipyard: None,
        hangar: None,
    }
}

/// What changing a wall mid-build does (design 16): the new plan's line
/// re-traced, its new cells' ground read from `ground`, checked as a wall,
/// and its pieces diffed against the old by id; the built pieces no longer
/// on the line are marked to take down, a marked piece the new plan wants
/// back as it stands is kept. The new body and the diff.
#[allow(clippy::too_many_arguments)]
pub fn change(
    old: &super::site::SiteBody,
    new: &WallPlan,
    presets: &super::presets::Presets,
    tun: &Tunables,
    cells: &Cells,
    ground: &dyn Fn(u32) -> Option<u16>,
    standing: &BTreeMap<u64, Piece>,
    costs: &super::costs::CostTable,
) -> Result<(super::site::SiteBody, super::site::Diff), (WallRefusal, Vec<u32>)> {
    let line = trace(new);
    // The cells it already held keep their ground; new ones read the world.
    let kept = old
        .wall
        .as_ref()
        .map(|w| w.ground.clone())
        .unwrap_or_default();
    let known = |c: u32| kept.get(&c).copied().or_else(|| ground(c));
    check(new, tun, &line, &known, &|c| cells.pentagon(c))?;
    let mut plan = new.clone();
    plan.ground = kept;
    let plan = with_ground(&plan, &line, ground);
    let mut body = old.clone();
    body.wall = Some(plan);
    let old_pieces: Vec<Piece> = site_pieces(old, presets, tun, cells)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, p)| p)
        .collect();
    let new_pieces: Vec<Piece> = site_pieces(&body, presets, tun, cells)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, p)| p)
        .collect();
    let d = super::site::diff(&old_pieces, &new_pieces, standing, costs, tun);
    for p in &d.marked {
        body.marked.insert(p.id(), p.clone());
    }
    body.marked
        .retain(|pid, p| !new_pieces.iter().any(|n| n.id() == *pid && n == p));
    Ok((body, d))
}

#[cfg(test)]
mod tests;
