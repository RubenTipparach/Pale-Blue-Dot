## Context

`Equipment` holds the tool slot (`held: Option<Tool>`); `Slots` holds the ten
hotbar slots and `selected`. `Item::Tool(Tool)` exists as a slot item (chests,
drops), so a tool stack can sit in the hotbar. `held.rs` (about line 1710) draws
`tools.held()`, and every rule reads the tool slot. Right click is read in about
twenty places, each gated on what the hotbar holds, so the hotbar already is a
right hand in all but name.

## Decisions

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
