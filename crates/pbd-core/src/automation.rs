//! Early automation (`early-automation`): what the mills can run on their
//! own. A powered station with a standing order takes its inputs from the
//! hopper over it and drops what it makes into the bin beside it; chutes
//! and short powered belts carry a bin's goods to a hopper; a noria lifts a
//! river into a flume that waters the tilled cells round its end; a fish
//! trap catches small fish; a daylight switch and a lever decide what the
//! line runs; a hired hand works a hand station by day; an electric fence
//! turns predators away; and an aqueduct carries water downhill, and goods
//! in little boats ([`aqueduct`]).
//!
//! ONE rule for single player and the server (design 9): no Bevy here. The
//! host (the server in multiplayer) is the only caller that writes.
//!
//! - **The pieces are blocks** an edit placed ([`placed_of`]), their record
//!   id their cell and layer as a station's is. What they hold is a store
//!   record of the chest's kind ([`crate::chest::CHEST_KIND`]), sized by the
//!   piece ([`slots_of`]).
//! - **The joins are derived** ([`layout`]): which hopper is over which
//!   station, which bin beside it, what a chute or a belt pours from and
//!   into, and the chains those joins make. Never saved. A chain's id is the
//!   smallest record id in it.
//! - **A chain settles, it does not stream** ([`settle`], design 8): every
//!   `settle_s`, when a piece of it is opened, and when its network's share
//!   moves. A settle works out from the elapsed time how many whole jobs ran
//!   and how many items moved, in closed form, and the caller writes it as
//!   one journal line for the chain. It moves goods from what the slots hold
//!   at that moment, so what a player took since is never put back, and it
//!   never writes a field the player wrote (a standing order, a lever).

use crate::inventory::{Item, Stack};
use crate::records::{Record, Records};
use crate::station::{Recipe, record_id};
use crate::terrain::Material;
use crate::vehicle::hold::Hold;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub mod aqueduct;

/// The shipped `assets/config/automation.ron`.
pub const AUTOMATION_RON: &str = include_str!("../../../assets/config/automation.ron");

// ---- The tunables (design 11) ----------------------------------------------

/// A chute (design 2 A2, 3).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChuteSettings {
    pub items_per_s: f32,
    /// A bin pours into a hopper this many cells away at most.
    pub reach_cells: u16,
    /// At least this many layers lower for each 2 cells.
    pub drop_layers: u16,
}

/// The noria and its flume (A4).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NoriaSettings {
    pub lift_layers: u16,
    pub flume_cells: u16,
    pub water_radius_cells: u16,
    pub max_cells: u16,
}

/// The fish trap (A6).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FishTrapSettings {
    pub secs_per_fish: f32,
    pub slots: u16,
}

/// The hired hand (A8).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HiredHandSettings {
    pub wage_coins_per_day: u32,
    pub from_hour: f32,
    pub to_hour: f32,
}

/// The electric fence (A9).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FenceSettings {
    pub draw_kw_per_cell: f32,
    pub wake_cells: u16,
    pub scare_s: f32,
}

/// The saw bench (A3).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SawBenchSettings {
    pub draw_kw: f32,
}

/// A powered belt (design 17).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BeltSettings {
    pub items_per_s: f32,
    pub draw_kw_per_cell: f32,
    pub max_cells: u16,
    /// It rises at most one layer for this many cells.
    pub rise_per_cells: u16,
}

/// `assets/config/automation.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationSettings {
    /// World seconds between a chain's settles.
    pub settle_s: f32,
    pub hopper_slots: u16,
    pub bin_slots: u16,
    pub chute: ChuteSettings,
    pub noria: NoriaSettings,
    pub fish_trap: FishTrapSettings,
    pub hired_hand: HiredHandSettings,
    pub fence: FenceSettings,
    pub saw_bench: SawBenchSettings,
    pub belt: BeltSettings,
    pub aqueduct: aqueduct::AqueductSettings,
}

impl Default for AutomationSettings {
    fn default() -> Self {
        Self {
            settle_s: 10.0,
            hopper_slots: 4,
            bin_slots: 8,
            chute: ChuteSettings {
                items_per_s: 2.0,
                reach_cells: 2,
                drop_layers: 1,
            },
            noria: NoriaSettings {
                lift_layers: 2,
                flume_cells: 3,
                water_radius_cells: 2,
                max_cells: 12,
            },
            fish_trap: FishTrapSettings {
                secs_per_fish: 600.0,
                slots: 6,
            },
            hired_hand: HiredHandSettings {
                wage_coins_per_day: 3,
                from_hour: 6.0,
                to_hour: 18.0,
            },
            fence: FenceSettings {
                draw_kw_per_cell: 0.05,
                wake_cells: 4,
                scare_s: 20.0,
            },
            saw_bench: SawBenchSettings { draw_kw: 2.0 },
            belt: BeltSettings {
                items_per_s: 2.0,
                draw_kw_per_cell: 0.1,
                max_cells: 12,
                rise_per_cells: 2,
            },
            aqueduct: aqueduct::AqueductSettings::default(),
        }
    }
}

impl AutomationSettings {
    /// The shipped file, parsed and checked.
    pub fn shipped() -> Self {
        let s: Self = ron::from_str(AUTOMATION_RON).expect("automation.ron parses");
        s.validate().expect("automation.ron is valid");
        s
    }

