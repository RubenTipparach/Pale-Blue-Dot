//! Crops need water (`crop-water`, the owner's answer to survey G16): each
//! crop cell has a moisture level from 0 (dry) to 1 (waterlogged) that falls
//! on world time, and the crop grows at the rate a curve of its moisture
//! gives. A crop dry for `dry_hours` game hours withers.
//!
//! The rule is pure and the server's (design 6): the host in single player
//! and the server in a joined game call the same functions. A plot stores
//! its moisture only when something adds water or changes its irrigation, as
//! a level at a world time ([`Wet`]); between writes everything is DERIVED in
//! closed form, so a growing, drying field writes nothing.
//!
//! The ways a cell is watered all come through here: the bucket and rain add
//! to it ([`Wet::add`]); a noria's flume or an aqueduct's outlet
//! (`early-automation`) holds it at a floor while water runs
//! ([`Wet::irrigate`]), which is the hook those outlets call.

use super::Climate;
use crate::daylight::DAY_S;
use serde::{Deserialize, Serialize};

/// A game hour, world seconds: a game day is 24 of them.
pub const HOUR_S: f64 = DAY_S as f64 / 24.0;

/// The world-wide record of when the rule started in this world (design 7):
/// one line, written the first time a world opens under it.
pub const CROP_WATER_KIND: &str = "crop_water";
pub const CROP_WATER_SCHEMA: u32 = 1;
/// The record's only id.
pub const CROP_WATER_ID: u64 = 0;
/// The world process that writes rain and irrigation into plots: its lines
/// are authored `@wcropwater:plot/<cell>` (design 6).
pub const PROCESS: &str = "cropwater";

/// The `crop_water` record's body: the world time this world first opened
/// under the rule. A plot sown before it reads by the old rule up to it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Since {
    pub since_s: f64,
}

/// How fast soil dries in each climate, times `dry_per_day`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DryScale {
    pub cold: f32,
    pub temperate: f32,
    pub hot: f32,
}

impl DryScale {
    /// The scale for a climate; a cell with none (the sea floor) dries at
    /// the temperate rate.
    pub fn of(&self, climate: Option<Climate>) -> f32 {
        match climate {
            Some(Climate::Cold) => self.cold,
            Some(Climate::Hot) => self.hot,
            Some(Climate::Temperate) | None => self.temperate,
        }
    }
}

/// The water rule's tunables, `farming.ron`'s `water` (design 8).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WaterSettings {
    /// The growth rate by moisture, `(moisture, rate)` points ascending from
    /// 0 to 1, linear between; rate 1 is a crop's listed speed.
    pub curve: Vec<(f32, f32)>,
    /// Moisture lost a game day in a temperate climate, 0..1 a day.
    pub dry_per_day: f32,
    /// Each climate's drying, times `dry_per_day`.
    pub dry_scale: DryScale,
    /// Moisture of a new sowing, 0..1.
    pub sown_moisture: f32,
    /// Moisture an old save's crop reads as from the `crop_water` record's
    /// time, 0..1.
    pub migrated_moisture: f32,
    /// Game hours from dry to withered.
    pub dry_hours: f32,
    /// Seeds a withered crop gives back when it is cleared, items.
    pub withered_seeds: u16,
    /// Moisture one watering from the bucket adds, 0..1.
    pub bucket_adds: f32,
    /// Moisture a game hour of full rain adds to a cell open to the sky, 0..1.
    pub rain_per_hour: f32,
    /// The floor a running flume or aqueduct outlet holds its cells at, 0..1.
    pub irrigated: f32,
    /// The world process's period, game hours.
    pub step_hours: f32,
}

impl Default for WaterSettings {
    fn default() -> Self {
        Self {
            curve: vec![
                (0.0, 0.0),
                (0.15, 0.6),
                (0.35, 1.0),
                (0.55, 1.5),
                (0.75, 1.5),
                (0.9, 0.7),
                (1.0, 0.4),
            ],
            dry_per_day: 0.5,
            dry_scale: DryScale {
                cold: 0.7,
                temperate: 1.0,
                hot: 1.5,
            },
            sown_moisture: 0.4,
            migrated_moisture: 0.65,
            dry_hours: 24.0,
            withered_seeds: 1,
            bucket_adds: 0.3,
            rain_per_hour: 0.08,
            irrigated: 0.65,
            step_hours: 1.0,
        }
    }
}

