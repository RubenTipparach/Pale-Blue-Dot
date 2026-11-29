//! Regrowing everything (`regrow-everything`): every wild plant the player
//! can take gives its own propagule (a species' sapling, a cactus cutting,
//! a fern frond, grass seed), planted on open ground where its kind grows,
//! that grows into the full plant over game days.
//!
//! A planted plant is a `plant` record by the cell's key, saved with the
//! player's slots in one line, as a crop plot is. Its stage is DERIVED from
//! the time it was planted and the time now, as a crop's is, so nothing is
//! written while it grows and no world process runs for it. A grown tree is
//! worked for logs as a generated one is, its logs counted on its own
//! record, so the generator's trees, their `tree` records and the GPU draw
//! are untouched (`regrow-everything` design 2). Old saves hold no `plant`
//! record and read exactly as before; the older generic `sapling` keeps its
//! own rule (`crate::saplings`).

use crate::farming::Climate;
use crate::goods::Good;
use crate::inventory::{Item, Slots};
use crate::terrain::Material;
use crate::tree_kit::Species;
use serde::{Deserialize, Serialize};

/// The record kind of a planted plant, by the cell's key.
pub const PLANT_KIND: &str = "plant";
pub const PLANT_SCHEMA: u32 = 1;

/// What a propagule grows into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grows {
    /// A tree of a species, drawn with the species' own model.
    Tree(Species),
    /// A fern clump.
    Fern,
    /// A cover of grass tufts on bare earth.
    Grass,
}

/// The ground a plant takes root in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Grass, dry or jungle grass, dirt or soil.
    Earth,
    /// A beach's or a desert's sand.
    Sand,
    /// Earth or sand (a palm).
    EarthOrSand,
    /// Earth or snow (a pine).
    EarthOrSnow,
    /// Bare dirt or soil, where grass is gone.
    Bare,
}

impl Ground {
    pub fn takes(self, m: Material) -> bool {
        let earth = matches!(
            m,
            Material::Grass
                | Material::DryGrass
                | Material::JungleGrass
                | Material::Dirt
                | Material::Soil
        );
        match self {
            Ground::Earth => earth,
            Ground::Sand => m.is_sand(),
            Ground::EarthOrSand => earth || m.is_sand(),
            Ground::EarthOrSnow => earth || m == Material::Snow,
            Ground::Bare => matches!(m, Material::Dirt | Material::Soil),
        }
    }
}

/// One plant of the roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantRow {
    /// Its saved name, in a `plant` record. Never changes.
    pub code: &'static str,
    /// The good that plants it.
    pub good: Good,
    pub grows: Grows,
    pub climates: &'static [Climate],
    pub ground: Ground,
}

impl PlantRow {
    /// Its name: `plant.<code>.name` in the locale file.
    pub fn name(&self) -> crate::locale::Localized {
        crate::locale::tr(&format!("plant.{}.name", self.code))
    }
}

use Climate::{Cold, Hot, Temperate};

/// The roster. **Append only**; a record names its plant by code, so the
/// order is memory and never a save.
pub const PLANTS: &[PlantRow] = &[
    PlantRow {
        code: "oak",
        good: Good::OAK_SAPLING,
        grows: Grows::Tree(Species::Oak),
        climates: &[Temperate],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "birch",
        good: Good::BIRCH_SAPLING,
        grows: Grows::Tree(Species::Birch),
        climates: &[Temperate, Cold],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "kapok",
        good: Good::KAPOK_SAPLING,
        grows: Grows::Tree(Species::Kapok),
        climates: &[Hot],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "palm",
        good: Good::PALM_SAPLING,
        grows: Grows::Tree(Species::Palm),
        climates: &[Hot, Temperate],
        ground: Ground::EarthOrSand,
    },
    PlantRow {
        code: "acacia",
        good: Good::ACACIA_SAPLING,
        grows: Grows::Tree(Species::Acacia),
        climates: &[Hot, Temperate],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "pine",
        good: Good::PINE_SAPLING,
        grows: Grows::Tree(Species::Pine),
        climates: &[Cold, Temperate],
        ground: Ground::EarthOrSnow,
    },
    PlantRow {
        code: "willow",
        good: Good::WILLOW_SAPLING,
        grows: Grows::Tree(Species::Willow),
        climates: &[Temperate],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "cactus",
        good: Good::CACTUS_CUTTING,
        grows: Grows::Tree(Species::Cactus),
        climates: &[Hot],
        ground: Ground::Sand,
    },
    PlantRow {
        code: "fern",
        good: Good::FERN_FROND,
        grows: Grows::Fern,
        climates: &[Temperate, Hot],
        ground: Ground::Earth,
    },
    PlantRow {
        code: "grass",
        good: Good::GRASS_SEED,
        grows: Grows::Grass,
        climates: &[Temperate, Hot, Cold],
        ground: Ground::Bare,
    },
];

