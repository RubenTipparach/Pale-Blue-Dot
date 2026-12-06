//! Goods: every item that is not a block, a tool or a fish, in ONE
//! append-only table (`farming-and-smelting` decision 1).
//!
//! Seeds, produce, coal, ore and ingots now; food, eggs, milk, wool and feed
//! next, as rows. A row is a short code, a name, a stack limit and an icon.
//!
//! **A good is saved by its code, never its index.** [`Good`] carries the
//! row's index in memory only; the save writes `g<code>,<count>`. Two
//! branches that each append a row therefore merge as two rows in either
//! order, and no save written by one is misread by the other. A code, once
//! shipped, never changes and never names anything else.

use crate::locale::{Localized, tr};

/// One row of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodRow {
    /// The saved name: lower-case letters, digits and hyphens.
    pub code: &'static str,
    /// How many one slot holds.
    pub stack: u16,
    /// The 16 x 16 icon, under `assets/`.
    pub icon: &'static str,
}

const fn row(code: &'static str, stack: u16, icon: &'static str) -> GoodRow {
    GoodRow { code, stack, icon }
}

impl GoodRow {
    /// What a tooltip says: `item.<code>.name` in the locale file.
    pub fn name(&self) -> Localized {
        tr(&format!("item.{}.name", self.code))
    }
}

