//! Early power (`early-power` design 4 to 9 and 13): the windmill's wind,
//! the water mill's flow, the light line's networks, the share every
//! appliance runs at, and the work clock a powered station keeps.
//!
//! ONE rule for single player and the server (design 13.9): no Bevy here.
//! The host (the server in multiplayer) is the only caller that publishes a
//! share; a joined client reads the shares it was sent and derives the same
//! networks from the same records, so it never computes a share that decides
//! anything.
//!
//! - **Nodes are stored**: a mill, a pole, an appliance is a block an edit
//!   placed (its record id is its cell and layer, as a station's is). The
//!   sluice is the mill's one setting, a `power-mill` record.
//! - **Networks are derived** ([`networks`]): a union-find over the nodes in
//!   record-id order, never saved. Its id is the smallest record id in it.
//! - **The tick** ([`tick`]): supply, demand and the share in twentieths.
//! - **Nothing is stored between ticks**: there is no battery.
//! - **A powered station's queue** runs on a work clock ([`WorkClock`]): one
//!   checkpoint when its share changes, and progress derived from it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The shipped `assets/config/power.ron`.
pub const POWER_RON: &str = include_str!("../../../assets/config/power.ron");

/// The windmill (design 4).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WindmillSettings {
    /// The sails stand below this wind, m/s.
    pub cut_in_m_s: f32,
    /// Full speed from here, m/s.
    pub full_m_s: f32,
    /// Furled above this, m/s.
    pub furl_m_s: f32,
    /// On a rise: its ground this many layers above every cell within
    /// `rise_radius_cells`.
    pub rise_layers: u16,
    pub rise_radius_cells: u16,
    /// No tree within this many cells.
    pub tree_clear_cells: u16,
    /// A grinder on its floor at full wind, times the hand's speed.
    pub grinder_speed: f32,
    /// Its worth at full wind, kW, for the panel only.
    pub shaft_kw: f32,
    /// The wind it turns on is a mean over this, s.
    pub wind_mean_s: f32,
    /// The ways it can face: this many steps to a turn (design 15.1).
    pub facing_steps: u8,
    /// Its facing share is `max(0, cos a)` raised to this (design 15.2).
    pub facing_exponent: f32,
    /// World seconds a turn of its cap takes; its sails stand meanwhile.
    pub turn_s: f32,
}

/// Wooden shafts and gearboxes (design 15.5).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShaftSettings {
    /// The share of its power a network loses to each shaft cell.
    pub loss_per_cell: f32,
    /// And to each gearbox.
    pub loss_per_gearbox: f32,
    /// What a wooden shaft or gearbox carries, kW.
    pub cap_kw: f32,
    /// A shaft rests on a support this many cells along its run, or nearer.
    pub span_cells: u16,
}

/// The water mill (design 5).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WaterMillSettings {
    /// The slowest water it may be set on, m/s.
    pub min_flow_m_s: f32,
    /// Its rated output from this flow, m/s.
    pub full_flow_m_s: f32,
    pub rated_kw: f32,
    /// The flow it turns on is a mean over this, s.
    pub flow_mean_s: f32,
}

/// The light line (design 6).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LineSettings {
    /// A pole joins every pole this many cells away or nearer.
    pub pole_reach_cells: u16,
    /// A mill or an appliance joins a pole this near.
    pub join_reach_cells: u16,
    /// What a line carries, kW.
    pub capacity_kw: f32,
}

/// The tick (design 13.3).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    /// World seconds between ticks.
    pub tick_s: f32,
    /// The share is published in this many steps.
    pub share_steps: u8,
}

/// One appliance's draw (design 8, 14.1).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplianceRow {
    pub code: String,
    /// kW while it works.
    pub draw_kw: f32,
    /// The share of its recipe time a job takes on power; none is 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_scale: Option<f32>,
}

impl ApplianceRow {
    /// Recipe seconds a world second at full power.
    pub fn speed(&self) -> f64 {
        1.0 / f64::from(self.time_scale.unwrap_or(1.0))
    }
}

/// `assets/config/power.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PowerSettings {
    pub windmill: WindmillSettings,
    pub water_mill: WaterMillSettings,
    pub line: LineSettings,
    pub shaft: ShaftSettings,
    pub network: NetworkSettings,
    pub appliances: Vec<ApplianceRow>,
}

impl Default for PowerSettings {
    fn default() -> Self {
        let row = |code: &str, draw_kw: f32, time_scale: Option<f32>| ApplianceRow {
            code: code.to_string(),
            draw_kw,
            time_scale,
        };
        Self {
            windmill: WindmillSettings {
                cut_in_m_s: 3.0,
                full_m_s: 8.0,
                furl_m_s: 20.0,
                rise_layers: 2,
                rise_radius_cells: 3,
                tree_clear_cells: 2,
                grinder_speed: 2.0,
                shaft_kw: 3.0,
                wind_mean_s: 60.0,
                facing_steps: 12,
                facing_exponent: 1.0,
                turn_s: 2.0,
            },
            water_mill: WaterMillSettings {
                min_flow_m_s: 0.4,
                full_flow_m_s: 1.2,
                rated_kw: 6.0,
                flow_mean_s: 60.0,
            },
            line: LineSettings {
                pole_reach_cells: 4,
                join_reach_cells: 1,
                capacity_kw: 20.0,
            },
            shaft: ShaftSettings {
                loss_per_cell: 0.005,
                loss_per_gearbox: 0.03,
                cap_kw: 8.0,
                span_cells: 2,
            },
            network: NetworkSettings {
                tick_s: 1.0,
                share_steps: 20,
            },
            appliances: vec![
                row(LAMP, 0.1, None),
                row("motor-grinder", 2.0, Some(0.5)),
                row("motor-mixer", 2.5, Some(0.5)),
                row("bellows", 1.5, Some(0.6)),
                row(STOVE, 1.0, Some(0.6)),
                row(BOILER, 1.5, None),
                row(BLAST_FURNACE, 4.0, None),
                row(ROLLING_MILL, 5.0, None),
                row(DOCK_PUMP, 2.0, None),
                row(MILLSTONES, 1.5, None),
                row(SHAFT_GRINDER, 2.0, Some(0.5)),
                row(SHAFT_MIXER, 2.5, Some(0.5)),
                row(SHAFT_SAW, 2.0, None),
                row(SHAFT_ROLLING_MILL, 5.0, None),
                row(SHAFT_BLAST_FURNACE, 4.0, None),
            ],
        }
    }
}