    /// The shipped file, read once.
    pub fn get() -> &'static Self {
        static SHIPPED: std::sync::OnceLock<AutomationSettings> = std::sync::OnceLock::new();
        SHIPPED.get_or_init(Self::shipped)
    }

    /// Every count at least 1, every rate and time positive and finite,
    /// `from_hour` before `to_hour`, `grade_cells` within the water rule's
    /// range.
    pub fn validate(&self) -> Result<(), String> {
        let positive = |name: &str, v: f32| {
            if v.is_finite() && v > 0.0 {
                Ok(())
            } else {
                Err(format!("{name} must be above zero and finite, got {v}"))
            }
        };
        let count = |name: &str, v: u32| {
            if v >= 1 {
                Ok(())
            } else {
                Err(format!("{name} must be at least 1"))
            }
        };
        positive("settle_s", self.settle_s)?;
        count("hopper_slots", u32::from(self.hopper_slots))?;
        count("bin_slots", u32::from(self.bin_slots))?;
        if usize::from(
            self.hopper_slots
                .max(self.bin_slots)
                .max(self.fish_trap.slots),
        ) > crate::vehicle::hold::HOLD_MAX
        {
            return Err(format!(
                "a store holds at most {} slots",
                crate::vehicle::hold::HOLD_MAX
            ));
        }
        positive("chute.items_per_s", self.chute.items_per_s)?;
        count("chute.reach_cells", u32::from(self.chute.reach_cells))?;
        count("chute.drop_layers", u32::from(self.chute.drop_layers))?;
        let n = &self.noria;
        count("noria.lift_layers", u32::from(n.lift_layers))?;
        count("noria.flume_cells", u32::from(n.flume_cells))?;
        count("noria.max_cells", u32::from(n.max_cells))?;
        positive("fish_trap.secs_per_fish", self.fish_trap.secs_per_fish)?;
        count("fish_trap.slots", u32::from(self.fish_trap.slots))?;
        let h = &self.hired_hand;
        count("hired_hand.wage_coins_per_day", h.wage_coins_per_day)?;
        if !(h.from_hour.is_finite()
            && h.to_hour.is_finite()
            && 0.0 <= h.from_hour
            && h.from_hour < h.to_hour
            && h.to_hour <= 24.0)
        {
            return Err("hired_hand: from_hour must come before to_hour, within the day".into());
        }
        positive("fence.draw_kw_per_cell", self.fence.draw_kw_per_cell)?;
        count("fence.wake_cells", u32::from(self.fence.wake_cells))?;
        positive("fence.scare_s", self.fence.scare_s)?;
        positive("saw_bench.draw_kw", self.saw_bench.draw_kw)?;
        positive("belt.items_per_s", self.belt.items_per_s)?;
        positive("belt.draw_kw_per_cell", self.belt.draw_kw_per_cell)?;
        count("belt.max_cells", u32::from(self.belt.max_cells))?;
        count("belt.rise_per_cells", u32::from(self.belt.rise_per_cells))?;
        self.aqueduct.validate()
    }
}

// ---- The pieces ------------------------------------------------------------

/// What an automation block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Over a station: what it takes its inputs from.
    Hopper,
    /// Beside a station: what it drops into.
    Bin,
    /// A wooden trough from a bin down to a hopper.
    Chute,
    /// A lifting wheel on a river.
    Noria,
    /// A cell of the noria's flume.
    Flume,
    /// A hopper over a pen's feed: it keeps the herd fed.
    FeedHopper,
    /// A wicker trap in moving water.
    FishTrap,
    /// A switch on the line: on at dusk, off at dawn.
    DaylightSwitch,
    /// A lever on the line: the player's switch.
    Lever,
    /// A cell of electric fence (Survival worlds only).
    Fence,
    /// A cell of powered belt.
    Belt,
    /// A belt's motor, on the line.
    BeltDrive,
    /// An aqueduct's loader: boats and their cargo go in, boats go out.
    Loader,
    /// An aqueduct's unloader at the outlet.
    Unloader,
    /// A gate on an aqueduct: shut, it stops the run past it.
    Gate,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::Hopper,
        Kind::Bin,
        Kind::Chute,
        Kind::Noria,
        Kind::Flume,
        Kind::FeedHopper,
        Kind::FishTrap,
        Kind::DaylightSwitch,
        Kind::Lever,
        Kind::Fence,
        Kind::Belt,
        Kind::BeltDrive,
        Kind::Loader,
        Kind::Unloader,
        Kind::Gate,
    ];

    /// The block it is.
    pub fn material(self) -> Material {
        match self {
            Kind::Hopper => Material::Hopper,
            Kind::Bin => Material::Bin,
            Kind::Chute => Material::Chute,
            Kind::Noria => Material::Noria,
            Kind::Flume => Material::Flume,
            Kind::FeedHopper => Material::FeedHopper,
            Kind::FishTrap => Material::FishTrap,
            Kind::DaylightSwitch => Material::DaylightSwitch,
            Kind::Lever => Material::Lever,
            Kind::Fence => Material::ElectricFence,
            Kind::Belt => Material::Belt,
            Kind::BeltDrive => Material::BeltDrive,
            Kind::Loader => Material::AqueductLoader,
            Kind::Unloader => Material::AqueductUnloader,
            Kind::Gate => Material::AqueductGate,
        }
    }

    /// Whether goods are poured into it from above, by a chute or a belt.
    pub fn takes_goods(self) -> bool {
        matches!(self, Kind::Hopper | Kind::FeedHopper | Kind::Loader)
    }
}

/// The automation piece a block is, if it is one.
pub fn kind_of(material: Material) -> Option<Kind> {
    Kind::ALL.into_iter().find(|k| k.material() == material)
}

/// How many slots a store block holds: a hopper's, a bin's, a feed
/// hopper's, a fish trap's, a loader's and an unloader's; `None` for a
/// block that holds nothing.
pub fn slots_of(s: &AutomationSettings, material: Material) -> Option<usize> {
    Some(usize::from(match kind_of(material)? {
        Kind::Hopper | Kind::FeedHopper | Kind::Loader => s.hopper_slots,
        Kind::Bin | Kind::Unloader => s.bin_slots,
        Kind::FishTrap => s.fish_trap.slots,
        _ => return None,
    }))
}

/// One placed piece: its record id ([`record_id`]), cell, layer and kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Placed {
    pub id: u64,
    pub cell: u32,
    pub layer: u16,
    pub kind: Kind,
}

impl Placed {
    pub fn new(cell: u32, layer: u16, kind: Kind) -> Self {
        Self {
            id: record_id(cell, layer),
            cell,
            layer,
            kind,
        }
    }
}

/// Every automation piece an edit placed, in record-id order.
pub fn placed_of(edits: &crate::edits::Edits) -> Vec<Placed> {
    let mut out: Vec<Placed> = edits
        .all()
        .into_iter()
        .filter_map(|e| kind_of(e.material).map(|k| Placed::new(e.cell, e.layer, k)))
        .collect();
    out.sort();
    out
}

/// A station that may take a standing order: its record id, cell, layer
/// and block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationAt {
    pub id: u64,
    pub cell: u32,
    pub layer: u16,
    pub material: Material,
}

/// Every station block an edit placed, in record-id order.
pub fn stations_of(edits: &crate::edits::Edits) -> Vec<StationAt> {
    let mut out: Vec<StationAt> = edits
        .all()
        .into_iter()
        .filter(|e| crate::station::station_of(e.material).is_some_and(|r| r.max_jobs > 0))
        .map(|e| StationAt {
            id: record_id(e.cell, e.layer),
            cell: e.cell,
            layer: e.layer,
            material: e.material,
        })
        .collect();
    out.sort_by_key(|s| s.id);
    out
}

