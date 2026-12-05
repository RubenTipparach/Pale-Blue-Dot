//! Town growth (`town-growth` design 1 to 12): the world's towns grow when
//! the player builds for their people, and shrink when their needs fail.
//!
//! Every rule is a pure function over records, run by the steward (the
//! server's, in multiplayer): [`plot_check`], [`needs`], [`step`],
//! [`wants_to_missions`] and [`handed_in`]. No Bevy, no rendering.
//!
//! - **Only the player builds** (G21): the step changes a town's
//!   [`TownLife`] (households, store, stage, wants) and a template house's
//!   weathered flag, never a cell, a site or a piece.
//! - **Two records**, schema 1, keyed by the town's site id:
//!   [`TownPlan`] (claim, plots, streets) and [`TownLife`].
//! - **A stage is never lost** (design 7).

use crate::economy::jobs::{Job, JobKind, mix, scoped};
use crate::missions::{Kind, ObjectiveEntry};
use crate::sites::SiteKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PROCESS: &str = "town-growth";
pub const PLAN_KIND: &str = "town_plan";
pub const LIFE_KIND: &str = "town_life";
pub const SCHEMA: u32 = 1;
/// The growth layout rule's version, stored with a plan so a later rule
/// never moves a plot in a world that has one.
pub const GROWTH_LAYOUT: u32 = 1;

/// The steward's process: one step a world day.
pub const STEWARD: crate::records::steward::Process = crate::records::steward::Process {
    id: PROCESS,
    period_days: 1,
};

/// What a finished building counts for (design 4, 6).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    #[serde(default)]
    pub beds: u32,
    #[serde(default)]
    pub jobs: f32,
    #[serde(default)]
    pub water: u32,
    #[serde(default)]
    pub market: bool,
    #[serde(default)]
    pub workshop: bool,
    #[serde(default)]
    pub inn: bool,
}

/// `assets/config/town_growth.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tunables {
    pub claim_cells: (u32, u32, u32),
    pub claim_gap_cells: u32,
    pub plot_cells_max: u32,
    pub village_at: u32,
    pub town_at: u32,
    pub food_per_resident: f32,
    pub store_days_start: u32,
    pub food_low_days: u32,
    pub well_serves: u32,
    pub open_water_serves: u32,
    pub jobs_per_resident: f32,
    pub work_met_share: f32,
    pub short_days_to_leave: u32,
    pub dark_days: u32,
    pub weathered_days: u32,
    pub open_wants: u32,
    pub field_cell_food: f32,
    pub pen_food: f32,
    pub food: BTreeMap<String, f32>,
    pub fish_food: f32,
    pub dish_food: f32,
    pub buildings: BTreeMap<String, Counts>,
    pub coins: BTreeMap<WantKind, u64>,
    /// A world town's building is a house when its name holds one of these
    /// words (lower case), with `template_beds` beds.
    pub template_house_words: Vec<String>,
    pub template_beds: u32,
    /// Words in a template building's name that make it an inn, a workshop.
    pub template_inn_words: Vec<String>,
    pub template_workshop_words: Vec<String>,
    /// Planks a weathered house's mending asks for (design 9).
    pub mend_planks: u32,
    /// Whether a town wants power at its town stage. Not in the file: it
    /// is `phases.ron`'s (`early-power` design 16.4), where the want waits
    /// for electricity's phase.
    #[serde(skip)]
    pub power_want: bool,
}