/// The appliance codes this change places as blocks.
pub const LAMP: &str = "electric-lamp";
pub const STOVE: &str = "electric-stove";
pub const BOILER: &str = "boiler";
/// `advanced-smelting` design 1: rung 2 of the steel ladder, on the line.
pub const BLAST_FURNACE: &str = "advanced-blast-furnace";
pub const ROLLING_MILL: &str = "rolling-mill";
/// What a shaft network drives (design 15.4, 16.2): the dock's pump, a
/// windmill's own stones, and a grinder, a mixer or a saw bench set beside
/// a shaft's end or a gearbox.
pub const DOCK_PUMP: &str = "dock-pump";
pub const MILLSTONES: &str = "millstones";
pub const SHAFT_GRINDER: &str = "shaft-grinder";
pub const SHAFT_MIXER: &str = "shaft-mixer";
pub const SHAFT_SAW: &str = "shaft-saw";
/// The steel ladder's second rung on a shaft (`steam-and-coal-power` 7).
pub const SHAFT_ROLLING_MILL: &str = "shaft-rolling-mill";
pub const SHAFT_BLAST_FURNACE: &str = "shaft-blast-furnace";

impl PowerSettings {
    /// The shipped file, parsed and checked.
    pub fn shipped() -> Self {
        let s: Self = ron::from_str(POWER_RON).expect("power.ron parses");
        s.validate().expect("power.ron is valid");
        s
    }

    pub fn validate(&self) -> Result<(), String> {
        let finite = |name: &str, v: f32| {
            if v.is_finite() {
                Ok(())
            } else {
                Err(format!("{name} must be finite"))
            }
        };
        let positive = |name: &str, v: f32| {
            finite(name, v)?;
            if v > 0.0 {
                Ok(())
            } else {
                Err(format!("{name} must be above zero, got {v}"))
            }
        };
        let w = &self.windmill;
        for (n, v) in [
            ("windmill.cut_in_m_s", w.cut_in_m_s),
            ("windmill.full_m_s", w.full_m_s),
            ("windmill.furl_m_s", w.furl_m_s),
        ] {
            finite(n, v)?;
        }
        if !(0.0 <= w.cut_in_m_s && w.cut_in_m_s < w.full_m_s && w.full_m_s < w.furl_m_s) {
            return Err("windmill speeds must ascend: cut_in < full < furl".into());
        }
        positive("windmill.grinder_speed", w.grinder_speed)?;
        positive("windmill.shaft_kw", w.shaft_kw)?;
        positive("windmill.wind_mean_s", w.wind_mean_s)?;
        if !(4..=24).contains(&w.facing_steps) || !w.facing_steps.is_multiple_of(2) {
            return Err("windmill.facing_steps must be even, 4 to 24".into());
        }
        positive("windmill.facing_exponent", w.facing_exponent)?;
        positive("windmill.turn_s", w.turn_s)?;
        let sh = &self.shaft;
        for (n, v) in [
            ("shaft.loss_per_cell", sh.loss_per_cell),
            ("shaft.loss_per_gearbox", sh.loss_per_gearbox),
        ] {
            finite(n, v)?;
            if !(0.0..1.0).contains(&v) {
                return Err(format!("{n} must be in [0, 1), got {v}"));
            }
        }
        positive("shaft.cap_kw", sh.cap_kw)?;
        if sh.span_cells == 0 {
            return Err("shaft.span_cells must be at least 1".into());
        }
        let m = &self.water_mill;
        finite("water_mill.min_flow_m_s", m.min_flow_m_s)?;
        if m.min_flow_m_s < 0.0 {
            return Err("water_mill.min_flow_m_s must not be negative".into());
        }
        positive("water_mill.full_flow_m_s", m.full_flow_m_s)?;
        positive("water_mill.rated_kw", m.rated_kw)?;
        positive("water_mill.flow_mean_s", m.flow_mean_s)?;
        positive("line.capacity_kw", self.line.capacity_kw)?;
        if self.line.pole_reach_cells == 0 {
            return Err("line.pole_reach_cells must be at least 1".into());
        }
        positive("network.tick_s", self.network.tick_s)?;
        if self.network.share_steps == 0 {
            return Err("network.share_steps must be at least 1".into());
        }
        let mut seen = BTreeSet::new();
        for a in &self.appliances {
            if !crate::records::is_word(&a.code) {
                return Err(format!("appliance {:?} is not a word", a.code));
            }
            if !seen.insert(a.code.as_str()) {
                return Err(format!("appliance {} twice", a.code));
            }
            positive(&format!("{}.draw_kw", a.code), a.draw_kw)?;
            if let Some(t) = a.time_scale
                && !(t.is_finite() && t > 0.0 && t <= 1.0)
            {
                return Err(format!("{}.time_scale must be in (0, 1], got {t}", a.code));
            }
        }
        for code in [
            LAMP,
            STOVE,
            BOILER,
            BLAST_FURNACE,
            ROLLING_MILL,
            DOCK_PUMP,
            MILLSTONES,
            SHAFT_GRINDER,
            SHAFT_MIXER,
            SHAFT_SAW,
            SHAFT_ROLLING_MILL,
            SHAFT_BLAST_FURNACE,
        ] {
            if !seen.contains(code) {
                return Err(format!("no appliance row {code}"));
            }
        }
        Ok(())
    }

