# Provenance of the goods, crop and station art

All made by `tools/art/farming_icons.py` (`farming-and-smelting` task 4.7)
from the mockups' own pixel art, which was drawn in code with the
balatro-pixel-art kit in the Sweaft-64 palette:

- `docs/mockups/farming/` (mockup M8, `tools/art/farming_art.py`): crop stage
  sprites (32 px), produce and the seed sack (24 px);
- `docs/mockups/crafting/` (mockup M3, `tools/art/crafting_art.py`): coal,
  tin ore, the ingots and the forge (32 px).

| Where | What | How |
| --- | --- | --- |
| `assets/items/crops/<crop>_<stage>.png` | M8's four stage sprites per crop, in their outline-free world version (`docs/mockups/farming/world/`, drawn by `docs/mockups/farming/world_art.py`; since 2026-11-15, `flora-v2` design 11; no sparkles and folded highlights since 2026-11-16, `farming-and-smelting` decision 16) | copied byte for byte, 32 px |
| `assets/items/crops/flame.png` | the forge's flame in the world | the fire of M3's `forge.png`, cut out alone |
| `assets/items/goods/<crop>.png` | produce | M8's produce, reduced to 16 px |
| `assets/items/goods/<crop>-seed.png` | seeds | M8's seed sack at 16 px, the produce as a 9 px badge |
| `assets/items/goods/{coal,tin-ore,copper-ingot,iron-ingot,bronze-ingot}.png` | smelting | M3's icons, reduced to 16 px |
| `assets/items/stations/forge.png` | the forge block's slot icon | M3's `forge.png`, reduced to 16 px |

A reduction is an area average cut at half alpha, each pixel snapped to a
colour of its own source, so no colour enters that the source lacks. Every
picture is drawn nearest-sampled. Each good's row in `pbd_core::goods` names
its file, and `farm::tests::every_good_has_its_icon` holds them together.

## animal-husbandry

`fence`, `gate`, `egg`, `wool` and `milk` are new to Pale Blue Dot and drawn by
`tools/gen_item_icons.py` (`animal-husbandry` design 12, S6) from its pixel
grids and one palette (`FARM`); `python3 tools/gen_item_icons.py --check`
fails if a PNG differs from what it draws: two posts and two rails; a gate
with its brace; a cream egg; a shorn fleece; an iron pail of milk.

## Cooking (`cooking` design S1)

The dishes (`grilled-fish`, `chili-fish`, `flatbread`, `roast-turnip`,
`kale-skewer`, `fried-egg`, `roast-meat`) are made by
`tools/art/cooking_icons.py` from the M27 mockup's own pixel art
(`docs/mockups/cooking/`, `tools/art/cooking_art.py`, balatro-pixel-art kit,
Sweaft-64), reduced from 24 px to 16 px the same way as above. The script
names which mockup picture each dish takes.

## tool-crafting

Made by `tools/art/crafting_icons.py` (`tool-crafting` task 2.1), by the same
reduction:

| Where | What | How |
| --- | --- | --- |
| `assets/items/goods/{fibre,stone,log,planks,rope}.png` | tier 0 and the hands work | M3 icons, reduced to 16 px |
| `assets/items/stations/workbench.png` | the workbench block slot icon | M3 `workbench.png`, reduced to 16 px |
| `assets/items/tools/{stone,bronze,iron}-pickaxe.png` | a pick of each tier | M3 `pick-<tier>.png`, reduced to 16 px |
| `assets/items/tools/{stone,bronze,iron}-{shovel,axe}.png` | a shovel and an axe of each tier | the game own `shovel.png` and `axe.png` with the head three greys swapped for the tier three (iron is the picture as drawn) |

`fertile-egg` and `incubator` (`animal-husbandry` design 13, E3 and E4) are
drawn the same way by `tools/gen_item_icons.py`, in the same palette with a
speckle brown and two glass blues (`HATCH`).

## flora-v2 design 12.5: the trees' fruit