/// Every good. **Append rows at the end of the block they belong to's
/// section, or at the very end; never reorder, rename or remove one** - the
/// order is only memory, but the named constants below index into it and a
/// test holds them together.
pub const GOODS: &[GoodRow] = &[
    // ---- farming-and-smelting: crops (M8). Seeds and produce.
    row("wheat-seed", 99, "items/goods/wheat-seed.png"),
    row("wheat", 99, "items/goods/wheat.png"),
    row("turnip-seed", 99, "items/goods/turnip-seed.png"),
    row("turnip", 99, "items/goods/turnip.png"),
    row("frost-kale-seed", 99, "items/goods/frost-kale-seed.png"),
    row("frost-kale", 99, "items/goods/frost-kale.png"),
    row("chili-seed", 99, "items/goods/chili-seed.png"),
    row("chili", 99, "items/goods/chili.png"),
    // ---- farming-and-smelting: smelting (M3's first tier).
    row("coal", 99, "items/goods/coal.png"),
    row("tin-ore", 99, "items/goods/tin-ore.png"),
    row("copper-ingot", 99, "items/goods/copper-ingot.png"),
    row("iron-ingot", 99, "items/goods/iron-ingot.png"),
    row("bronze-ingot", 99, "items/goods/bronze-ingot.png"),
    // ---- animal-husbandry: a pen's pieces (fences and gates stand on hex
    // edges as `fence` records, not as blocks) and what kept animals give.
    row("fence", 64, "items/goods/fence.png"),
    row("gate", 64, "items/goods/gate.png"),
    row("egg", 32, "items/goods/egg.png"),
    row("wool", 32, "items/goods/wool.png"),
    row("milk", 16, "items/goods/milk.png"),
    // ---- tool-crafting: tier 0 by hand (M3 section 2) and what the hands
    // work it into. Named by code, never by index (`Good::FIBRE` and the
    // rest are found by code at compile time), so other branches' rows can
    // land above or below these in either order.
    row("fibre", 99, "items/goods/fibre.png"),
    row("stone", 99, "items/goods/stone.png"),
    row("log", 99, "items/goods/log.png"),
    row("planks", 99, "items/goods/planks.png"),
    row("rope", 99, "items/goods/rope.png"),
    // ---- Append new goods here (food, feed ...).
    // cooking (`cooking` design S1): the campfire's dishes. Saved by code.
    row("grilled-fish", 16, "items/goods/grilled-fish.png"),
    row("chili-fish", 16, "items/goods/chili-fish.png"),
    row("flatbread", 32, "items/goods/flatbread.png"),
    row("roast-turnip", 32, "items/goods/roast-turnip.png"),
    row("kale-skewer", 16, "items/goods/kale-skewer.png"),
    row("fried-egg", 16, "items/goods/fried-egg.png"),
    row("roast-meat", 16, "items/goods/roast-meat.png"),
    // ---- water-flow E11: the wooden bucket, empty and full.
    row("bucket", 4, "items/goods/bucket.png"),
    row("water-bucket", 1, "items/goods/water-bucket.png"),
    // ---- animal-husbandry design 13: a hen's egg with a cockerel in her
    // pen (its parentage rides in a `brood` record), and the incubator piece.
    row("fertile-egg", 32, "items/goods/fertile-egg.png"),
    row("incubator", 8, "items/goods/incubator.png"),
    // ---- flora-v2 design 12.5: the trees' fruit, picked by hand, in
    // `pbd_core::flora::FRUIT_KINDS` order.
    row("apple", 32, "items/goods/apple.png"),
    row("pear", 32, "items/goods/pear.png"),
    row("plum", 32, "items/goods/plum.png"),
    row("cherry", 32, "items/goods/cherry.png"),
    row("mango", 32, "items/goods/mango.png"),
    row("papaya", 32, "items/goods/papaya.png"),
    row("marula", 32, "items/goods/marula.png"),
    row("baobab", 32, "items/goods/baobab.png"),
    row("pine-cone", 32, "items/goods/pine-cone.png"),
    // ---- starter-missions G1: worms dug from wet ground at the shore, put
    // on the hook when a cast is made with them in the pack.
    row("bait", 99, "items/goods/bait.png"),
    // ---- small-boats design 3: a made boat, carried until it is launched.
    row("inner-tube", 1, "items/goods/inner-tube.png"),
    row("raft", 1, "items/goods/raft.png"),
    row("rowboat", 1, "items/goods/rowboat.png"),
    // ---- glowing-mushrooms design 3: the glowing plant the meadows grow,
    // picked with F and eaten for the body glow.
    row("glowing-mushroom", 32, "items/goods/glowing-mushroom.png"),
    // ---- small-boats design 2e: a cow's hide, tanned; what an inner tube is
    // made of (owner, 2026-11-18: "tubes: would probably need just leather",
    // "cows and horses should").
    row("leather", 32, "items/goods/leather.png"),
    // ---- townsfolk design 9: a delivery job's parcel, handed to the named
    // town's people.
    row("parcel", 1, "items/goods/parcel.png"),
    // ---- townsfolk design 31: crushed stone, laid as a gravel road.
    row("gravel", 99, "items/goods/gravel.png"),
    // ---- townsfolk design 41: the grinder's crushed stone, which the mixer
    // makes gravel of, and survey stakes, a road's waypoints.
    row("crushed-stone", 99, "items/goods/crushed-stone.png"),
    row("survey-stakes", 32, "items/goods/survey-stakes.png"),
    // ---- land-transport design 10: a cart wheel, and the two carts,
    // carried until they are set down as vehicles.
    row("wheel", 8, "items/goods/wheel.png"),
    row("hand-cart", 1, "items/goods/hand-cart.png"),
    row("horse-cart", 1, "items/goods/horse-cart.png"),
    // ---- player-building design B8: a door, made at the workbench and hung
    // in a doorway.
    row("door", 8, "items/goods/door.png"),
    // ---- furniture design 2: the carpenter's pieces, placed in build mode.
    row("chair", 4, "items/goods/chair.png"),
    row("stool", 4, "items/goods/stool.png"),
    row("bench", 4, "items/goods/bench.png"),
    row("table", 4, "items/goods/table.png"),
    row("bed", 4, "items/goods/bed.png"),
    row("drawers", 4, "items/goods/drawers.png"),
    row("closet", 4, "items/goods/closet.png"),
    row("chest", 4, "items/goods/chest.png"),
    row("banded-chest", 4, "items/goods/banded-chest.png"),
    row("crate", 4, "items/goods/crate.png"),
    // ---- building-planner design 6: the mallet a site's pieces are struck
    // with, carried in the pack.
    row("mallet", 1, "items/goods/mallet.png"),
    // ---- sea-gathering design 1: each sea-floor model is its own good, in
    // `pbd_core::sea_gather::SeaPiece` order; the grinder's fertiliser and
    // the campfire's two sea dishes (design 6, 7).
    row("staghorn-coral", 16, "items/goods/staghorn-coral.png"),
    row("finger-coral", 16, "items/goods/finger-coral.png"),
    row("brain-coral", 16, "items/goods/brain-coral.png"),
    row("table-coral", 16, "items/goods/table-coral.png"),
    row("soft-coral", 16, "items/goods/soft-coral.png"),
    row("tube-sponge", 16, "items/goods/tube-sponge.png"),
    row("barrel-sponge", 16, "items/goods/barrel-sponge.png"),
    row("sea-fan", 16, "items/goods/sea-fan.png"),
    row("sea-anemone", 16, "items/goods/sea-anemone.png"),
    row("sea-lettuce", 32, "items/goods/sea-lettuce.png"),
    row("coral-rubble", 32, "items/goods/coral-rubble.png"),
    row("mussels", 32, "items/goods/mussels.png"),
    row("kelp", 32, "items/goods/kelp.png"),
    row("fertilizer", 32, "items/goods/fertilizer.png"),
    row("steamed-mussels", 16, "items/goods/steamed-mussels.png"),
    row("kelp-crisps", 16, "items/goods/kelp-crisps.png"),
    // ---- survival-mode design 15 to 17 (task 4.10): what a kill gives, the
    // straw, the weapons (made, held and thrown as goods, one a slot, their
    // wear the survival rules'), the arrows, what is worn and the bedroll,
    // and the stew. Saved by code; Explorer offers none of their recipes.
    row("raw-meat", 32, "items/goods/raw-meat.png"),
    row("hide", 16, "items/goods/hide.png"),
    row("bone", 32, "items/goods/bone.png"),
    row("feather", 64, "items/goods/feather.png"),
    row("straw", 1, "items/goods/straw.png"),
    row("stone-spear", 1, "items/goods/stone-spear.png"),
    row("bronze-spear", 1, "items/goods/bronze-spear.png"),
    row("iron-spear", 1, "items/goods/iron-spear.png"),
    row("bow", 1, "items/goods/bow.png"),
    row("stone-arrow", 32, "items/goods/stone-arrow.png"),
    row("bone-arrow", 32, "items/goods/bone-arrow.png"),
    row("bronze-arrow", 32, "items/goods/bronze-arrow.png"),
    row(
        "bronze-hunting-axe",
        1,
        "items/goods/bronze-hunting-axe.png",
    ),
    row("iron-hunting-axe", 1, "items/goods/iron-hunting-axe.png"),
    row("bronze-sword", 1, "items/goods/bronze-sword.png"),
    row("iron-sword", 1, "items/goods/iron-sword.png"),
    row("straw-hat", 1, "items/goods/straw-hat.png"),
    row("wool-cloak", 1, "items/goods/wool-cloak.png"),
    row("bedroll", 1, "items/goods/bedroll.png"),
    row("meat-stew", 16, "items/goods/meat-stew.png"),
    // survival-mode design 15: a bucket filled at the sea (salt, undrinkable);
    // every `water-bucket` an older save holds stays fresh.
    row("sea-bucket", 1, "items/goods/sea-bucket.png"),
    // wildfire design 8: what a burnt tree's snag gives the axe.
    row("charcoal", 32, "items/goods/charcoal.png"),
    // tree-saplings design 2: what a felled tree may drop, planted where a
    // tree was cut to grow it back.
    row("sapling", 16, "items/goods/sapling.png"),
    // regrow-everything design 1: each wild plant's own propagule.
    row("oak-sapling", 32, "items/goods/oak-sapling.png"),
    row("birch-sapling", 32, "items/goods/birch-sapling.png"),
    row("kapok-sapling", 32, "items/goods/kapok-sapling.png"),
    row("palm-sapling", 32, "items/goods/palm-sapling.png"),
    row("acacia-sapling", 32, "items/goods/acacia-sapling.png"),
    row("pine-sapling", 32, "items/goods/pine-sapling.png"),
    row("willow-sapling", 32, "items/goods/willow-sapling.png"),
    row("cactus-cutting", 32, "items/goods/cactus-cutting.png"),
    row("fern-frond", 32, "items/goods/fern-frond.png"),
    row("grass-seed", 32, "items/goods/grass-seed.png"),
    // more-crops: four crops, two fruits, three fruit trees, two dishes.
    row(
        "strawberry-runners",
        99,
        "items/goods/strawberry-runners.png",
    ),
    row("strawberry", 99, "items/goods/strawberry.png"),
    row("seed-potato", 99, "items/goods/seed-potato.png"),
    row("potato", 99, "items/goods/potato.png"),
    row("onion-set", 99, "items/goods/onion-set.png"),
    row("onion", 99, "items/goods/onion.png"),
    row("tomato-seed", 99, "items/goods/tomato-seed.png"),
    row("tomato", 99, "items/goods/tomato.png"),
    row("orange", 32, "items/goods/orange.png"),
    row("lemon", 32, "items/goods/lemon.png"),
    row("apple-sapling", 32, "items/goods/apple-sapling.png"),
    row("orange-sapling", 32, "items/goods/orange-sapling.png"),
    row("lemon-sapling", 32, "items/goods/lemon-sapling.png"),
    row("baked-potato", 16, "items/goods/baked-potato.png"),
    row("garden-stew", 16, "items/goods/garden-stew.png"),
    // ---- early-power design 3 and 14: the millwright's parts, the line's
    // wire and motors, the mill's flour and the boiler's hot water.
    row("wooden-gear", 32, "items/goods/wooden-gear.png"),
    row("axle", 16, "items/goods/axle.png"),
    row("millstone", 8, "items/goods/millstone.png"),
    row("copper-wire", 99, "items/goods/copper-wire.png"),
    row("dynamo", 8, "items/goods/dynamo.png"),
    row("motor", 8, "items/goods/motor.png"),
    row("bellows", 8, "items/goods/bellows.png"),
    row("flour", 99, "items/goods/flour.png"),
    row("loaf", 16, "items/goods/loaf.png"),
    row("hot-water", 1, "items/goods/hot-water.png"),
    // ---- hammers design 2: the three hammers that strike a site's wood
    // pieces (the mallet strikes its stone ones), one to a slot.
    row("stone-hammer", 1, "items/goods/stone-hammer.png"),
    row("bronze-hammer", 1, "items/goods/bronze-hammer.png"),
    row("iron-hammer", 1, "items/goods/iron-hammer.png"),
    // townsfolk design 41b: cement, from the mixer (owner, 2026-11-29).
    row("cement", 32, "items/goods/cement.png"),
    // ---- early-automation design 16.4: the aqueduct's little boat.
    row("aqueduct-boat", 16, "items/goods/aqueduct-boat.png"),
    // ---- survival-mode design 11 (run 10): a worn-out tool's broken item,
    // one per wearer (`survival::broken`); icons by `tools/art/broken_icons.py`.
    row("broken-stone-rod", 1, "items/goods/broken-stone-rod.png"),
    row("broken-bronze-rod", 1, "items/goods/broken-bronze-rod.png"),
    row("broken-iron-rod", 1, "items/goods/broken-iron-rod.png"),
    row("broken-steel-rod", 1, "items/goods/broken-steel-rod.png"),
    row(
        "broken-stone-shovel",
        1,
        "items/goods/broken-stone-shovel.png",
    ),
    row(
        "broken-bronze-shovel",
        1,
        "items/goods/broken-bronze-shovel.png",
    ),
    row(
        "broken-iron-shovel",
        1,
        "items/goods/broken-iron-shovel.png",
    ),
    row(
        "broken-steel-shovel",
        1,
        "items/goods/broken-steel-shovel.png",
    ),
    row(
        "broken-stone-pickaxe",
        1,
        "items/goods/broken-stone-pickaxe.png",
    ),
    row(
        "broken-bronze-pickaxe",
        1,
        "items/goods/broken-bronze-pickaxe.png",
    ),
    row(
        "broken-iron-pickaxe",
        1,
        "items/goods/broken-iron-pickaxe.png",
    ),
    row(
        "broken-steel-pickaxe",
        1,
        "items/goods/broken-steel-pickaxe.png",
    ),
    row("broken-stone-axe", 1, "items/goods/broken-stone-axe.png"),
    row("broken-bronze-axe", 1, "items/goods/broken-bronze-axe.png"),
    row("broken-iron-axe", 1, "items/goods/broken-iron-axe.png"),
    row("broken-steel-axe", 1, "items/goods/broken-steel-axe.png"),
    row(
        "broken-stone-spear",
        1,
        "items/goods/broken-stone-spear.png",
    ),
    row(
        "broken-bronze-spear",
        1,
        "items/goods/broken-bronze-spear.png",
    ),
    row("broken-iron-spear", 1, "items/goods/broken-iron-spear.png"),
    row(
        "broken-bronze-hunting-axe",
        1,
        "items/goods/broken-bronze-hunting-axe.png",
    ),
    row(
        "broken-iron-hunting-axe",
        1,
        "items/goods/broken-iron-hunting-axe.png",
    ),
    row(
        "broken-bronze-sword",
        1,
        "items/goods/broken-bronze-sword.png",
    ),
    row("broken-iron-sword", 1, "items/goods/broken-iron-sword.png"),
    row("broken-bow", 1, "items/goods/broken-bow.png"),
    row("broken-straw", 1, "items/goods/broken-straw.png"),
    row("broken-mallet", 1, "items/goods/broken-mallet.png"),
    row(
        "broken-stone-hammer",
        1,
        "items/goods/broken-stone-hammer.png",
    ),
    row(
        "broken-bronze-hammer",
        1,
        "items/goods/broken-bronze-hammer.png",
    ),
    row(
        "broken-iron-hammer",
        1,
        "items/goods/broken-iron-hammer.png",
    ),
    // ---- early-power decision 3: the windmill's feed mash.
    row("feed-mash", 32, "items/goods/feed-mash.png"),
    // ---- town-growth design 14.5: the building goods a town never stocks.
    row("cloth", 64, "items/goods/cloth.png"),
    row("glass", 32, "items/goods/glass.png"),
    row("iron-fittings", 64, "items/goods/iron-fittings.png"),
    // ---- advanced-smelting design 1 to 3: coke and steel in two rungs, and
    // tar for boats; cloth and glass (above) are now made at the loom and
    // the glass kiln. Icons by `tools/art/smelting_icons.py`.
    row("coke", 99, "items/goods/coke.png"),
    row("steel-ingot", 99, "items/goods/steel-ingot.png"),
    row("steel-bar", 99, "items/goods/steel-bar.png"),
    row("steel-plate", 64, "items/goods/steel-plate.png"),
    row("tar", 32, "items/goods/tar.png"),
    // ---- vehicle-yards 11.1: a hex ship's blocks, one good a cell
    // (`vehicle::hex_ship::Block::good`); icons by
    // `tools/art/ship_block_icons.py`.
    row("ship-keel", 16, "items/goods/ship-keel.png"),
    row("ship-hull", 16, "items/goods/ship-hull.png"),
    row("ship-ballast", 16, "items/goods/ship-ballast.png"),
    row("ship-bulkhead", 16, "items/goods/ship-bulkhead.png"),
    row("ship-deck", 16, "items/goods/ship-deck.png"),
    row("ship-hold", 16, "items/goods/ship-hold.png"),
    row("ship-cabin", 16, "items/goods/ship-cabin.png"),
    row("ship-hatch", 16, "items/goods/ship-hatch.png"),
    row("ship-mast", 16, "items/goods/ship-mast.png"),
    row("ship-sail", 16, "items/goods/ship-sail.png"),
    row("ship-rudder", 16, "items/goods/ship-rudder.png"),
    row("ship-helm", 16, "items/goods/ship-helm.png"),
    row("ship-capstan", 16, "items/goods/ship-capstan.png"),
    row("ship-rail", 16, "items/goods/ship-rail.png"),
    row("ship-lantern", 16, "items/goods/ship-lantern.png"),
    row("ship-oar-bench", 16, "items/goods/ship-oar-bench.png"),
    row("ship-boiler", 16, "items/goods/ship-boiler.png"),
    row("ship-turbine", 16, "items/goods/ship-turbine.png"),
    row("ship-coal-bunker", 16, "items/goods/ship-coal-bunker.png"),
    row("ship-funnel", 16, "items/goods/ship-funnel.png"),
    row("ship-diesel", 16, "items/goods/ship-diesel.png"),
    row("ship-oil-tank", 16, "items/goods/ship-oil-tank.png"),
    row("ship-reactor", 16, "items/goods/ship-reactor.png"),
    row("ship-shielding", 16, "items/goods/ship-shielding.png"),
    row("ship-battery", 16, "items/goods/ship-battery.png"),
    row("ship-motor", 16, "items/goods/ship-motor.png"),
    row("ship-propeller", 16, "items/goods/ship-propeller.png"),
    row("ship-gangway", 16, "items/goods/ship-gangway.png"),
    // ---- vehicle-yards design 15: the aircraft's parts, one good a cell
    // (`vehicle::aircraft::PlanePart::good`), and the two materials they
    // need from `advanced-smelting` design 3; icons by
    // `tools/art/aircraft_part_icons.py`.
    row("part-cockpit", 16, "items/goods/part-cockpit.png"),
    row("part-fuselage", 16, "items/goods/part-fuselage.png"),
    row("part-prop-engine", 16, "items/goods/part-prop-engine.png"),
    row("part-jet", 16, "items/goods/part-jet.png"),
    row("part-wing", 16, "items/goods/part-wing.png"),
    row("part-tailplane", 16, "items/goods/part-tailplane.png"),
    row("part-fin", 16, "items/goods/part-fin.png"),
    row("part-rotor-mast", 16, "items/goods/part-rotor-mast.png"),
    row("part-tail-rotor", 16, "items/goods/part-tail-rotor.png"),
    row("part-tilt-nacelle", 16, "items/goods/part-tilt-nacelle.png"),
    row("part-landing-gear", 16, "items/goods/part-landing-gear.png"),
    row("part-float", 16, "items/goods/part-float.png"),
    row("part-fuel-tank", 16, "items/goods/part-fuel-tank.png"),
    row("part-cargo-pod", 16, "items/goods/part-cargo-pod.png"),
    row("part-utility-pod", 16, "items/goods/part-utility-pod.png"),
    row("part-gas-cell", 16, "items/goods/part-gas-cell.png"),
    row("part-gondola", 16, "items/goods/part-gondola.png"),
    row("part-engine-pod", 16, "items/goods/part-engine-pod.png"),
    row("part-airship-fin", 16, "items/goods/part-airship-fin.png"),
    row("part-ballast-tank", 16, "items/goods/part-ballast-tank.png"),
    row("part-mooring-cone", 16, "items/goods/part-mooring-cone.png"),
    row("rubber", 32, "items/goods/rubber.png"),
    row("control-board", 32, "items/goods/control-board.png"),
    // ---- land-transport design 22: track, a rail wheel, and the three
    // cars, carried until they are set down on a track; icons by
    // `tools/art/rail_icons.py`.
    row("rail-track", 64, "items/goods/rail-track.png"),
    row("rail-wheel", 16, "items/goods/rail-wheel.png"),
    row("wagon", 1, "items/goods/wagon.png"),
    row("coach", 1, "items/goods/coach.png"),
    row("tank-engine", 1, "items/goods/tank-engine.png"),
    // ---- crop-water design 12: the watering can, empty and full (fresh
    // water only); icons by `tools/gen_item_icons.py`.
    row("watering-can", 1, "items/goods/watering-can.png"),
    row("full-watering-can", 1, "items/goods/full-watering-can.png"),
];

