//! Saplings (`tree-saplings`): a felled tree may drop a sapling, and a
//! sapling planted where a tree was felled grows back into that cell's tree.
//!
//! The tree a cell grows is the generator's (its species, size and look are
//! the foliage pass's roll on the cell), so a sapling replants the felled
//! cell's own tree rather than placing a new one: the draw already knows how
//! to show it, and nothing about generation changes (`tree-saplings` design
//! 1, recommendation taken: ask only with screenshots).
//!
//! A planted sapling is a `sapling` record by the cell's key, saved with the
//! player's slots in one line, as a crop plot is. When it has grown, the
//! world's `sapling` process writes the cell's `tree` record back to no logs
//! taken (the tree stands again) and marks the sapling grown, in one store:
//! a change the world makes, on the durable path, naming its author.
//! Old saves hold no `sapling` record and read exactly as before.

use crate::gather::TreeTaken;
use crate::inventory::{Item, Slots};
use crate::terrain::Material;
use serde::{Deserialize, Serialize};

/// The record kind of a planted sapling, by the cell's key.
pub const SAPLING_KIND: &str = "sapling";
pub const SAPLING_SCHEMA: u32 = 1;

/// The world process that grows a sapling into a tree.
pub const GROW_PROCESS: &str = "sapling";

/// The tunables (`assets/config/saplings.ron`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct SaplingSettings {
    /// The share of felled trees that drop saplings, 0 to 1.
    pub drop_chance: f32,
    /// How many saplings a tree that drops them gives.
    pub drop_count: u16,
    /// Game days from planting to a full tree.
    pub grow_days: f64,
    /// How many young stages it shows before it is grown (for the draw).
    pub stages: u8,
}

impl Default for SaplingSettings {
    fn default() -> Self {
        Self {
            drop_chance: 0.6,
            drop_count: 1,
            grow_days: 3.0,
            stages: 3,
        }
    }
}

impl SaplingSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.drop_chance) {
            return Err("saplings.drop_chance must be 0 to 1".into());
        }
        if self.drop_count == 0 {
            return Err("saplings.drop_count must be at least 1".into());
        }
        if !(self.grow_days.is_finite() && self.grow_days > 0.0) {
            return Err("saplings.grow_days must be above 0".into());
        }
        if self.stages == 0 {
            return Err("saplings.stages must be at least 1".into());
        }
        Ok(())
    }

    /// How many saplings felling the tree of `cell` gives: the same answer
    /// for the same cell every time (a hash of its key, never a random
    /// draw), so a replay or a reload agrees.
    pub fn drops(&self, cell: u32) -> u16 {
        let roll = (mix(u64::from(cell) ^ 0x5a91_1e55) >> 11) as f64 / (1u64 << 53) as f64;
        if roll < f64::from(self.drop_chance) {
            self.drop_count
        } else {
            0
        }
    }

    /// The young stage at `now_s` of a sapling planted at `planted_s`:
    /// `Some(0..stages)` while it grows, `None` once it is a tree.
    pub fn stage(&self, planted_s: f64, now_s: f64) -> Option<u8> {
        let grow_s = self.grow_days * f64::from(crate::daylight::DAY_S);
        let t = ((now_s - planted_s) / grow_s).max(0.0);
        if t >= 1.0 {
            None
        } else {
            Some(((t * f64::from(self.stages)) as u8).min(self.stages - 1))
        }
    }
}

/// A `sapling` record's body.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Sapling {
    /// The layer it is planted on (the ground block).
    pub layer: u16,
    /// Game seconds it was planted at.
    pub planted_s: f64,
    /// It has grown into the cell's tree, and the tree stands.
    #[serde(default)]
    pub grown: bool,
}

impl Sapling {
    /// Whether it is still growing (planted, not yet a tree).
    pub fn growing(&self) -> bool {
        !self.grown
    }

    /// Whether the world should now grow it into its tree.
    pub fn due(&self, settings: &SaplingSettings, now_s: f64) -> bool {
        !self.grown && settings.stage(self.planted_s, now_s).is_none()
    }
}

/// Ground a sapling takes root in.
pub fn takes_root(m: Material) -> bool {
    matches!(
        m,
        Material::Grass
            | Material::DryGrass
            | Material::JungleGrass
            | Material::Dirt
            | Material::Soil
    )
}

/// The `tree` record a grown sapling writes: the tree stands again.
pub fn standing_tree() -> TreeTaken {
    TreeTaken { logs: 0 }
}

/// The rule, shared by single player and the server.
pub mod accept {
    use super::*;
    use crate::goods::Good;