impl WaterSettings {
    /// Design 2: the curve ascends from 0 to 1 with rate 0 at 0; every
    /// other number finite and not below zero (zero is a value), the levels
    /// within 0..1 and the step above zero.
    pub fn validate(&self) -> Result<(), String> {
        let c = &self.curve;
        if c.len() < 2 {
            return Err("water.curve needs at least two points".into());
        }
        if c[0] != (0.0, 0.0) {
            return Err("water.curve starts at (0.0, 0.0): dry soil grows nothing".into());
        }
        if c[c.len() - 1].0 != 1.0 {
            return Err("water.curve ends at moisture 1.0".into());
        }
        for pair in c.windows(2) {
            if pair[1].0.partial_cmp(&pair[0].0) != Some(std::cmp::Ordering::Greater) {
                return Err("water.curve's moistures ascend".into());
            }
        }
        if c.iter()
            .any(|&(m, r)| !(m.is_finite() && r.is_finite() && r >= 0.0))
        {
            return Err("water.curve's rates are finite and not below zero".into());
        }
        let not_negative = [
            ("dry_per_day", self.dry_per_day),
            ("dry_scale.cold", self.dry_scale.cold),
            ("dry_scale.temperate", self.dry_scale.temperate),
            ("dry_scale.hot", self.dry_scale.hot),
            ("dry_hours", self.dry_hours),
            ("rain_per_hour", self.rain_per_hour),
        ];
        for (name, v) in not_negative {
            if !(v.is_finite() && v >= 0.0) {
                return Err(format!("water.{name} is finite and not below zero"));
            }
        }
        let levels = [
            ("sown_moisture", self.sown_moisture),
            ("migrated_moisture", self.migrated_moisture),
            ("bucket_adds", self.bucket_adds),
            ("irrigated", self.irrigated),
        ];
        for (name, v) in levels {
            if !(v.is_finite() && (0.0..=1.0).contains(&v)) {
                return Err(format!("water.{name} is a level from 0 to 1"));
            }
        }
        if !(self.step_hours.is_finite() && self.step_hours > 0.0) {
            return Err("water.step_hours must be above zero".into());
        }
        Ok(())
    }

    /// The growth rate at moisture `m` (the curve, linear between points).
    pub fn rate(&self, m: f32) -> f64 {
        let m = f64::from(m.clamp(0.0, 1.0));
        for pair in self.curve.windows(2) {
            let (m0, r0) = (f64::from(pair[0].0), f64::from(pair[0].1));
            let (m1, r1) = (f64::from(pair[1].0), f64::from(pair[1].1));
            if m <= m1 {
                return r0 + (r1 - r0) * (m - m0) / (m1 - m0);
            }
        }
        f64::from(self.curve.last().map_or(0.0, |p| p.1))
    }

    /// The curve's area from 0 to moisture `m`: growth seconds per unit of
    /// moisture lost, times the drying rate.
    fn area(&self, m: f64) -> f64 {
        let m = m.clamp(0.0, 1.0);
        let mut sum = 0.0;
        for pair in self.curve.windows(2) {
            let (m0, r0) = (f64::from(pair[0].0), f64::from(pair[0].1));
            let (m1, r1) = (f64::from(pair[1].0), f64::from(pair[1].1));
            if m <= m0 {
                break;
            }
            let top = m.min(m1);
            let r_top = r0 + (r1 - r0) * (top - m0) / (m1 - m0);
            sum += (r0 + r_top) * 0.5 * (top - m0);
        }
        sum
    }

    /// The moisture band the curve is at its best in: the first and last
    /// moisture at the highest rate, for the field guide and the wiki.
    pub fn best_band(&self) -> (f32, f32) {
        let best = self.curve.iter().map(|p| p.1).fold(0.0_f32, f32::max);
        let at_best: Vec<f32> = self
            .curve
            .iter()
            .filter(|p| p.1 == best)
            .map(|p| p.0)
            .collect();
        (
            at_best.first().copied().unwrap_or(0.0),
            at_best.last().copied().unwrap_or(1.0),
        )
    }

    /// Moisture lost a world second in `climate`.
    pub fn dry_rate(&self, climate: Option<Climate>) -> f64 {
        f64::from(self.dry_per_day) * f64::from(self.dry_scale.of(climate)) / f64::from(DAY_S)
    }

    /// World seconds from dry to withered.
    pub fn dry_span_s(&self) -> f64 {
        f64::from(self.dry_hours) * HOUR_S
    }