/// How a station is driven (design 1), for a standing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// The windmill's sails: its own share of the wind.
    Wind,
    /// A motor on the line: its network's share.
    Electric,
    /// A hired hand, by day, at hand speed.
    Hand,
}

/// How a station may run on its own: the windmill on the wind, the saw
/// bench on the line, a grinder or a mixer worked by a hired hand. Every
/// other station is the player's (design 4).
pub fn drive_of(material: Material) -> Option<Drive> {
    match material {
        Material::Windmill => Some(Drive::Wind),
        Material::SawBench => Some(Drive::Electric),
        Material::Grinder | Material::Mixer => Some(Drive::Hand),
        _ => None,
    }
}

// ---- Why a piece stands still, and why it was refused -----------------------

/// What a piece's panel and the eye on it say (design 1, 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    HopperEmpty,
    BinFull,
    NoPower,
    NoWind,
    NoWater,
    SaltWater,
    NoBoats,
    GateShut,
    TrapFull,
    WagesDue,
    Watered,
    /// No standing order set.
    Idle,
}

impl Status {
    /// Its key in the locale file.
    pub fn key(self) -> &'static str {
        match self {
            Status::Running => "automation.status.running",
            Status::HopperEmpty => "automation.status.hopper_empty",
            Status::BinFull => "automation.status.bin_full",
            Status::NoPower => "automation.status.no_power",
            Status::NoWind => "automation.status.no_wind",
            Status::NoWater => "automation.status.no_water",
            Status::SaltWater => "automation.status.salt_water",
            Status::NoBoats => "automation.status.no_boats",
            Status::GateShut => "automation.status.gate_shut",
            Status::TrapFull => "automation.status.trap_full",
            Status::WagesDue => "automation.status.wages_due",
            Status::Watered => "automation.status.watered",
            Status::Idle => "automation.status.idle",
        }
    }

    pub fn text(self) -> crate::locale::Localized {
        crate::locale::tr(self.key())
    }
}

/// Why a piece was not placed, or an aqueduct's trace refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A chute with no bin beside it.
    NoBin,
    /// A chute with no hopper in reach.
    NoHopper,
    /// A chute that would run level or uphill.
    NotDownhill,
    /// A belt or an aqueduct longer than it may be.
    TooLong,
    /// A belt rising faster than a layer in `rise_per_cells`.
    TooSteep,
    /// An aqueduct whose next cell is higher than the last: "Runs uphill".
    RunsUphill,
    /// An aqueduct on one level for longer than `grade_cells`: "Too flat".
    TooFlat,
    /// A support taller than its build allows: "Too high".
    TooHigh,
    /// A gap between supports wider than its build spans.
    TooWide,
    /// An aqueduct with fewer than two stakes, or a cell off the known
    /// ground.
    Short,
    /// Not a lever or a gate.
    NoSwitch,
    /// A fence in an Explorer world.
    SurvivalOnly,
}

impl Refused {
    pub fn key(self) -> &'static str {
        match self {
            Refused::NoBin => "automation.refused.no_bin",
            Refused::NoHopper => "automation.refused.no_hopper",
            Refused::NotDownhill => "automation.refused.not_downhill",
            Refused::TooLong => "automation.refused.too_long",
            Refused::TooSteep => "automation.refused.too_steep",
            Refused::RunsUphill => "automation.refused.runs_uphill",
            Refused::TooFlat => "automation.refused.too_flat",
            Refused::TooHigh => "automation.refused.too_high",
            Refused::TooWide => "automation.refused.too_wide",
            Refused::Short => "automation.refused.short",
            Refused::NoSwitch => "automation.refused.no_switch",
            Refused::SurvivalOnly => "automation.refused.survival_only",
        }
    }

    pub fn text(self) -> crate::locale::Localized {
        crate::locale::tr(self.key())
    }
}

// ---- Stores ----------------------------------------------------------------

/// How many of `item` a store holds.
pub fn count(store: &Hold, item: Item) -> u32 {
    store
        .slots
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| u32::from(s.count))
        .sum()
}

/// How many more of `item` fit in a store.
pub fn room(store: &Hold, item: Item) -> u32 {
    let limit = u32::from(item.stack_limit());
    store
        .slots
        .iter()
        .map(|s| match s {
            None => limit,
            Some(s) if s.item == item => u32::from(s.room()),
            Some(_) => 0,
        })
        .sum()
}

/// Put `n` of `item` in a store, onto its own stacks first, then the first
/// empty slots: what did not fit.
pub fn give(store: &mut Hold, item: Item, mut n: u32) -> u32 {
    for slot in store.slots.iter_mut().flatten() {
        if n == 0 {
            break;
        }
        if slot.item == item {
            let k = n.min(u32::from(slot.room()));
            slot.count += k as u16;
            n -= k;
        }
    }
    for slot in store.slots.iter_mut() {
        if n == 0 {
            break;
        }
        if slot.is_none() {
            let k = n.min(u32::from(item.stack_limit()));
            *slot = Some(Stack::new(item, k as u16));
            n -= k;
        }
    }
    n
}

/// Take up to `n` of `item` from a store, last slot first: how many were
/// taken.
pub fn take(store: &mut Hold, item: Item, n: u32) -> u32 {
    let mut left = n;
    for slot in store.slots.iter_mut().rev() {
        if left == 0 {
            break;
        }
        if let Some(s) = slot
            && s.item == item
        {
            let k = left.min(u32::from(s.count));
            s.count -= k as u16;
            left -= k;
            if s.count == 0 {
                *slot = None;
            }
        }
    }
    n - left
}

/// Pour up to `max` items from one store into another, slot by slot from
/// the first, each only as far as it fits: how many moved.
pub fn pour(from: &mut Hold, to: &mut Hold, max: u32) -> u32 {
    let mut moved = 0;
    for i in 0..from.slots.len() {
        if moved >= max {
            break;
        }
        let Some(stack) = from.slots[i] else {
            continue;
        };
        let k = (max - moved)
            .min(u32::from(stack.count))
            .min(room(to, stack.item));
        if k == 0 {
            continue;
        }
        give(to, stack.item, k);
        let left = stack.count - k as u16;
        from.slots[i] = (left > 0).then_some(Stack::new(stack.item, left));
        moved += k;
    }
    moved
}

