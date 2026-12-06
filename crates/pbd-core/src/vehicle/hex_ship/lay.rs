//! Laying a ship down (`vehicle-yards` task 11.1): each block is a good the
//! player makes at a station, a design's bill is one good a cell, and Lay
//! down at a finished yard's office takes the bill from the pack and
//! writes the ship's record. The rule here is the order of the refusals and
//! the sums; the app takes the goods and writes the record.

use super::checks::{Check, check};
use super::hydro::solve;
use super::{Block, ShipConfig, ShipDesign};
use crate::goods::Good;
use crate::locale::{Localized, tr, tr_with};

/// Text with its named values, each written as a string.
fn said(key: &str, args: &[(&str, String)]) -> Localized {
    let args: Vec<(&str, &dyn std::fmt::Display)> = args
        .iter()
        .map(|(k, v)| (*k, v as &dyn std::fmt::Display))
        .collect();
    tr_with(key, &args)
}
use std::collections::BTreeMap;

impl Block {
    /// The block's own word in a good's code: `oar-bench`.
    pub fn code(self) -> &'static str {
        match self {
            Block::Keel => "keel",
            Block::Hull => "hull",
            Block::Ballast => "ballast",
            Block::Bulkhead => "bulkhead",
            Block::Deck => "deck",
            Block::Hold => "hold",
            Block::Cabin => "cabin",
            Block::Hatch => "hatch",
            Block::Mast => "mast",
            Block::Sail => "sail",
            Block::Rudder => "rudder",
            Block::Helm => "helm",
            Block::Capstan => "capstan",
            Block::Rail => "rail",
            Block::Lantern => "lantern",
            Block::OarBench => "oar-bench",
            Block::Boiler => "boiler",
            Block::Turbine => "turbine",
            Block::CoalBunker => "coal-bunker",
            Block::Funnel => "funnel",
            Block::Diesel => "diesel",
            Block::OilTank => "oil-tank",
            Block::Reactor => "reactor",
            Block::Shielding => "shielding",
            Block::Battery => "battery",
            Block::Motor => "motor",
            Block::Propeller => "propeller",
            Block::Gangway => "gangway",
        }
    }

    /// The good a block is in the pack: `ship-<code>`.
    pub fn good(self) -> Good {
        Good::by_code(&format!("ship-{}", self.code())).expect("every block has its good")
    }

    /// The block a good is, if it is one.
    pub fn of_good(good: Good) -> Option<Block> {
        Block::ALL.into_iter().find(|b| b.good() == good)
    }
}

/// Goods by code and count.
pub type Inputs = &'static [(&'static str, u16)];

/// A block, its station, its seconds and its inputs.
pub type BlockRecipe = (Block, &'static str, f32, Inputs);

/// A recipe's row: its code, station, seconds, inputs and output's code.
pub type RecipeRow = (String, &'static str, f32, Vec<(&'static str, u16)>, String);

