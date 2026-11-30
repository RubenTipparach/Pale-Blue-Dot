//! Broken tools (`survival-mode` design 11, run 10; the owner: "Broken
//! pickaxe cannot be equipped it must be removed from equipment an placed as
//! inventory with broken pickaxe icon", "apply these rules to other tools as
//! well, including hammers and mallets"). A worn-out tool leaves the tool
//! slot or the hand for the pack as a broken good, which is not a tool and
//! cannot be used; a workbench repair turns it back into the tool.

use crate::goods::Good;
use crate::inventory::{Equipment, Item, Slots, Tier, Tool};

/// What a broken good mends back into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    /// A tool of the tool slot, at its tier.
    Tool(Tool, Tier),
    /// A good that wears in the hand: a melee weapon, the bow, the straw,
    /// the mallet or a hammer.
    Good(Good),
}

/// The goods that wear in the hand, by code: every one has a broken good.
pub const WEARING_GOODS: [&str; 13] = [
    "stone-spear",
    "bronze-spear",
    "iron-spear",
    "bronze-hunting-axe",
    "iron-hunting-axe",
    "bronze-sword",
    "iron-sword",
    "bow",
    "straw",
    "mallet",
    "stone-hammer",
    "bronze-hammer",
    "iron-hammer",
];

impl Whole {
    /// Every wearer in the game, each tool at each tier, then the goods.
    pub fn roster() -> Vec<Whole> {
        let tools = Tool::ALL
            .iter()
            .flat_map(|&tool| Tier::ALL.iter().map(move |&tier| Whole::Tool(tool, tier)));
        let goods = WEARING_GOODS
            .iter()
            .map(|code| Whole::Good(Good::by_code(code).expect("a wearing good's row")));
        tools.chain(goods).collect()
    }

    /// Its broken good.
    pub fn broken(self) -> Good {
        let code = match self {
            Whole::Tool(tool, tier) => format!("broken-{}-{}", tier.code(), tool.code()),
            Whole::Good(good) => format!("broken-{}", good.code()),
        };
        Good::by_code(&code).unwrap_or_else(|| panic!("no broken row {code}"))
    }

    /// What `good` mends into, if it is a broken one.
    pub fn of_broken(good: Good) -> Option<Whole> {
        if !good.code().starts_with("broken-") {
            return None;
        }
        Whole::roster().into_iter().find(|w| w.broken() == good)
    }
}

/// Whether `item` is a broken tool.
pub fn is_broken(item: Item) -> bool {
    matches!(item, Item::Good(g) if Whole::of_broken(g).is_some())
}

/// Move a worn-out `whole` into the pack as its broken good: a tool leaves
/// the tool slot (no longer owned), a good leaves the slots (one of it).
/// `false`, and nothing changed, when there is no room for the broken good
/// or the whole is not there.
pub fn break_into_pack(equipment: &mut Equipment, slots: &mut Slots, whole: Whole) -> bool {
    let mut after = slots.clone();
    let mut kit = *equipment;
    match whole {
        Whole::Tool(tool, tier) => {
            if kit.tier(tool) != Some(tier) {
                return false;
            }
            kit.lose(tool);
        }
        Whole::Good(good) => {
            if !after.take_item(Item::Good(good), 1) {
                return false;
            }
        }
    }
    if after.give(Item::Good(whole.broken()), 1) != 0 {
        return false;
    }
    *slots = after;
    *equipment = kit;
    true
}

/// Take a worn-out `whole` out of the tool slot or the slots with no room
/// for its broken good (run 11: a full pack): it leaves as [`break_into_pack`]
/// has it leave, and the broken good it returns is for the caller to drop at
/// the feet. `None`, and nothing changed, when the whole is not there.
pub fn break_to_ground(equipment: &mut Equipment, slots: &mut Slots, whole: Whole) -> Option<Good> {
    match whole {
        Whole::Tool(tool, tier) => {
            if equipment.tier(tool) != Some(tier) {
                return None;
            }
            equipment.lose(tool);
        }
        Whole::Good(good) => {
            if !slots.take_item(Item::Good(good), 1) {
                return None;
            }
        }
    }
    Some(whole.broken())
}

