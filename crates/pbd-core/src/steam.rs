//! Steam (`steam-and-coal-power` design 2 to 5): what a fuel is worth in a
//! firebox, how long water lasts, and what the steam turns.
//!
//! ONE rule for every boiler: the one that stands in a cell, fired through
//! its station queue, and the one that travels, whose fire and water are a
//! [`Tender`]. Nothing here knows Bevy, the shaft network or the line: a
//! steaming boiler is worth a number of kW, and [`engine_kw`] says what
//! each engine beside it gets.
//!
//! Derived, like a station's queue: a fire burns down from the moment it
//! was stoked, and nothing is written while it burns.

use crate::goods::Good;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// The two blocks, in code order: the boiler and the engine.
pub const BLOCKS: [crate::terrain::Material; 2] = [
    crate::terrain::Material::SteamBoiler,
    crate::terrain::Material::SteamEngine,
];

/// The shipped `assets/config/steam.ron`.
pub const STEAM_RON: &str = include_str!("../../../assets/config/steam.ron");

/// One fuel's heat.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FuelRow {
    /// The good's code.
    pub good: String,
    /// What one item gives a fire, MJ.
    pub heat_mj: f32,
}

/// A boiler's firebox and water.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoilerSettings {
    /// What a firebox burns, kW of heat.
    pub fire_kw: f32,
    /// A bucket of water steams this long, s.
    pub bucket_s: f32,
    /// What a steaming boiler's steam is worth on a shaft, kW.
    pub steam_kw: f32,
    /// Fuel items in one firing.
    pub charge: u16,
}

/// A steam engine.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EngineSettings {
    /// The most one engine turns a shaft with, kW.
    pub rated_kw: f32,
}

/// What a tender holds.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TenderSettings {
    /// The most fire it holds, s of steaming.
    pub fuel_s: f32,
    /// And water, s of steaming.
    pub water_s: f32,
}

/// `assets/config/steam.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SteamSettings {
    pub fuels: Vec<FuelRow>,
    pub boiler: BoilerSettings,
    pub engine: EngineSettings,
    pub tender: TenderSettings,
}

impl Default for SteamSettings {
    fn default() -> Self {
        let fuel = |good: &str, heat_mj: f32| FuelRow {
            good: good.to_string(),
            heat_mj,
        };
        Self {
            fuels: vec![
                fuel("log", 15.0),
                fuel("charcoal", 25.0),
                fuel("coal", 30.0),
                fuel("coke", 40.0),
            ],
            boiler: BoilerSettings {
                fire_kw: 500.0,
                bucket_s: 320.0,
                steam_kw: 8.0,
                charge: 4,
            },
            engine: EngineSettings { rated_kw: 8.0 },
            tender: TenderSettings {
                fuel_s: 1920.0,
                water_s: 1920.0,
            },
        }
    }
}

impl SteamSettings {
    /// The shipped file, read and checked once.
    pub fn shipped() -> &'static Self {
        static SHIPPED: OnceLock<SteamSettings> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            let s: SteamSettings =
                ron::from_str(STEAM_RON).unwrap_or_else(|e| panic!("steam.ron: {e}"));
            s.validate().unwrap_or_else(|e| panic!("steam.ron: {e}"));
            s
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        let positive = |name: &str, v: f32| {
            if v.is_finite() && v > 0.0 {
                Ok(())
            } else {
                Err(format!("{name} must be above zero, got {v}"))
            }
        };
        positive("boiler.fire_kw", self.boiler.fire_kw)?;
        positive("boiler.bucket_s", self.boiler.bucket_s)?;
        positive("boiler.steam_kw", self.boiler.steam_kw)?;
        positive("engine.rated_kw", self.engine.rated_kw)?;
        positive("tender.fuel_s", self.tender.fuel_s)?;
        positive("tender.water_s", self.tender.water_s)?;
        if self.boiler.charge == 0 {
            return Err("boiler.charge must be at least 1".into());
        }
        if self.fuels.is_empty() {
            return Err("no fuels".into());
        }
        let mut seen = BTreeSet::new();
        for f in &self.fuels {
            let Some(good) = Good::by_code(&f.good) else {
                return Err(format!("fuel {:?} is no good", f.good));
            };
            if !seen.insert(f.good.as_str()) {
                return Err(format!("fuel {} twice", f.good));
            }
            positive(&format!("{}.heat_mj", f.good), f.heat_mj)?;
            let firing = self.burn_s(good, self.boiler.charge);
            if firing > f64::from(self.boiler.bucket_s) {
                return Err(format!(
                    "a charge of {} burns {firing} s, longer than a bucket's {}",
                    f.good, self.boiler.bucket_s
                ));
            }
        }
        Ok(())
    }

    /// A good's row, if it burns.
    pub fn fuel(&self, good: Good) -> Option<&FuelRow> {
        let code = good.row().code;
        self.fuels.iter().find(|f| f.good == code)
    }

    /// How long `count` of `good` fires a boiler, s; none for what does not
    /// burn.
    pub fn burn_s(&self, good: Good, count: u16) -> f64 {
        self.fuel(good).map_or(0.0, |f| {
            f64::from(f.heat_mj) * 1000.0 / f64::from(self.boiler.fire_kw) * f64::from(count)
        })
    }

    /// The fuels, as goods, in the file's order.
    pub fn fuels(&self) -> Vec<Good> {
        self.fuels
            .iter()
            .filter_map(|f| Good::by_code(&f.good))
            .collect()
    }
}