impl Tunables {
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::parse_at(text, crate::phase::Phases::shipped())
    }

    /// [`Tunables::parse`] for a build playing `phases`.
    pub fn parse_at(text: &str, phases: &crate::phase::Phases) -> Result<Self, String> {
        let mut t: Tunables = ron::from_str(text).map_err(|e| format!("town_growth.ron: {e}"))?;
        t.power_want = !phases.want_later("power");
        t.validate()?;
        Ok(t)
    }

    /// The shipped file.
    pub fn shipped() -> Self {
        Self::parse(include_str!("../../../assets/config/town_growth.ron"))
            .expect("the shipped town_growth.ron")
    }

    pub fn validate(&self) -> Result<(), String> {
        let (h, v, t) = self.claim_cells;
        if h == 0 || h > v || v > t {
            return Err("town_growth: claim_cells grow with the stage".into());
        }
        if self.village_at == 0 || self.town_at <= self.village_at {
            return Err("town_growth: village_at before town_at".into());
        }
        if self.plot_cells_max == 0 || self.well_serves == 0 || self.open_wants == 0 {
            return Err("town_growth: plot_cells_max, well_serves, open_wants".into());
        }
        if self.dark_days == 0 || self.weathered_days < self.dark_days {
            return Err("town_growth: dark_days before weathered_days".into());
        }
        if !(0.0..=1.0).contains(&self.work_met_share)
            || self.food_per_resident.is_nan()
            || self.food_per_resident <= 0.0
            || self.jobs_per_resident.is_nan()
            || self.jobs_per_resident <= 0.0
        {
            return Err("town_growth: shares and rates".into());
        }
        for kind in WantKind::ALL {
            if !self.coins.contains_key(&kind) {
                return Err(format!("town_growth: no coins for {}", kind.code()));
            }
        }
        if !self.buildings.values().any(|c| c.beds > 0) {
            return Err("town_growth: no building has beds".into());
        }
        Ok(())
    }

    /// A stage's claim radius, cells.
    pub fn claim(&self, stage: Stage) -> u32 {
        match stage {
            Stage::Hamlet => self.claim_cells.0,
            Stage::Village => self.claim_cells.1,
            Stage::Town => self.claim_cells.2,
        }
    }

    /// What a good feeds: `is_dish` names the cooked dishes.
    pub fn food_of(&self, code: &str, is_dish: bool) -> f32 {
        if is_dish {
            self.dish_food
        } else if code.starts_with("fish:") {
            self.fish_food
        } else {
            self.food.get(code).copied().unwrap_or(0.0)
        }
    }

    /// The presets that count for `pick`, in name order.
    fn presets(&self, pick: impl Fn(&Counts) -> bool) -> Vec<&str> {
        self.buildings
            .iter()
            .filter(|(_, c)| pick(c))
            .map(|(id, _)| id.as_str())
            .collect()
    }
}

/// A town's stage (design 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Stage {
    Hamlet,
    Village,
    Town,
}

impl Stage {
    /// The stage a world town starts at, by what it is.
    pub fn of_kind(kind: SiteKind) -> Stage {
        match kind {
            SiteKind::Walled | SiteKind::Harbour | SiteKind::Cave => Stage::Town,
            _ => Stage::Village,
        }
    }
}

/// A plot's kind (design 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlotKind {
    House,
    Field,
    Pasture,
    Market,
    Workshop,
    Civic,
}

/// A run of whole cells inside a claim, of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    /// Exact cell keys.
    pub cells: Vec<u64>,
    pub kind: PlotKind,
    /// The player who painted it; `None` for the growth layout's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<u32>,
}

/// `town_plan` (design 11): the town's claim, plots and streets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownPlan {
    /// The claim's centre, an exact cell key.
    pub centre: u64,
    /// Its radius, cells.
    pub radius: u32,
    #[serde(default)]
    pub plots: Vec<Plot>,
    /// Cells marked for paving.
    #[serde(default)]
    pub streets: Vec<u64>,
    pub growth_layout: u32,
}

/// One household (design 4): 1 to 4 people in one house.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Household {
    pub id: u64,
    /// Its house: a building's id (a template house's index, or a site's).
    pub house: u64,
    pub people: u8,
    /// The world day it moved in.
    pub since: u64,
    /// What its family name and looks are derived from.
    pub seed: u64,
}

/// A want, most pressing first (design 5, 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WantKind {
    House,
    Food,
    Well,
    Market,
    Work,
    Inn,
    Street,
    Power,
    Wall,
    /// A weathered house to mend (design 9).
    Mend,
}

impl WantKind {
    pub const ALL: [WantKind; 10] = [
        WantKind::House,
        WantKind::Food,
        WantKind::Well,
        WantKind::Market,
        WantKind::Work,
        WantKind::Inn,
        WantKind::Street,
        WantKind::Power,
        WantKind::Wall,
        WantKind::Mend,
    ];

