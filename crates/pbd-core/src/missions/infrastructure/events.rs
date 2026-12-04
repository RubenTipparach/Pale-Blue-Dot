//! The infrastructure tree's events, read off the game's own rules
//! (`infrastructure-missions` 3.1, 3.3, 3.5 and 3.6).
//!
//! Each function here is the one rule for what a happening counts as: the
//! host's systems call it with what they decided (a paved cell, a finished
//! wall, the power's nodes and networks, a settled chain) and raise what it
//! returns as the missions' events. Nothing here decides the world; it only
//! names what the world's rules already did.

use super::super::{Happened, Kind};
use crate::power::{Networks, Node, NodeKind};
use std::collections::{BTreeMap, BTreeSet};

// ---- Roads (3.1) ---------------------------------------------------------------

/// The most road cells one look walks: a road longer than this still counts,
/// from the part of it nearest the cell paved.
pub const ROAD_WALK: usize = 20_000;

/// The road cells joined to `from` through `road`, `from` itself among them.
fn component(
    from: u32,
    road: &dyn Fn(u32) -> bool,
    neighbours: &dyn Fn(u32) -> Vec<u32>,
) -> BTreeSet<u32> {
    let mut seen = BTreeSet::from([from]);
    let mut edge = vec![from];
    while let Some(c) = edge.pop() {
        if seen.len() >= ROAD_WALK {
            break;
        }
        for n in neighbours(c) {
            if road(n) && seen.insert(n) {
                edge.push(n);
            }
        }
    }
    seen
}

/// What a road touches: the towns whose footprint is beside one of its
/// cells, and whether a building's door opens on one of them.
fn touches(
    cells: &BTreeSet<u32>,
    neighbours: &dyn Fn(u32) -> Vec<u32>,
    town_of: &dyn Fn(u32) -> Option<u32>,
    door: &dyn Fn(u32) -> bool,
) -> (BTreeSet<u32>, bool) {
    let mut towns = BTreeSet::new();
    let mut at_door = false;
    for &c in cells {
        at_door |= door(c);
        towns.extend(town_of(c));
        for n in neighbours(c) {
            towns.extend(town_of(n));
        }
    }
    (towns, at_door)
}

/// What paving `paved` counts (design 3.1), with `road` saying which cells
/// are paved road now (`paved` among them):
///
/// - `pave towns`, once, when this cell joins one road to two towns' footprints
///   that no road beside it joined before ("Town to town");
/// - `pave street`, when the road through this cell runs from a building's
///   door to a town: the road's cells when this cell first joins them, one
///   for each cell paved on it after ("A street to the door").
pub fn paved(
    paved: u32,
    road: &dyn Fn(u32) -> bool,
    neighbours: &dyn Fn(u32) -> Vec<u32>,
    town_of: &dyn Fn(u32) -> Option<u32>,
    door: &dyn Fn(u32) -> bool,
) -> Vec<Happened> {
    let after = component(paved, road, neighbours);
    let (towns, at_door) = touches(&after, neighbours, town_of, door);
    // The roads beside it before it was paved.
    let without = |c: u32| c != paved && road(c);
    let mut before: Vec<(BTreeSet<u32>, bool)> = Vec::new();
    let mut walked: BTreeSet<u32> = BTreeSet::new();
    for n in neighbours(paved) {
        if !without(n) || walked.contains(&n) {
            continue;
        }
        let part = component(n, &without, neighbours);
        walked.extend(part.iter().copied());
        before.push(touches(&part, neighbours, town_of, door));
    }
    let mut out = Vec::new();
    if towns.len() >= 2 && before.iter().all(|(t, _)| t.len() < 2) {
        out.push(Happened::new(Kind::Pave, "towns", 1));
    }
    if at_door && !towns.is_empty() {
        let was = before.iter().any(|(t, d)| *d && !t.is_empty());
        let n = if was { 1 } else { after.len() as u32 };
        out.push(Happened::new(Kind::Pave, "street", n));
    }
    out
}

// ---- Town walls (3.3) ----------------------------------------------------------

