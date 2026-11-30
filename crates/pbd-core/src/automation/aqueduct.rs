//! Aqueducts (`early-automation` design 16): a channel carrying water
//! downhill from a source to an outlet, in wood or in stone, watering what
//! is at its outlet and floating goods down in little boats.
//!
//! **The trace.** Built like a town wall (`building::wall`): survey stakes
//! from the source to the outlet, each at the channel's bed layer where it
//! is driven, the cells between them by [`hex_line`] (never stored). The
//! bed falls evenly between two stakes and never runs below the ground.
//!
//! **The rules** ([`check`]): the channel never rises ("Runs uphill"), it
//! drops at least a layer every `grade_cells` (the water rule's range,
//! `liquid::RANGE`; "Too flat" at the cell where it would stop), a support
//! stands no taller than the build allows ("Too high"), and the gap between
//! two supports is no wider than the build spans ("Too wide").
//!
//! **The pieces** ([`pieces`]): a run in every cell, a pier (a trestle in
//! wood) at every support, an arch under each raised stone cell between
//! two piers. They are `piece` records struck on the building planner's
//! site path, the mallet for stone and a hammer for wood
//! (`building_costs.ron`'s `aqueducts`).
//!
//! **The water is drawn, never liquid cells**: it never enters the water
//! rule, so an aqueduct can never flood a save. It runs while the source
//! does, as far as the first gap or shut gate ([`wet_to`]).
//!
//! **Boats** ([`settle_boats`]) are settled with the chain in closed form:
//! the launches that fit in the elapsed time, each boat's place from its
//! launch and the flow; nothing is ticked per boat per frame.

use super::{Refused, give, room, take};
use crate::building::{Piece, Shape};
use crate::farming::water::Source;
use crate::inventory::{Item, Stack};
use crate::roads::planner::hex_line;
use crate::vehicle::hold::Hold;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One build's numbers (design 16.2).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BuildSettings {
    /// Supports at most this many cells apart.
    pub span_cells: u16,
    /// The bed at most this many layers over the ground at a support.
    pub max_height_layers: u16,
    pub max_cells: u16,
    /// Whether it burns in a wildfire.
    pub burns: bool,
}

/// `automation.ron`'s `aqueduct`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AqueductSettings {
    pub grade_cells: u16,
    pub boat_items: u16,
    pub flow_cells_per_s: f32,
    pub launch_s: f32,
    pub outlet_radius_cells: u16,
    pub outlet_max_cells: u16,
    pub wood: BuildSettings,
    pub stone: BuildSettings,
}

impl Default for AqueductSettings {
    fn default() -> Self {
        Self {
            grade_cells: 8,
            boat_items: 16,
            flow_cells_per_s: 0.5,
            launch_s: 4.0,
            outlet_radius_cells: 2,
            outlet_max_cells: 12,
            wood: BuildSettings {
                span_cells: 2,
                max_height_layers: 4,
                max_cells: 48,
                burns: true,
            },
            stone: BuildSettings {
                span_cells: 3,
                max_height_layers: 8,
                max_cells: 96,
                burns: false,
            },
        }
    }
}

impl AqueductSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.grade_cells == 0 || self.grade_cells > u16::from(crate::liquid::RANGE) {
            return Err(format!(
                "aqueduct.grade_cells must be from 1 to {}",
                crate::liquid::RANGE
            ));
        }
        if self.boat_items == 0 || self.outlet_max_cells == 0 {
            return Err("aqueduct: boat_items and outlet_max_cells must be at least 1".into());
        }
        for (name, v) in [
            ("aqueduct.flow_cells_per_s", self.flow_cells_per_s),
            ("aqueduct.launch_s", self.launch_s),
        ] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} must be above zero and finite, got {v}"));
            }
        }
        for (name, b) in [("wood", &self.wood), ("stone", &self.stone)] {
            if b.span_cells == 0 || b.max_height_layers == 0 || b.max_cells < 2 {
                return Err(format!(
                    "aqueduct.{name}: span and height at least 1, a run at least 2 cells"
                ));
            }
        }
        Ok(())
    }

    pub fn build(&self, build: Build) -> &BuildSettings {
        match build {
            Build::Wood => &self.wood,
            Build::Stone => &self.stone,
        }
    }
}