    pub fn code(self) -> &'static str {
        match self {
            WantKind::House => "house",
            WantKind::Food => "food",
            WantKind::Well => "well",
            WantKind::Market => "market",
            WantKind::Work => "work",
            WantKind::Inn => "inn",
            WantKind::Street => "street",
            WantKind::Power => "power",
            WantKind::Wall => "wall",
            WantKind::Mend => "mend",
        }
    }
}

/// `town_life` (design 11): who lives in a town and what it has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TownLife {
    pub stage: Stage,
    #[serde(default)]
    pub households: Vec<Household>,
    /// Food in store.
    pub store: f32,
    /// Days running food or water has been short.
    #[serde(default)]
    pub short_days: u32,
    /// Days each house has stood empty, by house id.
    #[serde(default)]
    pub empty_days: BTreeMap<u64, u32>,
    /// The template houses weathered (design 9).
    #[serde(default)]
    pub weathered: BTreeSet<u64>,
    /// Today's wants, most pressing first.
    #[serde(default)]
    pub wants: Vec<WantKind>,
    /// Want missions handed in so far, by kind: a want mission's id is
    /// derived from it, so a handed-in mission is never posted again.
    #[serde(default)]
    pub served: BTreeMap<WantKind, u32>,
    /// The family waiting for a handed-in house (design 5), first in.
    #[serde(default)]
    pub waiting: Vec<u64>,
    /// The food sold at its market so far, as last counted.
    #[serde(default)]
    pub sold_seen: f32,
    /// The next household's id.
    pub next_household: u64,
    /// The last world day stepped.
    pub evaluated_through: u64,
    /// The people the town had when its record was first written: its
    /// template's water and work are counted for them (design 4, 10).
    #[serde(default)]
    pub founded_people: u32,
    /// The plan's streets still to pave when last stepped: a street
    /// mission asks for them.
    #[serde(default)]
    pub unpaved: u32,
    /// A live line reached the claim when last stepped.
    #[serde(default)]
    pub lined: bool,
    /// The seed of each waiting family whose house mission named it
    /// (`town-growth` 4.2), by household id: it moves in with that seed,
    /// so its family name is the one the mission showed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub family_seeds: BTreeMap<u64, u64>,
}

impl TownLife {
    pub fn people(&self) -> u32 {
        self.households.iter().map(|h| u32::from(h.people)).sum()
    }
}

/// A building in the claim as the step reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct House {
    pub id: u64,
    pub beds: u32,
    /// The world's (a template house), which may weather; a player's never.
    pub template: bool,
}

/// What a town has today, counted from the world by the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// Every building with beds, finished, in the claim.
    pub houses: Vec<House>,
    /// People served by wells in the claim.
    pub well_water: u32,
    /// Whether open fresh water lies in the claim.
    pub open_water: bool,
    /// Jobs in the claim (design 6).
    pub jobs: f32,
    pub market: bool,
    pub workshop: bool,
    pub inn: bool,
    /// A paved road from the claim to another town.
    pub road: bool,
    /// A closed wall round the claim.
    pub walled: bool,
    /// Food sold at its market so far (cumulative).
    pub sold: f32,
    /// Food the town's fields and pens give a day.
    pub grown: f32,
    /// Households with a stove and hot water on a live line.
    pub powered: u32,
    /// The plan's streets marked and not yet paved, cells.
    pub unpaved_streets: u32,
    /// A live line (one a mill or a windmill feeds) reaches into the claim.
    pub lined: bool,
}

/// The needs as shares, 0..=1 (design 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub housing: f32,
    pub food: f32,
    pub water: f32,
    pub work: f32,
    /// At town stage only; never gates a stage.
    pub power: Option<f32>,
}

fn share(have: f32, want: f32) -> f32 {
    if want <= 0.0 {
        1.0
    } else {
        (have / want).clamp(0.0, 1.0)
    }
}