// ---- The standing order (design 6) -----------------------------------------

/// The record a station's standing order is kept in, at the station's id:
/// the player's own field, which a settle never writes.
pub const ORDER_KIND: &str = "standing-order";
pub const ORDER_SCHEMA: u32 = 1;

/// A standing order: the recipe the station runs on its own, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct OrderBody {
    pub recipe: Option<String>,
}

/// The record a station's work on its order is kept in, at its id: the
/// recipe seconds worked toward the next job, written by the settle.
pub const WORK_KIND: &str = "order-work";
pub const WORK_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct OrderWork {
    pub carry_s: f64,
}

/// A station's standing order as the records hold it.
pub fn order_of(records: &Records, id: u64) -> Option<String> {
    records
        .get(ORDER_KIND, id)
        .and_then(|r| r.read::<OrderBody>())
        .and_then(|b| b.recipe)
}

pub fn order_record(id: u64, recipe: Option<&str>) -> Record {
    Record::of(
        ORDER_KIND,
        id,
        ORDER_SCHEMA,
        &OrderBody {
            recipe: recipe.map(str::to_string),
        },
    )
}

pub fn work_of(records: &Records, id: u64) -> OrderWork {
    records
        .get(WORK_KIND, id)
        .and_then(|r| r.read::<OrderWork>())
        .unwrap_or_default()
}

pub fn work_record(id: u64, work: &OrderWork) -> Record {
    Record::of(WORK_KIND, id, WORK_SCHEMA, work)
}

/// Set a station's standing order, the rule the host and the server both
/// decide `Request::Order` with: `recipe` must be one of the station's own
/// and the station must be one that runs on its own.
pub fn set_order(
    material: Material,
    cell: u32,
    layer: u16,
    recipe: Option<&Recipe>,
) -> Result<Record, OrderRefused> {
    let row = crate::station::station_of(material).ok_or(OrderRefused::NoStation)?;
    if drive_of(material).is_none() {
        return Err(OrderRefused::NotPowered);
    }
    if let Some(r) = recipe
        && r.station.code != crate::station::makes(row.code)
    {
        return Err(OrderRefused::NotHere);
    }
    Ok(order_record(
        record_id(cell, layer),
        recipe.map(|r| r.code.as_str()),
    ))
}

/// Why a standing order was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderRefused {
    NoStation,
    /// A station with no wind, line or hired hand to run it.
    NotPowered,
    /// A recipe made at another station.
    NotHere,
}

/// What one settle of a station's order did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ran {
    pub jobs: u32,
    /// Recipe seconds toward the next job, kept for the next settle.
    pub carry_s: f64,
    pub status: Status,
}

/// One settle of a standing order (design 6): `work_s` recipe seconds were
/// worked in the elapsed time (its speed times its share times the world
/// seconds), on top of `carry_s` from before. While the hopper holds the
/// inputs and the bin has room for the outputs, each whole job's inputs
/// leave the hopper and its outputs reach the bin. A job is a division, not
/// a step: the jobs the time allows, the inputs allow and the room allows,
/// the least of the three. A station that stops (hopper short, bin full)
/// keeps no carry: it was not working.
pub fn run_order(
    recipe: &Recipe,
    work_s: f64,
    carry_s: f64,
    hopper: &mut Hold,
    bin: &mut Hold,
) -> Ran {
    let secs = f64::from(recipe.secs).max(1e-6);
    let worked = carry_s.max(0.0) + work_s.max(0.0);
    let by_time = (worked / secs + 1e-9).floor().max(0.0) as u32;
    let by_input = recipe
        .inputs
        .iter()
        .map(|&(item, n)| count(hopper, item) / u32::from(n.max(1)))
        .min()
        .unwrap_or(u32::MAX);
    // Room for whole jobs' outputs: each output's room over its count, the
    // least, as one division; a bin shared by two outputs is checked again
    // as the jobs are given.
    let by_room = recipe
        .outputs
        .iter()
        .map(|&(item, n)| room(bin, item) / u32::from(n.max(1)))
        .min()
        .unwrap_or(u32::MAX);
    let mut jobs = by_time.min(by_input).min(by_room);
    // Two outputs share the empty slots: give job by job past the first
    // division, so nothing is ever given that does not fit.
    let mut done = 0;
    while done < jobs {
        let mut trial = bin.clone();
        if recipe
            .outputs
            .iter()
            .any(|&(item, n)| give(&mut trial, item, u32::from(n)) > 0)
        {
            jobs = done;
            break;
        }
        for &(item, n) in &recipe.inputs {
            take(hopper, item, u32::from(n));
        }
        *bin = trial;
        done += 1;
    }
    let short_in = recipe
        .inputs
        .iter()
        .any(|&(item, n)| count(hopper, item) < u32::from(n));
    let full = recipe
        .outputs
        .iter()
        .any(|&(item, n)| room(bin, item) < u32::from(n));
    let status = if jobs < by_time && full {
        Status::BinFull
    } else if jobs < by_time && short_in {
        Status::HopperEmpty
    } else if full {
        Status::BinFull
    } else if short_in {
        Status::HopperEmpty
    } else {
        Status::Running
    };
    let carry_s = if status == Status::Running {
        worked - f64::from(jobs) * secs
    } else {
        0.0
    };
    Ran {
        jobs,
        carry_s,
        status,
    }
}

// ---- Chutes (A2) -----------------------------------------------------------

/// Whether a chute may pour from a bin into a hopper `cells` away and
/// `drop` layers lower (design 2 A2): at most `reach_cells`, and at least
/// `drop_layers` lower for each 2 cells (so a bin beside a hopper, or right
/// over it, needs one layer).
pub fn chute_fits(s: &ChuteSettings, cells: u16, drop: i32) -> Result<(), Refused> {
    if cells > s.reach_cells {
        return Err(Refused::NoHopper);
    }
    let need = i32::from(s.drop_layers) * i32::from(cells.div_ceil(2).max(1));
    if drop < need {
        return Err(Refused::NotDownhill);
    }
    Ok(())
}

/// Items a flow of `items_per_s` moves in `elapsed_s` on top of `carry`
/// (a fraction of an item from before): the whole items, and the carry
/// left. Closed form: one multiplication.
pub fn flow_items(items_per_s: f32, elapsed_s: f64, carry: f64) -> (u32, f64) {
    let total = carry.max(0.0) + f64::from(items_per_s.max(0.0)) * elapsed_s.max(0.0);
    let whole = (total + 1e-9).floor();
    (whole as u32, (total - whole).max(0.0))
}