/// Whether `anchor` stands inside the closed ring through `ring` (unit
/// directions, in order): the ring seen flat from over the anchor, and the
/// anchor's point counted by its winding.
pub fn inside_ring(ring: &[glam::Vec3], anchor: glam::Vec3) -> bool {
    let a = anchor.normalize_or_zero();
    if ring.len() < 3 || a == glam::Vec3::ZERO {
        return false;
    }
    let (u, v) = a.any_orthonormal_pair();
    let mut flat = Vec::with_capacity(ring.len());
    for p in ring {
        let d = p.dot(a);
        // Past a quarter turn the ring cannot hold the anchor.
        if d <= 0.0 {
            return false;
        }
        let q = *p / d;
        flat.push(glam::Vec2::new(q.dot(u), q.dot(v)));
    }
    let mut inside = false;
    let mut j = flat.len() - 1;
    for i in 0..flat.len() {
        let (pi, pj) = (flat[i], flat[j]);
        if (pi.y > 0.0) != (pj.y > 0.0) && 0.0 < (pj.x - pi.x) * (0.0 - pi.y) / (pj.y - pi.y) + pi.x
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// What a finished town wall counts (design 3.3): `build wall-gate` for a
/// wall raised with its gate, and `build walled` for a closed ring with a
/// gate round a town's anchor (`ring` its stakes' directions).
pub fn wall_raised(
    plan: &crate::building::wall::WallPlan,
    ring: &[glam::Vec3],
    towns: &[glam::Vec3],
) -> Vec<Happened> {
    let mut out = Vec::new();
    if plan.gate.is_none() {
        return out;
    }
    out.push(Happened::new(Kind::Build, "wall-gate", 1));
    if plan.closed && towns.iter().any(|t| inside_ring(ring, *t)) {
        out.push(Happened::new(Kind::Build, "walled", 1));
    }
    out
}

// ---- Power (3.5) ---------------------------------------------------------------

/// How far a pole must be from its mill for "String a line", in cells
/// (`early-power` design 2: "a mill joined to a pole 12 cells away").
pub const LINE_CELLS: u16 = 12;

/// What the power's watch has seen this opening, so each thing counts once.
#[derive(Clone, Debug, Default)]
pub struct PowerWatch {
    serial: Option<u64>,
    nodes: BTreeSet<u64>,
    poles: BTreeSet<u64>,
    lines: BTreeSet<u64>,
    sluices: BTreeMap<u64, bool>,
    driven: BTreeSet<u64>,
    wh: f64,
}

/// What the power stands at now, as the watch reads it.
pub struct PowerLook<'a> {
    /// The world's opening: a new one starts the watch again.
    pub serial: u64,
    pub nodes: &'a [Node],
    pub networks: &'a Networks,
    /// Whether a mill's sluice is open.
    pub sluice_open: &'a dyn Fn(u64) -> bool,
    /// Whether it is night at the mill.
    pub night: &'a dyn Fn(u32) -> bool,
    pub neighbours: &'a dyn Fn(u32) -> Vec<u32>,
    /// Each station driven now (fitted, or on a windmill's floor), by its
    /// record id, with its `drive` name (`power::drive_name`).
    pub driven: &'a [(u64, &'static str)],
}

/// The Power branch's events since the last look (`early-power` design 2):
/// `rise windmill` and `flow water-mill` for a windmill or a water mill set
/// (placing either is refused off a rise or off moving water), `pole` for
/// each pole first joined to a water mill's line, `line` for a mill first
/// joined to a pole [`LINE_CELLS`] or more away, `sluice` for a sluice shut
/// at night, `drive <name>` for each station first seen driven. The first
/// look in an opening counts nothing.
pub fn power_seen(watch: &mut PowerWatch, look: &PowerLook) -> Vec<Happened> {
    let first = watch.serial != Some(look.serial);
    if first {
        *watch = PowerWatch {
            serial: Some(look.serial),
            ..Default::default()
        };
    }
    let mut out = Vec::new();
    let say = |out: &mut Vec<Happened>, h: Happened| {
        if !first {
            out.push(h);
        }
    };
    for n in look.nodes {
        if watch.nodes.insert(n.id) {
            match n.kind {
                NodeKind::Windmill => say(&mut out, Happened::new(Kind::Rise, "windmill", 1)),
                NodeKind::Mill => say(&mut out, Happened::new(Kind::Flow, "water-mill", 1)),
                NodeKind::Wheel => say(&mut out, Happened::new(Kind::Flow, "water-wheel", 1)),
                _ => {}
            }
        }
    }
    let live: BTreeSet<u64> = look.nodes.iter().map(|n| n.id).collect();
    watch.nodes.retain(|id| live.contains(id));
    let mills: Vec<&Node> = look
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Mill)
        .collect();
    let net_of = |id: u64| look.networks.network(id);
    for pole in look.nodes.iter().filter(|n| n.kind == NodeKind::Pole) {
        let Some(net) = net_of(pole.id) else { continue };
        if mills.iter().any(|m| net_of(m.id) == Some(net)) && watch.poles.insert(pole.id) {
            say(&mut out, Happened::new(Kind::Pole, "pole", 1));
        }
    }
    for mill in &mills {
        if watch.lines.contains(&mill.id) {
            continue;
        }
        let Some(net) = net_of(mill.id) else { continue };
        let poles: Vec<&Node> = look
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Pole && net_of(n.id) == Some(net))
            .collect();
        if poles.is_empty() {
            continue;
        }
        let near = crate::power::within(mill.cell, LINE_CELLS - 1, &look.neighbours);
        if poles.iter().any(|p| !near.contains_key(&p.cell)) {
            watch.lines.insert(mill.id);
            say(&mut out, Happened::new(Kind::Line, "line", 1));
        }
    }
    for mill in &mills {
        let open = (look.sluice_open)(mill.id);
        let was = watch.sluices.insert(mill.id, open);
        if was == Some(true) && !open && (look.night)(mill.cell) {
            say(&mut out, Happened::new(Kind::Sluice, "sluice", 1));
        }
    }
    for &(id, name) in look.driven {
        if watch.driven.insert(id) {
            say(&mut out, Happened::new(Kind::Drive, name, 1));
        }
    }
    let driven: BTreeSet<u64> = look.driven.iter().map(|d| d.0).collect();
    watch.driven.retain(|id| driven.contains(id));
    out
}

