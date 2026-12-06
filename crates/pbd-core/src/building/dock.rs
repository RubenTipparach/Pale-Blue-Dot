//! The shipyard's dock and its water (`vehicle-yards` design 11, point 2;
//! the owner, 2026-12-03: "Ok fix it. Make shipyard good"; and design 16:
//! "water must fill before the doors open, so we should have a system that
//! gradually lets water in, and before a ship can be built the player must
//! pump water out, or use some kind of mechanical power (windmill or
//! watermill) to pump out water"). The caisson gate is a wall to the water
//! rule (`liquid`) until it swings open; the pump house lets the sea in
//! through the gate's sluices a metered few cells a second ([`fill`]),
//! opens the gate only on a full basin, and pumps the basin dry only while
//! something works the pump: a hand at it, or a mechanical source's share
//! ([`PumpDrive`]). By hand (design 17) the player holds F at the pump
//! house and each stroke lifts a set part of a layer out over the gate
//! ([`stroke_cells`], [`hand_stroke`]). One rule for single player and the
//! server.
//!
//! The dock's state is never stored: it is read from what the pump house
//! was last told (the dock's record, [`Works`]) and the water in the basin
//! ([`Water`]), so it cannot disagree with the cells.

use super::shipyard::{Laid, ShipyardPlan, YardPreset};
use crate::liquid::{Cell, Grid};
use crate::locale::{Localized, tr};
use crate::terrain::Material;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The dock's record kind: one a shipyard site, its id the site's.
pub const DOCK_KIND: &str = "shipyard-dock";
pub const DOCK_SCHEMA: u32 = 1;

/// What the pump house was last told. Saved, so a variant is never renamed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Works {
    /// The gate shut, its sluices shut, the pump still.
    #[default]
    Shut,
    /// The gate's sluices open: the sea comes in, metered (design 16).
    Flood,
    /// The gate swung open.
    Open,
    /// The gate shut and the pump running.
    Drain,
}

impl Works {
    /// Whether water crosses the gate by the water rule's own flow: only
    /// through its open mouth. The sluices are metered ([`fill`]), so a
    /// flooding dock's gate still holds (design 16).
    pub fn passes(self) -> bool {
        self == Works::Open
    }
}

/// The dock's record body. No record reads as `Dock::default()`: shut, the
/// gantry parked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Dock {
    pub works: Works,
    /// The gantry crane's place, centimetres along its rails and across
    /// the dock (`building::gantry`); none is parked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gantry_cm: Option<[i32; 2]>,
    /// The hook's height above the basin's floor, centimetres (design 21);
    /// none hangs it at the top, where a record from before kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gantry_hook_cm: Option<i32>,
}

/// The basin's water: its cells from the floor up to the sea's level, and
/// how many hold water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Water {
    pub wet: usize,
    pub cells: usize,
}

impl Water {
    /// Counted from each basin cell's material.
    pub fn of(materials: impl IntoIterator<Item = Material>) -> Self {
        materials
            .into_iter()
            .fold(Water { wet: 0, cells: 0 }, |w, m| Water {
                wet: w.wet + usize::from(m.is_water()),
                cells: w.cells + 1,
            })
    }

    pub fn full(self) -> bool {
        self.cells > 0 && self.wet >= self.cells
    }

    pub fn dry(self) -> bool {
        self.wet == 0
    }
}

/// The dock's five states (design 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Dry,
    Flooding,
    Flooded,
    Draining,
    GateOpen,
}

impl State {
    pub fn key(self) -> &'static str {
        match self {
            State::Dry => "dock.state.dry",
            State::Flooding => "dock.state.flooding",
            State::Flooded => "dock.state.flooded",
            State::Draining => "dock.state.draining",
            State::GateOpen => "dock.state.gate_open",
        }
    }

    pub fn text(self) -> Localized {
        tr(self.key())
    }
}

/// The state from the works and the water: an open gate is open; a full
/// basin flooded; with the sluices open and the basin not full, flooding;
/// otherwise an empty basin dry, and a part-full one draining while the
/// pump runs and flooding otherwise.
pub fn state(works: Works, water: Water) -> State {
    match works {
        Works::Open => State::GateOpen,
        _ if water.full() => State::Flooded,
        Works::Flood => State::Flooding,
        _ if water.dry() => State::Dry,
        Works::Drain => State::Draining,
        _ => State::Flooding,
    }
}

/// What the pump house panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Flood,
    Drain,
    OpenGate,
    ShutGate,
}

impl Action {
    pub const ALL: [Action; 4] = [
        Action::Flood,
        Action::Drain,
        Action::OpenGate,
        Action::ShutGate,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Action::Flood => "dock.action.flood",
            Action::Drain => "dock.action.drain",
            Action::OpenGate => "dock.action.open",
            Action::ShutGate => "dock.action.shut",
        }
    }

    pub fn text(self) -> Localized {
        tr(self.key())
    }
}

