## Context

`Equipment` holds the tool slot (`held: Option<Tool>`); `Slots` holds the ten
hotbar slots and `selected`. `Item::Tool(Tool)` exists as a slot item (chests,
drops), so a tool stack can sit in the hotbar. `held.rs` (about line 1710) draws
`tools.held()`, and every rule reads the tool slot. Right click is read in about
twenty places, each gated on what the hotbar holds, so the hotbar already is a
right hand in all but name.

## Decisions

### 0. Owner, 2026-11-29: the hands as drawn, the box on the right, the buttons

Supersedes the hand assignment in 1 and the "only new behaviour" of 2.

- On a shot with the spear (hotbar) in the left hand and the shovel (tool
  slot) in the right: "I would argue hand holding items is correct, but the
  gear equipment box should be on the right side". The drawing stays: the
  selected hotbar item in the left hand, the tool slot's tool in the right.
  The tool slot box moves to the right end of the hotbar, in the HUD (between
  the hotbar and the coins, which move right by a slot) and in the pack's
  HOTBAR row (the label on the left, the box over the last slot, its list
  opening leftward). The G picker opens leftward from the box, so it stays
  on screen at narrow widths.
- On the buttons: "when dual weild, bot should nknow TO RIGHT CLICK to use
  RIGHT HAND", then "the buttons CHANGE ONLY WHEN DUAL WEILD ACTIVE, if not
  dual weilding, then left click is right hand". The rule
  (`pbd_core::inventory::Hands`, fields `hotbar`, `slot`, `dual`):
  - **Dual wielding** is a tool in the tool slot and a selected hotbar item
    the drawing puts in the left hand beside it: a weapon or a light
    (`held::left_handed`, the one predicate the drawing and the rule read).
    Then the left button works the left hand (the weapon strikes, the light
    is held) and the right button the right hand: the tool slot's tool digs.
  - **Otherwise** one thing is in hand, drawn in the right: the left button
    works it (a hotbar tool, else the tool slot's tool, else bare hands) and
    the right button keeps its use from before dual wield: place a block, sow,
    eat and the rest of the table in 2. A hotbar tool with a tool in the slot
    is not dual: one tool is drawn, the hotbar's, and the left button swings
    it. Blocks, seeds and food are not held in the left hand, so they never
    make the hands dual; recommendation taken (ask only with screenshots).
  - A rod in front fishes with both buttons and digs nothing, as before.
- The same day, on the pack open with STATS, PACK and CRAFT side by side: "the 3
  xs for closing the same panel hasnt been fixed". Panels open together show
  one X, the rightmost, which closes them all (`menu::one_close_x`, over every
  panel's X from `menu::close_x`); a panel open alone keeps its own.
- Not built here: the bot (`showcase.rs`) follows this mapping in its own
  commit.

### 1. The hands: one rule

```rust
pub enum Hand { Left, Right }
pub struct Hands { pub left: Option<Tool>, pub right: Option<Item> }
impl Hands {
    pub fn of(equipment: &Equipment, slots: &Slots) -> Hands;
    pub fn right_tool(&self) -> Option<Tool>;           // an Item::Tool in the right hand
    pub fn tool_for(&self, hand: Hand) -> Option<Tool>; // the tool that hand's button swings
    pub fn shown(&self) -> Option<Tool>;                // right tool, else left: the one in front
}
```

`Hand::Left` is the left button, `Hand::Right` the right. It lives in
`pbd-core`, so single player and `pbd-server` call the same function (one
authoritative rule). A right-hand tool's tier is that tool's tier in
`Equipment` when owned, else Stone. Recommendation taken (ask only with
screenshots): if a slot item later carries its own tier, that wins.

### 2. What right click does today, and how it maps

| Right click today (reader) | Right hand holds | Under dual wield |
| --- | --- | --- |
| place a block (`digging.rs` 1109) | `Item::Block` | unchanged |
| sow, plant a sapling, water (`digging.rs`, `farm.rs`) | seed, sapling, bucket | unchanged |
| eat, drink, straw, bedroll (`survival_play.rs` 1120, `survival/places.rs`, `survival_places.rs`) | goods | unchanged |
| incubator, feed, breed (`husbandry.rs`) | goods | unchanged |
| survey stakes (`roads/planner.rs`), paving (`roads.rs` 1025) | stakes, gravel | unchanged; paving's shovel check reads either hand |
| cart, boat (`vehicles/carts.rs`, `vehicles/launch.rs`) | cart, boat | unchanged |
| kitchen, sea gather, torch (`kitchen.rs`, `sea_gather.rs`, `fire_play.rs`) | goods | unchanged |
| reel in (`fish.rs` 573) | anything, with a line out | unchanged: a line out is wound in by the right button whichever hand cast |
| melee right / block (`combat.rs` 580) | weapon in the item slot | unchanged (see 4) |
| bare-hand action (`survival_play.rs` 1074) | both hands empty | unchanged |
| build mode, furniture, map, pack | screens | unchanged: screens take the button first |
| **nothing** | `Item::Tool` | **new**: the right button swings that tool |

The only new behaviour is the last row.

### 3. Left click

The left button acts with `Hands::tool_for(Hand::Left)`, the tool slot, as
today; a bare left hand digs bare as today.

### 3a. Built (2026-11-29)

- `Hands` adds `holds(tool)` (either hand: the shovel for tilling and paving,
  F actions), `digging(hand, equipment)`, `bare(hand)` and `working(left_down,
  right_down)`: the right hand works the ground while the right button is down
  and it holds a tool, else the left; a held left button keeps the left hand
  (one break at a time).
- A rod picked on the hotbar fishes with both buttons as the rod does today
  (left casts, right reels), and the left hand digs nothing while it is
  picked. Recommendation taken (ask only with screenshots).
- `ToolSlot::hands(hotbar)` is the one way the app asks. Readers moved: the
  drawn tool and stroke (`held.rs`), digging and chopping (`digging.rs`),
  the shovel for farm F actions (`farm.rs`) and road work (`roads.rs`), the
  rod (`fish.rs`), the melee tool (`combat.rs`) and tool wear
  (`survival_play.rs`). The tool-slot UI keeps showing the tool slot.
- The server takes accepted edits and reads no tool today, so there is no
  server reader to move; when it judges tools, it calls `Hands`.
- Input: the mouse buttons are not rebindable on the input page (only
  keyboard slots are), so there is no binding to migrate; the two rows now
  read as the left and right hand. Rebindable mouse hands are a follow-up.
- Not moved yet: the light/weapon "hand busy" checks (`held/light.rs`,
  `held/weapon.rs`), cart/boat free-hand checks, paving's tick, tree-hit dust,
  survival bare-hand actions and the showcase bots; they read the tool slot
  as before.

### 3b. A weapon beside a tool leaves the tool's button free (2026-11-30)

Found by the survival bot (run 4): with a spear selected beside the shovel,
no block could be dug at all. `combat::swing` set `CombatClaim` whenever a
weapon was in hand, and `digging::dig_and_place` drops its aim and its
stroke while the claim stands, so the right hand's tool never aimed or
dug. The claim is now `weapon_claims`: a weapon held alone claims every
click, as before; beside a tool (dual) it claims only while its own left
button is down or its swing runs on, so the tool's aim shows and the right
button digs. Pinned by `a_weapon_beside_a_tool_leaves_the_tools_button_to_dig`.

### 3c. A light beside a tool leaves the tool on the left button (owner, 2026-12-05)

The owner, underground with the torch selected (drawn lit in the left hand)
and the pickaxe in the tool slot (drawn in the right): "why can't I mine
and hold torch at same time? fix it".

**Finding.** `held::left_handed` (a weapon or a light) was the one predicate
for both the drawing and the buttons, so a torch beside a tool made the hands
*dual*: the left button worked the left hand, and a torch has no work, so
left click did nothing; the right button dug with the pickaxe. And the
right button is also the torch's place input, but a held right button that
digs returns before placing (`dig_and_place`), so on diggable ground the
torch could not be placed at all.

**Fix.** The drawing and the buttons get separate predicates:
- `held::left_handed` (a weapon or a light) still says which hotbar item is
  drawn in the left hand beside a tool. Unchanged: the torch is drawn in the
  left, the pickaxe in the right.
- `held::works_left` (a weapon only) says which make the *buttons* dual. A
  light is held, not worked, so a light beside a tool is not dual for the
  buttons: the left button works the tool slot's tool (mines at its tier's
  speed, as with nothing selected), and the right button places the torch,
  as for any hotbar block. With a weapon beside a tool the buttons stay as
  design 0 and 3b. With the torch selected and the tool slot empty, the
  torch is in the right hand and the left button digs bare, as before.
  Recommendation taken (ask only with screenshots); it keeps the owner's
  design 0 rule ("the buttons CHANGE ONLY WHEN DUAL WEILD ACTIVE") with a
  light no longer counted as wielded.
- Tests: `Hands` with a torch and a pickaxe digs on the left button and
  places on the right; the drawing's hand and the button's tool agree for
  a torch, a spear and a block; an app test holds the left button with a
  torch selected and a shovel in the slot and digs, and a right click places
  the torch.

### 4. Lights and weapons

A light or weapon in the item slot is held in the right hand today only when
the tool slot is empty (`held/light.rs` 1044 and `held/weapon.rs` 344 read
`tools.held().is_some()` as "the hand is busy"). That stays, read through
`Hands::left`. A right-hand tool from the hotbar puts the light or weapon away
(the hotbar pick is the newer choice), and the stroke reads the hotbar tool.

### 5. Drawing

`held.rs` draws the right hand's tool in today's pose and the left hand's tool
with the same rig mirrored across the view (a mirrored transform with the
winding corrected), from the same baked glTF: no mesh built in code, lit with
`LitByField` and `LitLikeTerrain`. The stroke beat is per hand: the left button
animates the left, the right button the right. A mockup of the two-hand view
beside today's single hand comes before the drawing ships (animation skill), to
the owner with screenshots. Until then the bug fix ships alone: the drawn tool
is `Hands::shown()`.

### 6. Readers routed through `Hands`

Rule readers: `held.rs` 1710 (stroke, tier), `combat.rs` 584, `farm.rs` 885 and
1106, `fish.rs` 485 and 2979, `roads.rs` 1021, `roads/paving.rs` 554,
`vehicles/draw.rs` 677, `vehicles/launch.rs` 154, `survival_play.rs` 957, 1007,
1074, 1209 and 1321, `survival_panels.rs` 527, `held/light.rs` 1044,
`held/weapon.rs` 344, every caller of `Equipment::digging`, and `pbd-server`'s
actions. UI readers (`equipment.rs`, `slots.rs` 189) keep showing the tool
slot. Showcase bots read `Hands` so their "tool in hand" checks stay true.

### 7. Input and settings

- `controls.rs`: the left and right button rows read "left hand" and "right
  hand" uses; new locale keys, no literals.
- Rebind page: two actions, `hand_left` (default left button) and `hand_right`
  (default right button), replacing dig and place; old bindings migrate to them
  when the settings file is read.
- The G picker is unchanged: it fills the left hand.

### 8. Saves

None. Both hands are made from what is already saved.

## Risks

- Right click with a hotbar tool did nothing; now it digs. A player may break a
  block by habit. It takes the same hold-to-break time as the left button.
- Both buttons held: one break in progress at a time, owned by the first
  button down.
- A rod in both hands: one line; a second cast is refused while a line is out.
- Bots and showcases assume one tool; their checks move to `Hands`.
- The mirrored rig must not show back faces or a reversed texture; checked
  close up in the mockup.

## Later

Weapons in both hands, a shield in the left, and two-handed tools that take
both hands are a follow-up with their own mockup.