/// `power kwh` for what the water mills made over `seconds` at `kw`
/// (design 2, "Make power"): whole kWh, the rest kept for the next tick.
pub fn power_made(watch: &mut PowerWatch, kw: f32, seconds: f64) -> Option<Happened> {
    if !(kw.is_finite() && seconds.is_finite()) || kw <= 0.0 || seconds <= 0.0 {
        return None;
    }
    watch.wh += f64::from(kw) * seconds / 3.6;
    let kwh = (watch.wh / 1000.0).floor();
    if kwh < 1.0 {
        return None;
    }
    watch.wh -= kwh * 1000.0;
    Some(Happened::new(Kind::Power, "kwh", kwh as u32))
}

/// What `jobs` of `recipe` made at a station count (design 3.5, 3.6): `grind
/// <input>` for each good the windmill ground; `auto ground` for what a
/// windmill made on its own, `auto gravel` for what a mixer did, by the
/// goods made. `on_its_own` is a standing order's work, not the player's.
pub fn station_made(recipe: &crate::station::Recipe, jobs: u32, on_its_own: bool) -> Vec<Happened> {
    let mut out = Vec::new();
    if jobs == 0 {
        return out;
    }
    let station = recipe.station.code;
    if station == "windmill" {
        // What went in (`grind wheat`) and what came out (`grind
        // feed-mash`, `early-power` "Fittings").
        for &(item, n) in recipe.inputs.iter().chain(&recipe.outputs) {
            out.push(Happened::new(
                Kind::Grind,
                super::super::item_code(item),
                u32::from(n) * jobs,
            ));
        }
    }
    let made: u32 = recipe
        .outputs
        .iter()
        .map(|(_, n)| u32::from(*n))
        .sum::<u32>()
        * jobs;
    if on_its_own && made > 0 {
        match station {
            "windmill" => out.push(Happened::new(Kind::Auto, "ground", made)),
            "mixer" => out.push(Happened::new(Kind::Auto, "gravel", made)),
            _ => {}
        }
    }
    out
}

/// `auto boat` for the goods boats unloaded, `auto belt` for the goods a
/// belt carried, `auto watered` for the cells first watered by a noria or an
/// aqueduct, `auto aqueduct` for an aqueduct's cells raised: each by its
/// count, none for nought.
pub fn auto(what: &str, count: u32) -> Option<Happened> {
    (count > 0).then(|| Happened::new(Kind::Auto, what, count))
}

/// The daylight switches' and the pens' watch (design 3.6): `auto dusk` when
/// a daylight switch that stood open by day closes at dusk, `auto fed` once
/// a world day that a pen is kept fed and watered by its pieces.
#[derive(Clone, Debug, Default)]
pub struct AutoWatch {
    fed_day: Option<u64>,
}

/// `auto dusk` for each switch that was open and now closes (`was` and `now`
/// each switch's closed state; one missing from `was` is new and counts
/// nothing).
pub fn dusk(was: &BTreeMap<u64, bool>, now: &BTreeMap<u64, bool>) -> Option<Happened> {
    let n = now
        .iter()
        .filter(|(id, on)| **on && was.get(id) == Some(&false))
        .count() as u32;
    auto("dusk", n)
}

/// `auto fed` on the first look of each world day that a pen's cells are fed
/// and watered with no hand on them; the first look in an opening only
/// marks its day.
pub fn fed(watch: &mut AutoWatch, day: u64, fed: bool) -> Option<Happened> {
    match watch.fed_day {
        None => {
            watch.fed_day = Some(day);
            None
        }
        Some(d) if d == day => None,
        Some(_) => {
            watch.fed_day = Some(day);
            fed.then(|| Happened::new(Kind::Auto, "fed", 1))
        }
    }
}

#[cfg(test)]
mod tests;