    /// Moisture `hours` game hours of rain at strength `rain` (0..1) adds.
    pub fn rain_adds(&self, rain: f32, hours: f32) -> f32 {
        self.rain_per_hour * rain.clamp(0.0, 1.0) * hours.max(0.0)
    }
}

/// A plot's water and growth as of a world time (design 1 and 2): the
/// stored state every derived reading starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wet {
    /// Moisture at `at_s`, 0..1.
    pub m: f32,
    pub at_s: f64,
    /// Growth seconds at rate 1 as of `at_s`.
    pub grown_s: f64,
    /// Held at the irrigated floor by a running flume or aqueduct outlet.
    pub irrigated: bool,
    /// Withered for good.
    pub withered: bool,
}

/// What reading a [`Wet`] needs besides itself: the tunables, the cell's
/// drying rate and the crop's span.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    pub water: &'a WaterSettings,
    /// Moisture lost a world second ([`WaterSettings::dry_rate`]).
    pub dry_rate: f64,
    /// Growth seconds from sowing to ripe.
    pub span_s: f64,
}

impl Wet {
    fn floor(&self, r: &Reading) -> f32 {
        if self.irrigated {
            r.water.irrigated
        } else {
            0.0
        }
    }

    /// Its moisture at `at_s`, raised to the floor when irrigated.
    fn start(&self, r: &Reading) -> f64 {
        f64::from(self.m.max(self.floor(r)))
    }

    /// Moisture at world time `t`: falling at the drying rate, never below
    /// the irrigated floor (design 1).
    pub fn moisture_at(&self, r: &Reading, t: f64) -> f32 {
        let floor = f64::from(self.floor(r));
        let fallen = self.start(r) - r.dry_rate * (t - self.at_s).max(0.0);
        fallen.max(floor) as f32
    }

    /// The world time its moisture reaches 0, or `None` if it never does
    /// (irrigated, or soil that does not dry).
    pub fn dry_at(&self, r: &Reading) -> Option<f64> {
        if self.irrigated && r.water.irrigated > 0.0 {
            return None;
        }
        let m = self.start(r);
        if m <= 0.0 {
            return Some(self.at_s);
        }
        (r.dry_rate > 0.0).then(|| self.at_s + m / r.dry_rate)
    }

    /// Growth seconds at world time `t`, in closed form (design 2): the
    /// moisture falls linearly to the floor, the curve is linear between its
    /// points, so the growth is the curve's area over the moisture lost,
    /// divided by the drying rate, then the floor's rate for the time after.
    pub fn grown_at(&self, r: &Reading, t: f64) -> f64 {
        let dt = t - self.at_s;
        if dt <= 0.0 || self.withered {
            return self.grown_s;
        }
        let w = r.water;
        let m0 = self.start(r);
        let floor = f64::from(self.floor(r));
        if r.dry_rate <= 0.0 || m0 <= floor {
            return self.grown_s + w.rate(m0 as f32) * dt;
        }
        let falling_s = (m0 - floor) / r.dry_rate;
        if dt <= falling_s {
            let m_t = m0 - r.dry_rate * dt;
            self.grown_s + (w.area(m0) - w.area(m_t)) / r.dry_rate
        } else {
            self.grown_s
                + (w.area(m0) - w.area(floor)) / r.dry_rate
                + w.rate(floor as f32) * (dt - falling_s)
        }
    }

    /// Whether it ripens before it dries out: a ripe crop does not wither.
    fn ripe_before_dry(&self, r: &Reading, dry: f64) -> bool {
        self.grown_at(r, dry) >= r.span_s
    }

    /// The world time it withers, or `None` if it never will as it stands
    /// (design 3): dry, then `dry_hours` more, unless it ripened first.
    pub fn withers_at(&self, r: &Reading) -> Option<f64> {
        if self.withered {
            return Some(self.at_s);
        }
        let dry = self.dry_at(r)?;
        (!self.ripe_before_dry(r, dry)).then(|| dry + r.water.dry_span_s())
    }

    /// Whether it has withered by `t`.
    pub fn withered_at(&self, r: &Reading, t: f64) -> bool {
        self.withers_at(r).is_some_and(|at| t >= at)
    }

    /// Game hours left before it withers, whole and rounded up, while it is
    /// dry at `t` (design 3, "{hours}h left"); `None` while it has water, is
    /// ripe, or has withered.
    pub fn hours_left(&self, r: &Reading, t: f64) -> Option<u32> {
        let dry = self.dry_at(r)?;
        if t < dry || self.withered_at(r, t) || self.ripe_before_dry(r, dry) {
            return None;
        }
        let left = self.withers_at(r)? - t;
        Some((left / HOUR_S).ceil().max(0.0) as u32)
    }