/// The row a code names, at compile time: a constant that cannot point at the
/// wrong row whatever was appended before it. Fails the build for a code the
/// table lacks.
const fn by_code_const(code: &str) -> Good {
    let mut index = 0;
    while index < GOODS.len() {
        let row = GOODS[index].code.as_bytes();
        let want = code.as_bytes();
        if row.len() == want.len() {
            let mut k = 0;
            while k < row.len() && row[k] == want[k] {
                k += 1;
            }
            if k == row.len() {
                return Good(index as u16);
            }
        }
        index += 1;
    }
    panic!("no such good")
}

/// A row of [`GOODS`], by index. In memory only: see the module docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Good(u16);

impl Good {
    pub const WHEAT_SEED: Good = Good(0);
    pub const WHEAT: Good = Good(1);
    pub const TURNIP_SEED: Good = Good(2);
    pub const TURNIP: Good = Good(3);
    pub const FROST_KALE_SEED: Good = Good(4);
    pub const FROST_KALE: Good = Good(5);
    pub const CHILI_SEED: Good = Good(6);
    pub const CHILI: Good = Good(7);
    pub const COAL: Good = Good(8);
    pub const TIN_ORE: Good = Good(9);
    pub const COPPER_INGOT: Good = Good(10);
    pub const IRON_INGOT: Good = Good(11);
    pub const BRONZE_INGOT: Good = Good(12);
    // animal-husbandry
    pub const FENCE: Good = Good(13);
    pub const GATE: Good = Good(14);
    pub const EGG: Good = Good(15);
    pub const WOOL: Good = Good(16);
    pub const MILK: Good = Good(17);
    // tool-crafting, by code (see `by_code_const`).
    pub const FIBRE: Good = by_code_const("fibre");
    pub const LOOSE_STONE: Good = by_code_const("stone");
    pub const LOG: Good = by_code_const("log");
    pub const PLANKS: Good = by_code_const("planks");
    pub const ROPE: Good = by_code_const("rope");
    pub const BUCKET: Good = by_code_const("bucket");
    pub const WATER_BUCKET: Good = by_code_const("water-bucket");
    pub const FERTILE_EGG: Good = by_code_const("fertile-egg");
    pub const INCUBATOR: Good = by_code_const("incubator");
    pub const BAIT: Good = by_code_const("bait");
    // small-boats: the made boats.
    pub const INNER_TUBE: Good = by_code_const("inner-tube");
    pub const RAFT: Good = by_code_const("raft");
    pub const ROWBOAT: Good = by_code_const("rowboat");
    // glowing-mushrooms: the glowing plant, picked.
    pub const GLOWING_MUSHROOM: Good = by_code_const("glowing-mushroom");
    // townsfolk: a delivery's parcel.
    pub const PARCEL: Good = by_code_const("parcel");
    // townsfolk: crushed stone for a gravel road.
    pub const GRAVEL: Good = by_code_const("gravel");
    // townsfolk design 41: the grinder's output, and a road's waypoints.
    pub const CRUSHED_STONE: Good = by_code_const("crushed-stone");
    pub const CEMENT: Good = by_code_const("cement");
    pub const SURVEY_STAKES: Good = by_code_const("survey-stakes");
    // player-building: a door to hang in a doorway.
    pub const DOOR: Good = by_code_const("door");
    // building-planner: the mallet.
    pub const MALLET: Good = by_code_const("mallet");
    // hammers design 2.
    pub const STONE_HAMMER: Good = by_code_const("stone-hammer");
    pub const BRONZE_HAMMER: Good = by_code_const("bronze-hammer");
    pub const IRON_HAMMER: Good = by_code_const("iron-hammer");
    // sea-gathering design 6.
    pub const FERTILIZER: Good = by_code_const("fertilizer");
    // survival-mode design 15 to 17.
    pub const RAW_MEAT: Good = by_code_const("raw-meat");
    pub const HIDE: Good = by_code_const("hide");
    pub const BONE: Good = by_code_const("bone");
    pub const FEATHER: Good = by_code_const("feather");
    pub const STRAW: Good = by_code_const("straw");
    pub const STONE_SPEAR: Good = by_code_const("stone-spear");
    pub const BRONZE_SPEAR: Good = by_code_const("bronze-spear");
    pub const IRON_SPEAR: Good = by_code_const("iron-spear");
    pub const BOW: Good = by_code_const("bow");
    pub const STONE_ARROW: Good = by_code_const("stone-arrow");
    pub const BONE_ARROW: Good = by_code_const("bone-arrow");
    pub const BRONZE_ARROW: Good = by_code_const("bronze-arrow");
    pub const BRONZE_HUNTING_AXE: Good = by_code_const("bronze-hunting-axe");
    pub const IRON_HUNTING_AXE: Good = by_code_const("iron-hunting-axe");
    pub const BRONZE_SWORD: Good = by_code_const("bronze-sword");
    pub const IRON_SWORD: Good = by_code_const("iron-sword");
    pub const STRAW_HAT: Good = by_code_const("straw-hat");
    pub const WOOL_CLOAK: Good = by_code_const("wool-cloak");
    pub const BEDROLL: Good = by_code_const("bedroll");
    pub const MEAT_STEW: Good = by_code_const("meat-stew");
    pub const SEA_BUCKET: Good = by_code_const("sea-bucket");
    pub const SAPLING: Good = by_code_const("sapling");
    pub const OAK_SAPLING: Good = by_code_const("oak-sapling");
    pub const BIRCH_SAPLING: Good = by_code_const("birch-sapling");
    pub const KAPOK_SAPLING: Good = by_code_const("kapok-sapling");
    pub const PALM_SAPLING: Good = by_code_const("palm-sapling");
    pub const ACACIA_SAPLING: Good = by_code_const("acacia-sapling");
    pub const PINE_SAPLING: Good = by_code_const("pine-sapling");
    pub const WILLOW_SAPLING: Good = by_code_const("willow-sapling");
    pub const CACTUS_CUTTING: Good = by_code_const("cactus-cutting");
    pub const FERN_FROND: Good = by_code_const("fern-frond");
    pub const GRASS_SEED: Good = by_code_const("grass-seed");
    pub const STRAWBERRY_RUNNERS: Good = by_code_const("strawberry-runners");
    pub const STRAWBERRY: Good = by_code_const("strawberry");
    pub const SEED_POTATO: Good = by_code_const("seed-potato");
    pub const POTATO: Good = by_code_const("potato");
    pub const ONION_SET: Good = by_code_const("onion-set");
    pub const ONION: Good = by_code_const("onion");
    pub const TOMATO_SEED: Good = by_code_const("tomato-seed");
    pub const TOMATO: Good = by_code_const("tomato");
    pub const APPLE: Good = by_code_const("apple");
    pub const ORANGE: Good = by_code_const("orange");
    pub const LEMON: Good = by_code_const("lemon");
    pub const APPLE_SAPLING: Good = by_code_const("apple-sapling");
    pub const ORANGE_SAPLING: Good = by_code_const("orange-sapling");
    pub const LEMON_SAPLING: Good = by_code_const("lemon-sapling");
    pub const BAKED_POTATO: Good = by_code_const("baked-potato");
    pub const GARDEN_STEW: Good = by_code_const("garden-stew");
    // advanced-smelting.
    pub const COKE: Good = by_code_const("coke");
    pub const STEEL_INGOT: Good = by_code_const("steel-ingot");
    pub const STEEL_BAR: Good = by_code_const("steel-bar");
    pub const STEEL_PLATE: Good = by_code_const("steel-plate");
    pub const GLASS: Good = by_code_const("glass");
    pub const CLOTH: Good = by_code_const("cloth");
    pub const TAR: Good = by_code_const("tar");
    // land-transport design 22: the railway.
    pub const RAIL_TRACK: Good = by_code_const("rail-track");
    // crop-water design 12: the watering can.
    pub const WATERING_CAN: Good = by_code_const("watering-can");
    pub const FULL_WATERING_CAN: Good = by_code_const("full-watering-can");