/// A plant, by its row in [`PLANTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Plant(u8);

impl Plant {
    pub fn all() -> impl Iterator<Item = Plant> {
        (0..PLANTS.len() as u8).map(Plant)
    }
    pub fn row(self) -> &'static PlantRow {
        &PLANTS[self.0 as usize]
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
    pub fn by_code(code: &str) -> Option<Plant> {
        Plant::all().find(|p| p.row().code == code)
    }
    /// The plant a held good plants, or `None` for any other good.
    pub fn of_good(good: Good) -> Option<Plant> {
        Plant::all().find(|p| p.row().good == good)
    }
    /// The plant a felled tree of `species` gives the sapling of: its own,
    /// and the pine's for the tree line's stunted pine.
    pub fn of_species(species: Species) -> Plant {
        let species = match species {
            Species::Krummholz => Species::Pine,
            s => s,
        };
        Plant::all()
            .find(|p| p.row().grows == Grows::Tree(species))
            .expect("every species has its sapling")
    }
    pub fn grows_in(self, climate: Option<Climate>) -> bool {
        climate.is_some_and(|c| self.row().climates.contains(&c))
    }
    pub fn is_tree(self) -> bool {
        matches!(self.row().grows, Grows::Tree(_))
    }
}

/// The tunables (`assets/config/regrow.ron`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RegrowSettings {
    /// Game days from planting to grown: a tree, a cactus, a fern, grass.
    pub tree_days: f64,
    pub cactus_days: f64,
    pub fern_days: f64,
    pub grass_days: f64,
    /// How many young stages a plant shows before it is grown.
    pub stages: u8,
    /// Digging a grassy cell turns up grass seed in one cell in this many.
    pub grass_seed_one_in: u32,
    /// And a fern frond, where the biome grows ferns, in one in this many.
    pub frond_one_in: u32,
}

impl Default for RegrowSettings {
    fn default() -> Self {
        Self {
            tree_days: 3.0,
            cactus_days: 2.0,
            fern_days: 1.0,
            grass_days: 0.5,
            stages: 3,
            grass_seed_one_in: 3,
            frond_one_in: 5,
        }
    }
}

impl RegrowSettings {
    pub fn validate(&self) -> Result<(), String> {
        for (name, d) in [
            ("tree_days", self.tree_days),
            ("cactus_days", self.cactus_days),
            ("fern_days", self.fern_days),
            ("grass_days", self.grass_days),
        ] {
            if !(d.is_finite() && d > 0.0) {
                return Err(format!("regrow.{name} must be above 0"));
            }
        }
        if self.stages == 0 {
            return Err("regrow.stages must be at least 1".into());
        }
        if self.grass_seed_one_in == 0 || self.frond_one_in == 0 {
            return Err("regrow.*_one_in must be at least 1".into());
        }
        Ok(())
    }

    /// Game days a plant takes to grow.
    pub fn days(&self, plant: Plant) -> f64 {
        match plant.row().grows {
            Grows::Tree(Species::Cactus) => self.cactus_days,
            Grows::Tree(_) => self.tree_days,
            Grows::Fern => self.fern_days,
            Grows::Grass => self.grass_days,
        }
    }

    /// What digging a grassy cell turns up besides its crop seed: grass
    /// seed in one cell in `grass_seed_one_in`, else a fern frond in one in
    /// `frond_one_in` where `ferns` grow and the climate suits one. The same
    /// cell always answers the same (a hash of its key).
    pub fn dug_grass(&self, cell: u32, climate: Option<Climate>, ferns: bool) -> Option<Good> {
        let h = mix(u64::from(cell) ^ 0x9a55_5eed_0001);
        if climate.is_none() {
            return None;
        }
        if h.is_multiple_of(u64::from(self.grass_seed_one_in)) {
            return Some(Good::GRASS_SEED);
        }
        let fern = Plant::of_good(Good::FERN_FROND).expect("fern row");
        (ferns && fern.grows_in(climate) && (h >> 20).is_multiple_of(u64::from(self.frond_one_in)))
            .then_some(Good::FERN_FROND)
    }
}