// ---- Belts (design 17) -----------------------------------------------------

/// Whether a belt run whose cells stand at `layers` (from the bin's end to
/// the hopper's) may be laid: at most `max_cells`, never a step of more than
/// a layer, and rising at most one layer in `rise_per_cells` cells over its
/// length from the first cell.
pub fn belt_fits(s: &BeltSettings, layers: &[u16]) -> Result<(), Refused> {
    if layers.len() > usize::from(s.max_cells) {
        return Err(Refused::TooLong);
    }
    let Some(&first) = layers.first() else {
        return Ok(());
    };
    for (i, w) in layers.windows(2).enumerate() {
        if w[1] > w[0] + 1 {
            return Err(Refused::TooSteep);
        }
        let rise = i32::from(w[1]) - i32::from(first);
        let allowed = (i as i32 + 2) / i32::from(s.rise_per_cells.max(1));
        if rise > allowed {
            return Err(Refused::TooSteep);
        }
    }
    Ok(())
}

/// What a belt run draws, kW: a cell's draw while goods are on it, none
/// empty (design 17).
pub fn belt_draw_kw(s: &BeltSettings, cells: usize, carrying: bool) -> f32 {
    if carrying {
        s.draw_kw_per_cell * cells as f32
    } else {
        0.0
    }
}

// ---- The joins and the chains (design 8) -----------------------------------

/// A chute's or a belt's flow: the bin it takes from and the store it
/// pours into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The chute's id, or the belt run's first cell's.
    pub via: u64,
    pub from: u64,
    pub to: u64,
}

/// A belt run: its cells' ids in order from the bin's end, its drive, and
/// its flow if it has both ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeltRun {
    pub cells: Vec<u64>,
    pub drive: Option<u64>,
    pub link: Option<Link>,
}

impl BeltRun {
    pub fn id(&self) -> u64 {
        self.cells.iter().copied().min().unwrap_or(0)
    }
}

/// The joins, derived from the pieces and the stations (never saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// A station's hopper, and its bin, by station id.
    pub hopper_of: BTreeMap<u64, u64>,
    pub bin_of: BTreeMap<u64, u64>,
    /// A loader's cargo hopper is itself; an unloader's bin, by id.
    pub unloader_bin: BTreeMap<u64, u64>,
    pub chutes: Vec<Link>,
    pub belts: Vec<BeltRun>,
    /// Every joined id's chain: the smallest id joined to it.
    pub chain_of: BTreeMap<u64, u64>,
}

impl Layout {
    /// Every chain's id.
    pub fn chains(&self) -> BTreeSet<u64> {
        self.chain_of.values().copied().collect()
    }

    /// The ids in one chain, in order.
    pub fn members(&self, chain: u64) -> Vec<u64> {
        self.chain_of
            .iter()
            .filter(|(_, c)| **c == chain)
            .map(|(id, _)| *id)
            .collect()
    }
}