/// Mend a broken good carried in `slots`: it leaves the slots, and the tool
/// comes back into the tool slot (in hand if the hand is empty) or the good
/// into the pack. `false`, and nothing changed, when `broken` is not carried
/// or not broken, or the tool slot already has that tool at as good a tier.
pub fn mend(equipment: &mut Equipment, slots: &mut Slots, broken: Good) -> bool {
    let Some(whole) = Whole::of_broken(broken) else {
        return false;
    };
    let mut after = slots.clone();
    let mut kit = *equipment;
    if !after.take_item(Item::Good(broken), 1) {
        return false;
    }
    match whole {
        Whole::Tool(tool, tier) => {
            if kit.grant(tool, tier).is_err() {
                return false;
            }
            if kit.held().is_none() {
                kit.hold(tool);
            }
        }
        Whole::Good(good) => {
            if after.give(Item::Good(good), 1) != 0 {
                return false;
            }
        }
    }
    *slots = after;
    *equipment = kit;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit_with(tool: Tool, tier: Tier) -> Equipment {
        let mut tiers = [None; 4];
        tiers[tool.index()] = Some(tier);
        Equipment::from_tiers(tiers, Some(tool))
    }

    fn holding(whole: Whole) -> (Equipment, Slots) {
        match whole {
            Whole::Tool(tool, tier) => (kit_with(tool, tier), Slots::new()),
            Whole::Good(good) => {
                let mut s = Slots::new();
                s.give(Item::Good(good), 1);
                (Equipment::new_world(), s)
            }
        }
    }

    /// Every wearer has its own broken good, and it names it back.
    #[test]
    fn every_wearer_has_a_broken_good_of_its_own() {
        let roster = Whole::roster();
        assert_eq!(roster.len(), 16 + WEARING_GOODS.len());
        for whole in &roster {
            let broken = whole.broken();
            assert_eq!(Whole::of_broken(broken), Some(*whole));
            assert!(is_broken(Item::Good(broken)));
            let icon = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                broken.icon()
            );
            assert!(std::path::Path::new(&icon).exists(), "{icon}");
        }
        assert!(!is_broken(Item::Good(Good::by_code("stone").unwrap())));
    }

    /// Breaking moves each wearer to the pack: a tool leaves the slot and
    /// the hand, a good leaves the slots; the broken good is in the pack.
    #[test]
    fn breaking_moves_every_wearer_to_the_pack() {
        for whole in Whole::roster() {
            let (mut kit, mut slots) = holding(whole);
            assert!(break_into_pack(&mut kit, &mut slots, whole), "{whole:?}");
            assert_eq!(slots.count(Item::Good(whole.broken())), 1, "{whole:?}");
            match whole {
                Whole::Tool(tool, _) => {
                    assert!(!kit.owns(tool));
                    assert_eq!(kit.held(), None);
                }
                Whole::Good(good) => assert_eq!(slots.count(Item::Good(good)), 0),
            }
        }
    }

    /// A broken good is not a tool: the tool slot cannot take it, and with
    /// it selected nothing is in hand to swing.
    #[test]
    fn a_broken_tool_cannot_be_equipped() {
        for whole in Whole::roster() {
            let (mut kit, mut slots) = holding(whole);
            assert!(break_into_pack(&mut kit, &mut slots, whole));
            if let Whole::Tool(tool, _) = whole {
                assert!(!kit.hold(tool), "{whole:?}: not owned once broken");
            }
            let hands = crate::inventory::Hands::of(&kit, &slots, |_| false);
            assert_eq!(hands.shown(), None, "{whole:?}");
        }
    }

    /// Repair round trip: broken, then mended, the tool is back in the slot
    /// (or the good in the pack) and the broken good is gone.
    #[test]
    fn a_broken_tool_mends_back_into_the_tool() {
        for whole in Whole::roster() {
            let (mut kit, mut slots) = holding(whole);
            assert!(break_into_pack(&mut kit, &mut slots, whole));
            assert!(mend(&mut kit, &mut slots, whole.broken()), "{whole:?}");
            assert_eq!(slots.count(Item::Good(whole.broken())), 0);
            match whole {
                Whole::Tool(tool, tier) => {
                    assert_eq!(kit.tier(tool), Some(tier));
                    assert_eq!(kit.held(), Some(tool));
                }
                Whole::Good(good) => assert_eq!(slots.count(Item::Good(good)), 1),
            }
        }
    }
}