/// Why the pump house will not do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refused {
    /// The yard is not finished (decision 10): its gate and pump do nothing.
    Unfinished,
    /// The caisson gate is not built: nothing holds the sea out.
    GateFirst,
    /// A dock wall is not built: nothing holds the basin's water in.
    WallsFirst,
    GateOpen,
    Flooded,
    ShutFirst,
    Dry,
    FloodFirst,
    Shut,
    /// A ship is being built in the dock (`vehicle-yards` design 18): it
    /// is not flooded round the ghosts of its layers.
    ShipUnbuilt,
}

impl Refused {
    pub fn key(self) -> &'static str {
        match self {
            Refused::Unfinished => "dock.refused.unfinished",
            Refused::GateFirst => "shipyard.refused.gate_first",
            Refused::WallsFirst => "dock.refused.walls_first",
            Refused::GateOpen => "dock.refused.gate_open",
            Refused::Flooded => "dock.refused.flooded",
            Refused::ShutFirst => "dock.refused.shut_first",
            Refused::Dry => "dock.refused.dry",
            Refused::FloodFirst => "dock.refused.flood_first",
            Refused::Shut => "dock.refused.shut",
            Refused::ShipUnbuilt => "dock.refused.ship_unbuilt",
        }
    }

    pub fn text(self) -> Localized {
        tr(self.key())
    }
}

/// The works after `action`, or why not: Flood with the gate shut and the
/// basin not full; Drain with the gate shut and water in it; Open only when
/// the basin is level with the sea; Shut only an open gate. Nothing works
/// while the pump is not ready ([`pump_ready`]).
pub fn act(working: bool, works: Works, water: Water, action: Action) -> Result<Works, Refused> {
    if !working {
        return Err(Refused::Unfinished);
    }
    let open = works == Works::Open;
    match action {
        Action::Flood if open => Err(Refused::GateOpen),
        Action::Flood if water.full() => Err(Refused::Flooded),
        Action::Flood => Ok(Works::Flood),
        Action::Drain if open => Err(Refused::ShutFirst),
        Action::Drain if water.dry() => Err(Refused::Dry),
        Action::Drain => Ok(Works::Drain),
        Action::OpenGate if open => Err(Refused::GateOpen),
        Action::OpenGate if !water.full() => Err(Refused::FloodFirst),
        Action::OpenGate => Ok(Works::Open),
        Action::ShutGate if !open => Err(Refused::Shut),
        Action::ShutGate => Ok(Works::Shut),
    }
}

/// Whether a shipyard's pump house works yet (owner, 2026-12-04: "pump
/// house should totally work without having to finish the whole thing"):
/// once it stands, with what the water physically needs: the gate that
/// holds the sea out, and every dock wall that holds the basin in. The rest
/// of the yard (keel blocks, rails, office, scaffolding) does not matter
/// to the pump. The first piece missing, or `Ok`. `pieces` are the yard's
/// charted pieces, `built` the world's.
pub fn pump_ready<'a>(
    pieces: impl IntoIterator<Item = &'a super::Piece>,
    built: &std::collections::BTreeMap<u64, super::Piece>,
) -> Result<(), Refused> {
    use super::shipyard::Part;
    let (mut house, mut gate, mut walls) = (false, true, true);
    for p in pieces {
        let up = super::site::is_built(built, p);
        match super::yard::part_of(p) {
            Some(Part::PumpHouse) => house |= up,
            Some(Part::Gate) => gate &= up,
            Some(Part::DockWall) => walls &= up,
            _ => {}
        }
    }
    if !house {
        Err(Refused::Unfinished)
    } else if !gate {
        Err(Refused::GateFirst)
    } else if !walls {
        Err(Refused::WallsFirst)
    } else {
        Ok(())
    }
}

/// The basin's water cells, `(cell, layer)`: every basin cell from the
/// floor up to the sea's first air layer (exclusive).
pub fn basin_cells(preset: &YardPreset, plan: &ShipyardPlan, laid: &Laid) -> Vec<(u32, u16)> {
    let floor = preset.floor(plan.sea);
    laid.basin()
        .into_iter()
        .flat_map(|k| (floor..plan.sea).map(move |l| (k, l)))
        .collect()
}

/// How far under the basin's floor the pump reaches, layers (design 23):
/// a hole dug in the floor holds water the pump lifts too.
pub const SUMP_LAYERS: u16 = 8;