    /// Every good, in table order.
    pub fn all() -> impl Iterator<Item = Good> {
        (0..GOODS.len() as u16).map(Good)
    }

    /// The good a saved code names, or `None` for a code this build lacks.
    pub fn by_code(code: &str) -> Option<Good> {
        GOODS
            .iter()
            .position(|row| row.code == code)
            .map(|index| Good(index as u16))
    }

    pub fn row(self) -> &'static GoodRow {
        &GOODS[self.0 as usize]
    }

    pub fn code(self) -> &'static str {
        self.row().code
    }

    pub fn name(self) -> Localized {
        self.row().name()
    }

    pub fn stack_limit(self) -> u16 {
        self.row().stack
    }

    pub fn icon(self) -> &'static str {
        self.row().icon
    }

    /// The row's index: for drawing tables, never for saving.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[cfg(test)]
mod tests {
    /// Every good, crop and station has its name in the locale file, by
    /// its code.
    #[test]
    fn every_good_crop_and_station_has_its_name() {
        let english = crate::locale::Locale::english();
        let keys = super::GOODS
            .iter()
            .map(|r| format!("item.{}.name", r.code))
            .chain(
                crate::farming::CROPS
                    .iter()
                    .map(|r| format!("crop.{}.name", r.code)),
            )
            .chain(
                crate::station::STATIONS
                    .iter()
                    .map(|r| format!("station.{}.name", r.code)),
            )
            .chain(
                crate::flora::FRUIT_GOODS
                    .iter()
                    .map(|c| format!("item.{c}.many")),
            );
        for key in keys {
            assert!(english.get(&key).is_some(), "{key}");
        }
    }