/// The joins of `pieces` and `stations` (design 6, 8): a hopper is the
/// piece on the cell over a station; its bin the smallest-id bin on a cell
/// beside it, at its layer or the one under; a chute pours from a bin on
/// its own cell a layer up or beside it at its layer or the one over, into
/// the nearest hopper the rule allows ([`chute_fits`]); a belt run is the
/// belt cells joined side to side (a layer apart at most), from the end
/// beside a bin to the end beside a hopper, its drive a belt drive beside
/// any of its cells; an unloader's bin is found as a station's is. A chain
/// is every id joined by these, its id the smallest. `neighbours` gives a
/// cell's neighbours.
pub fn layout(
    s: &AutomationSettings,
    pieces: &[Placed],
    stations: &[StationAt],
    neighbours: &impl Fn(u32) -> Vec<u32>,
) -> Layout {
    let mut out = Layout::default();
    let at: BTreeMap<(u32, u16), Placed> = pieces.iter().map(|p| ((p.cell, p.layer), *p)).collect();
    let near = |cell: u32| -> Vec<u32> {
        let mut n = neighbours(cell);
        n.sort_unstable();
        n
    };
    let bin_beside = |cell: u32, layer: u16| -> Option<u64> {
        near(cell)
            .into_iter()
            .flat_map(|c| [(c, layer), (c, layer.saturating_sub(1))])
            .filter_map(|k| at.get(&k))
            .filter(|p| p.kind == Kind::Bin)
            .map(|p| p.id)
            .min()
    };
    for st in stations {
        if let Some(h) = at
            .get(&(st.cell, st.layer + 1))
            .filter(|p| p.kind == Kind::Hopper)
        {
            out.hopper_of.insert(st.id, h.id);
        }
        if let Some(b) = bin_beside(st.cell, st.layer) {
            out.bin_of.insert(st.id, b);
        }
    }
    for p in pieces.iter().filter(|p| p.kind == Kind::Unloader) {
        if let Some(b) = bin_beside(p.cell, p.layer) {
            out.unloader_bin.insert(p.id, b);
        }
    }
    // Chutes.
    let reach = s.chute.reach_cells;
    for c in pieces.iter().filter(|p| p.kind == Kind::Chute) {
        let mut sources: Vec<&Placed> = std::iter::once((c.cell, c.layer + 1))
            .chain(
                near(c.cell)
                    .into_iter()
                    .flat_map(|n| [(n, c.layer), (n, c.layer + 1)]),
            )
            .filter_map(|k| at.get(&k))
            .filter(|p| p.kind == Kind::Bin)
            .collect();
        sources.sort();
        let Some(bin) = sources.first() else {
            continue;
        };
        let around = crate::power::within(bin.cell, reach, &|x| near(x));
        let mut best: Option<(u16, u64)> = None;
        for p in pieces.iter().filter(|p| p.kind.takes_goods()) {
            let Some(&d) = around.get(&p.cell) else {
                continue;
            };
            let drop = i32::from(bin.layer) - i32::from(p.layer);
            if chute_fits(&s.chute, d, drop).is_ok() && best.is_none_or(|b| (d, p.id) < b) {
                best = Some((d, p.id));
            }
        }
        if let Some((_, to)) = best {
            out.chutes.push(Link {
                via: c.id,
                from: bin.id,
                to,
            });
        }
    }
    // Belt runs: the belt cells joined side to side, a layer apart at most.
    let belts: Vec<&Placed> = pieces.iter().filter(|p| p.kind == Kind::Belt).collect();
    let joined = |a: &Placed, b: &Placed| {
        a.id != b.id && a.layer.abs_diff(b.layer) <= 1 && near(a.cell).contains(&b.cell)
    };
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    for start in &belts {
        if seen.contains(&start.id) {
            continue;
        }
        // The run's cells, grown from `start`.
        let mut group = vec![**start];
        seen.insert(start.id);
        let mut i = 0;
        while i < group.len() {
            let here = group[i];
            for b in &belts {
                if !seen.contains(&b.id) && joined(&here, b) {
                    seen.insert(b.id);
                    group.push(**b);
                }
            }
            i += 1;
        }
        group.sort();
        // Its ends: the cells with one belt beside them (or the one cell).
        let ends: Vec<Placed> = group
            .iter()
            .filter(|c| group.iter().filter(|o| joined(c, o)).count() <= 1)
            .copied()
            .collect();
        let bin_at = |c: &Placed| -> Option<u64> {
            near(c.cell)
                .into_iter()
                .chain(std::iter::once(c.cell))
                .flat_map(|n| [(n, c.layer), (n, c.layer + 1)])
                .filter_map(|k| at.get(&k))
                .filter(|p| p.kind == Kind::Bin)
                .map(|p| p.id)
                .min()
        };
        let hopper_at = |c: &Placed| -> Option<u64> {
            near(c.cell)
                .into_iter()
                .flat_map(|n| [(n, c.layer), (n, c.layer.saturating_sub(1))])
                .filter_map(|k| at.get(&k))
                .filter(|p| p.kind.takes_goods())
                .map(|p| p.id)
                .min()
        };
        let source = ends.iter().find(|e| bin_at(e).is_some()).copied();
        // Walk the run from the source end (or the smallest end).
        let first = source.or_else(|| ends.first().copied()).unwrap_or(group[0]);
        let mut order = vec![first];
        let mut used = BTreeSet::from([first.id]);
        while let Some(next) = group
            .iter()
            .find(|o| !used.contains(&o.id) && joined(order.last().unwrap(), o))
        {
            used.insert(next.id);
            order.push(*next);
        }
        let drive = pieces
            .iter()
            .filter(|p| p.kind == Kind::BeltDrive)
            .filter(|d| {
                order
                    .iter()
                    .any(|c| c.cell == d.cell || near(c.cell).contains(&d.cell))
            })
            .map(|d| d.id)
            .min();
        let layers: Vec<u16> = order.iter().map(|c| c.layer).collect();
        let link = match (source.and_then(|c| bin_at(&c)), order.last()) {
            (Some(from), Some(last)) if order.len() == group.len() => hopper_at(last)
                .filter(|_| belt_fits(&s.belt, &layers).is_ok())
                .map(|to| Link {
                    via: order.iter().map(|c| c.id).min().unwrap_or(first.id),
                    from,
                    to,
                }),
            _ => None,
        };
        out.belts.push(BeltRun {
            cells: order.iter().map(|c| c.id).collect(),
            drive,
            link,
        });
    }
    // The chains.
    let mut parent: BTreeMap<u64, u64> = BTreeMap::new();
    fn root(parent: &mut BTreeMap<u64, u64>, x: u64) -> u64 {
        let mut r = x;
        while let Some(&p) = parent.get(&r) {
            if p == r {
                break;
            }
            r = p;
        }
        parent.insert(x, r);
        r
    }
    let mut join = |a: u64, b: u64| {
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        if ra < rb {
            parent.insert(rb, ra);
        } else if rb < ra {
            parent.insert(ra, rb);
        }
    };
    for (st, h) in &out.hopper_of {
        join(*st, *h);
    }
    for (st, b) in &out.bin_of {
        join(*st, *b);
    }
    for (u, b) in &out.unloader_bin {
        join(*u, *b);
    }
    for l in &out.chutes {
        join(l.via, l.from);
        join(l.via, l.to);
    }
    for run in &out.belts {
        for w in run.cells.windows(2) {
            join(w[0], w[1]);
        }
        if let Some(c) = run.cells.first() {
            join(*c, *c);
        }
        if let Some(d) = run.drive {
            join(run.id(), d);
        }
        if let Some(l) = &run.link {
            join(l.via, l.from);
            join(l.via, l.to);
        }
    }
    // Every store stands in a chain of its own at least, so it settles.
    for p in pieces {
        if matches!(
            p.kind,
            Kind::Hopper
                | Kind::Bin
                | Kind::FeedHopper
                | Kind::FishTrap
                | Kind::Loader
                | Kind::Unloader
        ) {
            join(p.id, p.id);
        }
    }
    let ids: Vec<u64> = parent.keys().copied().collect();
    for id in ids {
        let r = root(&mut parent, id);
        out.chain_of.insert(id, r);
    }
    out
}

/// The author a chain's settle is written under (design 8): the
/// `automation` world process, for the chain.
pub fn chain_author(chain: u64) -> crate::records::Author {
    crate::records::Author::World {
        process: "auto".into(),
        kind: "chain".into(),
        id: chain,
    }
}

/// Whether a chain is due a settle at `now_s`, last settled at `last_s`.
pub fn due(s: &AutomationSettings, last_s: Option<f64>, now_s: f64) -> bool {
    match last_s {
        None => true,
        // The clock went back (a world reopened): settle again from now.
        Some(t) if now_s < t => true,
        Some(t) => now_s - t >= f64::from(s.settle_s),
    }
}

// ---- One chain's settle (design 8) -----------------------------------------

/// A station in a chain, as a settle reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct StationRun {
    pub id: u64,
    /// The stores it takes from and drops into, by id.
    pub hopper: u64,
    pub bin: u64,
    pub recipe: Option<Recipe>,
    /// Recipe seconds worked a world second now: its speed times its share
    /// (0 with no power, no wind or no hand at work).
    pub rate: f64,
    pub carry_s: f64,
    /// Why it stands, before the stores are looked at: no power, no wind,
    /// wages due.
    pub stopped: Option<Status>,
}

/// A chute's or a belt's flow in a chain.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowRun {
    pub link: Link,
    /// Items a world second now: a chute's, a belt's at its share.
    pub items_per_s: f32,
    pub carry: f64,
}

/// What a chain holds for one settle: its stores by id, its stations, its
/// chutes and belts. The caller reads them from the records and writes the
/// changed ones back in one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChainState {
    pub stores: BTreeMap<u64, Hold>,
    pub stations: Vec<StationRun>,
    pub flows: Vec<FlowRun>,
}

