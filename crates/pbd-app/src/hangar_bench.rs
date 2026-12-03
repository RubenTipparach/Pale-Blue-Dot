//! A finished hangar's bench in the game (`vehicle-yards` design 15, tasks
//! 8.3 to 8.5): where each hangar's bench and apron are, whether the hangar
//! works, and Roll out, which takes a design's parts from the pack and
//! writes the aircraft's record through the durable path.
//!
//! The rules are the core's (`vehicle::aircraft::roll`); the records are
//! the save's aircraft file (`WorldSave::snapshot_aircraft`). A rolled-out
//! aircraft is a record parked on its hangar's apron: drawing and flying it
//! are task 6.2.

use crate::construction::Sites;
use crate::saves::WorldSave;
use pbd_core::building::Piece;
use pbd_core::building::hangar;
use pbd_core::building::presets::Presets;
use pbd_core::building::shipyard::Part;
use pbd_core::building::{site, yard};
use pbd_core::inventory::{Item, Slots};
use pbd_core::vehicle::aircraft::record::{
    AIRCRAFT_RECORD_VERSION, AircraftFile, AircraftRecord, Livery,
};
use pbd_core::vehicle::aircraft::roll::{self, Bay, Refused};
use pbd_core::vehicle::aircraft::{AircraftConfig, PlaneDesign};
use pbd_core::{DQuat, DVec3};
use std::collections::BTreeMap;

/// An aircraft's frame in the save.
pub const FRAME: &str = "planet:0";
/// How near an apron's middle a parked craft stands to hold it, metres.
pub const APRON_REACH_M: f64 = 8.0;

/// One hangar's bench as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Bench {
    pub site: u64,
    /// The bench piece's cell: its station record's cell.
    pub cell: u32,
    /// Every piece of the hangar is built.
    pub working: bool,
    /// The airship hangar's bench, not the hangar's.
    pub airship: bool,
    /// The doors' and the apron's middle cells, and the floor's layer.
    pub doors: u32,
    pub apron: u32,
    pub floor: u16,
}

impl Bench {
    /// The station record's cell and layer (`station::YARD_BENCH_LAYER`).
    pub fn station(&self) -> (u32, u16) {
        (self.cell, pbd_core::station::YARD_BENCH_LAYER)
    }

    /// Where a rolled-out craft parks, in the body's frame: the apron's
    /// middle at the floor's ground, its nose (+x) out of the doors, its
    /// up the planet's there.
    pub fn parking(&self) -> Option<(DVec3, DQuat)> {
        let up = pbd_core::cell_key::key_direction(self.apron)?.as_dvec3();
        let doors = pbd_core::cell_key::key_direction(self.doors)?.as_dvec3();
        let radius = f64::from(crate::planet::planet_radius())
            + f64::from(pbd_core::column::layer_altitude(usize::from(self.floor)));
        let out = up - doors;
        let nose = (out - up * out.dot(up)).try_normalize()?;
        let side = nose.cross(up);
        let turn = DQuat::from_mat3(&bevy::math::DMat3::from_cols(nose, up, side));
        Some((up * radius, turn.normalize()))
    }
}

/// Whether a yard site's every piece is built: the shipyard's rule
/// (`yard::working`).
fn working(s: &crate::construction::SiteShown, built: &BTreeMap<u64, Piece>) -> bool {
    let progress = site::progress(&s.charted, s.body.marked.len(), built);
    let stage = yard::stage(s.charted.iter().map(|(_, p)| p), built);
    yard::working(&s.body, &progress, stage).is_some()
}

/// Every hangar whose bench stands, by site.
pub fn benches(sites: &Sites, presets: &Presets, built: &BTreeMap<u64, Piece>) -> Vec<Bench> {
    let mut out = Vec::new();
    for (&id, s) in &sites.by_id {
        let Some(plan) = s.body.hangar.as_ref() else {
            continue;
        };
        let Some(spec) = presets.yard(&plan.preset).and_then(|p| p.hangar.as_ref()) else {
            continue;
        };
        let Some(laid) = hangar::plan_cells(&s.patch, spec, s.body.chart.origin, s.body.chart.turn)
            .and_then(|pc| hangar::lay(spec, &pc).ok())
        else {
            continue;
        };
        let Some(bench) = s
            .charted
            .iter()
            .map(|(_, p)| p)
            .find(|p| yard::part_of(p) == Some(Part::HangarBench) && site::is_built(built, p))
        else {
            continue;
        };
        let Some(&cell) = bench.shape.cells().first() else {
            continue;
        };
        let apron = &laid.layout.apron;
        let apron_mid = apron
            .get(apron.len() / 2)
            .copied()
            .unwrap_or_else(|| laid.layout.doors());
        out.push(Bench {
            site: id,
            cell,
            working: working(s, built),
            airship: spec.mast.is_some(),
            doors: laid.key(laid.layout.doors()),
            apron: laid.key(apron_mid),
            floor: plan.floor,
        });
    }
    out
}

/// What rolling out did: the pack after, and the record written.
#[derive(Debug)]
pub struct RolledOut {
    pub carried: Slots,
    pub record: AircraftRecord,
}

/// Roll `design` out of `bench` (`vehicle-yards` design 15): the core's
/// rule on the hangar and the pack, then the pack's line and the aircraft
/// file written through the durable path. If the file cannot be written
/// the pack goes back as it was.
pub fn roll_out(
    save: &mut WorldSave,
    config: &AircraftConfig,
    bench: &Bench,
    design: &PlaneDesign,
    livery: Livery,
    carried: &Slots,
) -> Result<RolledOut, Refused> {
    let file = save.aircraft.clone().unwrap_or(AircraftFile {
        version: AIRCRAFT_RECORD_VERSION,
        next_id: 1,
        aircraft: Vec::new(),
    });
    let (at, turn) = bench.parking().ok_or(Refused::Unfinished)?;
    let occupied = file
        .aircraft
        .iter()
        .any(|r| (DVec3::from(r.position) - at).length() < APRON_REACH_M);
    let bay = Bay {
        working: bench.working,
        occupied,
    };
    let have = |p: pbd_core::vehicle::aircraft::PlanePart| carried.count(Item::Good(p.good()));
    let bill = roll::check_roll(config, design, bay, &have)?;
    let mut after = carried.clone();
    for (part, n) in &bill {
        let taken = after.take_item(Item::Good(part.good()), *n as u16);
        debug_assert!(taken);
    }
    let id = file
        .next_id
        .max(file.aircraft.iter().map(|r| r.id + 1).max().unwrap_or(1));
    let record = AircraftRecord::plane(id, config, design, livery, FRAME, at, turn);
    let mut next = file.clone();
    next.aircraft.push(record.clone());
    next.aircraft.sort_by_key(|r| r.id);
    next.next_id = id + 1;
    if !save.record_pack(&after) {
        return Err(Refused::Unfinished);
    }
    if !save.snapshot_aircraft(&next) {
        save.record_pack(carried);
        return Err(Refused::Unfinished);
    }
    Ok(RolledOut {
        carried: after,
        record,
    })
}

#[cfg(test)]
mod tests;