    use super::*;

    /// Every code is a word the save line can carry (no comma, no space), and
    /// no two rows share one.
    #[test]
    fn codes_are_unique_saveable_words() {
        let mut seen = std::collections::BTreeSet::new();
        for row in GOODS {
            assert!(crate::records::is_word(row.code), "{}", row.code);
            assert!(seen.insert(row.code), "{} twice", row.code);
            assert!(row.stack > 0);
            assert!(row.icon.starts_with("items/goods/") && row.icon.ends_with(".png"));
        }
    }

    /// `survival-mode` task 4.10: the survival goods are appended after
    /// every older row (`kelp-crisps` was the last), so no saved code moves,
    /// and each has an icon of its own.
    #[test]
    fn survival_goods_are_appended_after_every_older_row() {
        let last_old = Good::by_code("kelp-crisps").unwrap().index();
        for code in [
            "raw-meat",
            "hide",
            "bone",
            "feather",
            "straw",
            "stone-spear",
            "bronze-spear",
            "iron-spear",
            "bow",
            "stone-arrow",
            "bone-arrow",
            "bronze-arrow",
            "bronze-hunting-axe",
            "iron-hunting-axe",
            "bronze-sword",
            "iron-sword",
            "straw-hat",
            "wool-cloak",
            "bedroll",
            "meat-stew",
            "sea-bucket",
        ] {
            let good = Good::by_code(code).unwrap_or_else(|| panic!("{code}"));
            assert!(good.index() > last_old, "{code} is appended");
            assert_eq!(good.icon(), format!("items/goods/{code}.png"));
            let path = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                good.icon()
            );
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
        assert_eq!(Good::RAW_MEAT.code(), "raw-meat");
        assert_eq!(Good::MEAT_STEW.code(), "meat-stew");
    }