    pub fn appliance(&self, code: &str) -> Option<&ApplianceRow> {
        self.appliances.iter().find(|a| a.code == code)
    }

    /// A share's fraction, 0..=1.
    pub fn fraction(&self, share: u8) -> f32 {
        fraction(share, self.network.share_steps)
    }

    /// The full share.
    pub fn full(&self) -> u8 {
        self.network.share_steps
    }
}

// ---- The windmill (design 4) ----------------------------------------------

/// The share of its speed a windmill works at in a wind of `v` m/s: none
/// below cut in, rising to full, full to the furl, none above it.
pub fn wind_share(s: &WindmillSettings, v: f32) -> f32 {
    if !v.is_finite() || v < s.cut_in_m_s || v > s.furl_m_s {
        0.0
    } else if v >= s.full_m_s {
        1.0
    } else {
        (v - s.cut_in_m_s) / (s.full_m_s - s.cut_in_m_s)
    }
}

/// The windmill's share in steps, rounded down as the line's is.
pub fn wind_steps(s: &PowerSettings, v: f32) -> u8 {
    steps_of(wind_share(&s.windmill, v), s.network.share_steps)
}

/// Why a mill was not placed (design 4, 5, 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A windmill not on a rise: "Needs higher ground".
    LowGround,
    /// A windmill with a tree too near: "Trees in the way".
    Trees,
    /// A water mill not on moving water: "Needs moving water".
    StillWater,
    /// A sluice asked of something that is no water mill.
    NoMill,
    /// A windmill's cap is still turning.
    Turning,
    /// A level shaft where none can lie: a pentagon, or across the end of
    /// another shaft. "Needs a gearbox here".
    NeedsGearbox,
    /// A shaft with nothing to rest on within its span: "Needs a support".
    NeedsSupport,
}

impl Refused {
    /// Its words, from the locale file.
    pub fn text(self) -> crate::locale::Localized {
        crate::locale::tr(match self {
            Refused::LowGround => "power.needs_rise",
            Refused::Trees => "power.trees",
            Refused::StillWater => "power.needs_flow",
            Refused::NoMill => "power.no_mill",
            Refused::Turning => "power.turning",
            Refused::NeedsGearbox => "power.needs_gearbox",
            Refused::NeedsSupport => "power.needs_support",
        })
    }
}

/// Whether a windmill may stand on ground at layer `here`: it stands
/// `rise_layers` above every cell within `rise_radius_cells` (`around`,
/// each cell's distance and ground layer; cells further out are ignored),
/// and no tree is within `tree_clear_cells` (`trees`, each tree's
/// distance).
pub fn windmill_site(
    s: &WindmillSettings,
    here: i32,
    around: impl IntoIterator<Item = (u16, i32)>,
    trees: impl IntoIterator<Item = u16>,
) -> Result<(), Refused> {
    let rise = i32::from(s.rise_layers);
    for (d, top) in around {
        if d > 0 && d <= s.rise_radius_cells && here < top + rise {
            return Err(Refused::LowGround);
        }
    }
    if trees.into_iter().any(|d| d <= s.tree_clear_cells) {
        return Err(Refused::Trees);
    }
    Ok(())
}

// ---- The water mill (design 5) --------------------------------------------

/// Whether a water mill may stand where its wheel meets water flowing at
/// `flow_m_s` (the flow sample; none over dry ground).
pub fn water_mill_site(s: &WaterMillSettings, flow_m_s: Option<f32>) -> Result<(), Refused> {
    match flow_m_s {
        Some(v) if v.is_finite() && v >= s.min_flow_m_s => Ok(()),
        _ => Err(Refused::StillWater),
    }
}

/// What a water mill makes, kW: its rating times its flow's share of the
/// full flow, none with its sluice shut or its river frozen.
pub fn mill_kw(s: &WaterMillSettings, flow_m_s: f32, sluice_open: bool, frozen: bool) -> f32 {
    if !sluice_open || frozen || !flow_m_s.is_finite() {
        return 0.0;
    }
    s.rated_kw * (flow_m_s / s.full_flow_m_s).clamp(0.0, 1.0)
}

/// The record a water mill's sluice is kept in (design 13.4): its one
/// stored setting. A mill with none is open.
pub const MILL_KIND: &str = "power-mill";
pub const MILL_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct MillRecord {
    pub sluice_open: bool,
    /// A windmill's facing, in `facing_steps` from its cell's side 0
    /// (design 15.1). None on a windmill never turned: it keeps the rule it
    /// was built with, sails that face the wind themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<u8>,
    /// The world second its cap was last turned at: its sails stand for
    /// `turn_s` after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_s: Option<f64>,
    /// A water mill's clutch (design 15.4). None is the line, as built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clutch: Option<Clutch>,
}

impl Default for MillRecord {
    fn default() -> Self {
        Self {
            sluice_open: true,
            facing: None,
            turned_s: None,
            clutch: None,
        }
    }
}