/// The five needs of `life` with `inputs`, for `people` residents.
pub fn needs_for(life: &TownLife, inputs: &Inputs, t: &Tunables, people: u32) -> Needs {
    let p = people as f32;
    let beds: u32 = inputs.houses.iter().map(|h| h.beds).sum();
    let water = inputs.well_water
        + if inputs.open_water {
            t.open_water_serves
        } else {
            0
        };
    let households = life.households.len() as f32;
    Needs {
        housing: share(beds as f32, p),
        food: share(life.store, p * t.food_per_resident),
        water: share(water as f32, p),
        work: share(inputs.jobs, p * t.jobs_per_resident),
        power: (t.power_want && life.stage == Stage::Town)
            .then(|| share(inputs.powered as f32, households)),
    }
}

/// The needs of `life` with `inputs`.
pub fn needs(life: &TownLife, inputs: &Inputs, t: &Tunables) -> Needs {
    needs_for(life, inputs, t, life.people())
}

/// What one day's step did.
#[derive(Clone, Debug, PartialEq)]
pub struct Stepped {
    pub life: TownLife,
    pub moved_in: Option<u64>,
    pub left: Option<u64>,
    pub reached: Option<Stage>,
}

/// One world day of a town (design 8): the store pays, a household moves
/// in or leaves, a stage is reached, wants are listed. `day` is the day
/// stepped; `seed` the town's.
pub fn step(day: u64, life: &TownLife, inputs: &Inputs, t: &Tunables, seed: u64) -> Stepped {
    let mut life = life.clone();
    // 1. The store takes what was sold and grown, and pays the day.
    let sold = (inputs.sold - life.sold_seen).max(0.0);
    life.sold_seen = life.sold_seen.max(inputs.sold);
    life.store += sold + inputs.grown;
    let eat = life.people() as f32 * t.food_per_resident;
    let fed = life.store >= eat;
    life.store = (life.store - eat).max(0.0);
    let now = needs(&life, inputs, t);
    let watered = now.water >= 1.0;
    if fed && watered {
        life.short_days = 0;
    } else {
        life.short_days += 1;
    }
    // 2. A household moves in, a waiting family first.
    let mut moved_in = None;
    let used: BTreeMap<u64, u32> = life.households.iter().fold(BTreeMap::new(), |mut m, h| {
        *m.entry(h.house).or_default() += u32::from(h.people);
        m
    });
    let roll = mix(seed ^ day.wrapping_mul(0x9e37));
    let size = 1 + (roll % 4) as u32;
    let size = if size == 4 && roll & 0x100 == 0 {
        2
    } else {
        size
    };
    let free = inputs
        .houses
        .iter()
        .find(|h| h.beds >= used.get(&h.id).copied().unwrap_or(0) + size.min(h.beds).max(1));
    let can_feed = life.store >= (life.people() + size) as f32 * t.food_per_resident;
    let after = needs_for(&life, inputs, t, life.people() + size);
    if let Some(house) = free
        && fed
        && can_feed
        && after.water >= 1.0
        && after.work >= t.work_met_share
    {
        let people = size.min(house.beds - used.get(&house.id).copied().unwrap_or(0));
        let id = if life.waiting.is_empty() {
            let id = life.next_household;
            life.next_household += 1;
            id
        } else {
            life.waiting.remove(0)
        };
        life.households.push(Household {
            id,
            house: house.id,
            people: people.max(1) as u8,
            since: day,
            seed: life
                .family_seeds
                .remove(&id)
                .unwrap_or_else(|| mix(seed ^ id)),
        });
        moved_in = Some(id);
    }
    // 3. A household leaves after days short: the newest first.
    let mut left = None;
    if moved_in.is_none()
        && life.short_days >= t.short_days_to_leave
        && let Some(h) = life.households.pop()
    {
        left = Some(h.id);
        life.short_days = 0;
    }
    // Empty houses: dark, then a template house weathers; lived in, its
    // count clears. A weathered house is lived in again only once mended.
    let lived: BTreeSet<u64> = life.households.iter().map(|h| h.house).collect();
    for house in &inputs.houses {
        if lived.contains(&house.id) {
            life.empty_days.remove(&house.id);
            continue;
        }
        let d = life.empty_days.entry(house.id).or_default();
        *d += 1;
        if house.template && *d >= t.weathered_days {
            life.weathered.insert(house.id);
        }
    }
    // 4. A stage is reached, never lost.
    let people = life.people();
    let mut reached = None;
    let has_water = inputs.well_water > 0 || inputs.open_water;
    if life.stage == Stage::Hamlet && people >= t.village_at && has_water && inputs.market {
        life.stage = Stage::Village;
        reached = Some(Stage::Village);
    }
    if life.stage == Stage::Village
        && people >= t.town_at
        && inputs.workshop
        && inputs.inn
        && inputs.road
    {
        life.stage = Stage::Town;
        reached = Some(Stage::Town);
    }
    // 5. Wants, most pressing first.
    life.unpaved = inputs.unpaved_streets;
    life.lined = inputs.lined;
    life.wants = wants(&life, inputs, t);
    life.evaluated_through = day;
    Stepped {
        life,
        moved_in,
        left,
        reached,
    }
}