    /// The state as of `t`, everything derived folded in: what any write
    /// starts from, so growth and a wither found are kept.
    pub fn fold(&self, r: &Reading, t: f64) -> Wet {
        let t = t.max(self.at_s);
        let withered = self.withered_at(r, t);
        Wet {
            m: self.moisture_at(r, t),
            at_s: t,
            grown_s: self.grown_at(r, t),
            irrigated: self.irrigated,
            withered,
        }
    }

    /// `amount` of water added at `t` (the bucket, rain): folded, then the
    /// moisture raised, waterlogged at 1 and no further. Water reaching a
    /// withered crop finds it withered.
    pub fn add(&self, r: &Reading, amount: f32, t: f64) -> Wet {
        let folded = self.fold(r, t);
        if folded.withered {
            return folded;
        }
        Wet {
            m: (folded.m + amount.max(0.0)).min(1.0),
            ..folded
        }
    }

    /// Irrigation started (`on`) or stopped at `t` by a flume or an aqueduct
    /// outlet (`early-automation` A4, A10): folded, then held at the floor
    /// from now, or let dry from where it stands. The hook those outlets
    /// call; nothing calls it until they are built.
    pub fn irrigate(&self, r: &Reading, on: bool, t: f64) -> Wet {
        let folded = self.fold(r, t);
        Wet {
            irrigated: on && !folded.withered,
            ..folded
        }
    }
}

/// What a source of water is, where it is not plain fresh water from the
/// bucket or the sky: the noria's flume and the aqueduct carry whatever they
/// were fed from (design 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Fresh,
    /// The sea's: it waters nothing.
    Salt,
}

impl Source {
    /// Whether it waters a crop at all.
    pub fn waters(self) -> bool {
        self == Source::Fresh
    }
}

/// The soil's look under a crop, from its moisture (design 5): what the
/// tilled cell is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Dry,
    Damp,
    Ideal,
    Soaked,
}

impl Band {
    /// Dry below the curve's rate-1 damp point, ideal in the best band,
    /// soaked past it, damp between.
    pub fn of(water: &WaterSettings, m: f32) -> Band {
        let (low, high) = water.best_band();
        if m > high {
            Band::Soaked
        } else if m >= low {
            Band::Ideal
        } else if water.rate(m) >= 1.0 {
            Band::Damp
        } else {
            Band::Dry
        }
    }
}

/// Sips and waterings taken from the fresh water bucket in hand (design 15
/// of `survival-mode`, `crop-watering` 2): one record of each player's,
/// by the player's number; none taken reads as a full bucket.
pub const BUCKET_KIND: &str = "bucket";
pub const BUCKET_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketSips {
    pub taken: u8,
    /// Crops watered from it (`crop-watering` 2). Absent in a record
    /// written before, which reads as none.
    #[serde(default)]
    pub watered: u8,
}

impl BucketSips {
    /// Whether its sips (of `sips`) and waterings (of `waterings`) together
    /// have used the bucket up.
    pub fn used_up(&self, sips: u8, waterings: u8) -> bool {
        let (sips, waterings) = (u32::from(sips.max(1)), u32::from(waterings.max(1)));
        u32::from(self.taken) * waterings + u32::from(self.watered) * sips >= sips * waterings
    }

    /// How many waterings the bucket still holds (`crop-water` design 11):
    /// what its sips (of `sips`) and waterings (of `waterings`) leave, in
    /// whole waterings.
    pub fn waterings_left(&self, sips: u8, waterings: u8) -> u8 {
        let (sips, waterings) = (u32::from(sips.max(1)), u32::from(waterings.max(1)));
        let used = u32::from(self.taken) * waterings + u32::from(self.watered) * sips;
        let left = (sips * waterings).saturating_sub(used) / sips;
        u8::try_from(left).unwrap_or(u8::MAX)
    }

    /// One watering more (a tenth of a bucket of ten): the record after it,
    /// and whether that emptied the bucket, in which case the record is back
    /// to full for the next one.
    pub fn watered_once(&self, sips: u8, waterings: u8) -> (BucketSips, bool) {
        let used = BucketSips {
            watered: self.watered.saturating_add(1),
            ..*self
        };
        if used.used_up(sips, waterings) {
            (BucketSips::default(), true)
        } else {
            (used, false)
        }
    }
}