/// What an aqueduct is built of (design 16.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Build {
    /// A plank flume on timber trestles.
    Wood,
    /// A dressed-stone channel on piers and arches.
    Stone,
}

impl Build {
    /// The kit its pieces are of.
    pub fn kit(self) -> &'static str {
        match self {
            Build::Wood => WOOD_KIT,
            Build::Stone => STONE_KIT,
        }
    }

    pub fn of_kit(kit: &str) -> Option<Build> {
        match kit {
            WOOD_KIT => Some(Build::Wood),
            STONE_KIT => Some(Build::Stone),
            _ => None,
        }
    }
}

pub const WOOD_KIT: &str = "aqueduct-wood";
pub const STONE_KIT: &str = "aqueduct-stone";

/// A piece of an aqueduct (design 16.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Part {
    /// The channel in its cell: its bed layer and the water drawn in it.
    Run,
    /// A pier (stone) or a trestle (wood) from the ground up to the bed.
    Pier,
    /// A stone arch's spandrel under the bed between two piers.
    Arch,
}

impl Part {
    pub fn id(self) -> &'static str {
        match self {
            Part::Run => "run",
            Part::Pier => "pier",
            Part::Arch => "arch",
        }
    }
}

/// A stake: a turn of the trace, and the bed's layer there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Stake {
    pub cell: u32,
    pub layer: u16,
}

/// An aqueduct set out on a site (a `building-site` record's `aqueduct`):
/// its build, its stakes from the source to the outlet, and each line
/// cell's ground when it was set out.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AqueductPlan {
    pub build: Build,
    pub stakes: Vec<Stake>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ground: BTreeMap<u32, u16>,
}

impl AqueductPlan {
    pub fn new(build: Build) -> Self {
        Self {
            build,
            stakes: Vec::new(),
            ground: BTreeMap::new(),
        }
    }

    /// Drive a stake at the end of the line: refused on the cell of the
    /// last.
    pub fn drive(&mut self, stake: Stake) -> bool {
        if self.stakes.last().is_some_and(|s| s.cell == stake.cell) {
            return false;
        }
        self.stakes.push(stake);
        true
    }

    /// The source's cell and the outlet's.
    pub fn ends(&self) -> Option<(u32, u32)> {
        Some((self.stakes.first()?.cell, self.stakes.last()?.cell))
    }
}

/// The line's cells from the source to the outlet, each once.
pub fn trace(plan: &AqueductPlan) -> Vec<u32> {
    trace_with(plan, &hex_line)
}

pub fn trace_with(plan: &AqueductPlan, line: &dyn Fn(u32, u32) -> Vec<u32>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for w in plan.stakes.windows(2) {
        for c in line(w[0].cell, w[1].cell) {
            if out.last() != Some(&c) {
                out.push(c);
            }
        }
    }
    if plan.stakes.len() == 1 {
        out.push(plan.stakes[0].cell);
    }
    out
}