/// A town's wants today (design 5), most pressing first: beds before food,
/// food before water, water before work, work before power.
pub fn wants(life: &TownLife, inputs: &Inputs, t: &Tunables) -> Vec<WantKind> {
    let mut out = Vec::new();
    let people = life.people();
    let beds: u32 = inputs.houses.iter().map(|h| h.beds).sum();
    let next = needs_for(life, inputs, t, people + 2);
    // A household wants to move in and no bed is free.
    if next.food >= 1.0 && next.water >= 1.0 && next.work >= t.work_met_share && beds < people + 1 {
        out.push(WantKind::House);
    }
    // A weathered house waits for the player to mend it.
    if !life.weathered.is_empty() {
        out.push(WantKind::Mend);
    }
    if life.store < people as f32 * t.food_per_resident * t.food_low_days as f32 {
        out.push(WantKind::Food);
    }
    let now = needs(life, inputs, t);
    if now.water < 1.0 || (inputs.well_water == 0 && !inputs.open_water) {
        out.push(WantKind::Well);
    }
    if life.stage >= Stage::Village && !inputs.market {
        out.push(WantKind::Market);
    }
    if now.work < t.work_met_share {
        out.push(WantKind::Work);
    }
    if life.stage == Stage::Village && people >= t.town_at && !inputs.inn {
        out.push(WantKind::Inn);
    }
    if inputs.unpaved_streets > 0 {
        out.push(WantKind::Street);
    }
    if life.stage == Stage::Town {
        if now.power.is_some_and(|p| p < 1.0) {
            out.push(WantKind::Power);
        }
        if !inputs.walled {
            out.push(WantKind::Wall);
        }
    }
    out
}

/// A want mission's id: from the town, the want and how many of it have
/// been handed in, so the same day gives the same board and a handed-in
/// one is never posted again. Never 0.
pub fn want_id(site: u32, kind: WantKind, served: u32) -> u64 {
    mix(mix(0x746f_776e ^ u64::from(site)) ^ ((kind as u64) << 32 | u64::from(served))).max(1)
}