/// What a water mill's wheel drives (design 15.4): its dynamo and the
/// line, or a shaft network at its axle's end. Never both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Clutch {
    #[default]
    Line,
    Shaft,
}

/// A mill's record as the records hold it: the defaults with none.
pub fn mill_record(records: &crate::records::Records, id: u64) -> MillRecord {
    records
        .get(MILL_KIND, id)
        .and_then(|r| r.read::<MillRecord>())
        .unwrap_or_default()
}

/// A mill's sluice as the records hold it: open unless a record says shut.
pub fn sluice_open(records: &crate::records::Records, id: u64) -> bool {
    mill_record(records, id).sluice_open
}

/// Set the sluice of the block at `(cell, layer)`, which is `material` now
/// and whose record is `was`: the record to journal, or why not. The rule
/// the host and the server both decide `Request::Sluice` with.
pub fn set_sluice(
    material: crate::terrain::Material,
    cell: u32,
    layer: u16,
    open: bool,
    was: MillRecord,
) -> Result<crate::records::Record, Refused> {
    if material != crate::terrain::Material::WaterMill {
        return Err(Refused::NoMill);
    }
    Ok(mill_line(
        cell,
        layer,
        MillRecord {
            sluice_open: open,
            ..was
        },
    ))
}

/// A mill's record as one line.
fn mill_line(cell: u32, layer: u16, record: MillRecord) -> crate::records::Record {
    crate::records::Record::of(
        MILL_KIND,
        crate::station::record_id(cell, layer),
        MILL_SCHEMA,
        &record,
    )
}

/// Set the clutch of the water mill at `(cell, layer)` (design 15.4): the
/// record to journal, or why not. The rule `Request::Clutch` is decided
/// with.
pub fn set_clutch(
    material: crate::terrain::Material,
    cell: u32,
    layer: u16,
    clutch: Clutch,
    was: MillRecord,
) -> Result<crate::records::Record, Refused> {
    if material != crate::terrain::Material::WaterMill {
        return Err(Refused::NoMill);
    }
    Ok(mill_line(
        cell,
        layer,
        MillRecord {
            clutch: Some(clutch),
            ..was
        },
    ))
}

/// Turn the windmill at `(cell, layer)` to `facing` at world second
/// `now_s` (design 15.1): the record to journal, or why not. A windmill
/// still turning is refused. The rule `Request::Facing` is decided with.
pub fn set_facing(
    s: &WindmillSettings,
    material: crate::terrain::Material,
    cell: u32,
    layer: u16,
    facing: u8,
    now_s: f64,
    was: MillRecord,
) -> Result<crate::records::Record, Refused> {
    if material != crate::terrain::Material::Windmill || facing >= s.facing_steps {
        return Err(Refused::NoMill);
    }
    if turning(s, &was, now_s) {
        return Err(Refused::Turning);
    }
    Ok(mill_line(
        cell,
        layer,
        MillRecord {
            facing: Some(facing),
            turned_s: Some(now_s),
            ..was
        },
    ))
}

/// Whether a windmill's cap is still turning at `now_s`: its sails stand.
pub fn turning(s: &WindmillSettings, record: &MillRecord, now_s: f64) -> bool {
    record
        .turned_s
        .is_some_and(|t| now_s >= t && now_s - t < f64::from(s.turn_s))
}

/// The facing one step left (`-1`) or right (`+1`) of `facing`.
pub fn facing_stepped(s: &WindmillSettings, facing: u8, step: i8) -> u8 {
    let n = i16::from(s.facing_steps.max(1));
    (i16::from(facing) + i16::from(step)).rem_euclid(n) as u8
}

/// The facing nearest the level direction `toward` for a windmill in
/// `cell`, given the direction to its side 0 (`side0`) and its up: what a
/// ghost aimed by the view snaps to (design 15.1).
pub fn facing_toward(
    s: &WindmillSettings,
    up: glam::Vec3,
    side0: glam::Vec3,
    toward: glam::Vec3,
) -> u8 {
    let flat = |v: glam::Vec3| (v - up * v.dot(up)).normalize_or_zero();
    let (a, t) = (flat(side0), flat(toward));
    let b = up.cross(a);
    let angle = t.dot(b).atan2(t.dot(a)).rem_euclid(std::f32::consts::TAU);
    let n = f32::from(s.facing_steps);
    ((angle / std::f32::consts::TAU * n).round() as i32).rem_euclid(n as i32) as u8
}

/// The level direction a windmill facing `facing` looks: its side 0's
/// direction turned counter-clockwise (seen from above) by `facing` steps.
pub fn facing_direction(
    s: &WindmillSettings,
    up: glam::Vec3,
    side0: glam::Vec3,
    facing: u8,
) -> glam::Vec3 {
    let a = (side0 - up * side0.dot(up)).normalize_or_zero();
    let b = up.cross(a);
    let angle = f32::from(facing) / f32::from(s.facing_steps.max(1)) * std::f32::consts::TAU;
    a * angle.cos() + b * angle.sin()
}

/// A windmill's facing share (design 15.2): `max(0, cos a) ^ exponent`,
/// where `a` is the angle between the way its sails face (`facing`, a
/// level unit vector) and the way the wind comes from (`wind`, the mean
/// wind's level vector, which blows the other way). None with no wind to
/// take a direction from.
pub fn facing_share(s: &WindmillSettings, facing: glam::Vec3, wind: glam::Vec3) -> f32 {
    let from = -wind.normalize_or_zero();
    let cos = facing.normalize_or_zero().dot(from);
    if !cos.is_finite() || cos <= 0.0 {
        return 0.0;
    }
    cos.min(1.0).powf(s.facing_exponent)
}