/// Where and how each block is made: the station, the seconds, and the
/// inputs (`recipes.ron`, written out from this table and held to it by
/// `the_shipped_recipes_resolve_and_agree_with_the_defaults`). Timber, rope
/// and canvas at the carpenter; iron and machinery at the forge, its coal
/// among the inputs as every forge recipe's is.
pub const BLOCK_RECIPES: [BlockRecipe; 28] = [
    (
        Block::Keel,
        "carpenter",
        6.0,
        &[("planks", 6), ("tar", 1), ("iron-fittings", 2)],
    ),
    (Block::Hull, "carpenter", 4.0, &[("planks", 4), ("tar", 1)]),
    (
        Block::Ballast,
        "carpenter",
        4.0,
        &[("stone", 8), ("planks", 1)],
    ),
    (
        Block::Bulkhead,
        "carpenter",
        4.0,
        &[("planks", 4), ("tar", 1)],
    ),
    (Block::Deck, "carpenter", 3.0, &[("planks", 3)]),
    (Block::Hold, "carpenter", 2.0, &[("planks", 1)]),
    (
        Block::Cabin,
        "carpenter",
        5.0,
        &[("planks", 4), ("cloth", 1)],
    ),
    (
        Block::Hatch,
        "carpenter",
        3.0,
        &[("planks", 2), ("iron-fittings", 1)],
    ),
    (Block::Mast, "carpenter", 5.0, &[("log", 3), ("rope", 2)]),
    (Block::Sail, "carpenter", 5.0, &[("cloth", 4), ("rope", 2)]),
    (
        Block::Rudder,
        "carpenter",
        4.0,
        &[("planks", 3), ("iron-fittings", 2)],
    ),
    (
        Block::Helm,
        "carpenter",
        4.0,
        &[("planks", 2), ("iron-fittings", 1), ("rope", 1)],
    ),
    (
        Block::Capstan,
        "carpenter",
        4.0,
        &[("log", 1), ("planks", 2), ("rope", 2)],
    ),
    (Block::Rail, "carpenter", 2.0, &[("planks", 1)]),
    (
        Block::Lantern,
        "carpenter",
        2.0,
        &[("glass", 1), ("iron-fittings", 1)],
    ),
    (
        Block::OarBench,
        "carpenter",
        3.0,
        &[("planks", 2), ("log", 1)],
    ),
    (
        Block::Gangway,
        "carpenter",
        3.0,
        &[("planks", 2), ("rope", 1)],
    ),
    (
        Block::Boiler,
        "forge",
        10.0,
        &[("steel-plate", 4), ("iron-fittings", 2), ("coal", 1)],
    ),
    (
        Block::Turbine,
        "forge",
        10.0,
        &[
            ("steel-plate", 3),
            ("steel-bar", 2),
            ("copper-ingot", 2),
            ("coal", 1),
        ],
    ),
    (
        Block::CoalBunker,
        "forge",
        6.0,
        &[("steel-plate", 2), ("iron-fittings", 2), ("coal", 1)],
    ),
    (
        Block::Funnel,
        "forge",
        5.0,
        &[("steel-plate", 2), ("coal", 1)],
    ),
    (
        Block::Diesel,
        "forge",
        10.0,
        &[
            ("steel-plate", 3),
            ("steel-bar", 3),
            ("bronze-ingot", 2),
            ("coal", 1),
        ],
    ),
    (
        Block::OilTank,
        "forge",
        6.0,
        &[("steel-plate", 3), ("tar", 1), ("coal", 1)],
    ),
    (
        Block::Reactor,
        "forge",
        20.0,
        &[
            ("steel-plate", 8),
            ("copper-ingot", 6),
            ("steel-bar", 4),
            ("coal", 2),
        ],
    ),
    (
        Block::Shielding,
        "forge",
        8.0,
        &[("steel-plate", 4), ("stone", 8), ("coal", 1)],
    ),
    (
        Block::Battery,
        "forge",
        8.0,
        &[
            ("copper-ingot", 4),
            ("steel-plate", 2),
            ("glass", 1),
            ("coal", 1),
        ],
    ),
    (
        Block::Motor,
        "forge",
        8.0,
        &[
            ("copper-ingot", 6),
            ("iron-ingot", 2),
            ("steel-bar", 1),
            ("coal", 1),
        ],
    ),
    (
        Block::Propeller,
        "forge",
        6.0,
        &[("bronze-ingot", 4), ("coal", 1)],
    ),
];

/// The recipes' rows as `recipes.ron` holds them: code, station, seconds,
/// inputs, and one block out.
pub fn recipes() -> Vec<RecipeRow> {
    BLOCK_RECIPES
        .iter()
        .map(|&(block, station, secs, inputs)| {
            let code = format!("ship-{}", block.code());
            (code.clone(), station, secs, inputs.to_vec(), code)
        })
        .collect()
}

/// A design's bill: how many of each block it takes, one a cell.
pub fn bill(design: &ShipDesign) -> BTreeMap<Block, u32> {
    let mut out = BTreeMap::new();
    for &b in design.cells.values() {
        *out.entry(b).or_insert(0) += 1;
    }
    out
}

/// The dock the ship would be laid down in, as the yard's rules see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Berth {
    /// Every piece of the yard is built (`yard::working`).
    pub working: bool,
    /// The basin holds no water (`dock::State::Dry`).
    pub dry: bool,
    /// A ship is already on the keel blocks.
    pub occupied: bool,
}

/// Why a design is not laid down.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    Unfinished,
    NotDry,
    Occupied,
    Empty,
    /// The design's first failing check.
    Fails(Check),
    /// It does not fit the yard's basin (design 14; the owner: "it should
    /// not, that would require a bigger yard").
    TooBig,
    /// The pack is short of a block: how many the design needs, and has.
    Short {
        block: Block,
        need: u32,
        have: u32,
    },
    /// A redesign gives back more blocks than the pack holds.
    PackFull,
}

impl Refused {
    pub fn text(&self) -> Localized {
        match self {
            Refused::Unfinished => tr("dock.refused.unfinished"),
            Refused::NotDry => tr("ship.lay.not-dry"),
            Refused::Occupied => tr("ship.lay.occupied"),
            Refused::Empty => tr("ship.lay.empty"),
            Refused::Fails(check) => check_text(check),
            Refused::TooBig => tr("ship.lay.too-big"),
            Refused::PackFull => tr("ship.pack_full"),
            Refused::Short { block, need, have } => tr_with(
                "ship.lay.short",
                &[("count", &(need - have)), ("block", &block.good().name())],
            ),
        }
    }
}