/// The want missions on a town's board (design 5): at most `open_wants`,
/// most pressing first, each a `town-want` job the counting reads like any
/// other. A street is paving the plan's marked cells (`pave <site>:street`);
/// power is a line brought into the claim (`line <site>:line`), once, and
/// once lined (stoves and boilers) is listed but not posted. A mending is
/// planks brought to the market (`sell <site>:planks`).
pub fn wants_to_missions(
    site: u32,
    life: &TownLife,
    t: &Tunables,
    food_codes: &[String],
) -> Vec<Job> {
    let raise = |presets: Vec<&str>| -> ObjectiveEntry {
        ObjectiveEntry {
            kind: Kind::Raise,
            what: presets
                .iter()
                .map(|p| scoped(site, p))
                .collect::<Vec<_>>()
                .join("|"),
            count: 1,
            label: None,
        }
    };
    let mut out = Vec::new();
    for &want in &life.wants {
        if out.len() as u32 >= t.open_wants {
            break;
        }
        let coins = t.coins.get(&want).copied().unwrap_or(0);
        let id = want_id(site, want, life.served.get(&want).copied().unwrap_or(0));
        let (kind, objective, reward, thing) = match want {
            WantKind::House => (
                JobKind::Build,
                raise(t.presets(|c| c.beds > 0 && !c.inn)),
                coins,
                "house",
            ),
            WantKind::Well => (
                JobKind::Build,
                raise(t.presets(|c| c.water > 0)),
                coins,
                "well",
            ),
            WantKind::Market => (
                JobKind::Build,
                raise(t.presets(|c| c.market)),
                coins,
                "shop",
            ),
            WantKind::Work => (
                JobKind::Build,
                raise(t.presets(|c| c.jobs > 0.0 && c.beds == 0)),
                coins,
                "workshop",
            ),
            WantKind::Inn => (JobKind::Build, raise(t.presets(|c| c.inn)), coins, "inn"),
            WantKind::Wall => (
                JobKind::Build,
                raise(vec!["palisade", "stone-wall", "stone-wall-towers"]),
                coins,
                "palisade",
            ),
            WantKind::Food => {
                if food_codes.is_empty() {
                    continue;
                }
                let count =
                    (life.people().max(1) as f32 * t.food_per_resident * t.food_low_days as f32)
                        .ceil()
                        .max(1.0) as u32;
                let job = Job {
                    id,
                    site,
                    kind: JobKind::Gather,
                    objectives: vec![ObjectiveEntry {
                        kind: Kind::Sell,
                        what: food_codes
                            .iter()
                            .map(|c| scoped(site, c))
                            .collect::<Vec<_>>()
                            .join("|"),
                        count,
                        label: None,
                    }],
                    reward: coins * u64::from(count),
                    to: None,
                    thing: food_codes.join("|"),
                };
                out.push(job);
                continue;
            }
            WantKind::Street => (
                JobKind::Build,
                ObjectiveEntry {
                    kind: Kind::Pave,
                    what: scoped(site, "street"),
                    count: life.unpaved.max(1),
                    label: None,
                },
                coins * u64::from(life.unpaved.max(1)),
                "street",
            ),
            WantKind::Power => {
                if life.lined || life.served.contains_key(&WantKind::Power) {
                    continue;
                }
                (
                    JobKind::Build,
                    ObjectiveEntry {
                        kind: Kind::Line,
                        what: scoped(site, "line"),
                        count: 1,
                        label: None,
                    },
                    coins,
                    "line",
                )
            }
            WantKind::Mend => (
                JobKind::Gather,
                ObjectiveEntry {
                    kind: Kind::Sell,
                    what: scoped(site, "planks"),
                    count: t.mend_planks.max(1),
                    label: None,
                },
                coins,
                "planks",
            ),
        };
        out.push(Job {
            id,
            site,
            kind,
            objectives: vec![objective],
            reward,
            to: None,
            // A house mission names the family it is for (4.2).
            thing: if want == WantKind::House {
                format!("{thing}{FAMILY_MARK}{}", family_index(family_seed(id)))
            } else {
                thing.into()
            },
        });
    }
    out
}

/// How many family names the locale file lists (`town_growth.family.<n>`).
pub const FAMILY_NAMES: u64 = 24;

/// Between a house mission's thing and its family's name index.
pub const FAMILY_MARK: char = '@';

/// The family name index of a household's seed.
pub fn family_index(seed: u64) -> u32 {
    (seed % FAMILY_NAMES) as u32
}

/// The seed of the family a house mission `job_id` is for: it moves in
/// with it once the house is handed in.
pub fn family_seed(job_id: u64) -> u64 {
    mix(job_id ^ 0x6661_6d69_6c79)
}

/// A job's thing and the family named in it, if any: `house@3` is a house
/// for family 3.
pub fn split_family(thing: &str) -> (&str, Option<u32>) {
    match thing.split_once(FAMILY_MARK) {
        Some((t, n)) => (t, n.parse().ok()),
        None => (thing, None),
    }
}

/// Whether a want job of this town was handed in (`handed` is the
/// player's handed-in job ids), and which want: the step then counts it
/// served and, for a house, a family waits to move in at the next dawn.
pub fn handed_in(site: u32, life: &TownLife, handed: &BTreeSet<u64>) -> Vec<WantKind> {
    WantKind::ALL
        .into_iter()
        .filter(|&w| handed.contains(&want_id(site, w, life.served.get(&w).copied().unwrap_or(0))))
        .collect()
}