/// What a settle did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settled {
    /// Each station's status and jobs, by id.
    pub stations: BTreeMap<u64, (Status, u32)>,
    /// Items each flow moved, by its `via`.
    pub moved: BTreeMap<u64, u32>,
    /// The stores whose slots changed.
    pub changed: BTreeSet<u64>,
}

/// Settle one chain over `elapsed_s` world seconds (design 8): each station
/// runs its order from its hopper to its bin, then each chute and belt
/// pours what its rate allows from its bin to its store, in that order, so
/// what a station made this settle may fall on down the chain the same
/// settle. Only what the slots hold now moves.
pub fn settle(state: &mut ChainState, elapsed_s: f64) -> Settled {
    let mut out = Settled::default();
    let before = state.stores.clone();
    for st in &mut state.stations {
        let Some(recipe) = st.recipe.clone() else {
            out.stations.insert(st.id, (Status::Idle, 0));
            continue;
        };
        if let Some(why) = st.stopped {
            st.carry_s = 0.0;
            out.stations.insert(st.id, (why, 0));
            continue;
        }
        let (Some(mut h), Some(mut b)) = (
            state.stores.get(&st.hopper).cloned(),
            state.stores.get(&st.bin).cloned(),
        ) else {
            out.stations.insert(st.id, (Status::HopperEmpty, 0));
            continue;
        };
        let ran = run_order(&recipe, st.rate * elapsed_s, st.carry_s, &mut h, &mut b);
        st.carry_s = ran.carry_s;
        state.stores.insert(st.hopper, h);
        state.stores.insert(st.bin, b);
        out.stations.insert(st.id, (ran.status, ran.jobs));
    }
    for f in &mut state.flows {
        let (n, carry) = flow_items(f.items_per_s, elapsed_s, f.carry);
        let (Some(mut from), Some(mut to)) = (
            state.stores.get(&f.link.from).cloned(),
            state.stores.get(&f.link.to).cloned(),
        ) else {
            continue;
        };
        let moved = pour(&mut from, &mut to, n);
        // What could not move does not pile up as carry.
        f.carry = if moved < n { 0.0 } else { carry };
        state.stores.insert(f.link.from, from);
        state.stores.insert(f.link.to, to);
        out.moved.insert(f.link.via, moved);
    }
    for (id, store) in &state.stores {
        if before.get(id) != Some(store) {
            out.changed.insert(*id);
        }
    }
    out
}

// ---- The noria and its flume (A4) ------------------------------------------

/// A noria's flume: the flume cells joined from the noria side to side, at
/// most `flume_cells`, nearest first; its end is the last.
pub fn flume_of(
    s: &NoriaSettings,
    noria: &Placed,
    pieces: &[Placed],
    neighbours: &impl Fn(u32) -> Vec<u32>,
) -> Vec<Placed> {
    let mut run: Vec<Placed> = Vec::new();
    let mut here = noria.cell;
    let mut used = BTreeSet::new();
    while run.len() < usize::from(s.flume_cells) {
        let mut next: Vec<&Placed> = pieces
            .iter()
            .filter(|p| p.kind == Kind::Flume && !used.contains(&p.id))
            .filter(|p| neighbours(here).contains(&p.cell))
            .collect();
        next.sort();
        let Some(n) = next.first() else {
            break;
        };
        used.insert(n.id);
        run.push(**n);
        here = n.cell;
    }
    run
}

/// The tilled cells an outlet waters (A4, A10): within `radius` cells of
/// `end`, nearest first and then by key, at most `max`; `tilled` says
/// whether a cell is tilled ground.
pub fn watered_cells(
    end: u32,
    radius: u16,
    max: u16,
    tilled: &impl Fn(u32) -> bool,
    neighbours: &impl Fn(u32) -> Vec<u32>,
) -> Vec<u32> {
    let mut cells: Vec<(u16, u32)> = crate::power::within(end, radius, neighbours)
        .into_iter()
        .filter(|(c, _)| tilled(*c))
        .map(|(c, d)| (d, c))
        .collect();
    cells.sort_unstable();
    cells.truncate(usize::from(max));
    cells.into_iter().map(|(_, c)| c).collect()
}

/// What the plots of `cells` become when a running outlet's water (`source`,
/// or none when it stops) reaches them at `now_s`, by `crop-water`'s rule
/// (`Plot::irrigated_by`): only the plots that change.
pub fn irrigate(
    plots: &BTreeMap<u32, crate::farming::Plot>,
    farm: &crate::farming::FarmSettings,
    soil: &impl Fn(u32) -> crate::farming::Soil,
    cells: &BTreeSet<u32>,
    source: Option<crate::farming::water::Source>,
    now_s: f64,
) -> Vec<(u32, crate::farming::Plot)> {
    plots
        .iter()
        .filter_map(|(cell, plot)| {
            let here = if cells.contains(cell) { source } else { None };
            plot.irrigated_by(farm, soil(*cell), here, now_s)
                .map(|p| (*cell, p))
        })
        .collect()
}

// ---- The fish trap (A6) ----------------------------------------------------

/// The fish a trap in `cell` catches between world seconds `from_s` and
/// `to_s` (A6, design 9): one every `secs_per_fish`, the n-th at the n-th
/// multiple of it, its species picked from `small` (the small common fish
/// the cell's fish map holds, by roster index) by a hash of the cell and n,
/// so the same cell and time give the same fish on every machine. At most
/// `room` of them (the trap's slots fill and it stops).
pub fn trap_catch(
    s: &FishTrapSettings,
    cell: u32,
    from_s: f64,
    to_s: f64,
    small: &[u16],
    room: u32,
) -> Vec<u16> {
    if small.is_empty() || to_s <= from_s {
        return Vec::new();
    }
    let every = f64::from(s.secs_per_fish);
    let first = (from_s / every).floor() as u64 + 1;
    let last = (to_s / every).floor() as u64;
    (first..=last)
        .take(room as usize)
        .map(|n| {
            let h = crate::fauna::hash2(u64::from(cell), n);
            small[(h % small.len() as u64) as usize]
        })
        .collect()
}

// ---- The daylight switch and the lever (A7) --------------------------------

/// The record a lever's or a gate's setting is kept in, at its id: the
/// player's own field. A lever or a gate with none is on (closed: it
/// passes power, or water).
pub const SWITCH_KIND: &str = "switch";
pub const SWITCH_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SwitchBody {
    pub on: bool,
}