`apple`, `pear`, `plum`, `cherry`, `mango`, `papaya`, `marula`, `baobab` and
`pine-cone` are M13's own hanging-fruit sprites
(`docs/mockups/foliage/fruit/hang_<kind>.png`, 16 px, drawn by
`docs/mockups/foliage/fruit_art.py` in the Sweaft-64 palette), given the 1 px
outline of an inventory icon (the sprite's darkest tone at 45%) by
`tools/gen_fruit_icons.py`; `--check` holds them.


## small-boats design 3: the made boats

`inner-tube`, `raft` and `rowboat` are drawn by `tools/gen_item_icons.py`
(`BOATS`): the tube M34's felted-wool ring with its pitched seam, the raft five
logs with rope across, and the rowboat a planked hull from above with its
thwart and oars. The palette is the fence's two browns and ink (`FARM`),
with the fibre's straw and the rope's tan. Each is an inventory icon with
the 1 px outline.

## Leather (`small-boats` design 2e)

`leather` is drawn by `tools/gen_item_icons.py` from its own pixel grid: a
tanned hide stretched out, in the fence's browns with a lighter grain.

## glowing-mushrooms design 3: the glowing mushroom

`glowing-mushroom` is drawn by `tools/gen_item_icons.py` (`GLOW`): the glowing
plant's low cap in the cyan its head burns with at night
(`pbd_core::flora::GLOW_HEAD_RGB`) over the plant's pale green stalk, with the
1 px outline of an inventory icon.

## storage-chests design 1: the chest

`assets/items/stations/chest.png`, the chest block's slot icon, is drawn by
`tools/gen_item_icons.py` (`stations/chest`) from its own pixel grid in the
fence's palette (`FARM`): a box of the two browns with a lid over a dark seam,
one iron band and a dark iron hasp, with the 1 px outline of an inventory
icon. In the world the chest has no outline: it is the workbench's wood block
(`render_code`, `WOOD`) with an iron strap and hasp stood on it
(`desktop/farm.rs`, `show`), lit as the ground is.

## townsfolk design 9: the parcel, and the coin

`parcel` is drawn by `tools/gen_item_icons.py` (`ECONOMY`): brown paper tied
with a cross of twine and a bow, the 1 px outline of an inventory icon. The
coin beside the hotbar (`assets/items/ui/coin.png`, design 5) is drawn by the
same script: a gold piece with a stamped square ring.

## player-building design B8: the door

`door` is drawn by `tools/gen_item_icons.py`: a door of planks with two iron
strap hinges on its hinge side and a ring pull, in the fence's browns and the
lights' irons (`FARM`), with the 1 px outline of an inventory icon. The leaf
in the world (`assets/textures/settlement/door.png`) has no outline and is
drawn by `tools/art/door_texture.py` from the `plank`, `timber` and `iron`
textures' own colours.

## townsfolk design 31: gravel

`gravel` is drawn by `tools/gen_item_icons.py` (`ROADS`): a heap of crushed
stone in four greys, with the 1 px outline of an inventory icon.

## land-transport design 10: the wheel and the carts

`wheel`, `hand-cart` and `horse-cart` are drawn by `tools/gen_item_icons.py`
(`CARTS`): a spoked wheel with its iron tyre, and the two carts side on, each
from a few shapes in the boats' browns with the 1 px outline of an inventory
icon.

## sea-gathering design 9: what the sea floor gives

Drawn by `tools/art/sea_gather_icons.py`, with the 1 px outline of an
inventory icon (the pieces in the world have none):

| Good | How |
| --- | --- |
| `staghorn-coral`, `finger-coral`, `brain-coral`, `table-coral`, `soft-coral`, `tube-sponge`, `barrel-sponge`, `sea-fan`, `sea-anemone`, `sea-lettuce`, `coral-rubble`, `mussels` | rendered from the game's own model of that piece (`fish::places::library`, dumped to `tools/art/sea_models.json` by the ignored test `dump_sea_models`): its triangles and vertex colours times its kind's first palette colour, the water life's atlas sampled nearest at its UVs, lit from the top left, three-quarter view from above; 64 px reduced to 16 px by area average, its colours snapped to five of its own |
| `kelp` | a frond in the colours of the kelp card the game draws (`assets/textures/water_life/kelp_card.png`), which is a card, not a model |
| `fertilizer`, `steamed-mussels`, `kelp-crisps` | pixel maps in the goods' browns and the reef's palette (no model) |

## survival-mode task 4.10: the kill, the weapons, what is worn

Drawn by `tools/art/survival_icons.py` from M33's Survival tab icons
(`tools/mockup_survival_icons.py`, the functions the owner saw on
`docs/mockups/mission-tree.html#survival`), with the 1 px outline of an
inventory icon (the things in the world have none): `raw-meat`, `hide`,
`bone`, `feather`, `straw`, `stone-spear`, `bronze-spear`, `iron-spear`,
`bow`, `stone-arrow`, `bone-arrow`, `bronze-arrow`, `bronze-hunting-axe`,
`iron-hunting-axe`, `bronze-sword`, `iron-sword`, `straw-hat`, `wool-cloak`,
`bedroll`, `meat-stew`, and the stations `tanning-rack` and `still` (under
`items/stations/`). A tier M33 did not draw is its drawing with the head's
ramp swapped for that tier's.

## wildfire: charcoal

`charcoal`: a split chunk of burnt log in the coal icon's own ramp and
outline, its rings cracked and two embers in them, drawn by
`tools/art/fire_art.py` (no model: it is a snag's yield, `wildfire`
design 8).

## tree-saplings: sapling

`sapling`: a young tree on its clod of earth, in the log and fibre icons'
own bark, leaf and earth colours with the 1 px icon outline, drawn by
`tools/art/sapling_icon.py` (`tree-saplings` design 2).

## hammers: the stone, bronze and iron hammers

`stone-hammer`, `bronze-hammer`, `iron-hammer` and each one's `-broken`
look: a hammer held head up on the diagonal, beside the mallet's icon, in
its style (`planner_icons.py`): the planks' wood ramp for the handle, a
rounded hammerstone lashed with cord in stone's greys, a forged head with a
worn bright face and a cross peen in the bronze ingot's warm ramp and the
iron tools' greys, the 1 px icon outline; broken, a crack through the head
and a split in the handle. Drawn by `tools/art/hammer_icons.py` (`hammers`
design 12).

`cloth.png`, `glass.png`, `iron-fittings.png`: the town's building goods
(`town-growth` design 14.5): a folded bolt of linen, a pane in a lead came,
and a strap hinge with a bracket (no nails), in the linen, glass and iron
ramps of the item set, the 1 px icon outline. Drawn by
`tools/art/town_goods_icons.py`.