/// Count the handed-in wants served: a house mission's family waits; a
/// mending clears the first weathered house's flag (design 9: the player
/// mends it, the town never does).
pub fn serve(life: &mut TownLife, served: &[WantKind]) {
    serve_at(None, life, served);
}

/// [`serve`] in town `site`: a handed-in house mission's family keeps the
/// seed its mission named it by, so it moves in under that name.
pub fn serve_at(site: Option<u32>, life: &mut TownLife, served: &[WantKind]) {
    for &w in served {
        let before = life.served.get(&w).copied().unwrap_or(0);
        *life.served.entry(w).or_default() += 1;
        if w == WantKind::House {
            if let Some(site) = site {
                let job = want_id(site, w, before);
                life.family_seeds
                    .insert(life.next_household, family_seed(job));
            }
            life.waiting.push(life.next_household);
            life.next_household += 1;
        }
        if w == WantKind::Mend
            && let Some(&house) = life.weathered.iter().next()
        {
            life.weathered.remove(&house);
            life.empty_days.remove(&house);
        }
    }
}

/// A world town's first `town_life` (design 4, 10): its stage by its kind,
/// its people as households in its template houses, a week of food.
pub fn first_life(
    kind: SiteKind,
    houses: &[House],
    people: u32,
    day: u64,
    seed: u64,
    t: &Tunables,
) -> TownLife {
    let mut life = TownLife {
        stage: Stage::of_kind(kind),
        households: Vec::new(),
        store: 0.0,
        short_days: 0,
        empty_days: BTreeMap::new(),
        weathered: BTreeSet::new(),
        wants: Vec::new(),
        served: BTreeMap::new(),
        waiting: Vec::new(),
        sold_seen: 0.0,
        next_household: 1,
        evaluated_through: day,
        founded_people: people,
        unpaved: 0,
        lined: false,
        family_seeds: BTreeMap::new(),
    };
    let mut left = people;
    'houses: for house in houses {
        let mut beds = house.beds;
        while beds > 0 {
            if left == 0 {
                break 'houses;
            }
            let id = life.next_household;
            let size = (1 + (mix(seed ^ id) % 3) as u32).min(beds).min(left);
            life.households.push(Household {
                id,
                house: house.id,
                people: size as u8,
                since: day,
                seed: mix(seed ^ id),
            });
            life.next_household += 1;
            beds -= size;
            left -= size;
        }
    }
    life.store = life.people() as f32 * t.food_per_resident * t.store_days_start as f32;
    life
}

/// The metres a cell spans, flat to flat (the gold standard's mean).
pub const CELL_M: f32 = 2.833;

/// A world town's template houses, by building index (`names` in the
/// settlement record's order): a building whose name holds a house word.
pub fn template_houses(names: &[&str], t: &Tunables) -> Vec<House> {
    names
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            let n = n.to_lowercase();
            t.template_house_words
                .iter()
                .any(|w| n.contains(w.as_str()))
        })
        .map(|(i, _)| House {
            id: i as u64,
            beds: t.template_beds,
            template: true,
        })
        .collect()
}

/// A claim's radius in cells (design 1): the stage's, or the radius that
/// holds the template's footprint of `footprint_cells`, the larger.
pub fn claim_radius(stage: Stage, footprint_cells: usize, t: &Tunables) -> u32 {
    // A hex of radius r holds 3r^2 + 3r + 1 cells.
    let mut r = 0u32;
    while ((3 * r * r + 3 * r + 1) as usize) < footprint_cells {
        r += 1;
    }
    t.claim(stage).max(r)
}

/// What a world town's template gives towards its needs: water and work
/// for the people it was founded with, and the trader's market.
pub fn template_inputs(life: &TownLife, t: &Tunables, inn: bool, workshop: bool) -> Inputs {
    Inputs {
        well_water: life.founded_people,
        jobs: life.founded_people as f32 * t.jobs_per_resident,
        market: true,
        inn,
        workshop,
        ..Default::default()
    }
}