/// Whether a design is laid down at this berth from a pack holding `have`
/// of each block, in the order a player meets them: the yard, the dock, the
/// blocks, the design, the pack. `Ok` is the bill to take.
pub fn check_lay(
    config: &ShipConfig,
    design: &ShipDesign,
    berth: Berth,
    have: &dyn Fn(Block) -> u32,
) -> Result<BTreeMap<Block, u32>, Refused> {
    if !berth.working {
        return Err(Refused::Unfinished);
    }
    if !berth.dry {
        return Err(Refused::NotDry);
    }
    if berth.occupied {
        return Err(Refused::Occupied);
    }
    if design.is_empty() {
        return Err(Refused::Empty);
    }
    let checks = check(config, design, &solve(config, design));
    if let Some(first) = checks.failing().next() {
        return Err(Refused::Fails(first.clone()));
    }
    if checks
        .results
        .iter()
        .any(|(_, c)| *c == Check::TooBigForDock)
    {
        return Err(Refused::TooBig);
    }
    let bill = bill(design);
    for (&block, &need) in &bill {
        let have = have(block);
        if have < need {
            return Err(Refused::Short { block, need, have });
        }
    }
    Ok(bill)
}

/// A check in the builder's words (`ship.check.*` in the locale file), its
/// numbers rounded as the M23 page shows them.
pub fn check_text(check: &Check) -> Localized {
    let one = |key: &str| tr(&format!("ship.check.{key}"));
    let with = |key: &str, args: &[(&str, String)]| said(&format!("ship.check.{key}"), args);
    let m = |v: f64| format!("{v:.2}");
    match check {
        Check::Empty => one("empty"),
        Check::NoHelm => one("no-helm"),
        Check::HelmAft => one("helm-aft"),
        Check::HelmNotOnDeck => one("helm-not-on-deck"),
        Check::HelmNotAft => one("helm-not-aft"),
        Check::NoRudder => one("no-rudder"),
        Check::RudderNotHung => one("rudder-not-hung"),
        Check::RudderWet => one("rudder-wet"),
        Check::RudderDry => one("rudder-dry"),
        Check::MastNotStepped { layer, .. } => {
            with("mast-not-stepped", &[("layer", layer.to_string())])
        }
        Check::MastsStepped { count } => with("masts-stepped", &[("count", count.to_string())]),
        Check::Sinks { mass_t } => with("sinks", &[("tonnes", format!("{mass_t:.1}"))]),
        Check::Freeboard { m: v } => with("freeboard", &[("metres", m(*v))]),
        Check::FreeboardLow { m: v } => with("freeboard-low", &[("metres", m(*v))]),
        Check::Stiff { gm } => with("stiff", &[("metres", m(*gm))]),
        Check::Tender { gm } => with("tender", &[("metres", m(*gm))]),
        Check::Capsizes { gm } => with("capsizes", &[("metres", m(*gm))]),
        Check::Loose { count } => with("loose", &[("count", count.to_string())]),
        Check::Joined => one("joined"),
        Check::Beam { rows, m: v } => with(
            "beam",
            &[("rows", rows.to_string()), ("metres", format!("{v:.1}"))],
        ),
        Check::TooNarrow => one("too-narrow"),
        Check::SailsUnhung { count } => with("sails-unhung", &[("count", count.to_string())]),
        Check::Cramped { count } => with("cramped", &[("count", count.to_string())]),
        Check::Headroom => one("headroom"),
        Check::NoGangway => one("no-gangway"),
        Check::WalkToHelm { places } => with("walk-to-helm", &[("count", places.to_string())]),
        Check::HelmUnreachable => one("helm-unreachable"),
        Check::BoilerHalf => one("boiler-half"),
        Check::ReactorHalf => one("reactor-half"),
        Check::NoCoal => one("no-coal"),
        Check::NoOil => one("no-oil"),
        Check::NoBattery => one("no-battery"),
        Check::NoTurbine => one("no-turbine"),
        Check::NoPropeller => one("no-propeller"),
        Check::Funnel => one("funnel"),
        Check::NoFunnel => one("no-funnel"),
        Check::ReactorBare { count } => with("reactor-bare", &[("count", count.to_string())]),
        Check::ReactorShielded => one("reactor-shielded"),
        Check::PropellerDry => one("propeller-dry"),
        Check::PropellerNotAft => one("propeller-not-aft"),
        Check::PropellerNoShaft => one("propeller-no-shaft"),
        Check::Propellers { count } => with("propellers", &[("count", count.to_string())]),
        Check::Shaft {
            kw,
            top_speed,
            hours,
        } => match hours {
            Some(h) => with(
                "shaft-hours",
                &[
                    ("kw", format!("{kw:.0}")),
                    ("speed", format!("{top_speed:.1}")),
                    ("hours", format!("{h:.0}")),
                ],
            ),
            None => with(
                "shaft",
                &[
                    ("kw", format!("{kw:.0}")),
                    ("speed", format!("{top_speed:.1}")),
                ],
            ),
        },
        Check::OarBenches { count, kw } => with(
            "oar-benches",
            &[("count", count.to_string()), ("kw", format!("{kw:.1}"))],
        ),
        Check::FitsDock => one("fits-dock"),
        Check::TooBigForDock => one("too-big-for-dock"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ShipConfig {
        ShipConfig::shipped().unwrap()
    }

    const BERTH: Berth = Berth {
        working: true,
        dry: true,
        occupied: false,
    };

    #[test]
    fn every_block_is_a_good_with_a_recipe_and_back() {
        for b in Block::ALL {
            assert_eq!(Block::of_good(b.good()), Some(b));
            assert!(b.good().icon().ends_with(&format!("ship-{}.png", b.code())));
            assert_eq!(
                BLOCK_RECIPES.iter().filter(|r| r.0 == b).count(),
                1,
                "{b:?}"
            );
        }
        for (_, station, secs, inputs) in BLOCK_RECIPES {
            assert!(["carpenter", "forge"].contains(&station) && secs > 0.0);
            for (code, n) in inputs {
                assert!(Good::by_code(code).is_some() && *n > 0, "{code}");
            }
        }
    }

    #[test]
    fn a_preset_lays_down_with_its_bill() {
        let c = config();
        let d = c.preset("sloop").unwrap();
        let bill = bill(&d);
        assert_eq!(bill.values().sum::<u32>() as usize, d.cells.len());
        let got = check_lay(&c, &d, BERTH, &|b| bill.get(&b).copied().unwrap_or(0)).unwrap();
        assert_eq!(got, bill);
    }

    #[test]
    fn each_refusal_comes_in_its_order() {
        let c = config();
        let d = c.preset("sloop").unwrap();
        let plenty = |_| 999;
        let refused = |berth, d: &ShipDesign, have: &dyn Fn(Block) -> u32| {
            check_lay(&c, d, berth, have).unwrap_err()
        };
        let all_bad = Berth {
            working: false,
            dry: false,
            occupied: true,
        };
        assert_eq!(refused(all_bad, &d, &plenty), Refused::Unfinished);
        let wet = Berth {
            dry: false,
            occupied: true,
            ..BERTH
        };
        assert_eq!(refused(wet, &d, &plenty), Refused::NotDry);
        let taken = Berth {
            occupied: true,
            ..BERTH
        };
        assert_eq!(refused(taken, &d, &plenty), Refused::Occupied);
        assert_eq!(
            refused(BERTH, &ShipDesign::default(), &plenty),
            Refused::Empty
        );
        // A design with no helm fails its checks before the pack is asked.
        let mut helmless = d.clone();
        helmless.cells.retain(|_, b| *b != Block::Helm);
        assert!(matches!(
            refused(BERTH, &helmless, &|_| 0),
            Refused::Fails(_)
        ));
        // Longer than the basin: too big for this yard (the owner: "that
        // would require a bigger yard").
        let mut long = d.clone();
        let keel = *long.cells.keys().min_by_key(|k| (k.layer, k.q)).unwrap();
        let bow = long.cells.keys().map(|k| k.q).max().unwrap();
        for q in bow + 1..bow + 12 {
            long.cells.insert(
                super::super::ShipCell::new(q, keel.r, keel.layer),
                Block::Keel,
            );
        }
        let said = refused(BERTH, &long, &plenty);
        assert!(
            said == Refused::TooBig || matches!(said, Refused::Fails(_)),
            "{said:?}"
        );
        if said == Refused::TooBig {
            assert_eq!(said.text().to_string(), "Too big for this yard");
        }
        // A pack one hull block short.
        let bill = bill(&d);
        let short = refused(BERTH, &d, &|b| bill[&b] - u32::from(b == Block::Hull));
        let need = bill[&Block::Hull];
        assert_eq!(
            short,
            Refused::Short {
                block: Block::Hull,
                need,
                have: need - 1
            }
        );
    }
}