/// The cells under the basin's floor the pump also lifts (design 23): every
/// basin cell from `SUMP_LAYERS` under the floor to the floor (exclusive).
/// Solid there is ground; only the water in a hole is taken. Not counted in
/// the basin's own [`Water`]: a dock is full by its basin alone.
pub fn sump_cells(preset: &YardPreset, plan: &ShipyardPlan, laid: &Laid) -> Vec<(u32, u16)> {
    let floor = preset.floor(plan.sea);
    let low = floor.saturating_sub(SUMP_LAYERS);
    laid.basin()
        .into_iter()
        .flat_map(|k| (low..floor).map(move |l| (k, l)))
        .collect()
}

/// The basin's water with its sump's (design 23): full by the basin alone,
/// and dry only with the holes under its floor dry too, so a draining dock
/// keeps pumping until they are.
pub fn with_sump(basin: Water, sump_wet: usize) -> Water {
    if basin.dry() && sump_wet > 0 && basin.cells > 1 {
        Water {
            wet: sump_wet.min(basin.cells - 1),
            cells: basin.cells,
        }
    } else {
        basin
    }
}

/// The cells the pump takes next, at most `n` of the `wet` ones: the
/// highest layer first ("deepest last"), in key order within a layer.
pub fn pump(wet: impl IntoIterator<Item = (u32, u16)>, n: usize) -> Vec<(u32, u16)> {
    let mut wet: Vec<(u32, u16)> = wet.into_iter().collect();
    wet.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    wet.truncate(n);
    wet
}

/// How many cells the pump takes over `dt` seconds, carrying the part of a
/// cell left over in `carry`.
pub fn pumped(rate: f32, dt: f32, carry: &mut f32) -> usize {
    *carry += rate.max(0.0) * dt.max(0.0);
    let n = carry.floor();
    *carry -= n;
    n as usize
}

/// The cells the sluices fill next, at most `n` of the `dry` ones: the
/// lowest layer first, in key order within a layer, so the basin fills
/// from its floor as water poured in would (design 16).
pub fn fill(dry: impl IntoIterator<Item = (u32, u16)>, n: usize) -> Vec<(u32, u16)> {
    let mut dry: Vec<(u32, u16)> = dry.into_iter().collect();
    dry.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    dry.truncate(n);
    dry
}

/// What works a dock's pump now (design 16, 17): a hand at its handle (the
/// player holding F at the pump house) and the strokes it landed this
/// frame, and the share, 0 to 1, of whatever mechanical source drives it.
/// The source is not this module's business: today nothing feeds the
/// share, and the mill's wooden shafts and gearboxes (`early-power`) will
/// connect to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PumpDrive {
    pub hand: bool,
    pub strokes: u32,
    pub share: f32,
}

/// The pump's rates from the yard preset: the hand strokes that lift one
/// basin layer, and cells a second with a mechanical source's whole share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PumpRates {
    pub hand_strokes_per_layer: u32,
    pub powered: f32,
}

/// How many cells a second the powered pump takes for `drive`: the powered
/// rate by its share; none without one. The hand works by strokes
/// ([`stroke_cells`]), not by a rate.
pub fn pump_rate(rates: PumpRates, drive: PumpDrive) -> f32 {
    let share = if drive.share.is_finite() {
        drive.share.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (rates.powered * share).max(0.0)
}

/// The water one hand stroke lifts out, cells (design 17): one basin
/// layer's `layer_cells` over the strokes a layer takes. None for no layer
/// or no strokes set.
pub fn stroke_cells(layer_cells: usize, strokes_per_layer: u32) -> f32 {
    if strokes_per_layer == 0 {
        return 0.0;
    }
    layer_cells as f32 / strokes_per_layer as f32
}

/// How many whole cells `strokes` hand strokes lift, `per_stroke` each,
/// carrying the part of a cell left over in `carry`.
pub fn stroked(strokes: u32, per_stroke: f32, carry: &mut f32) -> usize {
    *carry += per_stroke.max(0.0) * strokes as f32;
    // A hair over, so a layer's strokes summed in f32 lift its last cell.
    let n = (*carry + 1e-4).floor();
    *carry = (*carry - n).max(0.0);
    n as usize
}

/// Whether a hand stroke may work the pump, and the works after it
/// (design 17): never with the gate open to the sea (it would only refill)
/// or a dry basin; otherwise the pump is draining, the sluices shut.
pub fn hand_stroke(working: bool, works: Works, water: Water) -> Result<Works, Refused> {
    if !working {
        Err(Refused::Unfinished)
    } else if works == Works::Open {
        Err(Refused::ShutFirst)
    } else if water.dry() {
        Err(Refused::Dry)
    } else {
        Ok(Works::Drain)
    }
}

/// The hand pump's lever (design 17, the owner: "hold pump to squeeze the
/// pump down, let go of F for the lever to go up and press F again to push
/// it down"): `down` from 0 (up) to 1 (down). Held, an armed lever goes
/// down over `down_s` and lands a stroke at the bottom; held on there it
/// does nothing more. Let go, it rises over `rise_s` and is armed again, so
/// a press before it is fully up pushes down from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PumpLever {
    pub down: f32,
    pub armed: bool,
}