/// Why a plot was refused (design 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotRefused {
    Empty,
    TooBig,
    OutsideClaim,
    NotContiguous,
    /// "Needs a street".
    NoStreet,
    Overlap,
}

/// The hex grid as a plot check reads it.
pub trait Grid {
    /// Cells between two cells.
    fn distance(&self, a: u64, b: u64) -> u32;
    fn adjacent(&self, a: u64, b: u64) -> bool;
    /// Whether a cell is on or beside a street or road: the town's, the
    /// world's or a paved one.
    fn fronts_street(&self, cell: u64) -> bool;
}

/// Whether `cells` may be a plot in `plan` (design 3): inside the claim,
/// contiguous, 1 to `plot_cells_max`, fronting a street, over no other plot.
pub fn plot_check(
    cells: &[u64],
    plan: &TownPlan,
    grid: &impl Grid,
    t: &Tunables,
) -> Result<(), PlotRefused> {
    if cells.is_empty() {
        return Err(PlotRefused::Empty);
    }
    if cells.len() as u32 > t.plot_cells_max {
        return Err(PlotRefused::TooBig);
    }
    if cells
        .iter()
        .any(|&c| grid.distance(plan.centre, c) > plan.radius)
    {
        return Err(PlotRefused::OutsideClaim);
    }
    let taken: BTreeSet<u64> = plan.plots.iter().flat_map(|p| p.cells.clone()).collect();
    if cells.iter().any(|c| taken.contains(c)) {
        return Err(PlotRefused::Overlap);
    }
    // Contiguity: every cell reached from the first through the plot.
    let mut reached = vec![cells[0]];
    let mut i = 0;
    while i < reached.len() {
        let at = reached[i];
        for &c in cells {
            if !reached.contains(&c) && grid.adjacent(at, c) {
                reached.push(c);
            }
        }
        i += 1;
    }
    if reached.len() != cells.len() {
        return Err(PlotRefused::NotContiguous);
    }
    let fronts = cells.iter().any(|&c| {
        grid.fronts_street(c) || plan.streets.iter().any(|&s| s == c || grid.adjacent(c, s))
    });
    if !fronts {
        return Err(PlotRefused::NoStreet);
    }
    Ok(())
}

/// A player's site as a house id, kept apart from a template's building
/// indices.
pub const PLAYER_HOUSE: u64 = 1 << 63;

/// The house id of the player's site `site`.
pub fn player_house(site: u64) -> u64 {
    site | PLAYER_HOUSE
}

/// The households living in houses the player built, with each house's
/// site id, in household order: the ones drawn at their own doors (design
/// 4, 13).
pub fn in_player_houses(life: &TownLife) -> Vec<(u64, &Household)> {
    life.households
        .iter()
        .filter(|h| h.house & PLAYER_HOUSE != 0)
        .map(|h| (h.house & !PLAYER_HOUSE, h))
        .collect()
}

/// A settlement texture and its weathered one (design 9): grey boards,
/// mossed thatch, stained plaster, drawn by `tools/art/weathered_textures.py`
/// into the settlement set. A weathered house is drawn with these in place
/// of its kit's; no piece and no mesh changes.
pub const WEATHERED: &[(&str, &str)] = &[
    ("plank", "plank_weathered"),
    ("boards", "boards_weathered"),
    ("timber", "timber_weathered"),
    ("thatch", "thatch_weathered"),
    ("plaster", "plaster_weathered"),
    ("shingle", "shingle_weathered"),
];

/// The baked boundary stone (`tools/art/wall_props.py`) set round a
/// town's claim (design 1, task 4.4), and how many stand round it.
pub const BOUNDARY_STONE: &str = "boundary_stone";
pub const BOUNDARY_STONES: usize = 12;

/// The texture a weathered house draws in place of `texture`.
pub fn weathered_texture(texture: &str) -> &str {
    WEATHERED
        .iter()
        .find(|(from, _)| *from == texture)
        .map_or(texture, |(_, to)| to)
}

pub mod land;
pub mod layout;
pub mod tree;

#[cfg(test)]
mod tests;