/// A windmill's share (design 15.2): its wind share times its facing
/// share. A windmill with no facing in its record keeps a facing share of
/// 1 (the rule it was built with); one turning its cap gives nothing.
pub fn windmill_share(
    s: &WindmillSettings,
    record: &MillRecord,
    speed_m_s: f32,
    wind: glam::Vec3,
    facing_of: impl Fn(u8) -> glam::Vec3,
    now_s: f64,
) -> f32 {
    if turning(s, record, now_s) {
        return 0.0;
    }
    let face = match record.facing {
        None => 1.0,
        Some(f) => facing_share(s, facing_of(f), wind),
    };
    wind_share(s, speed_m_s) * face
}

// ---- A mean over a window (design 13.4) -----------------------------------

/// The mean of a sampled value over the last `window_s` world seconds, so a
/// ripple is not a brownout and a gust does not flicker the lamps. Derived:
/// rebuilt from the samples after a load, never saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mean {
    samples: VecDeque<(f64, f32)>,
}

impl Mean {
    /// Take a sample at `at_s` and give the mean over `window_s` to it.
    pub fn push(&mut self, at_s: f64, value: f32, window_s: f32) -> f32 {
        if let Some(&(last, _)) = self.samples.back()
            && at_s < last
        {
            // The clock went back (a world reopened): start again.
            self.samples.clear();
        }
        self.samples.push_back((at_s, value));
        while let Some(&(t, _)) = self.samples.front() {
            if at_s - t > f64::from(window_s) && self.samples.len() > 1 {
                self.samples.pop_front();
            } else {
                break;
            }
        }
        self.value()
    }

    pub fn value(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        self.samples.iter().map(|s| s.1).sum::<f32>() / self.samples.len() as f32
    }
}

// ---- The network (design 13.2) --------------------------------------------

/// What a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// A water mill: a source.
    Mill,
    /// A power pole.
    Pole,
    /// Anything that draws: a lamp, a stove, a boiler, a motor, a belt.
    Appliance,
    /// A windmill: shaft power only, it joins no network (survey G14).
    Windmill,
    /// A water wheel (design 16.2): a shaft network's source only, it joins
    /// no line.
    Wheel,
    /// A daylight switch or a lever (`early-automation` A7): closed, a pole
    /// that joins as a pole does; open, a pole that joins nothing past
    /// itself, so it splits the line by a player's choice or the sun's
    /// (design 13.2).
    Switch,
}

/// One node: its record id (its cell and layer, [`crate::station::record_id`]),
/// its cell and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Node {
    pub id: u64,
    pub cell: u32,
    pub kind: NodeKind,
}

impl Node {
    pub fn new(cell: u32, layer: u16, kind: NodeKind) -> Self {
        Self {
            id: crate::station::record_id(cell, layer),
            cell,
            kind,
        }
    }
}

/// The node kind a block is, if it is one.
pub fn node_kind(material: crate::terrain::Material) -> Option<NodeKind> {
    use crate::terrain::Material as M;
    Some(match material {
        M::WaterMill => NodeKind::Mill,
        M::PowerPole => NodeKind::Pole,
        M::ElectricLamp | M::ElectricStove | M::Boiler => NodeKind::Appliance,
        // `early-automation`: the saw bench, a belt's drive and the fence
        // draw on the line; the switches route it.
        M::SawBench | M::BeltDrive | M::ElectricFence => NodeKind::Appliance,
        // `advanced-smelting` design 1: rung 2's furnace and the rolling
        // mill run on the line (the water mill's, standing in for a dam).
        M::AdvancedBlastFurnace | M::RollingMill => NodeKind::Appliance,
        M::DaylightSwitch | M::Lever => NodeKind::Switch,
        M::Windmill => NodeKind::Windmill,
        M::WaterWheel => NodeKind::Wheel,
        _ => return None,
    })
}

/// Every power node an edit placed, in record-id order: the nodes are the
/// blocks themselves, so a pole broken is a node gone with no list kept
/// beside the edits to forget it in.
pub fn nodes_of(edits: &crate::edits::Edits) -> Vec<Node> {
    let mut nodes: Vec<Node> = edits
        .all()
        .into_iter()
        .filter_map(|e| node_kind(e.material).map(|k| Node::new(e.cell, e.layer, k)))
        .collect();
    nodes.sort();
    nodes
}

/// The appliance row a block draws by.
pub fn appliance_code(material: crate::terrain::Material) -> Option<&'static str> {
    use crate::terrain::Material as M;
    match material {
        M::ElectricLamp => Some(LAMP),
        M::ElectricStove => Some(STOVE),
        M::Boiler => Some(BOILER),
        M::AdvancedBlastFurnace => Some(BLAST_FURNACE),
        M::RollingMill => Some(ROLLING_MILL),
        _ => None,
    }
}

/// Every node's network: derived, never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Networks {
    /// Each joined node's network id, by node id. A windmill is in none.
    pub of: BTreeMap<u64, u64>,
}

impl Networks {
    /// The network a node is on.
    pub fn network(&self, node: u64) -> Option<u64> {
        self.of.get(&node).copied()
    }

    /// Every network id, in order.
    pub fn ids(&self) -> BTreeSet<u64> {
        self.of.values().copied().collect()
    }

    /// The nodes on one network, in id order.
    pub fn members(&self, network: u64) -> Vec<u64> {
        self.of
            .iter()
            .filter(|(_, n)| **n == network)
            .map(|(id, _)| *id)
            .collect()
    }
}