/// What each engine gives its shaft, kW (design 5).
///
/// `boilers` is each steaming boiler beside any engine, as the ids of the
/// engines beside it; `engines` the engines asked about. A boiler's
/// `steam_kw` is split evenly among its engines, and an engine gives the
/// sum from its boilers, capped at its rating. In the order given, so the
/// same on every machine.
pub fn engine_kw(s: &SteamSettings, engines: &[u64], boilers: &[Vec<u64>]) -> Vec<(u64, f32)> {
    engines
        .iter()
        .map(|&e| {
            let steam: f32 = boilers
                .iter()
                .filter(|beside| beside.contains(&e))
                .map(|beside| s.boiler.steam_kw / beside.len() as f32)
                .sum();
            (e, steam.min(s.engine.rated_kw))
        })
        .collect()
}

/// Fire and water left at a checkpoint, in seconds of steaming: a boiler
/// that travels (a locomotive's tender). One stored line when it is stoked
/// or filled; what is left at any time follows from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Tender {
    /// Fire left at `at_s`, s.
    pub fuel_s: f64,
    /// Water left at `at_s`, s.
    pub water_s: f64,
    /// The world second of the checkpoint.
    pub at_s: f64,
}

impl Tender {
    /// The fire and the water left at `now_s`, s. A fire with no water
    /// boils nothing and still burns; water with no fire is kept.
    pub fn left(&self, now_s: f64) -> (f64, f64) {
        let dt = (now_s - self.at_s).max(0.0);
        let burnt = dt.min(self.fuel_s);
        ((self.fuel_s - dt).max(0.0), (self.water_s - burnt).max(0.0))
    }

    /// Whether it steams at `now_s`: fire and water both.
    pub fn steaming(&self, now_s: f64) -> bool {
        let (fuel, water) = self.left(now_s);
        fuel > 0.0 && water > 0.0
    }

    /// How long it will steam from `now_s`, s.
    pub fn steams_for(&self, now_s: f64) -> f64 {
        let (fuel, water) = self.left(now_s);
        fuel.min(water)
    }

    fn checkpoint(&mut self, now_s: f64) {
        let (fuel, water) = self.left(now_s);
        *self = Self {
            fuel_s: fuel,
            water_s: water,
            at_s: now_s,
        };
    }

    /// Stoke it with `count` of `good` at `now_s`. All or nothing: refused,
    /// and unchanged, for what does not burn or would not all fit.
    pub fn stoke(&mut self, s: &SteamSettings, good: Good, count: u16, now_s: f64) -> bool {
        let add = s.burn_s(good, count);
        let (fuel, _) = self.left(now_s);
        if add <= 0.0 || fuel + add > f64::from(s.tender.fuel_s) {
            return false;
        }
        self.checkpoint(now_s);
        self.fuel_s += add;
        true
    }