    /// Why a planting was refused.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Refused {
        /// The slot holds no sapling.
        EmptySlot,
        /// Not the ground of a felled tree, or not earth with air over it.
        NoStump,
        /// A sapling already grows there.
        Growing,
    }

    impl From<Refused> for crate::net::protocol::Refusal {
        fn from(r: Refused) -> Self {
            use crate::net::protocol::Refusal;
            match r {
                Refused::EmptySlot => Refusal::EmptySlot,
                Refused::NoStump => Refusal::NotTilled,
                Refused::Growing => Refusal::Growing,
            }
        }
    }

    /// Plant the sapling in `slot` on `layer` of a cell: `ground` and `over`
    /// the cell's materials there and above, `felled` whether the cell's
    /// tree has been felled, `growing` whether a sapling already grows
    /// there. The record and the slots with one sapling taken.
    #[allow(clippy::too_many_arguments)]
    pub fn plant(
        ground: Material,
        over: Material,
        felled: bool,
        growing: bool,
        slots: &Slots,
        slot: usize,
        layer: u16,
        now_s: f64,
    ) -> Result<(Sapling, Slots), Refused> {
        if slots.get(slot).map(|s| s.item) != Some(Item::Good(Good::SAPLING)) {
            return Err(Refused::EmptySlot);
        }
        if growing {
            return Err(Refused::Growing);
        }
        if !felled || !takes_root(ground) || over != Material::Air {
            return Err(Refused::NoStump);
        }
        let mut after = slots.clone();
        if after.take(slot, 1) != 1 {
            return Err(Refused::EmptySlot);
        }
        Ok((
            Sapling {
                layer,
                planted_s: now_s,
                grown: false,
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
    use super::accept::{Refused, plant};
    use super::*;
    use crate::goods::Good;

    fn holding(count: u16) -> Slots {
        let mut s = Slots::new();
        s.give(Item::Good(Good::SAPLING), count);
        s
    }

    fn slot_of(s: &Slots) -> usize {
        (0..64)
            .find(|&i| {
                s.get(i)
                    .is_some_and(|st| st.item == Item::Good(Good::SAPLING))
            })
            .expect("a sapling slot")
    }

    /// About the configured share of trees drop saplings, each the same on
    /// every roll, and a chance of 0 or 1 is none or all.
    #[test]
    fn a_share_of_felled_trees_drop_saplings_the_same_every_time() {
        let s = SaplingSettings::default();
        let n = 20_000u32;
        let dropped = (0..n).filter(|&c| s.drops(c) > 0).count() as f32 / n as f32;
        assert!((dropped - s.drop_chance).abs() < 0.03, "{dropped}");
        assert!((0..500).all(|c| s.drops(c) == s.drops(c)));
        let none = SaplingSettings {
            drop_chance: 0.0,
            ..s
        };
        let all = SaplingSettings {
            drop_chance: 1.0,
            drop_count: 2,
            ..s
        };
        assert!((0..500).all(|c| none.drops(c) == 0 && all.drops(c) == 2));
    }

    /// A sapling goes through its stages in order and is a tree after
    /// `grow_days`.
    #[test]
    fn a_sapling_grows_through_its_stages_into_a_tree() {
        let s = SaplingSettings::default();
        let day = f64::from(crate::daylight::DAY_S);
        assert_eq!(s.stage(100.0, 100.0), Some(0));
        assert_eq!(s.stage(100.0, 100.0 + day * s.grow_days * 0.5), Some(1));
        assert_eq!(s.stage(100.0, 100.0 + day * s.grow_days * 0.99), Some(2));
        assert_eq!(s.stage(100.0, 100.0 + day * s.grow_days), None);
        let young = Sapling {
            layer: 9,
            planted_s: 100.0,
            grown: false,
        };
        assert!(!young.due(&s, 100.0 + day));
        assert!(young.due(&s, 100.0 + day * s.grow_days));
        let grown = Sapling {
            grown: true,
            ..young
        };
        assert!(!grown.due(&s, 1.0e9), "a grown sapling is done");
    }

    /// Planting takes one sapling, only on a felled tree's earth with air
    /// over it, and not twice.
    #[test]
    fn a_sapling_is_planted_only_on_a_felled_trees_ground() {
        let slots = holding(2);
        let slot = slot_of(&slots);
        let (sap, after) = plant(
            Material::Grass,
            Material::Air,
            true,
            false,
            &slots,
            slot,
            12,
            50.0,
        )
        .unwrap();
        assert_eq!(after.count(Item::Good(Good::SAPLING)), 1);
        assert_eq!((sap.layer, sap.planted_s, sap.grown), (12, 50.0, false));
        let try_on = |ground, over, felled, growing| {
            plant(ground, over, felled, growing, &slots, slot, 12, 50.0).map(|_| ())
        };
        assert_eq!(
            try_on(Material::Grass, Material::Air, false, false),
            Err(Refused::NoStump)
        );
        assert_eq!(
            try_on(Material::Stone, Material::Air, true, false),
            Err(Refused::NoStump)
        );
        assert_eq!(
            try_on(Material::Dirt, Material::Stone, true, false),
            Err(Refused::NoStump)
        );
        assert_eq!(
            try_on(Material::Dirt, Material::Air, true, true),
            Err(Refused::Growing)
        );
        assert_eq!(
            plant(
                Material::Dirt,
                Material::Air,
                true,
                false,
                &Slots::new(),
                0,
                12,
                50.0
            )
            .map(|_| ()),
            Err(Refused::EmptySlot)
        );
    }

    /// The record reads back, and an older body without `grown` reads as
    /// still growing; the config file agrees with the code's defaults.
    #[test]
    fn the_record_and_config_read_back() {
        let sap = Sapling {
            layer: 3,
            planted_s: 7.5,
            grown: true,
        };
        let back: Sapling = ron::from_str(&ron::to_string(&sap).unwrap()).unwrap();
        assert_eq!(back, sap);
        let old: Sapling = ron::from_str("(layer: 3, planted_s: 7.5)").unwrap();
        assert!(old.growing());
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/config/saplings.ron"
        );
        let file: SaplingSettings = ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(file, SaplingSettings::default());
        assert!(file.validate().is_ok());
        assert!(
            SaplingSettings {
                drop_chance: 2.0,
                ..file
            }
            .validate()
            .is_err()
        );
    }
}