/// The cells within `reach` steps of `cell`, with their distance (the cell
/// itself at 0), found by `neighbours`.
pub fn within(cell: u32, reach: u16, neighbours: &impl Fn(u32) -> Vec<u32>) -> BTreeMap<u32, u16> {
    let mut seen = BTreeMap::from([(cell, 0u16)]);
    let mut edge = vec![cell];
    for d in 1..=reach {
        let mut next = Vec::new();
        for c in edge {
            for n in neighbours(c) {
                if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(n) {
                    e.insert(d);
                    next.push(n);
                }
            }
        }
        edge = next;
    }
    seen
}

/// The networks of `nodes` (design 13.2): a pole joins every pole within
/// `pole_reach_cells`, a mill or an appliance joins a pole within
/// `join_reach_cells`, two nodes in one cell join; a windmill joins nothing.
/// A union-find in record-id order, its result the same whatever order the
/// nodes are given in; each network's id is its smallest node id.
pub fn networks(
    nodes: &[Node],
    line: &LineSettings,
    neighbours: impl Fn(u32) -> Vec<u32>,
) -> Networks {
    networks_with(nodes, line, neighbours, &BTreeSet::new())
}

/// [`networks`] with the switches in `open` open (`early-automation` A7):
/// an open switch is on no network at all, so the line past it is its own
/// network, or none; a closed one joins as a pole.
pub fn networks_with(
    nodes: &[Node],
    line: &LineSettings,
    neighbours: impl Fn(u32) -> Vec<u32>,
    open: &BTreeSet<u64>,
) -> Networks {
    let mut sorted: Vec<Node> = nodes
        .iter()
        .copied()
        .filter(|n| !matches!(n.kind, NodeKind::Windmill | NodeKind::Wheel))
        .filter(|n| !(n.kind == NodeKind::Switch && open.contains(&n.id)))
        .map(|n| {
            if n.kind == NodeKind::Switch {
                Node {
                    kind: NodeKind::Pole,
                    ..n
                }
            } else {
                n
            }
        })
        .collect();
    sorted.sort();
    sorted.dedup_by_key(|n| n.id);
    let mut parent: Vec<usize> = (0..sorted.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (root(parent, a), root(parent, b));
        // The smaller index (the smaller id) stays the root.
        if ra < rb {
            parent[rb] = ra;
        } else if rb < ra {
            parent[ra] = rb;
        }
    };
    let mut by_cell: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, n) in sorted.iter().enumerate() {
        by_cell.entry(n.cell).or_default().push(i);
    }
    // Two nodes in one cell.
    for list in by_cell.values() {
        for w in list.windows(2) {
            join(&mut parent, w[0], w[1]);
        }
    }
    for (i, n) in sorted.iter().enumerate() {
        if n.kind != NodeKind::Pole {
            continue;
        }
        let reach = line.pole_reach_cells.max(line.join_reach_cells);
        for (cell, d) in within(n.cell, reach, &neighbours) {
            let Some(there) = by_cell.get(&cell) else {
                continue;
            };
            for &j in there {
                let limit = if sorted[j].kind == NodeKind::Pole {
                    line.pole_reach_cells
                } else {
                    line.join_reach_cells
                };
                if d <= limit {
                    join(&mut parent, i, j);
                }
            }
        }
    }
    let mut of = BTreeMap::new();
    for i in 0..sorted.len() {
        let r = root(&mut parent, i);
        of.insert(sorted[i].id, sorted[r].id);
    }
    Networks { of }
}

/// The networks of nodes on the planet's own cells.
pub fn networks_on_planet(nodes: &[Node], line: &LineSettings) -> Networks {
    networks(nodes, line, crate::roads::neighbours)
}

// ---- The tick and the share (design 13.3 to 13.5) --------------------------

/// A fraction in `steps`, rounded down, for a value in 0..=1.
pub fn steps_of(fraction: f32, steps: u8) -> u8 {
    if !fraction.is_finite() || fraction <= 0.0 {
        return 0;
    }
    // A hair over, so 6/6 is a whole and not 19.999 twentieths.
    let n = (f64::from(fraction.min(1.0)) * f64::from(steps) + 1e-6).floor();
    n.clamp(0.0, f64::from(steps)) as u8
}

/// A share's fraction, 0..=1.
pub fn fraction(share: u8, steps: u8) -> f32 {
    f32::from(share.min(steps)) / f32::from(steps.max(1))
}

/// The share a network gives with `supply_kw` made and `demand_kw` asked:
/// `min(1, min(supply, capacity) / demand)` rounded down to `steps`, and
/// whole when nothing draws.
pub fn share_of(supply_kw: f32, demand_kw: f32, capacity_kw: f32, steps: u8) -> u8 {
    if demand_kw.is_nan() || demand_kw <= 0.0 {
        return steps;
    }
    let carried = supply_kw.max(0.0).min(capacity_kw);
    steps_of(carried / demand_kw, steps)
}

/// One network after a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetState {
    pub supply_kw: f32,
    pub demand_kw: f32,
    /// In `share_steps`.
    pub share: u8,
}