    /// `advanced-smelting` task 2.1a: the smelting goods are appended after
    /// every older row (`feed-mash` was the last), so no saved code moves,
    /// and each has an icon of its own (`tools/art/smelting_icons.py`).
    #[test]
    fn smelting_goods_are_appended_with_their_icons() {
        let last_old = Good::by_code("feed-mash").unwrap().index();
        for (good, code) in [
            (Good::COKE, "coke"),
            (Good::STEEL_INGOT, "steel-ingot"),
            (Good::STEEL_BAR, "steel-bar"),
            (Good::STEEL_PLATE, "steel-plate"),
            (Good::GLASS, "glass"),
            (Good::CLOTH, "cloth"),
            (Good::TAR, "tar"),
        ] {
            assert_eq!(good.code(), code);
            assert!(good.index() > last_old, "{code} is appended");
            assert_eq!(good.icon(), format!("items/goods/{code}.png"));
            let path = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                good.icon()
            );
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }

    /// The named constants index the rows their names say.
    #[test]
    fn the_constants_name_their_rows() {
        for (good, code) in [
            (Good::WHEAT_SEED, "wheat-seed"),
            (Good::WHEAT, "wheat"),
            (Good::TURNIP_SEED, "turnip-seed"),
            (Good::TURNIP, "turnip"),
            (Good::FROST_KALE_SEED, "frost-kale-seed"),
            (Good::FROST_KALE, "frost-kale"),
            (Good::CHILI_SEED, "chili-seed"),
            (Good::CHILI, "chili"),
            (Good::COAL, "coal"),
            (Good::TIN_ORE, "tin-ore"),
            (Good::COPPER_INGOT, "copper-ingot"),
            (Good::IRON_INGOT, "iron-ingot"),
            (Good::BRONZE_INGOT, "bronze-ingot"),
            (Good::FENCE, "fence"),
            (Good::GATE, "gate"),
            (Good::EGG, "egg"),
            (Good::WOOL, "wool"),
            (Good::MILK, "milk"),
            (Good::FIBRE, "fibre"),
            (Good::LOOSE_STONE, "stone"),
            (Good::LOG, "log"),
            (Good::PLANKS, "planks"),
            (Good::ROPE, "rope"),
            (Good::FERTILE_EGG, "fertile-egg"),
            (Good::INCUBATOR, "incubator"),
            (Good::BAIT, "bait"),
            (Good::GLOWING_MUSHROOM, "glowing-mushroom"),
            (Good::DOOR, "door"),
        ] {
            assert_eq!(good.code(), code);
            assert_eq!(Good::by_code(code), Some(good));
        }
        assert_eq!(Good::by_code("dragon-egg"), None);
    }

    /// `crop-water` design 12: the watering can, empty and full, is
    /// appended after every older row (the tank engine was the last), so no
    /// saved code moves; each reads back by its code and has its icon.
    #[test]
    fn the_watering_can_is_appended() {
        let last_old = Good::by_code("tank-engine").unwrap().index();
        for (good, code) in [
            (Good::WATERING_CAN, "watering-can"),
            (Good::FULL_WATERING_CAN, "full-watering-can"),
        ] {
            assert!(good.index() > last_old, "{code} is appended");
            assert_eq!(Good::by_code(code), Some(good));
            assert_eq!(good.row().stack, 1);
            let path = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                good.icon()
            );
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }
}