/// The bed's layer in each line cell: falling evenly from each stake's to
/// the next's (rounded down toward the lower), raised to the ground where
/// the ground is higher. `line` is [`trace`]'s; the stakes' cells are on it.
pub fn bed(
    plan: &AqueductPlan,
    line: &[u32],
    ground: &dyn Fn(u32) -> Option<u16>,
) -> Vec<Option<u16>> {
    let mut beds: Vec<Option<u16>> = vec![None; line.len()];
    let mut at = 0usize;
    for w in plan.stakes.windows(2) {
        let (a, b) = (w[0], w[1]);
        let Some(end) = line[at..].iter().position(|&c| c == b.cell).map(|k| at + k) else {
            break;
        };
        let n = (end - at).max(1) as i32;
        for (j, slot) in beds[at..=end].iter_mut().enumerate() {
            let (la, lb) = (i32::from(a.layer), i32::from(b.layer));
            let v = la + ((lb - la) * j as i32).div_euclid(n);
            *slot = Some(v.max(0) as u16);
        }
        at = end;
    }
    if plan.stakes.len() == 1
        && let Some(slot) = beds.first_mut()
    {
        *slot = Some(plan.stakes[0].layer);
    }
    for (i, c) in line.iter().enumerate() {
        if let (Some(b), Some(g)) = (beds[i], ground(*c)) {
            beds[i] = Some(b.max(g));
        }
    }
    beds
}

/// One line cell as checked: its cell, ground, bed, and whether a support
/// stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub cell: u32,
    pub ground: Option<u16>,
    pub bed: u16,
    pub support: bool,
}

impl Cut {
    /// Layers between the ground and the bed.
    pub fn height(&self) -> u16 {
        self.ground.map_or(0, |g| self.bed.saturating_sub(g))
    }
}

/// Check an aqueduct's trace (design 16.3): the first failure and the line
/// cells it is on, or each cell cut with its supports. `ground` is the
/// ground's first air layer in a cell, `None` where no support can stand
/// (water, or a cell off the chart).
pub fn check(
    plan: &AqueductPlan,
    s: &AqueductSettings,
    line: &[u32],
    ground: &dyn Fn(u32) -> Option<u16>,
) -> Result<Vec<Cut>, (Refused, Vec<u32>)> {
    let b = s.build(plan.build);
    if plan.stakes.len() < 2 || line.len() < 2 {
        return Err((Refused::Short, Vec::new()));
    }
    if line.len() > usize::from(b.max_cells) {
        return Err((Refused::TooLong, Vec::new()));
    }
    let (first, last) = (line[0], line[line.len() - 1]);
    if ground(first).is_none() || ground(last).is_none() {
        return Err((Refused::Short, vec![first, last]));
    }
    let beds = bed(plan, line, ground);
    let mut cuts: Vec<Cut> = Vec::with_capacity(line.len());
    let mut level_run = 1u16;
    for (i, &cell) in line.iter().enumerate() {
        let Some(here) = beds[i] else {
            return Err((Refused::Short, vec![cell]));
        };
        if let Some(prev) = cuts.last() {
            if here > prev.bed {
                return Err((Refused::RunsUphill, vec![cell]));
            }
            if here == prev.bed {
                level_run += 1;
                if level_run > s.grade_cells {
                    return Err((Refused::TooFlat, vec![cell]));
                }
            } else {
                level_run = 1;
            }
        }
        cuts.push(Cut {
            cell,
            ground: ground(cell),
            bed: here,
            support: false,
        });
    }
    // Supports: the gap between two held cells (on the ground, or on a
    // support) is at most `span_cells`, and both ends are held; each
    // support as far on as it may stand.
    let span = usize::from(b.span_cells);
    let mut last: Option<usize> = None;
    let mut i = 0;
    while i < cuts.len() {
        if cuts[i].ground.is_some() && cuts[i].height() == 0 {
            last = Some(i);
            i += 1;
            continue;
        }
        let must = match last {
            None => true,
            Some(l) => i - l >= span || i + 1 == cuts.len(),
        };
        if !must {
            i += 1;
            continue;
        }
        let lo = last.map_or(0, |l| l + 1);
        let Some(k) = (lo..=i).rev().find(|&k| cuts[k].ground.is_some()) else {
            return Err((Refused::TooWide, vec![cuts[i].cell]));
        };
        if cuts[k].height() > b.max_height_layers {
            return Err((Refused::TooHigh, vec![cuts[k].cell]));
        }
        cuts[k].support = true;
        last = Some(k);
        i = k + 1;
    }
    Ok(cuts)
}