/// A `plant` record's body.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Planted {
    /// The plant's code ([`PlantRow::code`]).
    pub plant: String,
    /// The layer it is planted on (the ground block).
    pub layer: u16,
    /// Game seconds it was planted at.
    pub planted_s: f64,
    /// Logs taken from it once grown (a tree).
    #[serde(default)]
    pub logs: u16,
}

impl Planted {
    pub fn kind(&self) -> Option<Plant> {
        Plant::by_code(&self.plant)
    }

    /// How far it has grown, 0 planted to 1 grown.
    pub fn progress(&self, settings: &RegrowSettings, now_s: f64) -> f64 {
        let Some(plant) = self.kind() else {
            return 0.0;
        };
        let span = settings.days(plant) * f64::from(crate::daylight::DAY_S);
        ((now_s - self.planted_s) / span).clamp(0.0, 1.0)
    }

    /// Its young stage, `Some(0..stages)`, or `None` once grown.
    pub fn stage(&self, settings: &RegrowSettings, now_s: f64) -> Option<u8> {
        let t = self.progress(settings, now_s);
        if t >= 1.0 {
            None
        } else {
            Some(((t * f64::from(settings.stages)) as u8).min(settings.stages - 1))
        }
    }

    /// The size it is drawn at, a share of the grown plant: a third at
    /// planting, stepping up a stage at a time, whole once grown.
    pub fn scale(&self, settings: &RegrowSettings, now_s: f64) -> f32 {
        match self.stage(settings, now_s) {
            None => 1.0,
            Some(s) => {
                let n = f32::from(settings.stages);
                0.15 + 0.55 * f32::from(s) / n.max(1.0)
            }
        }
    }

    /// Whether a grown tree has given all its logs.
    pub fn spent(&self, axe_logs: u16) -> bool {
        self.logs >= axe_logs
    }

    /// Whether it still holds its cell: growing, or grown and not felled.
    pub fn stands(&self, axe_logs: u16) -> bool {
        match self.kind() {
            Some(p) if p.is_tree() => !self.spent(axe_logs),
            Some(_) => true,
            None => false,
        }
    }

    /// Whether it is a grown tree the axe can work now.
    pub fn standing_tree(&self, settings: &RegrowSettings, now_s: f64, axe_logs: u16) -> bool {
        self.kind().is_some_and(Plant::is_tree)
            && self.stage(settings, now_s).is_none()
            && !self.spent(axe_logs)
    }
}

/// The saplings a felled tree of `species` gives, at the cell's roll:
/// `saplings.ron`'s share and count, the tree's own species.
pub fn felled_drop(
    saplings: &crate::saplings::SaplingSettings,
    species: Species,
    cell: u32,
) -> Option<(Good, u16)> {
    let n = saplings.drops(cell);
    (n > 0).then(|| (Plant::of_species(species).row().good, n))
}

/// The rule, shared by single player and the server.
pub mod accept {
    use super::*;

    /// Why a planting was refused.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Refused {
        /// The slot holds nothing that plants.
        EmptySlot,
        /// Something already grows or stands there.
        Occupied,
        /// Not ground this plant takes root in, or no air over it.
        Ground(Ground),
        /// Not a climate it grows in (the place's climate, if any).
        Climate(Option<Climate>),
    }

    impl From<Refused> for crate::net::protocol::Refusal {
        fn from(r: Refused) -> Self {
            use crate::net::protocol::Refusal;
            match r {
                Refused::EmptySlot => Refusal::EmptySlot,
                Refused::Occupied => Refusal::Growing,
                Refused::Ground(_) => Refusal::NotTilled,
                Refused::Climate(_) => Refusal::Climate,
            }
        }
    }

    /// Whether `plant` would take on `ground` with `over` above it, in
    /// `climate`, where `occupied` says something already stands.
    pub fn takes(
        plant: Plant,
        ground: Material,
        over: Material,
        climate: Option<Climate>,
        occupied: bool,
    ) -> Result<(), Refused> {
        if occupied {
            return Err(Refused::Occupied);
        }
        if !plant.row().ground.takes(ground) || over != Material::Air {
            return Err(Refused::Ground(plant.row().ground));
        }
        if !plant.grows_in(climate) {
            return Err(Refused::Climate(climate));
        }
        Ok(())
    }

    /// Plant what slot `slot` holds on `layer` of a cell. The record and the
    /// slots with one taken.
    #[allow(clippy::too_many_arguments)]
    pub fn plant(
        ground: Material,
        over: Material,
        climate: Option<Climate>,
        occupied: bool,
        slots: &Slots,
        slot: usize,
        layer: u16,
        now_s: f64,
    ) -> Result<(Planted, Slots), Refused> {
        let Some(plant) = (match slots.get(slot).map(|s| s.item) {
            Some(Item::Good(good)) => Plant::of_good(good),
            _ => None,
        }) else {
            return Err(Refused::EmptySlot);
        };
        takes(plant, ground, over, climate, occupied)?;
        let mut after = slots.clone();
        if after.take(slot, 1) != 1 {
            return Err(Refused::EmptySlot);
        }
        Ok((
            Planted {
                plant: plant.row().code.to_string(),
                layer,
                planted_s: now_s,
                logs: 0,
            },
            after,
        ))
    }
}