/// One tick (design 13.3): each network's supply (its mills' output now,
/// `supply` by node id), its demand (its working appliances' draw now,
/// `loads` by node id) and its share. A node not on a network is ignored.
pub fn tick(
    networks: &Networks,
    supply: &BTreeMap<u64, f32>,
    loads: &BTreeMap<u64, f32>,
    s: &PowerSettings,
) -> BTreeMap<u64, NetState> {
    let mut out: BTreeMap<u64, NetState> = networks
        .ids()
        .into_iter()
        .map(|id| {
            (
                id,
                NetState {
                    supply_kw: 0.0,
                    demand_kw: 0.0,
                    share: 0,
                },
            )
        })
        .collect();
    for (node, kw) in supply {
        if let Some(n) = networks.network(*node).and_then(|n| out.get_mut(&n)) {
            n.supply_kw += kw.max(0.0);
        }
    }
    for (node, kw) in loads {
        if let Some(n) = networks.network(*node).and_then(|n| out.get_mut(&n)) {
            n.demand_kw += kw.max(0.0);
        }
    }
    for n in out.values_mut() {
        n.share = share_of(
            n.supply_kw,
            n.demand_kw,
            s.line.capacity_kw,
            s.network.share_steps,
        );
    }
    out
}

/// The shares as published: each network's, by id.
pub type Shares = BTreeMap<u64, u8>;

/// What changed between two publications: every network whose share moved
/// or that is new. A network gone is not sent; a node on no network known
/// reads as 0.
pub fn changed(before: &Shares, after: &Shares) -> Vec<(u64, u8)> {
    after
        .iter()
        .filter(|(id, s)| before.get(id) != Some(s))
        .map(|(id, s)| (*id, *s))
        .collect()
}

/// The share a node runs at, as `shares` has its network's.
pub fn node_share(networks: &Networks, shares: &Shares, node: u64) -> u8 {
    networks
        .network(node)
        .and_then(|n| shares.get(&n).copied())
        .unwrap_or(0)
}

// ---- A powered station's work clock (design 13.6) --------------------------

/// The record a powered station's checkpoint is kept in: its id is the
/// station's ([`crate::station::record_id`]).
pub const CLOCK_KIND: &str = "power-clock";
pub const CLOCK_SCHEMA: u32 = 1;

/// One checkpoint: at world second `at_s` the station had worked `done_s`
/// recipe seconds, and from then on it works at `share` (in `steps`) times
/// `speed` recipe seconds a world second.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Checkpoint {
    pub at_s: f64,
    pub done_s: f64,
    pub share: u8,
}

/// A powered station's clock: the recipe seconds it has worked, which its
/// queue runs on in place of world time ([`crate::station::StationState`]
/// takes it as its `now_s`). A station with no checkpoint has not worked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct WorkClock {
    pub last: Option<Checkpoint>,
}

impl WorkClock {
    /// Recipe seconds worked by world second `now_s`.
    pub fn at(&self, now_s: f64, steps: u8, speed: f64) -> f64 {
        match self.last {
            None => 0.0,
            Some(c) => {
                c.done_s + f64::from(fraction(c.share, steps)) * speed * (now_s - c.at_s).max(0.0)
            }
        }
    }

    /// The share it runs at now (none before its first checkpoint).
    pub fn share(&self) -> u8 {
        self.last.map_or(0, |c| c.share)
    }

    /// Run at `share` from world second `now_s`: a new checkpoint when the
    /// share moved (the record's one new line), none when it did not.
    pub fn reshare(&mut self, now_s: f64, share: u8, steps: u8, speed: f64) -> bool {
        if self.last.is_some_and(|c| c.share == share) {
            return false;
        }
        let done_s = self.at(now_s, steps, speed);
        self.last = Some(Checkpoint {
            at_s: now_s,
            done_s,
            share,
        });
        true
    }

    /// The clock recomputed with no checkpoint (design 13.6): from world
    /// second `from_s`, when it had `done_s`, to `now_s`, one tick of
    /// `tick_s` at a time at the share `share_at` gives for that tick's
    /// start. What a lost checkpoint is rebuilt from: the records and the
    /// clock.
    pub fn recompute(
        from_s: f64,
        done_s: f64,
        now_s: f64,
        tick_s: f64,
        steps: u8,
        speed: f64,
        share_at: impl Fn(f64) -> u8,
    ) -> f64 {
        let mut done = done_s;
        let mut t = from_s;
        while t < now_s {
            let next = (t + tick_s).min(now_s);
            done += f64::from(fraction(share_at(t), steps)) * speed * (next - t);
            t = next;
        }
        done
    }
}

/// A station's work clock as the records hold it.
pub fn work_clock(records: &crate::records::Records, id: u64) -> WorkClock {
    records
        .get(CLOCK_KIND, id)
        .and_then(|r| r.read::<WorkClock>())
        .unwrap_or_default()
}

/// The record a work clock is written as.
pub fn clock_record(id: u64, clock: &WorkClock) -> crate::records::Record {
    crate::records::Record::of(CLOCK_KIND, id, CLOCK_SCHEMA, clock)
}

/// What a powered station draws now, kW: its row's draw while it has a job
/// being worked, nothing with an empty queue (design 13.5). A job stopped
/// at a share of 0 still asks, so the share it waits on is the one that
/// would run it.
pub fn draw_kw(row: &ApplianceRow, working: bool) -> f32 {
    if working { row.draw_kw } else { 0.0 }
}

/// The light a lamp gives on `share` (0..=steps), on the field's 0..15
/// scale: its full level times the share, dark at 0.
pub fn lamp_level(full: u8, share: u8, steps: u8) -> u8 {
    (f32::from(full) * fraction(share, steps)).round() as u8
}

// ---- Fittings and the windmill's floor (design, "Fittings", 2026-12-01) ---

/// The record a station's fitting is kept in: one per station, its id the
/// station's record id. A station with none is driven by hand.
pub const FIT_KIND: &str = "power-fit";
pub const FIT_SCHEMA: u32 = 1;