/// The aqueduct's pieces (design 16.5), in the order they are built: the
/// supports first, then the arches, then the runs from the source on, so
/// the channel goes up on standing piers.
pub fn pieces(build: Build, cuts: &[Cut]) -> Vec<Piece> {
    let kit = build.kit();
    let mut supports = Vec::new();
    let mut arches = Vec::new();
    let mut runs = Vec::new();
    for c in cuts {
        let g = c.ground.unwrap_or(c.bed);
        if c.support && c.height() > 0 {
            supports.push(Piece::new(
                kit,
                Shape::Aqueduct {
                    cell: c.cell,
                    base: g,
                    top: c.bed,
                    part: Part::Pier,
                },
            ));
        } else if build == Build::Stone && c.height() > 0 {
            arches.push(Piece::new(
                kit,
                Shape::Aqueduct {
                    cell: c.cell,
                    base: c.bed - 1,
                    top: c.bed,
                    part: Part::Arch,
                },
            ));
        }
        runs.push(Piece::new(
            kit,
            Shape::Aqueduct {
                cell: c.cell,
                base: c.bed,
                top: c.bed + 1,
                part: Part::Run,
            },
        ));
    }
    supports.into_iter().chain(arches).chain(runs).collect()
}

/// How far the water runs down the line, in cells from the source: to the
/// first run piece not standing (a gap, a burnt plank), or through the
/// first shut gate's cell and no further; nothing with no source.
pub fn wet_to(source: Option<Source>, standing: &[bool], gate_shut: &[bool]) -> usize {
    if source.is_none() {
        return 0;
    }
    for (i, &up) in standing.iter().enumerate() {
        if !up {
            return i;
        }
        if gate_shut.get(i).copied().unwrap_or(false) {
            return i + 1;
        }
    }
    standing.len()
}

/// The source a head cell draws from (design 16.3): a turning noria beside
/// it; a river, lake or sea cell beside it at the channel's level or above;
/// a well beside it. `river` is the water beside the head, if any, with
/// whether it is the sea; the first of these found is the source.
pub fn source_of(noria: bool, well: bool, water: Option<bool>) -> Option<Source> {
    if noria || well {
        return Some(Source::Fresh);
    }
    water.map(|sea| if sea { Source::Salt } else { Source::Fresh })
}

// ---- Boats (design 16.4) ---------------------------------------------------

/// A boat in the channel: the cells it has come from the head, and its
/// cargo (none: an empty boat floating to the outlet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boat {
    pub at: f32,
    pub cargo: Option<Stack>,
}

/// The boats in a channel and the next moment a launch may be: the world
/// side of an aqueduct, settled with its chain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boats {
    pub boats: Vec<Boat>,
    pub next_launch_s: f64,
}

/// What a boats' settle did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoatsSettled {
    pub launched: u32,
    pub arrived: u32,
    /// Items put in the outlet's bin.
    pub delivered: u32,
}

/// The boat good.
pub fn boat_item() -> Item {
    Item::Good(crate::goods::Good::by_code("aqueduct-boat").expect("the aqueduct boat good"))
}

/// The loader end of a settle: its store (boats and their cargo) and its
/// cell's place on the line, cells from the head.
pub struct Loading<'a> {
    pub store: &'a mut Hold,
    pub at: u16,
}

/// The outlet end: the bin under the unloader (where the cargo goes) and
/// the unloader's own store (where the empty boats stack).
pub struct Unloading<'a> {
    pub bin: &'a mut Hold,
    pub boats: &'a mut Hold,
}