    /// Pour `buckets` of water in at `now_s`. All or nothing, as stoking.
    pub fn fill(&mut self, s: &SteamSettings, buckets: u16, now_s: f64) -> bool {
        let add = f64::from(s.boiler.bucket_s) * f64::from(buckets);
        let (_, water) = self.left(now_s);
        if add <= 0.0 || water + add > f64::from(s.tender.water_s) {
            return false;
        }
        self.checkpoint(now_s);
        self.water_s += add;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_valid_and_is_the_code_defaults() {
        let s = SteamSettings::shipped();
        assert_eq!(*s, SteamSettings::default());
        assert_eq!(s.validate(), Ok(()));
    }

    /// Design 10 (CLAUDE.md, "Saved games survive every change"): the two
    /// blocks take the codes after the water wheel's 103, and every code a
    /// save could name before them still reads as it did.
    #[test]
    fn the_blocks_take_new_codes_and_move_none() {
        use crate::terrain::{Material, material_code, material_of};
        assert_eq!(material_code(Material::SteamBoiler), 104);
        assert_eq!(material_code(Material::SteamEngine), 105);
        assert_eq!(material_code(Material::WaterWheel), 103);
        assert_eq!(material_code(Material::RollingMill), 93);
        for m in Material::ALL {
            assert_eq!(material_of(material_code(m)), Some(m), "{m:?}");
        }
        for m in BLOCKS {
            assert!(m.modelled(), "{m:?}");
        }
        assert_eq!(
            crate::station::station_of(Material::SteamBoiler).map(|r| r.code),
            Some("steam-boiler")
        );
        // The engine has no panel and is no line node.
        assert!(crate::station::station_of(Material::SteamEngine).is_none());
        assert!(crate::power::node_kind(Material::SteamEngine).is_none());
        assert!(crate::power::node_kind(Material::SteamBoiler).is_none());
    }

    /// Design 1 (owner, 2026-12-04: "no electrical stuff yet, still
    /// mechanical"): the gate still plays 4 and shelves every electric
    /// recipe; nothing steam or the steel ladder makes or takes is gated
    /// or electric.
    #[test]
    fn steam_leaves_electricity_shelved() {
        let phases = crate::phase::Phases::shipped();
        assert_eq!(phases.now, 4);
        for code in [
            "copper-wire",
            "dynamo",
            "water-mill",
            "power-pole",
            "electric-lamp",
            "motor",
            "bellows",
            "electric-stove",
            "boiler",
        ] {
            assert!(phases.recipe_later(code), "{code} stays shelved");
        }
        let book = crate::station::RecipeFile::default().resolve().unwrap();
        let electric = ["copper-wire", "dynamo", "motor"]
            .map(|c| crate::inventory::Item::Good(Good::by_code(c).unwrap()));
        for code in [
            "steam-boiler",
            "steam-engine",
            "fire-wood",
            "fire-charcoal",
            "fire-coal",
            "fire-coke",
            "coke",
            "steel-ingot",
            "rolling-mill",
            "advanced-blast-furnace",
            "steel-bar",
            "steel-plate",
            "steel-charge",
        ] {
            assert!(!phases.recipe_later(code), "{code} is not gated");
            let recipe = book.get(code).unwrap_or_else(|| panic!("{code}"));
            for (item, _) in &recipe.inputs {
                assert!(!electric.contains(item), "{code} takes {item:?}");
            }
        }
    }

    #[test]
    fn a_bad_file_is_refused() {
        let mut s = SteamSettings::default();
        s.fuels[0].good = "no-such-good".into();
        assert!(s.validate().is_err());
        let mut s = SteamSettings::default();
        s.fuels.push(s.fuels[0].clone());
        assert!(s.validate().is_err());
        let mut s = SteamSettings::default();
        s.boiler.fire_kw = 0.0;
        assert!(s.validate().is_err());
        // A charge that outlasts its bucket.
        let mut s = SteamSettings::default();
        s.boiler.bucket_s = 100.0;
        assert!(s.validate().is_err());
    }

    /// Design 2's table: each fuel at its own heat, coke outlasting wood.
    #[test]
    fn each_fuel_burns_for_its_own_heat() {
        let s = SteamSettings::default();
        let burn = |code: &str, n| s.burn_s(Good::by_code(code).unwrap(), n);
        assert_eq!(burn("log", 1), 30.0);
        assert_eq!(burn("charcoal", 1), 50.0);
        assert_eq!(burn("coal", 1), 60.0);
        assert_eq!(burn("coke", 1), 80.0);
        assert!(burn("coke", 4) > burn("log", 4));
        // Stone does not burn.
        assert_eq!(burn("stone", 4), 0.0);
        assert_eq!(s.fuels().len(), 4);
    }

    /// Every firing recipe is a charge of its fuel and a bucket of water,
    /// for the fuel's own time, and gives the bucket back (design 4).
    #[test]
    fn a_firing_is_a_charge_of_its_fuel_for_its_own_time() {
        let s = SteamSettings::default();
        let book = crate::station::RecipeFile::default().resolve().unwrap();
        let firings: Vec<_> = book.at("steam-boiler").collect();
        assert_eq!(firings.len(), s.fuels.len());
        for fuel in s.fuels() {
            let recipe = firings
                .iter()
                .find(|r| {
                    r.inputs
                        .contains(&(crate::inventory::Item::Good(fuel), s.boiler.charge))
                })
                .unwrap_or_else(|| panic!("no firing takes {}", fuel.row().code));
            assert_eq!(
                f64::from(recipe.secs),
                s.burn_s(fuel, s.boiler.charge),
                "{}",
                recipe.code
            );
            assert!(recipe.secs <= s.boiler.bucket_s, "{}", recipe.code);
            assert!(
                recipe
                    .inputs
                    .contains(&(crate::inventory::Item::Good(Good::WATER_BUCKET), 1))
            );
            assert_eq!(
                recipe.outputs,
                [(crate::inventory::Item::Good(Good::BUCKET), 1)]
            );
        }
    }

    /// Design 5: a boiler and an engine give the rating; two engines on one
    /// boiler half each; two boilers on one engine no more than its rating;
    /// no boiler, nothing.
    #[test]
    fn steam_is_split_among_the_engines_beside_a_boiler() {
        let s = SteamSettings::default();
        assert_eq!(engine_kw(&s, &[1], &[vec![1]]), [(1, 8.0)]);
        assert_eq!(engine_kw(&s, &[1, 2], &[vec![1, 2]]), [(1, 4.0), (2, 4.0)]);
        assert_eq!(engine_kw(&s, &[1], &[vec![1], vec![1]]), [(1, 8.0)]);
        assert_eq!(engine_kw(&s, &[1], &[]), [(1, 0.0)]);
        // An engine beside one boiler alone and sharing another.
        assert_eq!(
            engine_kw(&s, &[1, 2], &[vec![1], vec![1, 2]]),
            [(1, 8.0), (2, 4.0)]
        );
    }

    #[test]
    fn a_tender_burns_down_from_its_checkpoint() {
        let s = SteamSettings::default();
        let coal = Good::COAL;
        let mut t = Tender::default();
        assert!(!t.steaming(0.0));
        // Fire with no water does not steam.
        assert!(t.stoke(&s, coal, 4, 10.0));
        assert!(!t.steaming(10.0));
        assert!(t.fill(&s, 1, 10.0));
        assert!(t.steaming(10.0));
        assert_eq!(t.left(10.0), (240.0, 320.0));
        assert_eq!(t.left(110.0), (140.0, 220.0));
        assert_eq!(t.steams_for(110.0), 140.0);
        // The fire out: the water it did not boil is kept.
        assert!(!t.steaming(250.0));
        assert_eq!(t.left(1000.0), (0.0, 80.0));
        // Stoked again, it steams on what water is left.
        assert!(t.stoke(&s, coal, 1, 1000.0));
        assert_eq!(t.steams_for(1000.0), 60.0);
        // What does not burn, and what does not fit, is refused whole.
        let before = t;
        assert!(!t.stoke(&s, Good::by_code("stone").unwrap(), 1, 1000.0));
        assert!(!t.stoke(&s, Good::COKE, 99, 1000.0));
        assert!(!t.fill(&s, 99, 1000.0));
        assert_eq!(t, before);
    }
}