/// What may be fitted to a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fitting {
    Motor,
    Bellows,
}

impl Fitting {
    /// The good it is fitted from.
    pub fn good(self) -> &'static str {
        match self {
            Fitting::Motor => "motor",
            Fitting::Bellows => "bellows",
        }
    }

    /// The fitting a good is, if it is one.
    pub fn of_good(code: &str) -> Option<Self> {
        match code {
            "motor" => Some(Fitting::Motor),
            "bellows" => Some(Fitting::Bellows),
            _ => None,
        }
    }
}

/// A fitting's stored body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FitRecord {
    pub fit: Fitting,
}

/// The `power.ron` appliance row `fitting` on a `material` station draws
/// by: the one rule of what fits where.
pub fn fit_code(material: crate::terrain::Material, fitting: Fitting) -> Option<&'static str> {
    use crate::terrain::Material as M;
    match (material, fitting) {
        (M::Grinder, Fitting::Motor) => Some("motor-grinder"),
        (M::Mixer, Fitting::Motor) => Some("motor-mixer"),
        (M::Forge, Fitting::Bellows) => Some("bellows"),
        _ => None,
    }
}

/// The mission name a driven station counts under (`drive <name>`).
pub fn drive_name(material: crate::terrain::Material) -> Option<&'static str> {
    use crate::terrain::Material as M;
    match material {
        M::Grinder => Some("grinder"),
        M::Mixer => Some("mixer"),
        M::Forge => Some("bellows"),
        _ => None,
    }
}

/// Why a fitting was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitRefused {
    /// Not a station this fits: "Does not fit".
    NoFit,
    /// Already fitted.
    Fitted,
    /// A job in hand: the queue would change clocks under it.
    Busy,
}

impl FitRefused {
    /// Its words, from the locale file.
    pub fn text(self) -> crate::locale::Localized {
        crate::locale::tr(match self {
            FitRefused::NoFit => "power.no_fit",
            FitRefused::Fitted => "power.fitted",
            FitRefused::Busy => "power.busy",
        })
    }
}

/// The fitting the records hold for station `id`.
pub fn fitted(records: &crate::records::Records, id: u64) -> Option<Fitting> {
    records
        .get(FIT_KIND, id)
        .and_then(|r| r.read::<FitRecord>())
        .map(|f| f.fit)
}

/// The fitting a stood `material` station at `id` is driven by: a stored
/// fitting that fits what stands there now.
pub fn fitted_on(
    records: &crate::records::Records,
    id: u64,
    material: crate::terrain::Material,
) -> Option<Fitting> {
    fitted(records, id).filter(|&f| fit_code(material, f).is_some())
}

/// Fit `fitting` to the `material` station at `(cell, layer)`: the record
/// to journal, or why not. `busy` is whether its queue holds a job.
pub fn fit(
    records: &crate::records::Records,
    material: crate::terrain::Material,
    cell: u32,
    layer: u16,
    fitting: Fitting,
    busy: bool,
) -> Result<crate::records::Record, FitRefused> {
    if fit_code(material, fitting).is_none() {
        return Err(FitRefused::NoFit);
    }
    let id = crate::station::record_id(cell, layer);
    if fitted_on(records, id, material).is_some() {
        return Err(FitRefused::Fitted);
    }
    if busy {
        return Err(FitRefused::Busy);
    }
    Ok(crate::records::Record::of(
        FIT_KIND,
        id,
        FIT_SCHEMA,
        &FitRecord { fit: fitting },
    ))
}

/// The appliance row a block draws by, its fitting counted.
pub fn appliance_code_fitted(
    material: crate::terrain::Material,
    fitting: Option<Fitting>,
) -> Option<&'static str> {
    appliance_code(material).or_else(|| fitting.and_then(|f| fit_code(material, f)))
}

/// Every power node, a fitted station an appliance among them: the nodes
/// of [`nodes_of`] and each station a stored fitting fits.
pub fn nodes_of_fitted(
    edits: &crate::edits::Edits,
    records: &crate::records::Records,
) -> Vec<Node> {
    let mut nodes: Vec<Node> = edits
        .all()
        .into_iter()
        .filter_map(|e| {
            node_kind(e.material)
                .or_else(|| {
                    fitted_on(
                        records,
                        crate::station::record_id(e.cell, e.layer),
                        e.material,
                    )
                    .map(|_| NodeKind::Appliance)
                })
                .map(|k| Node::new(e.cell, e.layer, k))
        })
        .collect();
    nodes.sort();
    nodes
}

/// The windmill whose floor the grinder at `(cell, layer)` stands on: a
/// windmill in a neighbouring cell on its layer. Each windmill turns one
/// grinder, the lowest record id beside it; `grinders` are every grinder's
/// `(cell, layer)`.
pub fn on_floor(
    cell: u32,
    layer: u16,
    windmills: &[Node],
    grinders: &[(u32, u16)],
    neighbours: &impl Fn(u32) -> Vec<u32>,
) -> Option<u64> {
    let me = crate::station::record_id(cell, layer);
    let around = neighbours(cell);
    windmills
        .iter()
        .filter(|w| w.kind == NodeKind::Windmill && (w.id & 0xffff) as u16 == layer)
        .filter(|w| around.contains(&w.cell))
        .find(|w| {
            let near = neighbours(w.cell);
            grinders
                .iter()
                .filter(|&&(c, l)| l == layer && near.contains(&c))
                .map(|&(c, l)| crate::station::record_id(c, l))
                .min()
                == Some(me)
        })
        .map(|w| w.id)
}

pub mod shaft;

#[cfg(test)]
mod tests;