fn mix(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::accept::{Refused, plant, takes};
    use super::*;
    use crate::tree_kit::SPECIES;

    fn holding(good: Good, count: u16) -> (Slots, usize) {
        let mut s = Slots::new();
        s.give(Item::Good(good), count);
        let slot = (0..64)
            .find(|&i| s.get(i).is_some_and(|st| st.item == Item::Good(good)))
            .unwrap();
        (s, slot)
    }

    /// Every species has its own sapling good, and every row's good plants
    /// it and only it; codes are unique and named in the locale file.
    #[test]
    fn every_species_has_its_own_propagule() {
        let mut goods = std::collections::BTreeSet::new();
        for s in SPECIES {
            let p = Plant::of_species(s);
            assert!(p.is_tree());
        }
        assert_eq!(
            Plant::of_species(Species::Krummholz),
            Plant::of_species(Species::Pine)
        );
        let english = crate::locale::Locale::english();
        for p in Plant::all() {
            assert_eq!(Plant::of_good(p.row().good), Some(p));
            assert!(goods.insert(p.row().good), "{} twice", p.row().code);
            assert_eq!(Plant::by_code(p.row().code), Some(p));
            for key in [
                format!("plant.{}.name", p.row().code),
                format!("plant.{}.caps", p.row().code),
                format!("plant.{}.entry", p.row().code),
            ] {
                assert!(english.get(&key).is_some(), "{key}");
            }
        }
        assert_eq!(
            Plant::of_good(Good::SAPLING),
            None,
            "the old sapling keeps its rule"
        );
    }

    /// A cactus takes only sand in the heat, a fern earth but not the cold,
    /// grass only bare dirt, and nothing where something stands.
    #[test]
    fn planting_is_gated_by_ground_and_climate() {
        let cactus = Plant::of_good(Good::CACTUS_CUTTING).unwrap();
        let fern = Plant::of_good(Good::FERN_FROND).unwrap();
        let grass = Plant::of_good(Good::GRASS_SEED).unwrap();
        let oak = Plant::of_good(Good::OAK_SAPLING).unwrap();
        let air = Material::Air;
        assert_eq!(
            takes(cactus, Material::DesertSand, air, Some(Hot), false),
            Ok(())
        );
        assert_eq!(
            takes(cactus, Material::Grass, air, Some(Hot), false),
            Err(Refused::Ground(Ground::Sand))
        );
        assert_eq!(
            takes(cactus, Material::Sand, air, Some(Cold), false),
            Err(Refused::Climate(Some(Cold)))
        );
        assert_eq!(
            takes(fern, Material::JungleGrass, air, Some(Hot), false),
            Ok(())
        );
        assert_eq!(
            takes(fern, Material::Grass, air, Some(Cold), false),
            Err(Refused::Climate(Some(Cold)))
        );
        assert_eq!(takes(grass, Material::Dirt, air, Some(Cold), false), Ok(()));
        assert_eq!(
            takes(grass, Material::Grass, air, Some(Temperate), false),
            Err(Refused::Ground(Ground::Bare))
        );
        assert_eq!(
            takes(oak, Material::Grass, air, Some(Temperate), true),
            Err(Refused::Occupied)
        );
        assert_eq!(
            takes(
                oak,
                Material::Grass,
                Material::Stone,
                Some(Temperate),
                false
            ),
            Err(Refused::Ground(Ground::Earth))
        );
        assert_eq!(
            takes(oak, Material::Grass, air, None, false),
            Err(Refused::Climate(None))
        );
        let (slots, slot) = holding(Good::OAK_SAPLING, 2);
        let (rec, after) = plant(
            Material::Grass,
            air,
            Some(Temperate),
            false,
            &slots,
            slot,
            9,
            40.0,
        )
        .unwrap();
        assert_eq!(after.count(Item::Good(Good::OAK_SAPLING)), 1);
        assert_eq!(
            (rec.plant.as_str(), rec.layer, rec.planted_s),
            ("oak", 9, 40.0)
        );
        let (wheat, ws) = holding(Good::WHEAT_SEED, 1);
        assert_eq!(
            plant(
                Material::Grass,
                air,
                Some(Temperate),
                false,
                &wheat,
                ws,
                9,
                0.0
            )
            .map(|_| ()),
            Err(Refused::EmptySlot)
        );
    }

    /// A plant goes through its stages, larger each, and is grown after its
    /// days; a grown tree stands until its logs are taken.
    #[test]
    fn a_plant_grows_through_its_stages() {
        let s = RegrowSettings::default();
        let day = f64::from(crate::daylight::DAY_S);
        let p = Planted {
            plant: "pine".into(),
            layer: 3,
            planted_s: 100.0,
            logs: 0,
        };
        assert_eq!(p.stage(&s, 100.0), Some(0));
        assert_eq!(p.stage(&s, 100.0 + day * s.tree_days * 0.5), Some(1));
        assert_eq!(p.stage(&s, 100.0 + day * s.tree_days), None);
        let mut last = 0.0;
        for k in 0..=10 {
            let sc = p.scale(&s, 100.0 + day * s.tree_days * f64::from(k) / 10.0);
            assert!(sc >= last);
            last = sc;
        }
        assert_eq!(last, 1.0);
        let grown = 100.0 + day * s.tree_days;
        assert!(p.standing_tree(&s, grown, 4));
        assert!(!p.standing_tree(&s, 100.0, 4), "young");
        let felled = Planted {
            logs: 4,
            ..p.clone()
        };
        assert!(!felled.stands(4) && !felled.standing_tree(&s, grown, 4));
        let fern = Planted {
            plant: "fern".into(),
            ..p
        };
        assert_eq!(fern.stage(&s, 100.0 + day * s.fern_days), None);
        assert!(fern.stands(4) && !fern.standing_tree(&s, 1e9, 4));
    }

    /// A felled tree drops its own species' sapling at the cell's roll, and
    /// dug grass turns up grass seed or, where ferns grow, a frond.
    #[test]
    fn drops_are_by_species_and_by_cell() {
        let sap = crate::saplings::SaplingSettings {
            drop_chance: 1.0,
            ..Default::default()
        };
        assert_eq!(
            felled_drop(&sap, Species::Palm, 7),
            Some((Good::PALM_SAPLING, 1))
        );
        assert_eq!(
            felled_drop(&sap, Species::Cactus, 7),
            Some((Good::CACTUS_CUTTING, 1))
        );
        let none = crate::saplings::SaplingSettings {
            drop_chance: 0.0,
            ..sap
        };
        assert_eq!(felled_drop(&none, Species::Oak, 7), None);
        let s = RegrowSettings::default();
        let n = 6000u32;
        let seeds = (0..n)
            .filter(|&c| s.dug_grass(c, Some(Temperate), false) == Some(Good::GRASS_SEED))
            .count();
        assert!(
            (seeds as f32 / n as f32 - 1.0 / 3.0).abs() < 0.03,
            "{seeds}"
        );
        assert!(
            (0..n).all(|c| s.dug_grass(c, Some(Temperate), false) != Some(Good::FERN_FROND)),
            "no fern where none grow"
        );
        assert!((0..n).any(|c| s.dug_grass(c, Some(Hot), true) == Some(Good::FERN_FROND)));
        assert!((0..n).all(|c| s.dug_grass(c, Some(Cold), true) != Some(Good::FERN_FROND)));
        assert!((0..100).all(|c| s.dug_grass(c, None, true).is_none()));
        assert!(
            (0..100).all(|c| s.dug_grass(c, Some(Hot), true) == s.dug_grass(c, Some(Hot), true))
        );
    }

    /// The record reads back, an older body without `logs` reads as none
    /// taken, and the config file agrees with the code's defaults.
    #[test]
    fn the_record_and_config_read_back() {
        let p = Planted {
            plant: "cactus".into(),
            layer: 2,
            planted_s: 5.5,
            logs: 1,
        };
        let back: Planted = ron::from_str(&ron::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        let old: Planted = ron::from_str("(plant: \"oak\", layer: 2, planted_s: 5.5)").unwrap();
        assert_eq!(old.logs, 0);
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/config/regrow.ron"
        );
        let file: RegrowSettings = ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(file, RegrowSettings::default());
        assert!(file.validate().is_ok());
        assert!(RegrowSettings { stages: 0, ..file }.validate().is_err());
    }
}