/// The watering can's fill (`crop-water` design 12): one record of each
/// player's, by the player's number, its `watered` the waterings taken
/// (`taken` stays nought: a can is never drunk from); none reads as nothing
/// used.
pub const CAN_KIND: &str = "watering-can";
pub const CAN_SCHEMA: u32 = 1;

/// What waters a crop from the hand (`crop-water` design 12): the bucket,
/// which also pours and is drunk from, and the watering can, which only
/// waters. The fill is the good, so the slot's icon shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vessel {
    Bucket,
    Can,
}

/// Why the right button leaves a vessel as it is ([`Vessel::swap`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unswapped {
    /// A full watering can: it never pours.
    NeverPours,
    /// An empty watering can at the sea: it takes no salt water.
    SaltWater,
}

/// What a vessel holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Empty,
    Fresh,
    Sea,
}

impl Vessel {
    /// The vessel a good is, and what it holds; `None` for any other good.
    pub fn of(good: crate::goods::Good) -> Option<(Vessel, Fill)> {
        use crate::goods::Good;
        Some(match good {
            g if g == Good::BUCKET => (Vessel::Bucket, Fill::Empty),
            g if g == Good::WATER_BUCKET => (Vessel::Bucket, Fill::Fresh),
            g if g == Good::SEA_BUCKET => (Vessel::Bucket, Fill::Sea),
            g if g == Good::WATERING_CAN => (Vessel::Can, Fill::Empty),
            g if g == Good::FULL_WATERING_CAN => (Vessel::Can, Fill::Fresh),
            _ => return None,
        })
    }

    /// The vessel in a slot's item, and what it holds.
    pub fn in_item(item: Option<crate::inventory::Item>) -> Option<(Vessel, Fill)> {
        match item? {
            crate::inventory::Item::Good(good) => Self::of(good),
            _ => None,
        }
    }

    /// The good this vessel is, empty.
    pub fn empty(self) -> crate::goods::Good {
        match self {
            Vessel::Bucket => crate::goods::Good::BUCKET,
            Vessel::Can => crate::goods::Good::WATERING_CAN,
        }
    }

    /// What filling it at water gives: its full good, or `None` where it
    /// takes no water there. A can refuses the sea; there is no can of
    /// sea water.
    pub fn filled(self, sea: bool) -> Option<crate::goods::Good> {
        use crate::goods::Good;
        match (self, sea) {
            (Vessel::Bucket, false) => Some(Good::WATER_BUCKET),
            (Vessel::Bucket, true) => Some(Good::SEA_BUCKET),
            (Vessel::Can, false) => Some(Good::FULL_WATERING_CAN),
            (Vessel::Can, true) => None,
        }
    }

    /// Whether the right button pours it out where a block would go: the
    /// bucket only. A can never spills.
    pub fn pours(self) -> bool {
        self == Vessel::Bucket
    }

    /// What the right button swaps this vessel, holding `fill`, for: a full
    /// one pours and is empty after, an empty one fills at the water the
    /// eye meets (`sea` whether that is the sea's). A full can never pours,
    /// and an empty can is refused the sea; either way nothing in the world
    /// changes.
    pub fn swap(self, fill: Fill, sea: bool) -> Result<crate::goods::Good, Unswapped> {
        match fill {
            Fill::Empty => self.filled(sea).ok_or(Unswapped::SaltWater),
            Fill::Fresh | Fill::Sea if self.pours() => Ok(self.empty()),
            Fill::Fresh | Fill::Sea => Err(Unswapped::NeverPours),
        }
    }

    /// Its fill record's kind and schema.
    pub fn record(self) -> (&'static str, u32) {
        match self {
            Vessel::Bucket => (BUCKET_KIND, BUCKET_SCHEMA),
            Vessel::Can => (CAN_KIND, CAN_SCHEMA),
        }
    }

    /// Waterings a full one holds.
    pub fn waterings(self, farm: &super::FarmSettings) -> u8 {
        match self {
            Vessel::Bucket => farm.bucket_waterings,
            Vessel::Can => farm.can_waterings,
        }
    }

    /// Sips a full one gives (`survival-mode` design 15): a bucket's
    /// `bucket_sips`; a can is never drunk from, so its waterings alone use
    /// it up.
    pub fn sips(self, bucket_sips: u8) -> u8 {
        match self {
            Vessel::Bucket => bucket_sips,
            Vessel::Can => 1,
        }
    }
}

#[cfg(test)]
mod tests;