impl Default for PumpLever {
    fn default() -> Self {
        PumpLever {
            down: 0.0,
            armed: true,
        }
    }
}

impl PumpLever {
    /// One frame of `dt` s; whether a stroke landed (the lever reached the
    /// bottom).
    pub fn step(&mut self, held: bool, dt: f32, down_s: f32, rise_s: f32) -> bool {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if !held {
            self.armed = true;
            self.down = (self.down - dt / rise_s.max(1e-3)).max(0.0);
            return false;
        }
        if !self.armed {
            return false;
        }
        self.down = (self.down + dt / down_s.max(1e-3)).min(1.0);
        if self.down >= 1.0 {
            self.armed = false;
            return true;
        }
        false
    }
}

/// How full the basin is, 0 to 1, by layers holding water out of `layers`:
/// the panel's gauge.
pub fn gauge(wet_layers: usize, layers: usize) -> f32 {
    if layers == 0 {
        0.0
    } else {
        (wet_layers.min(layers) as f32) / layers as f32
    }
}

/// How many layers of the basin hold any water: what the pump's readout
/// says ("Water 5 layers").
pub fn wet_layers(wet: impl IntoIterator<Item = (u32, u16)>) -> usize {
    wet.into_iter()
        .map(|(_, l)| l)
        .collect::<BTreeSet<u16>>()
        .len()
}

/// Whether the panel says the pump needs working: told to drain, water
/// left, and nothing working it.
pub fn needs_work(works: Works, water: Water, rates: PumpRates, drive: PumpDrive) -> bool {
    works == Works::Drain && !water.dry() && !drive.hand && pump_rate(rates, drive) <= 0.0
}

/// An edge between two cells, in one order.
pub fn edge(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// The layers a barrier holds water across, `lo..hi` (half-open): a dock
/// wall's or the gate's own drawn span, from the basin's floor layer up to
/// the coping's (design 11, "Only the dock's own layers are walled").
pub type Span = (u16, u16);

/// The closed edges, by cell pair ([`edge`]), each with the layers it holds:
/// one structure the water rule, the build's flood and the mesher all read.
pub type Closed = BTreeMap<(u32, u32), Span>;

/// A dock's walls' and gate's span: the basin's floor layer up to the
/// coping's (exclusive), as the wall is drawn.
pub fn dock_span(preset: &YardPreset, plan: &ShipyardPlan) -> Span {
    (preset.floor(plan.sea), preset.top(plan.sea))
}

/// Close `e` across `span`, joined with what already closes it there.
pub fn close(closed: &mut Closed, e: (u32, u32), span: Span) {
    closed
        .entry(e)
        .and_modify(|s| *s = (s.0.min(span.0), s.1.max(span.1)))
        .or_insert(span);
}

/// Whether water crosses between cells `a` and `b` at `layer`: not across a
/// closed edge inside its span. Above or below the span the edge is open
/// ground, as any other.
pub fn crosses(closed: &Closed, a: u32, b: u32, layer: usize) -> bool {
    closed.is_empty()
        || closed
            .get(&edge(a, b))
            .is_none_or(|&(lo, hi)| layer < usize::from(lo) || layer >= usize::from(hi))
}

/// The gate's edges a dock closes now, across `span`: all of them while the
/// gate stands and its works do not let water through; none otherwise.
pub fn closed_edges(
    laid: &Laid,
    gate_built: bool,
    works: Works,
    span: Span,
) -> Vec<((u32, u32), Span)> {
    if !gate_built || works.passes() {
        return Vec::new();
    }
    laid.gate_edges()
        .into_iter()
        .map(|(a, b)| (edge(a, b), span))
        .collect()
}

/// A water grid with edges taken out: the rule sees no neighbour across a
/// closed edge inside its span. `key` names the cell (the column) and the
/// layer a grid id is in.
pub struct Gated<'a, G, K: Fn(u32) -> (u32, usize)> {
    pub grid: &'a mut G,
    pub closed: &'a Closed,
    pub key: K,
}

impl<G: Grid, K: Fn(u32) -> (u32, usize)> Grid for Gated<'_, G, K> {
    fn cell(&self, at: u32) -> Cell {
        self.grid.cell(at)
    }
    fn set(&mut self, at: u32, cell: Cell) {
        self.grid.set(at, cell);
    }
    fn around(&self, at: u32) -> [Option<u32>; 8] {
        let (here, layer) = (self.key)(at);
        self.grid
            .around(at)
            .map(|n| n.filter(|&n| crosses(self.closed, here, (self.key)(n).0, layer)))
    }
    fn sea(&self, at: u32) -> bool {
        self.grid.sea(at)
    }
}

#[cfg(test)]
mod tests;