impl Default for SwitchBody {
    fn default() -> Self {
        Self { on: true }
    }
}

/// A lever's or a gate's setting as the records hold it: on unless a record
/// says off.
pub fn switch_on(records: &Records, id: u64) -> bool {
    records
        .get(SWITCH_KIND, id)
        .and_then(|r| r.read::<SwitchBody>())
        .unwrap_or_default()
        .on
}

/// Set the lever or the gate at `(cell, layer)`, which is `material` now:
/// the record to journal, or why not. The rule the host and the server both
/// decide `Request::Lever` with.
pub fn set_switch(material: Material, cell: u32, layer: u16, on: bool) -> Result<Record, Refused> {
    if !matches!(material, Material::Lever | Material::AqueductGate) {
        return Err(Refused::NoSwitch);
    }
    Ok(Record::of(
        SWITCH_KIND,
        record_id(cell, layer),
        SWITCH_SCHEMA,
        &SwitchBody { on },
    ))
}

/// Whether a daylight switch passes power: on from dusk to dawn, the lamps'
/// own hysteresis (`daylight::Clock::is_dusk_lit`), so it flips at the
/// moments the dusk-lit lanterns do. Derived from the sun, never saved.
pub fn daylight_on(clock: crate::daylight::Clock, up: glam::Vec3, was: bool) -> bool {
    clock.is_dusk_lit(up, was)
}

// ---- The hired hand (A8) ---------------------------------------------------

/// The record a hired hand is kept in, at the station's id it works: who it
/// is and the game day its wages are paid to (exclusive).
pub const HAND_KIND: &str = "hired-hand";
pub const HAND_SCHEMA: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HiredHand {
    /// The townsfolk's id.
    pub person: u64,
    /// Paid for every game day before this one.
    pub paid_to_day: u64,
}

impl HiredHand {
    /// Hire for `days` game days from `day`: the hand and its wage, coins.
    pub fn hire(s: &HiredHandSettings, person: u64, day: u64, days: u64) -> (Self, u64) {
        (
            Self {
                person,
                paid_to_day: day + days,
            },
            u64::from(s.wage_coins_per_day) * days,
        )
    }

    /// Pay `days` more: the hand after, and the wage.
    pub fn pay(&self, s: &HiredHandSettings, days: u64, today: u64) -> (Self, u64) {
        (
            Self {
                paid_to_day: self.paid_to_day.max(today) + days,
                ..self.clone()
            },
            u64::from(s.wage_coins_per_day) * days,
        )
    }

    /// Whether it is at work on game day `day` at `hour`: by day, while its
    /// wages are paid.
    pub fn at_work(&self, s: &HiredHandSettings, day: u64, hour: f32) -> bool {
        day < self.paid_to_day && hour >= s.from_hour && hour < s.to_hour
    }

    /// Whether its wages are due: the day it is paid to has come.
    pub fn wages_due(&self, day: u64) -> bool {
        day >= self.paid_to_day
    }

    /// Whether it has left: a whole day unpaid.
    pub fn gone(&self, day: u64) -> bool {
        day > self.paid_to_day
    }
}

pub fn hand_of(records: &Records, station: u64) -> Option<HiredHand> {
    records.get(HAND_KIND, station).and_then(|r| r.read())
}

pub fn hand_record(station: u64, hand: &HiredHand) -> Record {
    Record::of(HAND_KIND, station, HAND_SCHEMA, hand)
}

/// The recipe seconds a hired hand works between world seconds `from_s`
/// and `to_s`: only the hours from `from_hour` to `to_hour` of each game
/// day it is paid for, at hand speed (1). Closed form over whole days.
pub fn hand_work_s(s: &HiredHandSettings, hand: &HiredHand, from_s: f64, to_s: f64) -> f64 {
    let day_s = f64::from(crate::daylight::DAY_S);
    let mut total = 0.0;
    if to_s <= from_s {
        return 0.0;
    }
    let first = (from_s / day_s).floor() as u64;
    let last = (to_s / day_s).floor() as u64;
    for day in first..=last.min(hand.paid_to_day.saturating_sub(1)) {
        let start = day as f64 * day_s + f64::from(s.from_hour) / 24.0 * day_s;
        let end = day as f64 * day_s + f64::from(s.to_hour) / 24.0 * day_s;
        let a = start.max(from_s);
        let b = end.min(to_s);
        if b > a {
            total += b - a;
        }
    }
    total
}

/// Game days a hire at a town's board pays for at once (`early-automation`
/// 3.5; recommendation taken, ask only with screenshots).
pub const HIRE_DAYS: u64 = 3;

/// Hire a hand at a town's board for the station `station` drives, or pay
/// the one it has for [`HIRE_DAYS`] more (`early-automation` 3.5): the hand
/// after and the wage, coins. A hand that has left (a whole day unpaid) is
/// hired anew from today. `None` for a station no hand works.
pub fn hire_at_board(
    s: &HiredHandSettings,
    material: Material,
    current: Option<&HiredHand>,
    person: u64,
    day: u64,
) -> Option<(HiredHand, u64)> {
    if drive_of(material) != Some(Drive::Hand) {
        return None;
    }
    Some(match current {
        Some(h) if !h.gone(day) => h.pay(s, HIRE_DAYS, day),
        _ => HiredHand::hire(s, person, day, HIRE_DAYS),
    })
}

// ---- The electric fence (A9) -----------------------------------------------

/// Whether a fence turns a predator `cells` away (A9): only in a Survival
/// world, only with power, only at its own cell or beside it.
pub fn fence_turns(survival: bool, powered: bool, cells: u16) -> bool {
    survival && powered && cells <= 1
}

/// What a run of `cells` fence cells draws, kW: their draw while a predator
/// is within `wake_cells`, none otherwise; nothing in an Explorer world.
pub fn fence_draw_kw(s: &FenceSettings, survival: bool, cells: usize, nearest: Option<u16>) -> f32 {
    if survival && nearest.is_some_and(|d| d <= s.wake_cells) {
        s.draw_kw_per_cell * cells as f32
    } else {
        0.0
    }
}

/// Whether a fence may be placed: a Survival world's only.
pub fn may_place_fence(survival: bool) -> Result<(), Refused> {
    if survival {
        Ok(())
    } else {
        Err(Refused::SurvivalOnly)
    }
}

#[cfg(test)]
mod tests;