/// Settle a channel's boats between world seconds `from_s` and `to_s`
/// (design 16.4): while water runs as far as `wet` cells of `len`, the
/// boats float on at `flow_cells_per_s`; the loader puts one stack of one
/// kind (up to `boat_items`) into a boat from its store at most once every
/// `launch_s`, each launch at its own moment in the span; at the outlet the
/// unloader takes each boat's cargo into the bin as far as it has room and
/// stacks the empty boat. A full bin holds the boats where they are, and
/// nothing is lost. Closed form: a launch is a moment, a boat's place a
/// multiplication.
#[allow(clippy::too_many_arguments)]
pub fn settle_boats(
    s: &AqueductSettings,
    boats: &mut Boats,
    loader: Option<Loading>,
    unloader: Option<Unloading>,
    len: u16,
    wet: u16,
    from_s: f64,
    to_s: f64,
) -> BoatsSettled {
    let mut out = BoatsSettled::default();
    let dt = (to_s - from_s).max(0.0);
    let flow = f64::from(s.flow_cells_per_s);
    let end = f32::from(len);
    let cap = f32::from(wet.min(len));
    if wet == 0 {
        // No water: nothing floats and nothing is launched.
        boats.next_launch_s = boats.next_launch_s.max(to_s);
        return out;
    }
    for b in &mut boats.boats {
        if b.at < cap {
            b.at = (b.at + (flow * dt) as f32).min(cap);
        }
    }
    if let Some(Loading { store, at }) = loader
        && f32::from(at) < cap
    {
        let boat = boat_item();
        let mut t = boats.next_launch_s.max(from_s);
        while t < to_s && super::count(store, boat) > 0 {
            // One stack of one kind: the first slot that is not a boat.
            let Some(first) = store
                .slots
                .iter()
                .flatten()
                .find(|st| st.item != boat)
                .map(|st| st.item)
            else {
                break;
            };
            let n = take(
                store,
                first,
                u32::from(s.boat_items.min(first.stack_limit())),
            );
            take(store, boat, 1);
            let moved = (flow * (to_s - t).max(0.0)) as f32;
            boats.boats.push(Boat {
                at: (f32::from(at) + moved).min(cap),
                cargo: Some(Stack::new(first, n as u16)),
            });
            out.launched += 1;
            t += f64::from(s.launch_s);
        }
        boats.next_launch_s = t.max(boats.next_launch_s);
    }
    if let Some(Unloading { bin, boats: dock }) = unloader
        && wet >= len
    {
        let boat = boat_item();
        let mut keep = Vec::new();
        // The furthest boat first: they queue in the order they came.
        boats.boats.sort_by(|a, b| b.at.total_cmp(&a.at));
        for mut b in std::mem::take(&mut boats.boats) {
            if b.at + 1e-4 < end {
                keep.push(b);
                continue;
            }
            if let Some(cargo) = b.cargo {
                let fit = room(bin, cargo.item).min(u32::from(cargo.count));
                give(bin, cargo.item, fit);
                out.delivered += fit;
                let left = cargo.count - fit as u16;
                b.cargo = (left > 0).then_some(Stack::new(cargo.item, left));
            }
            if b.cargo.is_none() && room(dock, boat) > 0 {
                give(dock, boat, 1);
                out.arrived += 1;
            } else {
                keep.push(b);
            }
        }
        keep.sort_by(|a, b| b.at.total_cmp(&a.at));
        boats.boats = keep;
    }
    out
}

/// A boat's place on the line `seconds` after its launch from cell `at`,
/// for drawing between settles: the same multiplication the settle makes.
pub fn boat_at(s: &AqueductSettings, at: f32, seconds: f64, wet: u16) -> f32 {
    (at + (f64::from(s.flow_cells_per_s) * seconds.max(0.0)) as f32).min(f32::from(wet))
}

/// The record an aqueduct's boats are kept in, at its site's id: written by
/// the settle. Each boat's place and cargo (in the save's stack text, which
/// the caller writes and reads), and the next launch.
pub const BOATS_KIND: &str = "aqueduct-boats";
pub const BOATS_SCHEMA: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct BoatsBody {
    pub boats: Vec<(f32, String)>,
    pub next_launch_s: f64,
}
