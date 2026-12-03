# Design

## Context

- **No survival today.** There is no health, no death, no hunger and no
  breath. `cooking` (decision 1, the owner's Q1 answer, asked with
  screenshots) made meals give buffs, with no hunger bar. `swimming` gives
  unlimited breath. `animal-husbandry` keeps predators wild-only, and they
  never attack the player.
- **The design doc says so too.** `docs/GAME_DESIGN.md` section 1 lists
  "survival through constant meter maintenance" as a non-goal. Section 8 says
  "survival creates planning, not chores", and that hazards "telegraph
  cause, trend, threshold, and mitigation".
- **Multiplayer (3b) comes first.** The server owns damage, and every
  survival rule is written for it from the start.
- **Positions and speeds** live in the floating origin. The walker's speed is
  a local `f32`, and "up" and gravity come from the body (`gravity-model`).

## Goals / Non-Goals

**Goals:**
- Survival as an opt-in mode per world, leaving Explorer exactly as it is.
- Pressures that read before they hurt: every damage source shows its cause
  and its trend before the first loss.
- Nothing a player made is lost to death: the pack waits where they fell.
- One set of rules, run by the server in multiplayer and by the in-process
  server alone.

**Non-Goals:**
- PvP, armour, disease, sleep, food spoiling.
- Difficulty levels. There is one tuning file, `assets/config/survival.ron`.
- Damage to craft from crashes.
- Forest fires and torches going out: `wildfire`.

(Ranged weapons and cold and heat were non-goals until the owner's
2026-11-26 message asked for both: design 13 to 16.)

## Decisions

### 1. Mode per world, Explorer by default for old saves

The world's identity record gains `mode: Explorer | Survival`. A save without
it is Explorer, so no world changes under a player (CLAUDE.md, "Saved games
survive every change"). The new-world screen offers both, and so does the
world list.

Recommendation taken (ask only with screenshots): the mode is fixed once
chosen. A switch would let a player step out of Survival at its hardest
moment, and switching back would leave a world with no history of being
survived. If the owner wants a switch, it is one stored field and a menu
entry.

### 2. Health

- One bar, 100 points, kept in the player record. Old saves get 100.
- It refills 1 point every 4 s while hunger is above a quarter, and at half
  that rate below a quarter.
- The numbers are in `survival.ron` with units, validated at load.

### 3. Falls

- Damage comes from the downward speed at impact, along the body's up, in the
  body-local frame: `max(0, v - v_safe) * k`.
- `v_safe = sqrt(2 * g * h_safe)`, with `h_safe` = 3.5 m (three layers and a
  half) and `g` the body's own surface gravity. A step off a two-layer ledge
  never hurts, and on a body with half the gravity the same height hurts
  less, as it should.
- `k` is tuned so a twenty-layer fall onto rock takes about 80 points on the
  home planet. With the home planet's 25 m/s^2 (`gravity::SURFACE_GRAVITY_MPS2_PER_G`
  at 1 g): `v_safe` = 13.2 m/s, a twenty-layer fall lands at 31.6 m/s, so
  `k` = 4.35 points per m/s over; ten layers (22.4 m/s) takes 40, and a
  standing jump (12 m/s, `walking.rs` `jump_speed`) never hurts.
- Landing in a water cell at least 2 layers deep cancels the damage. So does
  a hay or leaf block, if one exists later.

### 4. Hunger

- A bar of 100 food points (fp). Standing about, it empties in 75 minutes
  of play from full (0.0222 fp/s); with the stamina it pays for in normal
  play (design 12) it empties in about 45 minutes, a little under a world
  day (48 minutes). It counts play time only, so a closed game never
  starves anyone (the owner's world time rule).
- Every dish gains a `fills` value, scaled by its stars like its buff. Raw
  food fills a little.
- Empty: health stops refilling, then drains 1 point every 10 s. That gives
  over 16 minutes from empty to death, telegraphed by the bar the whole way.
- The buffs stay exactly as `cooking` made them, in both modes.

### 5. Breath and suit air

- **Breath:** 30 s while the head's cell is water, refilled in 3 s once out.
  Then health drains 5 points a second.
- **Suit air:** 60 s on foot where the body's atmosphere is below a
  breathable density (vacuum, airless bodies, very high altitude). It
  refills inside a sealed craft cabin or a breathable atmosphere. A larger
  suit tank is a crafted item, and waits for the rocketry tiers.
- The bar shows only while it is not full, so a walk on dry land shows
  nothing extra.

### 6. Predators

- The wild-only predators gain, in Survival only, a hunt state:
  - **notice**, by range, scaled up at night;
  - **stalk**;
  - **warn**: a growl and a crouch, held for at least 1.5 s before the first
    attack;
  - **attack**: a lunge, with damage from the species' table;
  - **flee**: below a third of its health, or when the player is out of reach
    for a while.
- They have health. The held tool is the weapon: the axe hits hardest, the
  pickaxe less, bare hands least. That uses the swing's own hit moment
  (`held-swing`).
- A killed predator drops its species' drops.
- In Explorer nothing changes: they never attack the player.
- In multiplayer the server runs them (`multiplayer` design 8), and each
  attack is a server change.

### 7. Townsfolk

- In Survival, a struck townsperson fights or flees by role. A guard with a
  spear fights, and the nearby guards come.
- The fight ends when the player leaves the town's walls or is downed.
  A downed player wakes at their bed, not in a cell (no jail in this phase).
- The town's standing with the player drops, through `townsfolk`'s
  reputation, which is built in phase 3.
- In Explorer, a swing at a townsperson does nothing.

### 8. Death and the dropped pack

- At zero health the whole pack, the hotbar included, drops as one bag
  record at the death place, body-relative `f64` like any drop.
- The bag is shown with an icon and a map marker, and never despawns.
- Walking into it returns everything that fits. What does not fit stays in
  the bag.
- The player wakes at the last bed they slept in (a bed is a placed block that
  sets a spawn; `player-building` makes beds) or at the world's spawn, with
  full health, half hunger and full breath.

### 9. The HUD

The owner, 2026-11-26 (survey G7, picking "a vertical stack at the left
edge"): "Don't need to show food or water till it's 50% or lower. You can
check in pack these stats at any time..if stats are full hide them." And on
heat stroke (G8): "Just show stroke warning above hot bar. See G 7 for
data."

- Survival only:
  - health, stamina, hunger and water as short bars **stacked one above the
    other at the left edge of the screen**, each with its icon (2026-11-26
    adds stamina and water; G7 moves them from beside the hotbar);
  - **a bar that is full is hidden.** Health and stamina show once they are
    below full; **hunger and water show only at 50% or lower** (G7). A
    player who is fed, watered, rested and unhurt sees only the hotbar and
    the compass, as in Explorer;
  - body temperature as a small thermometer under the bars, with its trend
    and its cause (design 13), shown only while the body is outside fine
    (36.0 to 38.0 C): the same rule as a full bar (recommendation taken, ask
    only with screenshots);
  - breath or suit air as a row of bubbles, only while not full;
  - **every stat, full or not, in the pack** (G7): the pack screen gains a
    small stats panel beside its slots, with health, stamina, hunger and
    water as bars with their numbers, the body's temperature with its trend
    and cause, and the two worn slots (hat, cloak; design 13). It is the one
    place to check a stat that the HUD is hiding;
  - **one warning above the hotbar for heat stroke** (G8): an icon and the
    locale's "Heat stroke", shown from heat exhaustion (39.5 C, design 14)
    until the body is back under 39.5 C, and over the pass-out fade. It is
    the only word the survival HUD shows while alive. The bars and the
    thermometer stay on the left stack;
  - "Winded" and the pass-out fade as states of those bars and the screen,
    not as lines of text: the empty stamina bar flashes;
  - a red edge on the screen for a moment when hit;
  - a plain line on death, "You died", with one button, "Wake up".
- In the stone-and-carved-wood UI (M29), a mockup first, lit at night. No
  explaining text on screen (CLAUDE.md, "Game text is plain"). Every word
  from the locale file (`hud.heat_stroke`, `pack.stats`, `hud.you_died`,
  `hud.wake_up`).
- Mocked up in `docs/mockups/survival.html#hud` (version 2): every state
  by day and lit at night, Explorer beside Survival, including all full
  (nothing shown), hunger at 40%, the stroke warning, and the pack open
  with its stats panel.

### 10. Rules in the core, run by the server

- `pbd_core::survival` holds the bars, the damage table and the fall rule, as
  pure functions of state, time step and events, with tests.
- The in-process server (`multiplayer` design 5) ticks them.
- A client predicts its own fall and breath for display, and the server's
  numbers win.
- No player can damage another (PvP stays off).

### 11. Tool wear

The owner, 2026-11-22: "for planning survival: can you add tool degredation?".

- **Survival only.** In Explorer a tool never wears, as today. Every
  recommendation below is taken (ask only with screenshots); the look goes
  to the owner on the HUD mockup (task 1.1).
- **Wear is counted in uses.** Each owned tool carries the uses it has left.
  A use is one finished action: a block broken, a tree felled, a field cell
  tilled, a fish landed, a hit on a creature or a townsperson. A swing at
  nothing, a cast that catches nothing, and a dig given up half way cost
  nothing, so practice and missed swings are free.
- **Harder work costs more.** Breaking a block whose tier is above the
  tool's own (allowed by `tool-crafting` decision 6) costs 2 uses; anything
  else costs 1.
- **The tier sets how long a tool lasts**, in `assets/config/survival.ron`
  (`tool_uses`, by tier): stone 60, bronze 160, iron 320, steel 640. The rod
  has one number per tier as well. These are starting values for the owner
  to play with, not a balance claim.
- **A worn-out tool breaks but is not lost.** At zero uses it leaves the
  tool slot and the hand at once and goes into the pack as a broken item
  (the owner, 2026-11-30: "Broken pickaxe cannot be equipped it must be
  removed from equipment an placed as inventory with broken pickaxe icon";
  and "apply these rules to other tools as well, including hammers and
  mallets"). This replaces the first plan, a broken tool kept in its slot
  that worked as bare hands. With no room in the pack, the broken item is
  dropped at the feet as a world drop, written with the slots in the same
  pass, and picked up like any other drop once there is room (run 11).
  - Every wearer has one: the rod, shovel, pickaxe and axe at each tier,
    each melee weapon, the bow, the straw, the mallet and each hammer. A
    broken one is a good, `broken-<tier>-<tool>` or `broken-<code>`, saved
    by its code like any good, named "Broken <name>", with the tool's own
    icon cracked (`tools/art/broken_icons.py`, one script for the roster).
  - A broken tool is not a tool: it cannot be put in the tool slot,
    selected into the hand or used. If the pack is full it drops at the
    feet. The line "Pickaxe broke" shows once, with the crack.
  - The wear count of what broke reads full again once it has left, so a
    second one of the same kind carried is not broken with it.
  - A save that holds a broken tool in its slot (written before this) is
    moved on open: the tool leaves the slot for the pack as its broken item.
  Nothing the player made disappears, in keeping with "Saved games survive".
- **Repair.**
  - At the workbench: half the tool's head materials, rounded up (`tool-crafting`'s recipe for that tool and tier), restore all its uses.
  - In a town: the smith or the trader repairs it for coins, priced from the tool's value (`townsfolk` design 5) times the share worn.
  - A broken tool is repaired the same way: the workbench takes the broken
    item with the materials and gives the working tool back, into the tool
    slot if it is empty, else into the pack.
  - Repairing never raises a tier.
- **What the player sees, Survival only:**
  - a thin bar along the bottom of the tool's slot icon (UI, so the icon's
    1 px outline rule applies), shown once the tool is below full;
  - the bar turns red below a tenth;
  - a short crack sound when it breaks.
  The held model in the world does not change.
- **Saving.** The owned-tool record gains `uses` (additive; a save without
  it reads as full). A use is written in the same durable line as the
  action that spent it (the dig's drop, the catch, the hit), so wear never
  costs an extra write and is never lost on a crash.
- **Multiplayer.** The server counts uses like any damage (decision 10). A
  client shows its own prediction, and the server's number wins.
- **Not in this decision:** tool enchantments or upgrades, wear on armour
  (no armour yet), wear on vehicles and boats (craft damage stays a
  follow-up), and tools wearing in Explorer.

### 12. Stamina, and what it costs in food (owner, 2026-11-26)

The owner: "Stamina regen relies on food levels. It'll consume stored energy
when it regens. Half stamina consumes less food. Pushing or exerting yourself
further, the stamina bar will decrease slowly but also consume food at the
same time and consume more food to regen back up", "Swimming will consume
stamina", "Jumping/climbing will consume stamina (slightly)".

Every number below is a recommendation taken (ask only with screenshots),
except where the owner's words set the shape. The curve goes to the owner on
the mockup's Stamina tab, whose sliders run this exact model
(`docs/mockups/survival.html#stamina`).

The owner looked at the curve on 2026-11-26 (survey G6) and picked no
option: "Some sort of js animation would be nice to see this in action. Add
an expand button to lazy load". So the numbers stay as drawn (still a
recommendation taken, not the owner's own numbers), and the Stamina tab
gains the model in action: behind an **Expand** button, made only when it
is pressed, a side view of a player sprinting across a field, swimming a
lake, jumping up rocks, climbing a ledge and resting by a campfire, with the
stamina bar (its strain hatched) and the food bar moving live by this
model and the page's sliders. It stands still until **Play** is pressed.

- **The bar.** Stamina, 0 to 100 points (pts), its own bar beside health.
- **What spends it.**

  | Action | Stamina | Food while doing it | Strain (design below) |
  | --- | --- | --- | --- |
  | Sprint (14 m/s on foot) | 1.0 pts/s | 0.03 fp/s | yes |
  | Swim (4 m/s, `swim-pace-and-current`) | 0.8 pts/s | 0.025 fp/s | yes |
  | Swim with sprint held (7 m/s) | 1.6 pts/s | 0.05 fp/s | yes |
  | Tread water (in deep water, not moving) | 0.25 pts/s | none | yes |
  | Jump | 2 pts each | none | no |
  | Climb (a layer stepped up, a ledge climbed out of water, a ladder) | 1.5 pts per metre risen | none | no |
  | Throw a spear, hold a bow fully drawn | 4 pts a throw, 0.5 pts/s drawn | none | no |
  | Walk, stand, dig, chop, swing, fish, craft | none | none | - |

  "Slowly" is the owner's word: a full bar sprints for 100 s (1.4 km), and
  swims 125 s (500 m). Tool work spends none, so the loop the owner built
  first (digging, chopping, farming, fishing) never waits on the bar.
- **The refill draws on food.** After 1.0 s with nothing spending it, the
  bar refills at 12 pts/s, and each point refilled costs food at the bar's
  height when it is refilled:
  - 0.02 fp a point while the bar is at or below half ("half stamina
    consumes less food");
  - rising in a straight line from 0.02 at half to 0.05 at full.

  So refilling the bottom half costs 1.0 fp and the top half 1.75 fp: a
  player who lets the bar sit low pays less, and one who keeps it brim full
  pays most.
- **Pushing on costs more to refill** ("consume more food to regen back
  up"). Points spent by an action marked strain above are counted as strain;
  while there is strain, every point refilled costs 1.5 times as much, and
  each point refilled pays off a point of strain. Jumps and climbs are the
  owner's "slightly": they spend points but leave no strain.
- **Food sets the refill.** At or above 50 fp the refill runs at its full
  12 pts/s; below that it slows in a straight line to 40% at 0 fp. Starving
  (0 fp), the bar refills only to half, from the body's last reserve, and
  costs no food (there is none to take).
- **Empty is winded.** At 0 the player is winded until a quarter of the bar
  is back: no sprint, swimming at half speed, jumps at 60% height, no
  climbing out of water. A winded swimmer floats with the head out and does
  not sink, so running out of stamina in the water is slow and recoverable,
  never a drowning on its own (breath is design 5).
- **Cold** halves the refill rate (design 14).

**Worked examples** (from full stamina, food at 80 fp; worked out by
`tools/survival/stamina_model.py`, a 10 ms step of exactly this model, which
the mockup's Stamina tab runs in the page too):

| Case | Stamina after | Food spent | Of which the effort |
| --- | --- | --- | --- |
| A minute of sprinting (840 m), then 10 s to refill | 40, then 100 after 5 s | 6.28 fp | 4.72 fp (1.80 burned while sprinting, 2.92 refilling 60 points of strain) |
| The same 70 s walking (560 m) | 100 | 1.56 fp | 0 |
| A 200 m swim (50 s at 4 m/s), then 6 s to refill | 60, then 100 | 4.77 fp | 3.53 fp (1.25 while swimming, 2.28 refilling) |
| A world day of normal play (48 min): 18 sprints of 20 s, two 60 s swims, 40 jumps, 30 layers climbed, the rest walking and working | - | 112.9 fp | 48.9 fp |
| A world day standing about | - | 64.0 fp | 0 |

A sprint covers ground about four times dearer in food than a walk. A
normal day eats a little over one full bar (design 4's "about 45 minutes"),
which is three or four meals (design 4's `fills`, below).

**Meals fill** (`fills`, fp, at one star; two stars x1.15, three x1.3):
grilled fish 25, chili fish 30, roast meat 35, meat stew 45 (new, design 17),
flatbread 20, roast turnip 20, kale skewer 25, fried egg 15, steamed mussels
20, kelp crisps 10. Raw: raw meat 8, fruit 6, egg 4. Raw fish is not eaten.

### 13. Body temperature: where it comes from (owner, 2026-11-26)

The owner: "Temperature will cause stress, like too hot or too cold. When in
hot weather the body will need to consume more water to avoid heat strokes."

Nothing new is invented for the weather: the atmosphere already models it
for every place on the planet, on the CPU, in the core, saved with the
world, and the server already runs it.

- **The air.** `pbd_core::atmosphere::Atmosphere::sample(direction)` at the
  player gives `air_c` (the air's temperature at the ground's own height,
  deg C), which already carries the biome, the latitude, the season
  (`orbit-and-seasons`), the hour and the altitude; and `humidity` (0..1),
  `wind` (m/s), `sunlight` (W/m^2), `rain_rate` (mm/s) and `snow`.
  Airless bodies have no atmosphere: the suit keeps the body at 37 C there,
  and only its air counts (design 5).
- **The "feels like" temperature** (`feel`, deg C), summed from:

  | Term | Rule |
  | --- | --- |
  | Air | `air_c` |
  | Sun | + 6 C at 1000 W/m^2 of `sunlight`, in proportion, when the sun is not shaded |
  | Shade | the sun term is 0 under a solid cell within 8 layers above, or in a tree's or a building's shadow: a short CPU march toward the sun through the column tier, never a GPU read |
  | Humid heat | above 26 C, + (humidity - 0.5) x 8 C |
  | Wind chill | below 20 C, - 0.5 C per m/s of wind above 2 m/s |
  | Rain or snow on the player | - 2 C, and the player is wet |
  | Wet | for 120 s after leaving water or rain: - 5 C, drying twice as fast within a fire's reach |
  | In water | the water's own temperature, `air_c` clamped to 2..28 C, - 4 C |
  | A fire | campfire + 18 C at the fire, falling in a straight line to 0 at 5 m; brazier + 14 C to 4 m; a held lit torch + 3 C |
  | Shelter | under a roof with walls (no sky above, the cell light field's sky term below a tenth), `feel` moves 40% of the way to 18 C |
  | Worn | a wool cloak + 10 C while `feel` is below 18 C (and - 2 C above 26 C); a straw hat halves the sun term |

- **The body.** `body_c` starts at 37.0 and moves toward a target with a time
  constant of 240 s (about 4 minutes to most of the way):
  - **comfortable** where `feel` is 10 to 26 C: the target is 37.0;
  - **hot**: target = 37 + (`feel` - 26) x 0.12, or x 0.20 while water is
    below 15, plus 0.8 while sprinting or swimming hard. Water is what keeps
    the heat down (the owner's "consume more water to avoid heat strokes");
  - **cold**: target = 37 - (10 - `feel`) x 0.10.
- **Worked examples** (all recommendation taken):
  - desert noon, 38 C air, 900 W/m^2 sun, dry air: `feel` 43.4 C. Watered,
    the body settles at 39.1 C: hot, drinking fast, never a stroke. Out of
    water, it heads for 40.5 C and reaches heat stroke's 40.0 C in about
    7.8 minutes. In the shade of a rock the same air settles at 38.4 C.
  - tundra night, - 18 C air, 6 m/s wind: `feel` - 20 C, the body heads
    for 34.0 C (hypothermia); with a wool cloak, 35.0 C (cold, not hurting);
    with the cloak and 2 m from a campfire, 36.1 C.
- **Shown** as a thermometer under the left stack's bars (Survival only;
  design 9: only while outside fine, and always in the pack), with the
  trend arrow the design doc's "telegraph cause, trend, threshold" asks for:
  the cause shows as a small icon (sun, wind, wet, fire, snow) beside it.
- **Worn slots.** Two, head and body, beside the pack's grid, in Survival
  only: a straw hat (by hand: 3 wheat; or 6 fibre) and a wool cloak (at the
  workbench: 4 wool, 1 rope). They are not armour and never wear out. They
  show on the player's model in multiplayer, textured like every model.

### 14. Too hot, too cold, and heat stroke (owner, 2026-11-26)

The owner: "Heat strokes will cause damage to health and cause players to
pass out."

Approved as drawn on 2026-11-26 (survey G8: the warm edge from 38 C, then
passing out for 30 s), with: "Just show stroke warning above hot bar. See G
7 for data". The warning is design 9's: an icon and "Heat stroke" above the
hotbar from heat exhaustion (39.5 C) on; the numbers stay on the left
stack.

| `body_c` | State | What it does |
| --- | --- | --- |
| 36.0 to 38.0 | fine | nothing |
| 38.0 to 39.5 | hot | water used faster (design 15) |
| 39.5 to 40.0 | heat exhaustion | as hot, and health - 0.2 a second; the screen's edge warms |
| 40.0 or more | heat stroke | 10 health at once, then the player passes out |
| 35.5 to 36.0 | cool | nothing |
| 34.5 to 35.5 | cold | stamina refills at half rate; food burns 1.5 times as fast (shivering) |
| below 34.5 | hypothermia | as cold, and health - 0.2 a second |

**Passing out** (heat stroke only; recommendation taken: cold hurts but does
not knock the player down, so a frozen night is a slow warning, not a
sudden loss):
- the view fades to dark over 1.5 s and the player drops where they stand;
  controls are off, and the world goes on (predators can find a body);
- out for 30 s of world time. Lying still, the body cools: its target is
  held at 39.0 C at most while out;
- it ends after the 30 s, or at once when the player is hit (the hit's
  damage still lands), or when another player revives them (hold use on
  them for 2 s with water in hand: + 20 water);
- they wake dazed for 60 s: no sprint, walking at 75%;
- a stroke in deep water floats the player face up, head out; the water
  cools them, so it does not drown them;
- if the health lost reaches 0, it is a death as any other (design 8).

### 15. Water and drinking (owner, 2026-11-26)

The owner: "When in hot weather the body will need to consume more water",
"You could craft straws to get juice out of cactus."

- **The bar.** Water, 0 to 100. At comfort it empties in 50 minutes of play
  (0.0333 a second); sprinting and swimming hard add 0.02 a second.
- **Heat raises it**: x (1 + (`feel` - 26) / 10) above 26 C, so x 2.7 at a
  desert noon (full to empty in 18 minutes); x 0.8 below 10 C.
- **Empty**: health - 1 every 12 s (halved from 6 s so the stroke comes
  first: "As built"), and the body heats at the dry rate
  (design 13). The bar is shown the whole way down.
- **Drinking.**

  | Source | Water | How |
  | --- | --- | --- |
  | Fresh water (`planet_gen::fresh_water_at`: rivers, lakes, swamp pools) | + 10 a sip, 1 s | crouch at it with an empty hand and hold use |
  | A water bucket (`water-bucket`, exists) | + 15 a sip, 4 sips | in hand, hold use; it becomes a `bucket` |
  | Milk | + 15 | eat it |
  | Fruit | + 4 | eat it |
  | Meat stew | + 20 | eat it |
  | A cactus, with a straw in hand | + 8 a sip, 1.5 s | aim at a standing cactus within reach, hold use |
  | Sea water | 0 | "Salt water", and nothing taken |
  | A still (`still`, decision 18) | + 10 a sip, up to 6 | beside a lit campfire, filled at the sea or by rain; drink from it as from fresh water |

- **Salt water is undrinkable** (owner, 2026-11-27: "Keep in mind salt
  water is undrinkable"). Every drink in the table above is fresh: the sea,
  and a bucket filled at the sea, give nothing, and no mission counts them.
  Drinking from a bucket of sea water reads "Salt water" as the sea does.
- **Trying to drink is one way to tell** (owner, 2026-11-27: "So that should
  be one way to test water salinity"). A sip from salt water costs nothing:
  no time beyond the second the sip takes, no water, no health, and the note
  "Salt water" above the hotbar. The owner's "one way" leaves room for
  others, proposed here (recommendation taken, ask only with screenshots):
  - **the look**: the sea's own colour and its surf, against a river's or a
    lake's clearer, greener water, as the water shader already draws them
    (no new rule, only kept distinct);
  - **a salt crust**: a pale rime on the shore's stones and sand just above
    the sea's waterline, drawn on the cells `planet_gen` already marks as
    sea shore, never on a lake's;
  - **the map**: sea and lakes drawn apart on the map (the map already names
    the sea places), with fresh water in its own colour;
  - **estuaries**: a river's last cells where it meets the sea are brackish
    and count as salt until a little way upstream (the cells within 6 of
    the sea along the river's own flow), so the sip test and the look agree
    at a river mouth.
- **Drinkable water on a coast or an island** (recommendation taken, ask only
  with screenshots). A Survival world can start where fresh water is far:
  - a new Survival world's spawn search prefers dry land within 150 m of
    fresh water (a river, a lake or a swamp pool), and falls back to today's
    rule when none is in reach; this is the spawn point only, not terrain, so
    no generator version moves and no saved world changes;
  - rain is fresh: standing in rain with an empty hand held up gives + 2 a
    second, an empty bucket left out fills in a minute of rain, and a still
    collects it too;
  - the still at the fire (decision 18) makes fresh water from the sea for
    an island with no river;
  - a cactus with a straw, fruit, milk and stew still count (the table).

- **The straw.** `straw`, by hand in the pack's Craft row: 2 fibre, 1 s.
  It is a tool with 30 sips of wear (design 11). A desert cactus
  (`tree_kit::grows_cactus`: desert sand and rock, 8 cells in 256) holds 3
  sips; each one taken is written to a `cactus` record keyed like a tree's
  (`FruitPicked`'s shape: the day and the sips taken), and the cactus gains
  a sip back each world day. A dry cactus says "Dry". Cacti stay scenery: a
  straw never fells or harms one, and its look does not change.
- **Explorer** has no water bar; drinking does nothing there.

### 16. Weapons (owner, 2026-11-26)

The owner: "Making spears, arrows, hunting axe, swords will all be a thing."

The looks drawn on `survival.html#weapons` (the stone spear, the bow and
arrows, the bronze hunting axe and the bronze sword) were approved as drawn
on 2026-11-26 (survey G10), for the animation step: the held models and
their swings go through the `animation` skill (M36) next, mockup first.

On the existing mechanism: recipes in `recipes.ron` at the pack's Craft row
(`hand`), the workbench and, through their ingots, the forge; each tier
behind the starter tree's unlocks (design 18). Every weapon is a tool with
uses (design 11, by tier) and a held model by the `animation` skill and
`held-swing`; every weapon's hit lands on the swing's own hit moment.

| Weapon | Recipe (station: inputs) | Damage | Reach or range | Time | Uses |
| --- | --- | --- | --- | --- | --- |
| Stone spear | hand: 1 log, 2 stone, 2 fibre | 14 thrust, 22 thrown | 2.6 m; thrown 18 m/s | 0.7 s | 60 |
| Bronze spear | workbench: 1 bronze ingot, 2 planks | 20, 30 | as stone | 0.7 s | 160 |
| Iron spear | workbench: 1 iron ingot, 2 planks | 26, 38 | as stone | 0.7 s | 320 |
| Bow | workbench: 2 planks, 2 rope | arrows' | 45 m/s at full draw (0.8 s) | 0.8 s draw | 120 |
| Stone arrows x4 | hand: 1 planks, 1 stone, 1 fibre | 18 at full draw | the body's own gravity | - | used up |
| Bone arrows x4 | workbench: 1 planks, 1 bone, 2 feather | 22 | - | - | used up |
| Bronze arrows x8 | workbench: 1 bronze ingot, 1 planks, 2 feather | 26 | - | - | used up |
| Bronze hunting axe | workbench: 2 bronze ingot, 1 planks, 1 leather | 24 | 2.0 m | 0.6 s | 160 |
| Iron hunting axe | workbench: 2 iron ingot, 1 planks, 1 leather | 30 | 2.0 m | 0.6 s | 320 |
| Bronze sword | workbench: 3 bronze ingot, 1 planks, 1 leather | 28 | 2.2 m | 0.5 s | 160 |
| Iron sword | workbench: 3 iron ingot, 1 planks, 1 leather | 36 | 2.2 m | 0.5 s | 320 |

- **The tools a player already has** hit too (design 6): bare hands 3, stone
  axe 10, bronze 14, iron 18; a pickaxe 0.7 of its tier's axe; a shovel 0.5.
- **What each is for.** The spear is the first weapon, made by hand, held
  or thrown (a thrown spear lands as a drop to pick up). The bow reaches
  game that runs. The hunting axe dresses a kill for its full drops (design
  17) and chops at its tier's axe speed with half the logs. The sword is
  only a weapon, the quickest and hardest-hitting, for predators and, in
  Survival, townsfolk who fight (design 7).
- **Arrows fly in the floating origin.** An arrow is a local `f32`
  projectile under the body's own gravity, moved by the origin's rebase
  like any simulated thing (`tests/origin_guard.rs`), hit-tested on the CPU
  against creature bodies and the column tier. The server flies it in
  multiplayer and the client draws its own prediction. An arrow that lands
  is kept 70% of the time (by a hash of its flight, so a replay agrees) and becomes a
  drop record where it stopped, kept until picked up; the rest break.
- **Explorer** has none of these recipes (recommendation taken: Explorer's
  animals never threaten, and nothing in it is hunted). A world's mode is
  fixed (decision 1), so no Explorer world ever holds a weapon.

### 17. Hunting (owner, 2026-11-26)

The owner: "Hunger is a thing, hunting is a thing too."

- **What is hunted**, Survival only. The home roster (`husbandry.ron`
  `land."home"`) today is the meadow hen, the woolback, the plodder and the
  horse. Wild members of the first three are game. Appended to the roster
  (append-only), with M7's species (`animal-husbandry` decision 1): the
  hare (wild only, skittish), the ridge goat and the rootling (tameable),
  and the predators of decision 6, the red fox and, in the desert, the dust
  hound.

  | Species | Health | Behaviour when hunted | Drops (per kill) |
  | --- | --- | --- | --- |
  | Meadow hen | 10 | runs at 3 m/s from 9 m | raw meat 1, feather 3 |
  | Hare | 12 | bolts at 9 m/s from 14 m, zigzags | raw meat 1, hide 1, bone 1 |
  | Woolback | 40 | the herd runs together | raw meat 3, hide 1, wool 2, bone 2 |
  | Ridge goat | 45 | runs uphill | raw meat 3, hide 1, bone 2 |
  | Rootling | 55 | a boar charges once if cornered (8 damage), then runs | raw meat 4, hide 1, bone 2 |
  | Plodder | 70 | lumbers off at 3.2 m/s | raw meat 5, hide 2, bone 3 |
  | Red fox | 30 | a predator (decision 6) | hide 1, bone 1 |
  | Dust hound | 50 | a predator | hide 1, bone 2 |

- **Never hunted:** protected species (`fauna.ron` and M25's list: otters,
  seals, beavers, reef turtles, wild dabblers) and every animal a player
  keeps or bought (tamed, penned, the horse). A strike at one does nothing,
  as in Explorer, and says "Protected" or nothing at all for a kept animal.
  Butchering a kept animal is not in this change (recommendation taken).
- **Dressing.** A kill drops its meat and bones as world drops at once. Its
  hide comes whole only when the carcass is dressed: use a hunting axe on it
  for the hide and one more meat; any other blade takes the hide one time in
  two (by a hash of the kill). The carcass lies 120 s, then its remaining
  drops lie as drops.
- **Herds come back.** A wild herd is seeded by its herd square
  (`husbandry.ron` `herds`). A kill writes a `hunted` record (the square's
  id, the member, the world day); the member is back after 3 world days of
  play. So the land is never hunted bare, and the record keeps a reload from
  bringing a killed animal straight back.
- **Where the kill goes.** Raw meat cooks into `roast-meat` at the campfire
  (in `cooking.ron`, waiting for `raw-meat` in `awaited` since `cooking`),
  and into a new `meat-stew` (raw meat 1, turnip 1, a water bucket; fills 45,
  water + 20). Hide becomes `leather` at a new tanning rack (workbench: 4
  planks, 2 rope; one hide, 60 s of world time), which the hunting axe, the
  sword and the bedroll want. Bone makes bone arrows and, by hand, 2
  `fertilizer` (an existing good) from 1 bone. Feathers fletch arrows.
- **The server decides** every hit, kill and drop (decision 10).

### 18. Survival's missions: the starter trunk, then paths after the fire (owner, 2026-11-26 and 2026-11-27)

The owner, 2026-11-26: "we're gonna work on survival mode which will add
new branch to starter missions to handle survival." Then, 2026-11-27:

> "Survival: consist of the starter tree today then (in the game) then
> branch off to all survival stuff like eating and drinking, hunting etc."

> "Important note: after making a fire present players with the tree and
> show them options on what branch to take. Then when they click on that
> topic show them the tree branch, then the tree continues along their
> chosen path"

**This supersedes the owner's G11 answer of 2026-11-26** ("Off Open the
pack", "Go right into survival after pack is opened (if survival mode is
active)"), which hung a Survival branch off "Open the pack" and made "Drink
water" the goal right after it. Nothing survival hangs off the pack now:
the first survival missions open with "Make a fire", and the player picks
which to follow.

#### The shape

- **One tree.** A Survival world's tree is the starter tree (`starter-missions`,
  "Missions are a tree that unlocks the tech") exactly as `missions.ron`
  has it today, up to and including "Make a fire": `gather`, `pack`, `axe`,
  `wood`, `planks-rope`, `crafting-table`, `stone-tools`, `fire`, and the
  trunk's `storage` after it. By the fire the stone axe, pickaxe and shovel
  are all made ("so the player has all basic tools first", 2026-11-26), and
  a test pins that `fire`'s ancestors hold every basic tool mission.
- **After "Make a fire" the tree branches into paths.** Each child branch of
  `fire` is a path: four new survival paths, and the starter tree's own
  Fishing, Farming, Herding, Mining and smelting, and Light and building,
  which already hang off `fire`. Cooking and Getting about open after "Go
  fishing", as they do today, and join the paths when they open. The
  survival missions carry `mode: survival` and a `branch` of their path;
  an Explorer world never shows or counts them, and its tree is unchanged.
- **The tree's rules hold**: one parent each, a hidden `after` gate for an
  extra need, unlocks as each mission's reward, ids append-only.
- Mocked up on M33's Survival tab, version 11
  (`docs/mockups/mission-tree.html#survival`).

| Path (branch) | id | Mission | Parent (after) | Objectives | Unlocks |
| --- | --- | --- | --- | --- | --- |
| Eat and drink (`eat-drink`) | `drink` | Drink water | `fire` | drink 3 sips of fresh water (**new** kind `drink`; fresh only, decision 15) | `straw`, `still` |
| | `forage` | Something to eat | `drink` | eat 2 raw foods (fruit, an egg) | - |
| | `cook-meal` | A hot meal | `forage` | cook 1 dish at the campfire; eat it | - |
| | `straw` | A cactus straw | `drink` | craft a straw | - |
| | `cactus` | Cactus juice | `straw` | drink 3 sips from a cactus | `straw-hat` |
| | `still` | Water from the sea | `drink` | set a still beside a lit campfire; drink 3 sips from it (`drink`, what `still`) | - |
| Hunting (`hunting`) | `spear` | Make a spear | `fire` | craft a stone spear | - |
| | `hunt` | Hunt | `spear` | **kill** 1 wild hen, hare or goat (**new** kind `kill`) | - |
| | `cook-meat` | Cook meat | `hunt` | cook 2 `roast-meat` | `meat-stew` |
| | `dress` | Dress a kill | `hunt` | take 1 hide from a kill | `tanning-rack` |
| | `tan` | Tan a hide | `dress` | make 1 leather at the tanning rack | `bow`, `stone-arrows` |
| | `bow` | Bow and arrows | `tan` | craft a bow and 8 arrows | `bone-arrows` |
| | `long-shot` | A long shot | `bow` | kill 1 animal with an arrow from 20 m or more | `bronze-hunting-axe` |
| | `hunting-axe` | A hunting axe | `long-shot` (`smelt`) | craft a bronze hunting axe; dress a kill with it | `bronze-sword`, `bronze-spear`, `bronze-arrows` |
| | `sword` | A sword | `hunting-axe` | craft a bronze sword | `iron-sword`, `iron-spear`, `iron-hunting-axe` (with `iron`) |
| | `fend-off` | Drive off a predator | `sword` | make a predator flee or kill it (**new** kind `drive-off`) | - |
| Fishing (`fishing`) | `rod` ... `sea-fishing` | the starter tree's own | `fire` | as `missions.ron` | as today |
| Farming (`farming`) | `find-seeds` ... `feast` | the starter tree's own | `fire` | as `missions.ron` | as today |
| Shelter and weather (`shelter`) | ~~`first-night`~~ | ~~The first night~~ (removed 2026-12-01, owner: "remove see dawn mission please", "that mission pointless"; sleeping and the dawn are taught by the trunk's "A night's sleep" after "Make a fire") | - | - | - |
| | `warm-up` | Warm by the fire | `fire` | warm from cold to fine within a fire's reach (**new** kind `warm`) | `wool-cloak` |
| | `dress-weather` | Dress for the weather | `warm-up` | wear a straw hat or a wool cloak (**new** kind `wear`) | - |
| | `cool-down` | Out of the heat | `fire` | cool from hot to fine (**new** kind `cool`) | - |
| | `relight` | Relight a torch | `fire` (`torch`) | relight a torch the rain put out (`wildfire`; **new** kind `relight`) | - |
| | `put-out` | Put out a fire | `relight` | put out 3 burning cells with water (`wildfire`; **new** kind `douse`) | - |
| In the water (`water`) | `long-swim` | A long swim | `fire` | swim 100 m without being winded (kind `swim`, held) | - |
| | `hold-breath` | Hold your breath | `long-swim` | stay under for 15 s and surface (**new** kind `dive`) | - |
| | `soft-landing` | Into the water | `hold-breath` | fall 10 layers or more into deep water unhurt (**new** kind `fall`) | - |
| Herding, Mining and smelting, Light and building | `fence`, `dig-deep`, `build` ... | the starter tree's own | `fire` | as `missions.ron` | as today |
| Cooking, Getting about | `cook-fish`, `map` ... | the starter tree's own | `go-fishing` | as `missions.ron` | as today |

25 survival missions, the 23 of 2026-11-26 and two new ones (`cook-meal`
and `still`), each marked `mode: survival`. What moved from the 2026-11-26 table: `drink`
now hangs off `fire`, not `pack`; `spear` heads Hunting off `fire`, not
`forage`; `cook-meat` loses its `after: fire` (the fire is its ancestor
now); `first-night` heads Shelter and weather off `fire`; `cool-down`,
`warm-up` and `relight` hang off `first-night` (and `warm-up` loses its
`after: fire`); `long-swim` heads In the water off `fire`. Fishing and
Farming keep `fire` as their parent, as decided on 2026-11-26; in a Survival
world they are paths beside the survival ones rather than drawn under one
Survival lane.

- **The spear's recipe** is named by no mission, so by the tree's own rule
  it is open from the start of a Survival world (a spear needs a log, so in
  practice the axe first). Every other weapon's recipe stays locked until
  its mission; in Explorer none of them exist (decision 16). Recommendation
  taken (ask only with screenshots).
- **The still** (`still`, a station, new; recommendation taken, ask only with
  screenshots): made at the workbench from 6 stone, 2 planks and 1 rope, set
  down within 2 cells of a campfire. Use it with an empty hand while it
  stands in reach of sea water (or pour a bucket of sea water in) to fill
  it; while the fire beside it burns it turns 1 sip of salt water into 1 sip
  of fresh water a minute, up to 6, drunk from it like fresh water (+ 10 a
  sip). Rain falling on it adds a sip a minute with the fire out too. See
  decision 15, "Drinkable water on a coast or an island".

#### The path picker

The owner's "present players with the tree and show them options on what
branch to take", as M33 version 11 draws it:

- **When "Make a fire" completes** in a Survival world, the Missions screen
  opens on its own with the picker over the tree. Its heading is "Choose a
  path" over the line "The fire is lit.". (Decision; alternative: a HUD
  prompt "Choose a path (O)" that waits for the player to open the screen.
  The owner's words are "present players with the tree", so it opens; it
  opens only on that moment and on a path's end, never mid-swing.)
- **A card a path** in the stone-and-carved-wood kit (the side panel's stone
  frame, a stone card, carved oak on hover): the path's icon in a slot, its
  name, one plain line ("Fresh water, wild food and a hot meal.", "A spear
  and a hunt, then a bow and blades.", "Seeds, a field and bread."), its
  first mission ("First: Drink water") and its count (0/6). The lines are
  game text, from the locale file (`mission_path.<branch>.line`).
- **A click picks it.** The picker closes, the tree pans to that path with
  its lane lit and its first open mission is **Now**; the HUD's mission
  block follows it, with the path's name over the mission's title.
- **The other paths stay open** (decision). Their missions open by the
  tree's rule and count whenever their work is done, as every open mission
  does today (`starter-missions` decision 9); the choice only says which is
  Now. A player can change path at any time from the picker (the Missions
  screen's **Paths** button). The alternative, locking the paths not taken
  until the chosen one is done, was weighed and not taken: it would take
  away work a player has already done in the world (a fish caught before
  the fishing path was picked would not count), it fights the tree's "every
  open mission counts", and the owner's words ask that the tree "continues
  along their chosen path", which Now does, not that the others close.
- **Now on a path** is the first open mission of the path in file order;
  when it is done, Now moves to the next open one of the same path.
- **When the path has nothing open**, because it is done or because its next
  mission waits on another path's (Hunting's `hunting-axe` waits on `smelt`,
  Shelter's `relight` on `torch`), the picker opens again, headed "Choose a
  path" over "Eat and drink is done." (or, for a path that waits, "Hunting
  waits on Smelt bronze."). It shows every path
  with something open, and a started path that waits keeps its card,
  greyed, with "Waits on Smelt bronze". A finished path is left off. When no
  path has anything open, Now falls back to the first open mission in file
  order, as today (the trunk's "A chest").
- **Later** closes the picker without a choice: the HUD then reads "Choose a
  path" and the picker shows when the Missions screen next opens.
- **Saved.** The chosen path is one more field of the player's `missions`
  record (`path`, a branch id, optional), schema 2, read as none from schema
  1; an older Survival world (there are none yet: decision 1) and every
  Explorer world read none and keep today's Now. In multiplayer each player
  picks their own path; the missions record is already the player's.
- **Explorer** has no picker: its Now is today's rule. (Recommendation taken,
  ask only with screenshots; the picker could come to Explorer later.)

#### Water before the fire

Water and food drain from the start in a Survival world, and the trunk to
the fire takes the first ten to twenty minutes, so the player may need a
drink before any mission says so. They are told by the HUD, not by a
mission (recommendation taken, ask only with screenshots):

- the water bar appears at 50% (decision 9, G7);
- at 50% the line "Thirsty" shows once above the hotbar for four seconds,
  where heat stroke's warning goes (G8), and again at 25% as "Very thirsty";
- the first time it shows in a world, the help line under it reads
  "Drink at a river or lake." (the same words as the drink mission's help);
- a sip of sea water gives nothing and the note "Salt water" (decision 15),
  so a player on a coast learns it the first time they try.

The mockup's bot plays this on a coastal start: "Thirsty" after "Gather
wood", a sip from the sea ("Salt water", nothing taken), then a river.

#### Rewards, help lines, saves, the bot

- **Rewards** are unlocks, as the rest of the starter tree's are: the paths
  open the survival recipes in the order the player needs them. The
  `bedroll` (by hand: 2 hide, 1 wool) is Shelter and weather's payoff: laid
  on the ground it sets the player's spawn (decision 8), so a Survival player
  has a place to wake before they can build a bed.
- **Help lines** are short and plain, in the locale file: "Crouch at a river
  or lake and hold use. Sea water is salt.", "Hunt with the spear. Thrown, it
  hits harder.", "Stand in the shade or get in the water.", "Fill the still at
  the sea. The fire boils the salt out.", "Fires start in the dry season."
- **The weapons' recipes are locked** in Survival until their mission
  (unlocks), the spear excepted (above); in Explorer they do not exist
  (decision 16).
- **Saves.** The paths' ids join the world's `missions` record,
  append-only; an older world is Explorer (decision 1) and never sees them.
- **The bot** picks through the same picker by the player's input. Its order:
  Eat and drink, Hunting (to the long shot), Shelter and weather, In the
  water, Fishing, Cooking, Farming, Herding, Mining and smelting (which opens
  the hunting axe), Hunting again, Light and building (which opens the
  torch), Shelter again, Getting about, then the chest. "Survive the first
  night in Survival" (task 5.1) is the trunk, Eat and drink, and Shelter and
  weather's "The first night".

#### As built (tasks 6.1, 6.2, 6.5; 2026-11-27)

- **The file.** The 25 missions are appended to `missions.ron`'s list with
  `mode: survival` (`pbd_core::missions::Mode`). `Chain::for_mode` cuts a
  world's tree; `pbd_app::missions` keeps every mode's as `AllMissions` and
  sets `MissionChain` to the open world's when it opens, so every reader of
  the starter tree (the stations' locks, the tab, the HUD) sees only its
  mode's missions. A mission for every world may not wait on one of a single
  mode (`resolve` refuses it).
- **Where the file differs from the table above**, to name what the game
  counts: "Something to eat" eats any fruit or an egg (`eat`); "A hot meal"
  is `cook` any dish and `eat` any dish; "Bow and arrows" is a bow and two
  arrow crafts (`recipe:stone-arrows|recipe:bone-arrows`, four arrows a
  craft, so eight); "Dress a kill" and the hunting axe's second objective
  are a hide taken (`gather hide`); "A long shot" is `kill long-shot`, which
  hunting raises beside the animal's own kill; "Drink water" counts
  `fresh|rain|bucket|still`; "A long swim" is `swim water 100` (winded is
  not checked until stamina is in the walker).
- **Pending until built.** The recipes, goods, station and game the survival
  build adds (`recipe:straw`, the weapons, `block:still`, `hide`, the hare
  and the ridge goat, ...) are in the file's `awaited`: a mission naming only
  these is pending (skipped, and met for the ones after it) until they land,
  then counts with no change to the file.
- **The mode.** `pbd_app::missions::mode_of` is the one place the missions
  ask a world's mode: the identity record's `WorldMode` (task 2.1), Explorer
  for every older world. `--mission-mode survival` is a capture instrument
  for a memory-only world.
- **The kinds.** All eleven are live. `dawn`, `dive` and `fall` are raised
  by the game now (`desktop::missions::dawn_watch` and `water_watch`); the
  rest are raised as `pbd_app::missions::Did` by the survival mechanics,
  `drink` named by `missions::drink_name(WaterSource)` (salt names nothing).
  Until then those missions are open and uncounted.
- **The picker.** `Progress.path` (record schema 2); `path_cards`,
  `path_now`, `choose_path`, `choosing` and `offer_after` are the rules;
  `desktop/path_picker.rs` draws it in the side panel's kit (a stone frame,
  an oak lintel, stone cards turning to carved oak under the pointer, a slot
  well for each path's icon). It opens when the player is back in play
  after the offer (never over a station's panel), with the Missions screen
  while a path is to be picked, and from the Paths plaque at the screen's
  top left. A pick re-centres the tree on the path's Now and rings its
  branch plaque. `--pick-path <branch>` is its capture instrument.

### 19. Explorer and Survival side by side

| | Explorer | Survival |
| --- | --- | --- |
| Health, falls, death, the dropped pack | none | decisions 2, 3, 8 |
| Hunger, meals' `fills` | buffs only (`cooking` Q1) | decision 4, buffs too |
| Stamina | none: sprint and swim as today | decision 12 |
| Water, body temperature, heat stroke | none | decisions 13 to 15 |
| Breath and suit air | unlimited (`swimming`) | decision 5 |
| Predators | never attack | decision 6 |
| Hunting, weapons, worn slots | none | decisions 13, 16, 17 |
| Tool wear | none | decision 11 |
| The Survival paths and the path picker | hidden; today's tree | decision 18 |
| Torches | as today: always lit, light only the world | they light things and the rain puts them out (`wildfire`) |
| Forest fires | none; lightning's short fires stay weather (`lightning-fire`) | they start in the dry season and spread (`wildfire`) |

### 20. `assets/config/survival.ron`, the proposed shape

One file, read at load, validated (every number finite and in its range,
every name a real good, species or recipe), the code's one source of
defaults. Units in the names or the comments. Not written until the build
(this is the plan).

```ron
// Survival (pbd_core::survival; openspec/changes/survival-mode). Points
// (pts) out of 100 unless named; seconds of play; world days are 48 minutes
// of play. Nothing here applies in an Explorer world.
(
    health: (max: 100.0, regen_s_per_pt: 4.0, regen_hungry_mult: 0.5,
             hungry_below_fp: 25.0, starving_drain_s_per_pt: 10.0),
    fall: (safe_height_m: 3.5, pts_per_mps: 4.35, water_depth_layers: 2),
    food: (max_fp: 100.0, idle_empty_min: 75.0, start_fp: 100.0,
           wake_fp: 50.0, cold_mult: 1.5),
    stamina: (
        max: 100.0, regen_pts_per_s: 12.0, regen_delay_s: 1.0,
        cost_low_fp_per_pt: 0.02,   // at or below half
        cost_high_fp_per_pt: 0.05,  // at full, linear from half
        strain_mult: 1.5,
        full_rate_above_fp: 50.0, rate_at_empty_food: 0.4,
        starving_cap: 50.0, winded_until: 25.0,
        winded: (swim_speed_mult: 0.5, jump_mult: 0.6),
        cold_regen_mult: 0.5,
        spend: (
            sprint: (pts_per_s: 1.0, fp_per_s: 0.03, strain: true),
            swim: (pts_per_s: 0.8, fp_per_s: 0.025, strain: true),
            swim_sprint: (pts_per_s: 1.6, fp_per_s: 0.05, strain: true),
            tread: (pts_per_s: 0.25, fp_per_s: 0.0, strain: true),
            jump_pts: 2.0, climb_pts_per_m: 1.5,
            spear_throw_pts: 4.0, bow_drawn_pts_per_s: 0.5,
        ),
    ),
    water: (max: 100.0, comfort_empty_min: 50.0, exertion_per_s: 0.02,
            heat_per_c_above: 0.1, cold_mult: 0.8, empty_drain_s_per_pt: 6.0,
            dry_below: 15.0),
    body: (
        start_c: 37.0, time_constant_s: 240.0,
        comfort_c: (10.0, 26.0),
        hot_c_per_c: 0.12, hot_dry_c_per_c: 0.20, exertion_c: 0.8,
        cold_c_per_c: 0.10,
        feel: (sun_c_at_1000_wm2: 6.0, humid_c_per_unit: 8.0,
               chill_c_per_mps: 0.5, chill_above_mps: 2.0, chill_below_c: 20.0,
               rain_c: -2.0, wet_c: -5.0, wet_s: 120.0,
               water_c: (2.0, 28.0), in_water_c: -4.0,
               shelter_pull: 0.4, shelter_c: 18.0, shade_march_layers: 8),
        fires: [("block:campfire", 18.0, 5.0), ("block:brazier", 14.0, 4.0),
                ("held:torch", 3.0, 0.0)],
        worn: [("wool-cloak", 10.0, -2.0), ("straw-hat", 0.0, 0.0)],
        hot_c: 38.0, exhaustion_c: 39.5, stroke_c: 40.0,
        cool_c: 36.0, cold_c: 35.5, hypothermia_c: 34.5,
        hurt_per_s: 0.2, stroke_pts: 10.0,
    ),
    pass_out: (fade_s: 1.5, out_s: 30.0, cool_to_c: 39.0, dazed_s: 60.0,
               dazed_walk_mult: 0.75, revive_hold_s: 2.0, revive_water: 20.0),
    breath: (under_s: 30.0, refill_s: 3.0, drown_pts_per_s: 5.0),
    suit_air: (reserve_s: 60.0),
    drinks: [(source: "fresh", water: 10.0, sip_s: 1.0),
             (source: "water-bucket", water: 15.0, sips: 4),
             (source: "cactus", water: 8.0, sip_s: 1.5, sips: 3, regrow_days: 1.0),
             (source: "milk", water: 15.0), (source: "fruit", water: 4.0),
             (source: "meat-stew", water: 20.0)],
    fills: {"grilled-fish": 25.0, "chili-fish": 30.0, "roast-meat": 35.0,
            "meat-stew": 45.0, "flatbread": 20.0, "roast-turnip": 20.0,
            "kale-skewer": 25.0, "fried-egg": 15.0, "steamed-mussels": 20.0,
            "kelp-crisps": 10.0, "raw-meat": 8.0, "fruit": 6.0, "egg": 4.0},
    star_fill_mult: [1.0, 1.15, 1.3],
    weapons: {
        "hand": (damage: 3.0, reach_m: 1.6, time_s: 0.5),
        "stone-spear": (damage: 14.0, thrown: 22.0, reach_m: 2.6, throw_mps: 18.0, time_s: 0.7),
        "bow": (draw_s: 0.8, arrow_mps: 45.0, kept_share: 0.7),
        "stone-arrow": (damage: 18.0), "bone-arrow": (damage: 22.0),
        "bronze-arrow": (damage: 26.0),
        "bronze-hunting-axe": (damage: 24.0, reach_m: 2.0, time_s: 0.6),
        "bronze-sword": (damage: 28.0, reach_m: 2.2, time_s: 0.5),
        // ... every tier as the design 16 table
    },
    tool_damage_share: {"pickaxe": 0.7, "shovel": 0.5},
    hunting: (
        carcass_s: 120.0, herd_back_days: 3.0, dress_bonus_meat: 1,
        other_blade_hide_share: 0.5,
        game: {
            "meadow-hen": (health: 10.0, flee_m: 9.0,
                           drops: [("raw-meat", 1), ("feather", 3)]),
            "hare": (health: 12.0, flee_m: 14.0,
                     drops: [("raw-meat", 1), ("hide", 1), ("bone", 1)]),
            "woolback": (health: 40.0, flee_m: 12.0,
                         drops: [("raw-meat", 3), ("hide", 1), ("wool", 2), ("bone", 2)]),
            "plodder": (health: 70.0, flee_m: 10.0,
                        drops: [("raw-meat", 5), ("hide", 2), ("bone", 3)]),
            // ridge goat, rootling, red fox, dust hound as design 17
        },
    ),
    tool_uses: (stone: 60, bronze: 160, iron: 320, steel: 640, straw: 30, bow: 120),
)
```

## As built: the core rules (2026-11-27)

Tasks 3.1 to 3.8 and 2.1's core half are built in `pbd_core::survival`,
with `assets/config/survival.ron` (design 20's shape, adjusted below). They
are rules only: nothing in the game calls them yet (tasks 4.x wire them), so
no requirement has moved to `openspec/specs/` yet; each moves in the commit
that makes the game do it.

### The API the game calls

- **Config.** `survival::SurvivalConfig::shipped()` parses and validates the
  built-in file; `SurvivalConfig::parse(text)` and `.validate()` for the
  app's own loader (`config.rs`'s `Validated`). `named_goods()` lists every
  good the file names, to check against the goods at load.
- **Mode.** `survival::WorldMode { Explorer, Survival }`,
  `WorldMode::of_saved(Option<WorldMode>)` (absent reads Explorer),
  `.is_survival()`, `.name()` (locale `survival.mode.*`). The app's
  `saves::format::Identity` gains `mode: Option<WorldMode>` (serde default,
  skipped when absent), `Identity::new_in(seed, mode)` and `.mode()`.
- **A player's state.** `survival::Vitals` (serde; the player record keeps
  it): `health`, `food_fp` and `water` (f64: a tick's few ten-thousandths of
  a point would round in an f32), `stamina`, `breath`, `body_c`, `wet_s`,
  `consciousness`.
  - `Vitals::for_mode(cfg, mode)` gives `None` in Explorer;
    `Vitals::new(cfg)`; `wake_up(cfg)` after a death.
  - `tick(cfg, &Conditions, dt) -> Tick`: one step of PLAY seconds (the
    only clock; a closed game changes nothing). `Conditions { effort,
    exposure, head_in_water, in_deep_water, thin_air, in_cabin }`.
    `Tick { damage: Vec<(Cause, f32)>, healed, events, feel_c }`; `Event`
    is `Winded`, `Recovered`, `PassedOut`, `Woke(Wake)`, `Died(Cause)`,
    `Note(Note)`, `HeatWarning(bool)`.
  - `hit(cfg, cause, pts)` (a fall's or a creature's damage; wakes a
    passed-out player), `revive(cfg)`, `eat(cfg, good, stars) -> Eaten`,
    `drink(cfg, &Sip)`, `burst(cfg, Burst::{Jump, Climb(m), SpearThrow})`,
    `limits(cfg, in_deep_water) -> (stamina::Limits, passout::Control)` for
    the walker, `shown(cfg) -> Shown` for the HUD's left stack (design 9),
    `state(cfg) -> BodyState`.
- **Pieces, each usable alone:** `stamina::{Stamina, Effort, Burst}`;
  `fall::{impact_speed(vel, up), fall_damage(cfg, v, g, Landing)}`;
  `hunger::{fills(cfg, good, stars), eaten_water, idle_burn_fp_per_s}`;
  `water::{sip(cfg, WaterSource, water_now) -> Sip, drain_per_s,
  rain_catch, thirst_note, CactusDrunk, Still}`, with `WaterSource::{Fresh,
  Sea, Brackish, Bucket { salt }, Cactus, Still}` and `Sip { water, sip_s,
  note, counts }` (salt gives 0, `Note::SaltWater`, and does not count for a
  `drink` objective); `Note::text()` from the locale file
  (`survival.note.*`); `temperature::{Exposure::from_sample(&Sample), feel,
  target_c, approach, BodyState, Wet, shaded(cfg, from, sun, up, solid)}`
  (the shade march takes a `solid(point)` closure for the column tier);
  `breath::{Breath, Air, head_air}`; `passout::Consciousness`;
  `wear::{Wear, Wearer, Action, Spend, uses_spent, repair_inputs,
  repair_coins}` (an absent `Wear` reads full: `Wear::of_saved`);
  `weapons::{Held, melee_damage, melee_reach_m, Projectile, Missile,
  Struck, Flight}` (a projectile flies in the body's frame as a `WorldPos`
  in f64; `step(cfg, g, dt, hit)` takes a segment test; `kept()` is the
  70% keep by a hash of the launch; on `tests/origin_guard.rs`);
  `hunting::{Quarry, strike, dress, Blade, carcass_lies, Hunted}`
  (`Quarry::Protected` from `fauna.ron`'s status, `Quarry::Kept` for a kept
  or bought animal).

### Where it differs from the plan, and why (recommendations taken)

- **An empty water bar's damage is halved, so the stroke comes first.**
  At design 15's 1 pt every 6 s and design 14's 0.2 a second, a body whose
  water was EMPTY in the desert sun died at about 7.3 minutes, before it
  reached heat stroke's 40 C at 7.8, so the stroke design 14 draws could
  never happen to a player out of water in the sun. Recommendation taken
  (ask only with screenshots): an empty water bar takes 1 pt every 12 s
  (`water.empty_drain_s_per_pt`, 6 to 12), and nothing else in the tuning
  moves. The empty bar is still shown the whole way down and still kills,
  in about 20 minutes on its own; in the desert sun the player passes out
  at about 7.8 minutes, still alive. Tests
  `health::tests::an_empty_bar_drains_a_point_every_ten_and_twelve_seconds`
  and `body::tests::an_empty_water_bar_in_the_desert_sun_has_the_stroke_before_it_kills`.
- **The day example runs from a full food bar**, as the mockup's day case
  does: starting at 80 fp, food reaches 0 while the bar still refills, and
  design 12's starving rule (free refill to half), which the planning model
  leaves out, makes it 112.7, not 112.9.
- **A hide is not a drop.** `hunting.game.<species>.hide` is apart from
  `drops`: the kill drops the rest at once, dressing gives the hide. An
  undressed carcass gone after `carcass_s` takes its hide with it.
- **New numbers:** suit air refills in 5 s (`suit_air.refill_s`); water
  wakes at 50 (`water.wake`); a steel axe hits 22 (iron's step on); a rod
  hits as bare hands; a winded swimmer cannot hard-swim (it swims plain).
  "Thirsty" and "Very thirsty" are notes the core raises
  (`water.thirsty_at`, `very_thirsty_at`).
- **Meals' `fills` live in `survival.ron`**, not in `cooking.ron`, so the
  kitchen's file is unchanged in Explorer.

## Combat: the swings, the hunt, the throw and the town (2026-11-27)

The owner, 2026-11-27: "continue building all of survival phase 4". That is
the request to build tasks 1.2, 1.6, 4.3, 4.4 and 4.5 after their mockups,
so the game's motion follows the drafted mockups (`survival.html#weapons`'s
Swing view and `survival.html#hunt`) and is retuned once the owner reviews
them: every number below is a tunable in a validated file, and the mockups
print the RON their sliders make. Everything here is a recommendation taken
(ask only with screenshots) unless it quotes the owner.

### C1. The swing is the rule's; the drawing follows it

- **The rule.** `pbd_core::survival::melee::Swing` is one swing's clock: a
  press starts it, its **hit lands `hit_share` of the weapon's `time_s`
  after the press** (`weapons.hit_share`, 0.45), and holding the button
  starts the next swing one `time_s` after the last (one steady beat, the
  animation skill's rule). A tool or bare hands swing on `weapons.tool_swing_s`
  (0.55 s), today's stroke period. The hit is tested **at the hit moment**,
  along the aim then (staging: the blow lands where the player looks when
  it lands), against what is within the weapon's reach, measured level
  along the ground from the eye (so an animal at the feet is in reach), and
  a swing sweeps an arc, so it meets a body the aim passes within 0.35 m
  of (`SWING_SLACK_M`).
- **The drawing.** `held.ron`'s `weapon_swing` keys each swing's poses
  (rest, top, coil, hit, recoil) on the fist's arc about the shoulder, with
  the weapon's own pitch and roll on top, blended by the skill's curves:
  windup eased out, anticipation a slow ease into a held pose, the hit eased
  in (t cubed, fastest at contact), a held frame, a quick recoil with an
  overshoot, then the ease home. The stage times are fitted to the rule:
  windup and anticipation scale so the hit's end lands on the rule's
  `hit_s`; the hold, recoil and recover scale into the rest of the period.
  The hit stage is never shortened. Drawn only: nothing reads the pose.
- **Per weapon** (the mockup's Proposed): the spear **thrusts** (drawn back
  along the shaft, then driven forward 0.4 m along the aim); the hunting axe
  **chops** overhand, a bigger raise than the tool stroke and faster; the
  sword **slashes** from the right shoulder down across to the left; a
  **thrown spear** is raised over the shoulder while the right button is
  held and leaves the hand on release; the **bow** is raised and drawn while
  the left button is held, and looses on release. Today's stroke (the tool's,
  `held.stroke`) stays as it is for the tools and bare hands.
- **Throwing and loosing** (design 16). A thrown spear leaves on release
  after at least `throw_min_s` (0.25 s) raised: it is taken from the hotbar
  slot and flies as a `weapons::Projectile` from the eye along the aim; it
  lands as a drop. A bow looses the first arrow in pack order (stone, bone
  or bronze) on release, at the share of `bow.draw_s` drawn; an arrow that
  lands is a drop 70% of the time (`Projectile::kept`). Both fly in the
  body's frame in f64 and are tested each step against the creatures and the
  column tier; the game draws them at the local point the origin gives.

### C2. The hunt (design 6)

`pbd_core::survival::predator::Hunt` is a pure state machine stepped with
what the predator senses (the player's distance, night, whether the player
is downed, its own health share, whether it was just struck). **In an
Explorer world it never leaves `Wander`**: the step returns at once.

| State | Enters when | Does | Leaves when |
| --- | --- | --- | --- |
| Wander | start; calm again | the herd's own pottering | the player within `notice_m` (x `night_mult` at night) |
| Stalk | noticed | walks at `stalk_mps`, low, toward the player | within `warn_m`: Warn; past `notice_m` x 1.5 for `give_up_s`: Wander |
| Warn | close | stops, crouches, growls, for at least `warn_s` (1.5 s or more) | the hold done and the player within `lunge_m`: Attack; the player backs past `notice_m`: Wander |
| Attack | warned, or struck | lunges at `lunge_mps`; a bite within `bite_m` at the lunge's end deals `damage`; backs off to `warn_m` and re-warns for `rewarn_s` | below a third of health: Flee |
| Flee | below `flee_below` of health, or the player out of reach for `give_up_s` | runs away at the species' run speed for `flee_s` | then Wander, and will not notice for `calm_s` |

- A predator never attacks a player who is downed (passed out or dead): it
  leaves (Flee).
- A struck predator with more than a third of its health goes straight to
  Attack (it fights back); the warning before the *first* attack is never
  skipped when it was not struck.
- Numbers (`survival.ron` `predators`): red fox notice 14 m, warn 5 m, lunge
  3.5 m at 8 m/s, bite 1.3 m for 6, warn 1.8 s; dust hound notice 18 m,
  warn 6 m, lunge 4 m at 9 m/s, bite 1.4 m for 10, warn 1.5 s; night x1.5;
  re-warn 0.8 s; flee below 1/3 for 10 s; calm 30 s; give up 8 s.
- **Predators hunt the player only**, never the herd, in this change.
- **Health and kills** (design 17): a wild game animal's health is
  `hunting.game`'s, kept on the yard's animal while it is near; a strike goes
  through `hunting::strike`. A kill drops its meat and bones at once as world
  drops where it lies; the carcass lies `carcass_s`; a blade swung at the
  carcass dresses it (`hunting::dress`, a hunting axe for the hide and one
  more meat, another blade the hide half the time by the kill's hash), and
  the hide drops. The kill writes the `hunted` record (its herd square, its
  member, the world day), and the yard leaves that member out until
  `herd_back_days` have passed. A kept or tamed animal is `Quarry::Kept`:
  a strike does nothing.
- The animation (the skill's creature rules): the stalk is the walk cycle
  low and slow, the head down level with the back; the warn is a crouch
  (the body down 30%, the head low and forward) with the tail held; the
  attack is the four stages on the body (gather back, hold, spring at
  full speed, land with a squash, recoil back); the flee is the run with the
  tail down.

### C3. Townsfolk fight back (design 7)

- **In Survival**, a swing that lands on a townsperson does them no harm (the
  townsfolk are derived from the settlement record, never killed in this
  phase) and:
  - drops the town's **standing** by `townsfolk.struck_standing` (10), on a
    `standing` record per town (`pbd_core::survival::standing`, from 0,
    clamped to -100..100, absent reads 0);
  - a guard (a person with a spear) **fights**: it and every guard within
    `call_m` (40 m) come at `guard_mps` (3.2 m/s) and strike within
    `guard_reach_m` (1.8 m), a `guard_windup_s` (0.7 s) telegraph, then
    `guard_damage` (8, `Cause::Townsfolk`), one blow every `guard_every_s`
    (1.4 s);
  - anyone else **flees** from the player for `flee_s` (6 s), then goes back
    to their post.
- The fight ends when the player is past the town's walls (`walls_m` from
  its centre plus `leave_m`, 12 m) or is downed; the guards walk back.
- Standing is stored and shown nowhere yet; trade by standing is a
  follow-up (`townsfolk`'s consequences).
- **In Explorer** a swing at a townsperson does nothing at all.

### C4. No player strikes another

The aim finds creatures and townsfolk only; `melee::Target::Player` is
refused by the rule (`melee::lands`) in every mode, so no client can hurt
another. The server (design 10) decides every strike, kill and drop; in a
joined world the client sends nothing new yet (task 4.7 runs the
two-machine check).

### Combat as built (2026-11-27)

- **The rules** are `pbd_core::survival::{melee, predator, standing}` with
  `survival.ron`'s new `weapons.hit_share`, `tool_swing_s`, `throw_min_s`,
  `predators`, `hunt` and `townsfolk` blocks (validated: bite < lunge <=
  warn < notice, every warning at least `hunt.warn_min_s`, a `hunting.game`
  row for every predator).
- **The game** is `pbd_app::combat` (the swing's rule each frame, the claim
  on the click, the hit at the rule's moment, the flights, the town fight,
  the bites), `husbandry::hunt` (health, the hunt's drive, the carcass and
  its dressing, the `hunted` record and the herd's return) and
  `held::weapon_swing` (the drawn swings, `held.ron`'s `weapon_swing`, the
  mockup's printout pasted in; a test holds the file to the code's
  defaults). The digging reads `CombatClaim` and leaves a claimed click
  alone.
- **Where it differs from the plan** (recommendations taken, ask only with
  screenshots):
  - A tool's or bare hands' strike is drawn with today's tool stroke on the
    rule's own beat: the dig's beat with the rule's swing as its block (a
    block of `hit_s`, a pause of the rest of the period), so the drawn
    impact lands on the rule's hit frame (`combat::tool_beat`; test
    `a_tools_drawn_impact_lands_on_the_rules_hit_frame`). (Round 2; it was a
    frame or two off on the free beat before.)
  - The warning growls (`predator_growl`, a CC0 recording through the
    `sound-effects` pipeline) once, as a stalk turns to a warning; a re-warn
    between lunges is silent.
  - The lunge is drawn as the Hunt tab draws it: the gather (it stops, low,
    for the first quarter of the lunge), the spring (an arc 0.12 m high,
    nose up then down) and the landing squash, from `survival.ron`'s
    `hunt.lunge_draw` (drawn only). The body's own squash and stretch are
    the mockup's; the game lowers and lifts the whole rig. A carcass lies as
    a resting animal does.
  - The bow's string is drawn back 0.42 m at full draw and snaps home on the
    loose, the bow turned to face its belly ahead while raised; no arrow is
    drawn on the string in hand yet.
  - Weapons wear as tools do (design 11): a landed hit spends a use of the
    weapon (`weapon_wear` record, one per weapon kind, an old save full),
    an arrow loosed a use of the bow; at zero it breaks with the
    `tool_break` crack and "{tool} broke", a broken weapon hits as bare
    hands and a broken bow does not loose. A tool's landed hit spends a use
    of the tool. A weapon is repaired as a tool is ("Weapon repair" below).
  - A thrown spear or a loosed arrow still in the air when the game closes
    is lost: the slot it left is saved at the throw, its drop at the
    landing.
  - A projectile falls by the home planet's surface gravity.
  - The bow looses the first arrow it finds in the order stone, bone,
    bronze.

## As built: survival in the game (2026-11-27)

Tasks 2.1 (its UI half), 4.1, 4.2, 4.6, 4.9 and parts of 4.8, 6.3 and 6.6.

- **The mode on the new-world screen.** Under the name, two oak plaques,
  Explorer and Survival, the picked one lit; NEW WORLD makes the world in it
  (`saves::create_in`, `Identity::new_in`). An Explorer world's identity is
  written as before modes, so nothing in an Explorer save changes. Each row
  of the world list says its mode under the name, beside when it was played.
- **The server ticks the bars** (design 10). `pbd_server::Player` gains
  `vitals: Option<Vitals>`; `Server::survive` ticks them by the core's
  `Vitals::tick` and `Server::survival_act` lands a hit, a meal, a sip, a
  jump or a climb, a wake. They are a world record, kind `vitals`, one per
  player, journaled through `Store::commit_record`: at once for anything
  that happens to the player, and every `VITALS_EVERY_S` (5 s) of play
  while they only tick (recommendation taken, ask only with screenshots: a
  line every frame would be sixty a second; five seconds is the most a crash
  can take back). Single player's in-process server reads them from the
  world's records when it is made (`WorldSave::survive`, `survival_act`,
  `vitals`); an old save has no record and reads Explorer, so it has none.
- **The walker** (`pbd_app::survival`, `walking.rs`). The walker reports its
  effort (sprint, swim, swim with sprint, tread), its jumps and the water at
  its head in `Activity`; the tick reads climbs (the feet rising a layer
  while they stand) and falls (the fastest downward speed along up while in
  the air, spent by `fall::fall_damage` on landing, on the ground or in
  water with its depth) off its motion, with the body's own gravity. It
  obeys `WalkerLimits`: winded (no sprint, `swim_speed_mult`, jumps at
  `jump_mult` of the height, no climbing out of water, a swimmer that floats
  up), passed out (no controls, floating face up in deep water), dazed (no
  sprint, `walk_mult`) and dead (no controls).
- **The conditions** at the player: the atmosphere's sample at the player
  (`Exposure::from_sample`), the shade by `temperature::shaded` with the
  column tier as its `solid` closure (`PlanetContact::column_material`),
  shelter as no open sky over the head, the placed campfires within 6 m
  (looked for twice a second), what is worn, and wet while in water. A
  craft's seat is a cabin.
- **Worn slots.** The right button with a straw hat or a wool cloak in the
  selected slot puts it on (a `worn` record, saved with the hands); what was
  worn there comes back. Shown in the pack's stats panel when that lands.
- **The HUD** (design 9, the approved mockup): the left stack of short stone
  bars with the mockup's icons (`assets/ui/survival/`, copied unchanged),
  hidden while full, hunger and water only at half or lower, a bar flashing
  when it is low (health under 30%, food under 15%, water dry, stamina
  winded), stamina's strain shown as a paler band past its fill; the
  thermometer only outside fine, with the reading, the trend arrow and the
  cause; breath as ten bubbles over the hotbar while not full; "Heat stroke"
  above the hotbar from heat exhaustion on, with a warm wash on the screen;
  the line above the hotbar for the core's notes ("Salt water", "Thirsty",
  "Very thirsty") and "Pickaxe broke"; a red edge for a moment when hit; the
  pass-out's fade to dark. "You died" with Wake up is a screen of its own
  (`Screen::Dead`), so it holds the pointer and Escape does not leave it.
  The pack's stats panel (G7) is not built yet: the pack screen is another
  change's in this round, and it follows.
- **Death and the bag** (design 8). At zero health the whole pack, the
  hotbar included, goes into one `pack-bag` record at the feet, body-relative
  f64 (`WorldPos`), written in one line with the emptied slots
  (`store_with_hands`); it is drawn turning slowly over the ground as its
  first stack's card, lit by the field. Walking within 1.6 m of it takes
  everything that fits, and what does not stays in it. The tool slot is not
  the pack and stays with the player (recommendation taken, ask only with
  screenshots). Wake up wakes with full health, half food and half water, at
  the spawn record a laid bedroll writes (`survival::spawn_point`, the hook
  for task 6.3: the bedroll is a good in this build, and laying it waits for
  its laid model) or else at the world's spawn.
- **Drinking** (design 15). F with an empty hand at water within 3 m, or
  standing in it, takes one sip (the interact table's last row, "Drink
  water"). Where the water is: the sea (the sea's level and not
  `fresh_water_at`), fresh (a river, a lake, a swamp pool, or water gathered
  off the sea's level), brackish (a river's water standing level with the sea,
  at its mouth; the design's "6 cells along the flow" is approximated by that
  level). Salt gives nothing and "Salt water"; a fresh sip raises the bar and
  counts the missions' `drink`. Holding the right button with an empty hand
  in rain under open sky catches it (`rain_catch`), counted as `drink rain`.
  Not built yet: the still, a bucket's sip, the cactus and the straw, and the
  spawn near fresh water.
- **Wear** (design 11). A `wear` record holds each tool's uses left (no
  entry reads full, so an old save is full). A finished dig, fell, till or
  catch, read off the missions' own `Did` messages, spends the tool in hand;
  the record is written in the same frame as the action's own line, the next
  line after it, not in it (the action's line is the edit's, and widening it
  would change the save format for every edit). The tool slot gains its bar
  (red below a tenth); a broken tool's icon is greyed, it digs as bare hands,
  and "Pickaxe broke" shows once. The workbench and the smith's repair are
  `survival::repair_tool` and the core's `repair_inputs` / `repair_coins`;
  their buttons are not on a panel yet.
- **What the missions count, raised here.** A sip of fresh water raises
  `drink` by `missions::drink_name` (salt none), rain `drink rain`; a body
  back to fine from hot `cool heat`, from cold `warm fire` within a fire's
  reach or `warm other`; a hat or a cloak put on `wear <good>`. A Survival
  death clears the dawn watch, so a night counts only if lived through.
  `kill`, `drive-off`, `relight` and `douse` wait for hunting, predators
  and the wildfire's torches.
- **The recipe book follows the world.** The open world's mode sets
  `RecipeBook.survival` each frame it differs, so a Survival world offers
  the spears, the bow, the tanning rack, the still, the bedroll and the stew,
  and an Explorer world does not.

## The rest of the non-combat pieces: the plan (2026-11-27)

Tasks 4.2 (the bag's marker and look), 4.6 (the pack's stats), 4.8 (the
repair buttons and the break sound), 6.3 (the bedroll) and 6.6 (the still,
the bucket, the cactus, the river mouth and the spawn), and the `drink`
mission's help line. Written before the code, on the owner's "continue
building all of survival phase 4". Every choice not quoted from the owner is
a recommendation taken (ask only with screenshots); the captures go with the
commits.

- **The pack's stats (G7).** A third panel in the pack's row, left of the
  pack, on the kit's stone frame, Survival only: the four bars with their
  numbers (heart, stamina, food, water; the HUD's icons and colours, the
  mockup's `.prow`), the thermometer with its reading, trend and cause, and
  the two worn slots (hat, cloak) as slot wells with the worn good's icon.
  Every bar shows whatever its height: this is where a hidden stat is read.
  Explorer's pack has no panel. Its words are the locale's `pack.stats`.
- **Repair at the workbench.** While the workbench is open in a Survival
  world and the tool in hand is worn, a small REPAIR panel beside the
  workbench's, in the station panels' own row as the pack's craft panel
  stands beside the pack (round 2; it stood over the screen's top first): the tool in hand's icon at its tier,
  its uses left as the slot's bar, and the price, `repair_inputs` of the
  recipe that made that tool at that tier (half its head, rounded up), drawn
  as the recipe rows' icons with their counts. The plaque is greyed while
  the tool is full or the pack lacks the price; pressing it takes the price
  and restores every use in one saved line (`survival::repair_tool`). A
  tool no recipe makes (none today) shows no price and cannot be repaired.
- **Repair in a town.** On the talk panel of a town's trader or smith, in a
  Survival world, while the tool in hand is worn: a REPAIR plaque with its
  price in coins (`repair_coins` of `values.ron`'s `tool:<code>` and the
  share worn). Pressing it spends the coins (the purse's `Bought`: a repair
  is bought) and restores the tool; the wear and the purse go in one line
  (`survival::places::repair_for_coins`; the two records are stored in one
  call, two journal lines back to back). Short of coins, the talk says the
  trade refusal's own "Not enough coins". REPAIR is one of the talk panel's
  own buttons, between TRADE and BYE, its price in coins after it (round 2;
  it stood over the screen's top first).
- **The break sound.** A short dry crack, cut from a CC0 recording by the
  `sound-effects` skill (`tools/audio/cc0_cues.json`, its source named in
  `assets/audio/sfx/SOURCES.md` and `AUDIO_SOURCES.md`), played once at the
  player when a tool breaks, as the hotbar's other one-shot sounds are.
- **The still** (decision 18). Its record is `still`, keyed by the cell and
  layer as a station's (`station::record_id`), holding the core's `Still`. F
  on it (the interact table's new `UseStill` row, the survival reader's): a
  bucket of sea water in hand is poured in (4 sips of salt), and with an
  empty hand a fresh sip is drunk as from a river (counted `drink still`).
  Nothing to drink says "Empty"; salt in it with no fire says "Needs a fire".
  Every still on the fine tier is stepped once a second of play by the
  core's `Still::step`: lit when a campfire stands within
  `still.fire_reach_cells` cells (a placed campfire burns until the
  wildfire change's douse, which this reads when it lands), raining when the
  weather rains on it under open sky. A step that changed what it holds is
  written at once; the boil's seconds are kept in memory between, so a
  reload loses at most part of one sip's boil. A still off the fine tier
  does not boil: world time passes only where the world is played. Its fresh
  water is drawn in its cup (round 2): a disc of water textured by
  `tools/art/still_water_texture.py`, rising up the cup's inside wall from
  its floor to under its rim as the sips come, gone when it is drunk dry.
- **A bucket's sip.** A bucket filled at the sea is a good of its own,
  `sea-bucket` (appended: a bucket of sea water; every `water-bucket` an old
  save holds stays fresh). The empty bucket takes the sea's water as a
  `sea-bucket` and any other water as a `water-bucket`; either pours as
  water. F with a full bucket in hand and nothing else to do drinks a sip:
  four sips empty a fresh bucket (`drinks.bucket.sips`), counted in a
  `bucket` record of sips taken, and the fourth hands back the empty bucket
  in the same line; a sea bucket gives nothing and "Salt water". Its icon is
  the water bucket's drawn by `tools/gen_item_icons.py` with the sea's
  grey-green water. Sea water poured out of a sea bucket stays salt (round 2): each pour
  is a `salt-water` record (where it was poured, body-relative f64), and
  water within four cells of one reads as the sea's wherever it stands
  (`places::water_source_in`); the empty bucket filled there is a sea bucket
  again.
- **The cactus and the straw.** With a straw in hand, F on a standing
  desert cactus within 3 m (the cell whose record `tree_kit::grows_cactus`
  says, its trunk the eye ray passes within 0.6 m of) drinks a cactus sip
  through `CactusDrunk::drink`; the `cactus` record, keyed by the cell, is
  written with it. A dry cactus says "Dry". The straw wears one use a sip
  (`wear.straw_uses`, under `straw` in the `wear` record); when it breaks it
  is used up (one straw leaves the stack, the next is new), since a straw is
  a stack of goods and not a slot's single tool.
- **The river mouth, measured along the flow.** Brackish water is river
  water within 6 cells (6 x 2.833 m) of the sea along the river's own flow,
  as the design says: from the sip's point, step one cell downstream
  (`rivers::at`'s `upstream`, reversed) at a time; if the sea (water the
  generator did not make fresh, under the sea's level) is met within six
  steps, the water is brackish. This replaces the stand-in "a river level
  with the sea". It reads the generator and writes nothing, so no
  generator version moves.
- **The spawn near fresh water.** Only a NEW Survival world's first
  arrival (`walking::arrive_new`, a world nobody has played): after the
  usual start, if no fresh water (`fresh_water_at`) lies within 150 m, the
  search walks rings out to 3 km for the nearest fresh water, then takes
  the usual level start nearest that water, or the nearest dry land to it,
  if that is within 150 m of it; otherwise the usual start stands. An
  Explorer world, a world already played (its saved pose) and a world
  reopened never call it, so no spawn a world has ever had moves; a test
  holds both.
- **The bedroll** (decision 8, task 6.3). The right button with a bedroll in
  hand, on foot, lays it on the ground the eye is on within reach: the
  bedroll leaves the hand, and a `bedroll` record (where it lies,
  body-relative f64, and which way it faces) and the `spawn` record are
  written in one line with the hands. One bedroll is laid at a time: laying
  another takes the old one back into the pack in the same line. F on a laid
  bedroll takes it up (and clears the spawn). It is drawn as one shaped
  piece: a rolled-out wool and hide pad with a rolled head end, its normals
  smooth across the roll and the pad's long edges, textured by a 32 px hide
  and wool texture drawn by `tools/art/bedroll_texture.py` (manifest row),
  sampled nearest, lit by the field as the ground. Death wakes the player
  at it.
- **The dropped bag** (task 4.2). The card at the feet becomes a standing
  icon: a dropped item lying in the world is an icon (CLAUDE.md), so the bag
  is the pack's own icon, a pack sack drawn at 16 px by
  `tools/gen_item_icons.py`, on a card twice a drop's size that stands
  upright on the ground and turns to the eye, lit by the field. On the map
  every bag lying in the world has a marker: a pack icon in the player's
  colour beside the waypoints (`MapMarker::Bag`), the newest two shown,
  drawn over the player's arrow and standing on its point as a pin does, so
  a bag at the feet is not hidden under the arrow (round 2).
- **Help text.** The `drink` mission's help: "Press F at a river or lake.
  Sea water is salt."

## Weapon repair (2026-11-27)

Weapons wear as tools do (design 11, "Combat as built"), and design 11's
repair covers them the same way; this is the plan, written before the code.
Recommendations taken (ask only with screenshots).

- **What is repaired.** The thing in hand: a weapon in the hotbar's
  selected slot (`held::weapon::weapon_of`) before the tool slot's tool, as
  the swing reads them. Both repair panels (the workbench's REPAIR beside
  the workbench, the talk panel's REPAIR at a town's trader or smith) show
  a worn weapon exactly as they show a worn tool: its icon, its wear bar,
  its price.
- **At the workbench**: half the head of the recipe that makes the weapon
  (its `outputs` name the good), rounded up, as for a tool. A recipe whose
  every input is a handle good (the bow: planks and rope) has no head; its
  price is then half of every input, rounded up, so no repair is free
  (`wear::repair_inputs`, which applies the same fallback to any tool, none
  of which has such a recipe today).
- **In a town**: the weapon's row in `values.ron` (its good code) times the
  share worn, rounded up, paid from the purse; the `weapon_wear` record and
  the purse stored together.
- **Saving.** The `weapon_wear` record (schema 1, unchanged) takes the
  weapon's full count, in the same line as the hands at the workbench and
  as the purse in town. A save without the record reads full, as before.
- **Words.** "Repaired {tool}" names the weapon by its good's name; no new
  locale key.

## The bot run (task 6.4, 2026-11-27)

The bot is the showcase bot (`step-videos`, `desktop/showcase.rs`): it plays
`assets/showcase/phase-4-survival.ron` through the player's own inputs and
logs `mission done: <id>` as each mission completes. What it needed, written
before the code (recommendations taken, ask only with screenshots):

- **A Survival world.** The shot list's `survival: true` makes the
  showcase's new world a Survival one (`saves::create_in` with
  `WorldMode::Survival`, or a memory-only world with that mode), so the
  missions, the recipe book and the bars are Survival's from the start.
- **The trunk** is the phase-1 trunk's shots to "Make a fire", at the same
  start (a pasture with the sea near).
- **`Path(branch)`**: the Missions screen (opened by the fire, or with O),
  the picker up (from its Paths plaque if not), the path's card pressed as
  the pointer presses a control, the screen shut. A player's clicks, no
  state set.
- **`Empty`** and **`Drink(n)`**: bare hands and an empty hotbar slot by its
  number key, then F at the water ahead, a sip at a time.
- **`Hunt(species, until)`**: the weapon in hand, the nearest wild animal of
  the kinds named walked up to and looked at, the left button held so the
  swing lands on it; a kill is struck again where it lies to dress it, and
  its drops are walked over. The bot reads where animals are, and whether a
  kill lies dressed, from the yard as a player sees them (`husbandry::Seen`
  gains `dead` and `dressed`).
- **The order** is design 18's: the trunk, Eat and drink (the drink, the
  straw), Hunting (the spear, the hunt, cooked meat), Shelter and weather
  (the first night, the clock sped and captioned), In the water (the long
  swim). The rest of the order (the still, the cactus, the bow, the long
  shot, fishing, farming, the smelt, the torch's relight) is left for later
  runs.
- **Found by the run: the pack's Craft list in a Survival world.** The
  list is built when the pack is first spawned, from the recipe book as it
  was then (Explorer's: a world's mode is applied to the book a frame
  later), so a Survival world's pack listed only Explorer's hand recipes
  (no straw, spear, arrows, hats or bedroll), and a row's press named the
  wrong recipe, since a row is the hands' k-th recipe of the book as it is
  now. Fix: the list's rows are rebuilt whenever the hands' recipes change
  (`craft::rebuild_hand_list`); the list keeps its height and scrolls.
- **In the cloud** the run renders on lavapipe (no GPU) at a reduced window
  (`PBD_WINDOW=960x600`, `--render-scale 50`) about one frame a second; the
  bot's clock steps at most 0.1 s a frame, so a run takes many times its
  game time. Its stills say so.

### Run 4 (2026-11-30): the bot's fixes, and checkpoints

Run 3 (`docs/screenshots/2026-11-29-survival-bot-3/`) stalled in a pit, hunted
with soil in hand and never closed on an animal. Fixed in the bot
(`desktop/showcase.rs`, recommendations taken, ask only with screenshots),
each with a unit test where it is pure:

- **Pit escape** never repeats a plan: a one-block rim with room over it is
  jumped first; each give-up after 90 s takes the next exit cell
  (`pit_exit_choice`) and walks away 90, 180, 270 degrees round
  (`pit_leave_turn`) for eight seconds before trying again.
- **The hunt** re-selects its weapon before every approach and stroke (a
  climb out's block select was taking the slot; the game's pickups were not:
  `Slots::give` fills the first empty slot, never the selected one). It
  strikes only near the animal, so a planned dig on the way is the tool's on
  its own button; runs straight at a live animal within 16 m while not held
  (`hunt_chases`), sprinting past 6 m; a panel left up past 8 s is shut.
- **`Dive(s)`** swims out to three metres of water and lets every key go
  (the game has no dive key: a swimmer sinks unless the jump is held), until
  the death; **`Revive`** sinks onto a bag on a sea floor and swims to shore
  after; **`SwimOut(m)`** swims away from the shore. The long swim is
  `Swim("reef")`: open water from the shore out to the nearest reef.
- **Far stations**: a campfire or bench far off and short of what a new one
  takes gathers it (stone dug, logs chopped) and makes one where it is; a
  chest made for junk gets planks enough for the bench and the chest.
- **Checkpoints** (owner, 2026-11-30: "You also shouldn't have to start from
  scratch every time. Save checkpoints"): a showcase playing `--world <w>`
  copies the world to `<w>-ckpt-<next shot>` after each passed shot, and
  `--world <that> --showcase-from <n>` resumes it at the saved place and
  clock (`Launch::resume_checkpoint`).
- **The heat, the still and the drown** have a second shot list,
  `phase-4-survival-kit` (with `--survival-kit`), starting in Tahal's desert.

### Run 5 (2026-11-30): repair, the still, a jump that hurt

Shots and the README in `docs/screenshots/2026-11-30-survival-bot-5/`.
Written up before each code change (recommendations taken, ask only with
screenshots):

- **A standing jump hurt in low gravity (game bug).** Walking about on the
  trunk's start, every jump took `SURVIVAL hit Fall for 0.8`. The jump is
  12 m/s on every body, and a jump comes down at the speed it went up; the
  safe speed is `sqrt(2 g 3.5 m)`, which is under 12 m/s on any body below
  about 0.82 g (13.2 m/s at 1 g; the start's body reads about 20 m/s^2,
  11.8 m/s). Fix: a landing no faster than the walker's own jump speed plus
  0.3 m/s never hurts (`fall::fall_damage` takes the jump speed; the tick
  passes `WalkingConfig::jump_speed`). Falls past a jump's own speed are
  judged as before. `fall::tests::a_standing_jump_never_hurts_in_low_gravity`.
  **Run 6 found it was not enough:** the trunk run still logged
  `SURVIVAL hit Fall for 0.8` a dozen times in its first minutes, each a
  bot jump landing a few tenths of a metre lower than it left (12.5 m/s
  against 12.3 allowed). Fix: a jump (the feet rose more than 0.2 m above
  the takeoff) is judged on the drop below its takeoff, not from its apex
  (`fall::judged_drop`; the tick keeps the takeoff radius). Jumping off a
  real ledge still hurts by how far below the takeoff it lands.
  `fall::tests::a_jump_landing_a_little_lower_never_hurts_in_low_gravity`.
- **Bot: `Repair`** walks to the nearest workbench with the worn tool in
  hand, F, presses the REPAIR plaque (`BenchRepairPlaque`, through the
  same pointer press as every panel control), shuts it. **`UseAt(block)`**
  walks to a placed block (the still), looks at it and presses F.
- **Bot: a full pack of kit with no junk** looped its clearing for minutes
  (the hotbar swap with nothing to swap); the clearing now stops when no
  junk is left, and drops from the pack itself after two swaps.
- **An empty bucket would not fill from a bank above the sea (game bug).**
  With no ground in reach the click had no target, so the bucket never
  filled though water lay inside reach. Fix: when the empty bucket is held
  and the ray finds no solid ground, it marches again treating water as a
  stop, the same rule the bucket's own fill march uses
  (`digging::dig_and_place`).
- `--survival-kit` carries a bucket for the still (a test instrument).
- New shot lists: `phase-4-survival-rest` (wear, repair, the still),
  `phase-4-survival-cold` (tundra at dusk), `phase-4-survival-heat` (a
  desert at 13:30 on day 172).

### Open for the owner after run 6 (2026-11-30): heat, cold, the shovel icon

Measured with `SURVIVAL_FEEL` (every 10 s) on the desktop, shots in
`docs/screenshots/2026-11-30-survival-bot-5/`. Climate and the art are
the owner's call; nothing was changed.

- **Heat stroke is out of reach in normal play.** The config needs a feel
  of at least 34.3 C to make the body hot (38 C) and 51 C (41 C with the
  water bar under 15) for a heat stroke (40 C). Measured:
  - `phase-4-survival-heat` (the `desert` spawn, 24.1 S 3.0 W, 66-72 m
    elevation, on the ground, 13:30), day 172 (its winter) and day 355
    (its summer): air 12.6-13.7 C, sun up to 733 W/m2, humidity
    0.31-0.56, feel 12.6-18.0 C, body 37.00 C throughout, sprinting 60 s
    included (`20-heat-desert-midday.png`).
  - Run 4, Tahal (1.7 S 1.3 W, 15.9 m, noon): body 37.0 C after 150 s in
    the sun.
  - The trunk's start (11.5 S 25.0 W, about 5 m) at midday: air 23 C, feel
    25.6 C.
  The generated desert air never reaches the 34 C the body needs, so heat,
  exhaustion and stroke never happen. Options: warmer desert air, a lower
  comfort top (26 C) or hot target, or a stronger sun term (6 C at
  1000 W/m2). Recommendation for the survey with these shots: raise the
  desert's afternoon air to 35-45 C in a new generator version (saves keep
  theirs), since a desert at 13 C is the odd number, not the body model.
- **Cold barely bites on the tundra at dusk.** `phase-4-survival-cold`
  (the `tundra` spawn, 64.6 S 28.4 E, 58.6 m, 1.6 m above ground on a
  branch, 18:00 to 18:10): air 8.2-8.4 C, feel 7.7-8.7 C, body 36.94 ->
  36.84 C in ten minutes (`21-cold-tundra-dusk.png`). The body is cool at
  36 C, which needs a feel of 0 C or less; cold (35.5 C) needs -5 C and
  hypothermia (34.5 C) -15 C. Wet and in water (-5 C, -4 C) and wind are
  the only ways under it here. Same question as the heat: the tundra's air,
  or `cold_c_per_c` (0.10).
- **The shovel's icon: closed (owner, 2026-12-01: "I didn't have problems
  with how weapons look. That's a you problem").** Not an open item.
- **The soft landing was not staged in the game.** `--height` needs
  `--fly`, and no bot act climbs above deep water. The rule (water 2 layers
  or deeper cancels a fall) is pinned by
  `fall::tests::a_fall_into_deep_water_does_not_hurt`; staging it (a pillar
  in the sea, then a step off) is left for the desktop's next run.

### Run 6 measurements left open (2026-11-30)

- **The path picker's main-thread cost is Bevy's text and layout.**
  `perf-picker-swim` on `bot6-ckpt-9` with the `system-times` build
  (desktop, RTX 3070, 1440x900, fast profile, 11.5 S 25.1 W): standing in
  play, `ui_layout_system` about 0.9 ms and `measure_text_system` under
  0.1 ms a frame; with the picker up over the mission tree,
  `measure_text_system` 3.9-5.6 ms, `ui_layout_system` 3.4-4.5 ms and
  `text_system` 1.6 ms, every frame. `path_picker::paint` and
  `mission_tree::relayout` write only on a change, so the per-frame
  re-measure is not found yet; the next step is a change-detection probe
  (`Changed<Text>`/`Changed<Node>` counts per frame under the picker).
  Not fixed this run, so no before/after.
- **The bot cannot cook at a campfire in a pit** (trunk shot 15, 13.07 S
  25.15 W, 20.9 m, in a dug pit): it stands 1.5 m from the fire with the
  ray on the soil beside it (`aim Soil`, no F prompt) and retries for
  minutes. Bot issue, open; the body read 38.0 C beside the fire, the only
  "hot" seen in any run.

### Run 7 (2026-11-30): the picker's text, the hole by the fire, the desert's day

Shots and the README in `docs/screenshots/2026-11-30-survival-bot-7/`.
Measured first, each finding written here before its change
(performance needs no permission; the rest recommendations taken, ask
only with screenshots):

- **The path picker's 9-12 ms was the mission tree's text written every
  frame (perf).** A change probe in the `system-times` build
  (`cpu_times::system_times::count_ui_changes`, logged as `UI_CHANGES`:
  entities per frame with a changed `Text`, `TextFont`, `Node`,
  `ContentSize`, `ImageNode`... named by their first component of ours)
  showed, with the picker up, `Text`, `TextColor` and `ContentSize`
  changed on every card's title, sub, objectives and detail: about 330
  texts a frame. `mission_tree::paint` runs whenever `Missions` is
  touched (every frame in play) and its `set_text` compared before
  writing but took `&mut Text`, so passing the query's `Mut` through
  `DerefMut` marked each text changed anyway; Bevy then measured, laid
  out and re-shaped them all. Fix: `set_text` takes the `Mut` and writes
  only on a difference. The same probe found every hotbar and pack icon
  (`SlotIcon`, 124 a frame) and the bench's wells (`WellIcon`, 80) marked
  changed every frame in play by `slots::paint_icon` writing its fields
  unconditionally, and the survival HUD's bar fills, breath bubbles,
  heat warning and line written each frame; all now write only on a
  change. The picture is the same: only writes of equal values are
  skipped.
  Before and after in one sitting (desktop, RTX 3070, 1440x900, fast
  profile with `system-times`, `perf-picker-swim` on `bot7-ckpt-9`,
  11.5 S 25.1 W): picker up, frame p50 31.9 -> 16.5 ms, p99 38.7 ->
  22.4 ms, main thread p50 23.8 -> 13.8 ms; `measure_text_system`
  5.1-5.4 -> under 0.1 ms, `text_system` 1.5 -> under 0.1 ms,
  `ui_layout_system` 4.0-4.2 -> 2.3-2.5 ms. Standing in play and the
  swim unchanged within the spread (p50 16.6 ms, vsync). The swim's
  58 ms spike of run 6 did not recur (max 36.7 before, 31.8 after); the
  main thread's 25-28 ms frames every 10 s in play are open, named by
  `SYSTEM_WORST` (now listing calls over 8 ms) in the trunk run's log.
- **The bot could not cook at a campfire beside its hole** (run 6's
  stall): the aim at the fire's ground missed from the hole, and the walk
  back in and the same aim looped. A miss now tries the next way in
  (`station_retry`): another aim point, then backing off to 3.5 m, then
  climbing out until level with the fire's ground.
- **The bot hunted from a ravine for minutes**: its quarry 5 m off and
  2 m up, the weapon select and the walk's way out took the slot in turn.
  A hunt more than 1.4 m below a quarry within 10 m now builds up first
  (`hunt_climbs`), and the climb takes dry grass and sand as well as dirt.
- **The desert at 13 C was the shot list's day, not the climate.** The
  year is 100 days (`daylight::YEAR_DAYS`) and day 0 is the summer
  solstice of the compass's south; runs 5 and 6 used Earth's day numbers,
  355 and 172, which put the sun north of the equator, the desert's
  winter. `phase-4-survival-heat` now plays day 100;
  `daylight::tests::the_southern_summer_is_day_zero_of_every_hundred`.
  Measured again on day 100 (24.12 S 2.96 W, 65.6 m, from 13:30): sun
  818-825 W/m2 (733 on day 355), air still 14.2-14.6 C, feel 19.1-19.5 C,
  body 37.00 C. No bug in the season, hemisphere or hour: the desert is
  cool in the atmosphere as designed, and heat stays the owner's
  question (run 6's open item).
- **Ordinary jumps no longer hurt** (run 6's `fall::judged_drop`): the
  trunk's first 15 shots logged three `SURVIVAL hit Fall`, each a walk
  off a 2-5 m ledge, none a jump on flat ground or a small step.
- **A fall was judged across a move by the game (game bug).** Woken
  after drowning, the walker was put at the spawn before its ground had
  loaded, lifted out of it and judged a 7 m fall (`SURVIVAL hit Fall for
  22.1`). Fix: a frame whose radius moves by more than the body's own
  speed along up could carry it (plus a metre) carries no fall across
  (`fall::moved_not_fell`, `fall::tests::a_move_by_the_game_is_not_a_fall`).
- **Cook meat stayed open**: six resumes in the same world left the bot in
  holes beside two campfires, the last aim on the block under the fire's
  dug-out ground. The shot was skipped and shots 16-22 passed to the end.
- **The soft landing is staged but not yet judged**: `Pillar(n)` and
  `Leap` acts and a `SURVIVAL_LANDING` log line; the pillar stands, the
  leap landed in shallows after the bot's own rescue moved it.

### Run 8 (2026-11-30): spared stations, a start past the intro, repo checkpoints

Shots and the README in `docs/screenshots/2026-11-30-survival-bot-8/`.
Recommendations taken (ask only with screenshots) unless marked as the owner's:

- **The bot never digs round a placed station.** Run 7's holes beside the
  campfire came from the walk's fallbacks (dig through, up and out) and the
  climb. Every dig stroke whose hit lies within 5 m across the ground of a
  campfire, workbench or forge, and less than a cell over its floor, is
  dropped (`showcase::spare_stations`, `station_spares`; the station's own
  cell is still taken, a block over the head in a hole still dug). A
  station not reached in 45 s is replaced: a fresh one made and placed
  where the bot stands. Test: `the_ground_round_a_station_is_spared`.
  Cook meat passed on the first try (from-fire shot 8).
- **A start past the intro (owner: "the first few missions are intro
  missions NOT related to actual SURVIVAL mechanics").** `--intro-done`
  marks "Make a fire" done on joining a world (its parents close with it,
  the picker opens) and gives the intro's results: stone axe, shovel and
  pickaxe recorded in the save's hand, a workbench and a campfire in the
  pack (`missions::IntroDone`, `survival_kit::give_intro`; test
  `the_intro_is_marked_done_once`). `phase-4-survival-from-fire` plays the
  trunk from the picker, the bench and fire set down by the bot's input.
- **Checkpoints live in the repository (owner: "SAVE THEM IN THE GOD DAMN
  REPO").** `assets/checkpoints/survival/<step>/`, about 2 MB each, one
  after the intro and one before each survival step reached, overwritten
  by newer passes; copied to `saves/` to resume. Listed in the README.
- **The soft landing is staged, not yet judged.** `DeepShore` finds a beach
  cell 0.3-3 m over the sea with water over two layers deep the next cell
  out (one sample every 2 m round each ring); `StepOff` walks off a pillar
  without a jump or a run, with no rescue while the pillar stands. The
  walks to the shore stalled or ended on a bank and the pillar was begun on
  a ledge, so no water landing was judged. Dry landings seen on the way:
  4 m hurt 2.3-12.3, 5 m 9.5, 7 m 22.2, under 3 m none.
- **The 25-28 ms main-thread frames (perf, measured, not fixed).** A
  `SYSTEM_SLOW` probe (every system call over 12 ms, with its time) in the
  `system-times` build over a 6-minute walk on the coast (12.4 S 22.5 W):
  after the loading burst, the only call over 12 ms on the slow frames was
  the instrument's own `system_times::report` (16.5 ms every 30 s). The
  slow frames (20-28 ms main, at 3-5 s intervals, not a clean 10 s) are
  several mid-size systems together while walking: `farm::offer` and
  `fruit::offer` 1.5 ms each a frame, `glow_plants::offer` 0.9 ms (their
  eye-ray rechecks run every frame the eye moves), with
  `count_ui_changes` 1.5 ms of probe. `SURVIVAL_FEEL` is one log line every
  10 s and is not among them. No change made, so no before/after; the next
  step is the offers' rechecks while walking.
- **Clippy on the new toolchain** (`pbd-core`): `as_chunks` for constant
  chunks, `fill` for a slice, one `allow` with a reason on
  `farming::plant`'s eight inputs.

### Run 9 (2026-11-30): the straw, the swim and the dive from checkpoints; the offers' scans

Shots and the README in `docs/screenshots/2026-11-30-survival-bot-9/`.
Recommendations taken (ask only with screenshots):

- **The straw's fibre loop.** Run 8's shot 4 picked up fibre with a tool
  in hand: the drink had left the bot under the lake's surface, the walk
  out dug with the shovel and pickaxe, and F with the shovel tilled the
  grass, so no fibre came and each piece was given up after 40 s. The shot
  now walks to the lake's bank first (`Fresh`), and `PickUp` puts any tool
  away before it presses F. Passed from `04-straw` (fibre, then the straw,
  in 37 s).
- **The long swim swims 100 m, not to a reef.** The mission counts 100 m
  swum; the reef 440 m off was a target the walk could not reach (it waded
  on a shallow bank, "no nearer in 30 s"). The shot is now `Shore,
  SwimOut(130)`. `SwimOut` heads for the deepest water round about (24
  ways, the height field 10-40 m out), counts only the metres the missions
  count (over a floor a metre down, the feet under the sea's level,
  `swum_here`), holds Space a third of each second as `Swim` does (held
  all the time it lifted the feet out of the counted water), and turns
  toward deeper water after 5 s without a swum metre (it ran aground on a
  bank across a bay at 89 m). Passed from `13-long-swim` in 35 s.
- **The dive goes to deep water first.** A dive begun with dry feet or over
  water less than 2 m deep (a resume from a checkpoint on land, or a swim
  that ended in the shallows) queues `Shore, SwimOut(30)` before it lets
  go, at most twice (`dive_needs_sea`); a diver still within 1.6 m of the
  top after 8 s swims on toward deeper water (it floated 1.1 m under for
  minutes on a shelf). The shot ends on the mission (`until:
  ["hold-breath"]`): after the drowning the dive's own death count had
  reset and it ran its full 400 s. Passed from `14-hold-breath` in 43 s,
  and wake-and-fetch after it.
- **Checkpoints carry their edits.** A global `*.log` ignore kept every
  checkpoint's `edits.v1.log` (the bench and fire set down, the ground
  dug) out of the repository; `.gitignore` now lets them in and
  `.gitattributes` keeps the checkpoints byte for byte (`-text`).
- **A fall into water was always judged as no depth (a game bug, fixed).**
  The landing read `WaterState::depth`, the water over the feet, which on
  the frame a falling body first gets wet is a few centimetres: every
  water landing logged `depth_layers: 0` and hurt as ground. Design 3
  means the water's depth at the landing: `Sea::depth_to_bed` steps down
  the column from the feet to the first solid layer (the height field's
  floor off the tier) and the landing is judged by that
  (`walking::tests::the_water_is_measured_down_to_its_bed`).
  `SURVIVAL_WATER_DEPTH` logs it.
- **The soft landing is still not judged in deep water.** From
  `landing-03-deep-shore` the falls (bank 4.8 m plus a pillar, stepped off
  at a run, which StepOff now holds so the body clears the shallow cell
  next to the pillar) came down in water 1.55-1.83 m to the bed, one
  layer: 10.1 m hurt 38.5, 5.0 m hurt 9.4. `DeepShore`'s "2 m deep" by
  the height field is under 2 m from the drawn sheet to the bed; it now
  asks 3.5 m at 3 and 5 m out (`DEEP_SHORE_M`), and no such shore lies
  within 600 m of 12.40 S 22.55 W. A bank up to 10 m over the sea now
  counts as a shore (the bank stands in for the pillar), and the climb
  builds with stone as well as soil and sand (the pillar stood 0 m up
  with 4 sand and 7 stone). Next: a start on a steep coast.
- **The offers' scans (perf).** Run 8 measured `farm::offer` and
  `fruit::offer` at about 1.5 ms a frame while walking and
  `glow_plants::offer` at 0.9 ms. Each recheck (every frame the eye moves)
  passed over every finest record, ~3,900, and the farm's read every
  plot's crop before asking whether it was in reach. The plan: one grid of
  the finest records by 16 m cells, built once per fine set on first use
  (`FineSet::finest_near`), which hands back, in record order, a superset
  of the records within a reach; the scans (`fruit_on_ray`,
  `tree_or_snag_on_ray`, `glow_plants::on_ray`, `clutter_on_ray`, the farm's
  wild pass) keep their own exact distance test over it, so what they find
  is unchanged; the farm tests a plot's reach before reading its crop.
  Test: `the_near_records_are_the_full_passs` (the grid's records within a
  reach are the full pass's, in order). Measured before and after in one
  sitting with one `system-times` fast exe, `PBD_NEAR_FULL_SCAN=1` giving
  the old full pass (a measurement switch only), `--walk --at 12.4029
  -22.5515 --walk-distance 900`, interleaved before, after, before, after
  (the desktop, RTX 3070, 1440x900, frames after 20 s and 5 m walked):

  | Run | `fruit::offer` | `farm::offer` | `glow_plants::offer` | main p50 | main p99 |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | before 1 (300 m) | 0.95 ms | 0.69 ms | 0.47 ms | 15.2 ms | 37.4 ms |
  | after 1 | < 0.08 ms | < 0.08 ms | < 0.08 ms | 8.7 ms | 145.5 ms |
  | before 2 | 0.79-2.24 ms | 0.65-1.91 ms | 0.40-1.16 ms | 13.2 ms | 73.7 ms |
  | after 2 | < 0.08 ms | < 0.08 ms | < 0.08 ms | 8.2 ms | 87.4 ms |

  The offers fell out of the report's top 40 systems (the 40th was
  0.077 ms). The p99 is the walk's terrain landings and loading, which
  swing run to run (the after runs walked more frames over new ground);
  the offers are not among the slow frames' systems.

## Eating in a Survival world (2026-11-27)

Found while checking why fruit gave no water: in the game, nothing eaten
reached the survival rules at all. `kitchen::eat` ran the dish's buff and
the missions' count, and never called `survival_act(Act::Eat)`, so in a
Survival world a meal filled neither food nor water. Design 4 ("Every dish
gains a `fills` value") and the hunger requirement already moved to the
specs say it does; the core rule and its tests were right, the call was
missing. And the raw foods design 12 lists (raw meat 8, fruit 6, egg 4) and
design 15's milk could not be eaten at all, because only `cooking.ron`'s
dishes are.

The plan, a fix to the design as written, not a change to it:

- **A dish eaten in Survival also fills.** After the dish's line is
  accepted, `kitchen::eat` calls `survival_act(Act::Eat(code, 1))`. Items
  carry no stars, so every meal is eaten at one star (design 4's star
  multipliers stay for when they do). Explorer is unchanged: `survival_act`
  is `None` there.
- **Raw food is eaten in Survival only.** The right button with a held good
  that is not a dish, but that `survival.ron` fills or waters (`fills` or
  `drinks.eaten`), eats one: the slot loses it in one saved line (the pack's
  line), then `Act::Eat`. No buff. In
  Explorer the same press does nothing, as today.
- **Every tree fruit is "fruit".** The tables name one `fruit` row; the
  goods are `flora::FRUIT_GOODS` (apple, pear, plum, ...; not the pine cone,
  which is wood). The core's
  `hunger::food_code` maps any of them to `fruit` before `fills` and
  `eaten_water` look it up, so each fruit fills 6 fp and 4 water without a
  row per fruit.
- Tests: `hunger::tests::every_tree_fruit_is_eaten_as_fruit` (core), and app
  tests that a dish eaten in Survival fills food, an apple fills food and
  water, raw meat is eaten only in Survival, and Explorer's meal leaves no
  bars. With them the water requirement moves to `openspec/specs`.

## Thin air on foot (2026-11-27)

The core spends suit air whenever `Conditions.thin_air` is set, but the
game never set it, so the breath requirement stayed in the change. Today
every walkable body is the home planet, whose air is always open: on foot
the only thin air design 5 can mean is "very high altitude".

- **`suit_air.thin_above_m`, 600 m** (recommendation taken, ask only with
  screenshots): the height above the body's mean radius past which the air
  is too thin on foot. The highest summits stand about 150 m and the sky
  shell's top is 960 m (1.2 R of 4,800 m), so only a tower built very high,
  or a walk out of a craft high up, reaches it. It is a validated number in
  `survival.ron`.
- **The tick reads it.** `pbd_app::survival::thin_air_at(radius_m)`
  compares the walker's radius (`SimOrigin::radius_at`, `f64`) with the
  planet's mean radius plus the ceiling; the tick sets
  `conditions.thin_air` from it while walking. A cabin still wins.
- An airless body is thin everywhere, and comes with the first one the
  player can walk on (none today).
- Tests: `breath::tests::thin_above_the_ceiling_only` (core),
  `pbd_app::survival::tests::{high_up_the_air_is_thin, thin_air_spends_the_suit_then_health}`.
  With them the breath requirement moves to `openspec/specs`.

## A fall is no faster than its height allows (2026-11-27)

The bot run died once while digging, with no cause logged. The tick takes
a fall's impact speed as the fastest downward velocity seen while airborne,
and a physics push (the walker shoved out of a cell that was just dug or
built, a rebase, a contact resolved after a long frame) can give one frame
a downward velocity no fall of that height could reach. Nothing measured
it; this guards against it, written up before the code.

- **The impact speed is capped by the drop.** While airborne the tick keeps
  the highest radius the feet reached (`SimOrigin::radius_at`, `f64`); on
  landing the drop is that minus the landing radius, and the speed used is
  `min(peak, 1.1 * sqrt(2 g drop) + 0.5 m/s)` (`fall::bounded_impact`). A
  real fall is never cut: free fall reaches exactly `sqrt(2 g h)`, and the
  10% and 0.5 m/s cover a frame's sampling. A drop of nothing hurts no one.
- **No gravity, no fall damage.** The tick read 0 gravity when the scene
  had none, which makes the safe speed 0 and any landing hurt.
  `fall_damage` takes no damage below 0.1 m/s^2.
- Tests: `fall::tests::{a_spike_is_capped_by_the_height_fallen, a_real_fall_is_not_cut, no_gravity_no_fall_damage}`.
  Whether this was the bot's death is for the desktop's playtest: the cause
  is now logged (`SURVIVAL hit`).

## Questions for the owner (with screenshots), 2026-11-26: answered

Asked only where there is something to look at (CLAUDE.md, "Ask only with
screenshots"); each recommendation is built into the mockup while the
question is open. Screenshots in `docs/screenshots/survival-mode/mockup/`.
To go into the survey (`docs/design/survey.html`) when the pages are
published.

| Id | Question | Options | Recommendation | Screenshots |
| --- | --- | --- | --- | --- |
| G6 | The stamina and food curve: a normal day eats about 1.1 bars of food, a minute's sprint 6.3 | as drawn; gentler (half the effort's food); harsher (half again) | as drawn: sprinting costs about four times walking, and three or four meals a day | `stamina-sprint.png`, `stamina-swim.png`, `stamina-day.png` |
| G7 | The survival HUD: four short bars and a thermometer above the hotbar | as drawn; a vertical stack at the left edge; bars only when not full | as drawn: one glance beside the hotbar, Explorer unchanged | `hud-day-fine.png`, `hud-night-fine.png`, `hud-day-hot.png`, `hud-night-cold.png`, `hud-night-winded.png`, `hud-day-worn.png` |
| G8 | Heat stroke and passing out: the edge warms, then the view fades for 30 s | as drawn; no pass-out, health only | as drawn: the owner asked for passing out, and it is telegraphed from 38 C | `hud-day-stroke.png`, `hud-day-hot.png` |
| G10 | The weapons' looks: stone spear, bow and arrow, bronze hunting axe, bronze sword | approve for the animation step; change a look | approve, then the held models and swings go through the `animation` skill (M36) | `weapons-day-all.png`, `weapons-night-all.png`, `weapons-day-spear.png`, `weapons-day-bow.png`, `weapons-day-axe.png`, `weapons-day-sword.png` |
| G11 | Where the Survival branch hangs: off "Open the pack" (answered, then superseded 2026-11-27: off "Make a fire", as paths) | off the pack; off "Make a fire" | off the pack: water empties first, so drinking is taught first | `m33-survival-fit.png`, `m33-survival-hunt.png`, `m33-survival-hunting.png`, `m33-survival-heat.png` |

(G9 is `wildfire`'s.)

**Answered by the owner, 2026-11-26** (the survey's "Already decided"):

| Id | The owner's answer | Where it went |
| --- | --- | --- |
| G6 | no option picked; "Some sort of js animation would be nice to see this in action. Add an expand button to lazy load" | the numbers stay as drawn; the Stamina tab's animation behind Expand (design 12) |
| G7 | "a vertical stack at the left edge"; "Don't need to show food or water till it's 50% or lower. You can check in pack these stats at any time..if stats are full hide them." | design 9: the left stack, full bars hidden, hunger and water from 50%, the pack's stats panel |
| G8 | as drawn; "Just show stroke warning above hot bar. See G 7 for data" | design 9 and 14: the warning above the hotbar |
| G10 | approved as drawn, for the animation step | design 16 |
| G11 | "Off Open the pack"; "Go right into survival after pack is opened (if survival mode is active)" | **superseded 2026-11-27** by the owner's "Survival: consist of the starter tree today then (in the game) then branch off to all survival stuff like eating and drinking, hunting etc." and "after making a fire present players with the tree and show them options on what branch to take": design 18 now opens the survival paths at "Make a fire", with the path picker |

**Recommendations taken (ask only with screenshots)**, not the owner's own
words: every number in design 12 to 17 and 20; tool work spends no stamina;
cold hurts but never knocks the player down; a winded swimmer floats; two
worn slots (hat, cloak) that are not armour; drinking by hand at fresh water;
the straw from 2 fibre with 30 sips; no hunting, weapons or worn slots in
Explorer; kept and bought animals cannot be struck (butchering a follow-up);
a kill's hide needs dressing; herds back after 3 world days; the survival
paths as branches of the starter tree, not a third tree; rewards as unlocks,
the bedroll as its payoff; (2026-11-27) the picker opening on its own at the
fire, the paths not taken staying open, the waiting path's card, Explorer
without a picker, the spear's recipe open from the start, the still, the
"Thirsty" warning before the fire, the other ways to tell salt water, and
the spawn near fresh water; and, after G7 and G8, health and stamina hidden only
when full, the thermometer shown only outside fine (36 to 38 C), the stroke
warning from heat exhaustion (39.5 C), and the pack's stats panel holding
the worn slots.

## Risks / Trade-offs

- **Wear can feel like a chore.** That is why missed swings and abandoned digs are free, why a broken tool is kept and can be repaired, and why the numbers live in one file.

- **It reverses a decision the owner made with screenshots** (`cooking` Q1),
  but only in Survival. Explorer keeps it. The owner sees both on the HUD
  mockup.
- **Predators that hunt can make the night a chore.** That is why every
  attack is warned first, why they flee when hurt, and why the tuning lives
  in one file the owner can play with.
- **Fall damage depends on the walker reporting impact speed correctly** in
  the floating origin, on every body. A test lands on the home planet and on a
  lower-gravity body.
- **Stamina could tax the calm loop.** That is why tool work spends none,
  why the bar is slow ("slowly" is the owner's word), why a winded swimmer
  floats, and why the whole curve is on the mockup's sliders for the owner
  to feel before a number is built.
- **Heat stroke can feel like a sudden loss.** It is telegraphed from 38 C
  (the thermometer, its trend and its cause), water holds it off entirely,
  and passing out lasts 30 s with the pack kept.
- **Body temperature reads the atmosphere at the player.** That is a CPU
  sample of a saved, deterministic model the server already runs, so it
  needs no new authority; the shade test is a short CPU march, never a GPU
  read (CLAUDE.md, "Architecture and authority").
- **Fighting townsfolk needs `townsfolk`** (phase 3) to have reputation and
  guards. Phase 4 comes after it, so it will.

### Run 10 (2026-11-30): the soft landing in deep water; an edit's copies of the fine set

Shots and the README in `docs/screenshots/2026-11-30-survival-bot-10/`.
Recommendations taken (ask only with screenshots):

- **A deep shore found offline.** No shore within 600 m of 12.40 S
  22.55 W had water 3.5 m deep by the height field. The `pbd-core` test
  `deep_shore_finder` (ignored; run by hand) scans the planet on a 12 m grid
  for a dry bank 0.3-10 m over the sea with the height field under -2.5 m
  3-8 m out and to both sides. One bank was found, 1.3 km off: 28.04,
  -23.07 (frame degrees), 9 m over water three layers deep. A survey of
  every dry cell found the sea within 5 m of land never deeper than 4 m,
  so a coast deeper than that close in does not exist on this planet.
  `landing-03-deep-shore` now stands on that bank (its `world.ron`
  position moved there; nothing else changed) and the showcase starts there.
- **The water's depth was read short twice (a game bug, fixed).**
  `Sea::depth_to_bed` measured from the drawn sheet, which the water pass
  draws `depth_offset_m` (0.4 m) under the sea's level, and to the feet
  less a whole number of steps rather than the solid layer's top, so it was
  up to half a layer off either way. Water two layers deep read 1.55-1.83 m,
  one layer, and hurt as ground. It is now counted from the water's cells'
  top (the sea's level where the surface is the sheet, a pool's own level
  otherwise) to the top of the first solid layer, with a whisker so exactly
  two layers is two (`walking::tests::the_water_is_measured_down_to_its_bed`,
  `the_seas_depth_is_counted_from_its_level_not_the_drawn_sheet`).
  `DEEP_SHORE_M` is 2.5 (a height of -3, three layers). The layer count
  also divided by the walker's step height (`column::STEP_M`, 1.05 m), not
  the layer (`ELEVATION_STEP`, 1 m), so 2.0 m read as one layer; it divides
  by the layer now.
- **Soft landing passed.** From the bank: 7.1 m into 2 layers hurt 0, 8.0 m
  into 2 layers hurt 0, 11.3 m into 3 layers hurt 0. Before the fix, the
  same 7.1 m into water then read as 1 layer hurt 22.2. Dry ground this
  run: 3.0-3.9 m hurt 0-0.4, 4.0 m 2.2, 5.0 m 9.5 (run 9: 7 m 22.2, 8 m
  21.6-38.7). The dry same-height step-off from a pillar on the bank did not
  fall in the shot's 3 s and is still owed.
- **Shot order.** Dry first, then the water: after the fall into the sea
  the dry shot had to climb the 9 m bank and tunnelled up through its stone
  until the pickaxe wore out.
- **"Too hard to dig by hand" with a pickaxe drawn (the owner's shot).**
  The run's log: "SURVIVAL the Pickaxe broke" at 18:44:18 while the bot dug
  a stair up through the bank (cell 658117700, layer 156); from 18:45:33 it
  aimed at 658117701/159 with the pickaxe in the slot and got "TOO HARD TO
  DIG BY HAND". The hands were right: a station on the hotbar with a
  pickaxe in the slot digs with the pickaxe
  (`a_station_on_the_hotbar_and_a_pickaxe_in_the_slot_dig_stone_with_the_pickaxe`).
  A broken tool digs as hands, and the message said "by hand". It now says
  "Pickaxe is broken" (`a_broken_tool_is_named_not_digging_by_hand`). The
  owner then asked for a broken tool to leave the slot for the pack, which
  replaces this message (next item, below).
- **The F3 graph** sits on the right, a third of the way down, clear of the
  missions panel (a dev overlay only).
- **Perf: an edit or a water tick copied the whole fine set.** Run 9's
  87-145 ms p99 frames on the coast walk were measured with the
  `system-times` build: every `dig_and_place` spike over 12 ms (25-35 ms)
  was a block the walk dug, with a `tick_water` spike (15-20 ms) after it.
  The debug "edit cost" line split it: a copy of the set 8.7-9.6 ms
  (`(*fine.set).clone()`, all four levels' records to write the finest
  one), and the contact tier's own copy of the finest records 5.6-7.0 ms.
  The water tick paid the same two (`TICK_PARTS` clone 8.8-12.3, contact
  6.0-7.1). The cut, the picture unchanged: the levels are shared
  (`Arc<Vec<GpuCell>>`, written through `Arc::make_mut`, so only a written
  level is copied), the contact tier reads the set's finest records and
  neighbour table in place instead of copying them, and the near grid of
  run 9 is built on the set's own task and shared. One sitting, one
  scenario (`--walk --at 12.4029 -22.5515 --walk-distance 900`, 120 s),
  before exe then after, the desktop (RTX 3070), fast profile with
  `system-times`:

  | | edit: clone | edit: contact | edit total | tick: clone | tick: contact | `tick_water` over 12 ms |
  | --- | ---: | ---: | ---: | ---: | ---: | --- |
  | before | 8.7-9.6 ms | 5.6-7.0 ms | 15.2-18.0 ms | 8.8-12.3 ms | 6.0-7.1 ms | yes (19.5 ms) |
  | after | 3.0-3.1 ms | 4.3-5.4 ms | 11.6-11.8 ms | 2.0-3.2 ms | 3.7-4.1 ms | none |

  `dig_and_place` on a dug block is still 27-28 ms (34 before); what remains
  after the edit (the drops and the set's swap) is the next to measure.

### Run 11 (2026-11-30): the dry step-off; a broken tool with a full pack; the server's worms

The shots and their README are in `docs/screenshots/2026-11-30-survival-bot-11/`. Recommendations
taken (ask only with screenshots):

- **The dry fall from the landing checkpoint.** In run 10 the step-off from
  the pillar ended after a fixed 3 s. `StepOff` now keeps walking until it
  sees the drop. It counts a fall once the feet are 2 m down, stops pressing
  keys after that, and finishes once the feet have gone no lower for a second.
  It fails if nothing drops in 15 s. Each step-off logs its fall. `StepOff("land")`
  now picks, out of twelve directions, the one whose generated ground 3 m out
  is lowest while still above the sea. Straight inland, the ground rose:
  8 blocks gave 4.7 m and 12 blocks gave 3.8 m. From `landing-03-deep-shore`,
  with the same pillar of 8 (8.4 m up):

  | Fall | Total fall | Judged drop | Impact | Hurt |
  | --- | ---: | ---: | ---: | ---: |
  | Off the pillar, onto dry ground | 8.7 m | 5.0 m | 17.9 m/s | 20.3 |
  | Off the bank into 3 layers of water | 12.0 m | 10.5 m | 22.1 m/s | 0 |
  | (run 10) into 2 layers / 2 layers / 3 layers | | 7.1 / 8.0 / 11.3 m | | 0 / 0 / 0 |
  | (this run, other passes) into 2 layers | | 14.3 / 18.0 m | 28.8 / 29.6 m/s | 0 / 0 |

  The dry drop came in two parts. The walker landed 5.0 m down, took 20.3
  damage, and then went down the bank's slope another 3.7 m without a landing.
  So 5 m onto dry ground hurts badly, and any drop into water two layers deep
  or more hurts nothing.
  One pass that chose a different direction logged no landing at all for a
  3.6 m drop. A check that counts feet sinking faster than 4 m/s while the
  walker reads as standing caught one frame of that, but did not change the
  judged drop. It was taken out again because nothing showed it was the
  cause. That pass is left open.
- **A broken tool with a full pack** (design 11). `sweep_broken`, given the
  feet and the world time, takes a worn-out tool or weapon that has no room
  in the pack out of its slot and drops its broken item at the feet. The
  drop is written with the slots (`record_toss`) and added to the live drops.
  `pbd_core::survival::broken::break_to_ground` takes it out of the slot. Test:
  `a_broken_tool_with_a_full_pack_drops_at_the_feet`. It has not been played
  in the game. Like any drop, it goes after `drops::LIFE_S` (300 s) if
  nobody picks it up.
- **Perf: what was left of a dug block's cost.** The edit is now timed in
  parts by an instrument, `PBD_EDIT_COST=1`, which logs an `info!` line per
  edit. The old `debug!` line is compiled out of the fast build. On run 10's
  build, the server's decision (`decide`) took 7-8.6 ms of a 14-16 ms edit. The server
  gathered the worms for each dug column with `worms::gather`, which scans
  the whole lattice. The cut, with the same picture: the server keeps one
  worm region, 240 m wide (`WORM_REGION_M`). A new system,
  `warm_server_worms`, gathers it on the async pool when the walker leaves
  the middle quarter. A column inside half the region's width reads the
  region's worms, and any other column still does its own gather.
  `a_region_gather_makes_the_same_columns` (`pbd-server`) checks the columns
  match, over 400 cells that cross the region. A first attempt gathered the
  region on the frame and spiked the first dig to 35.8 ms, which is why it
  moved to the pool.
  Measured in one sitting: the desktop (RTX 3070), fast profile with
  `system-times`, `landing-02-blocks` shot 1 (`Dig(Times(12))`), the
  before exe then the after exe:

  | | decide | clone | repack | contact | edit total | `dig_and_place` over 12 ms |
  | --- | ---: | ---: | ---: | ---: | ---: | --- |
  | before | 7.3-8.6 ms | 1.6-2.3 ms | 2.1-3.0 ms | 2.9-4.7 ms | 14.3-16.2 ms | every dig (14.4-16.3 ms) |
  | after | 0.06-0.09 ms | 1.7-2.4 ms | 2.1-2.5 ms | 2.5-4.6 ms | 6.8-9.4 ms | none |

  The edit no longer reaches 12 ms. The remaining parts (the set's copy, its
  repack and the contact tier) are 2-3 ms each.
- **Broken items had no price.** Run 10's 29 broken goods had no row in
  `values.ron`, so `every_item_the_game_knows_has_a_value` failed. Each is
  now worth a third of its whole tool as scrap, at least 1 coin. Broken
  tools go by tier: 2, 4, 5 and 6 coins.
- **Clippy** on the files this session's runs touched: an `if` that could
  be collapsed in `digging.rs`, a test-only import in `pack.rs`, and
  `is_multiple_of` in the survival tests.

### Run 12 (2026-11-30): a fall ends where its speed is taken; the broken tool played

The shots and their README are in `docs/screenshots/2026-11-30-survival-bot-12/`. Recommendations
taken (ask only with screenshots):

- **The 3.6 m step-off that logged no landing, found.** A measurement,
  `PBD_FALL_TRACE=1`, logs every frame of a fall (radius, speed along up,
  grounded, wet). It caught the same pass again. The bot's last pillar jump
  put the block under the walker, and the walker drifted off the pillar's
  edge before it landed on it. It was never grounded from the jump to the
  ground, 3.85 m below the apex, and hit at 13.4 m/s. A jump was judged
  only on the drop below its takeoff (`judged_drop`), and the impact speed
  was capped by that drop. The takeoff was the layer under the new block,
  so the drop came out under 2 m. That is the log's threshold, so no line
  was written, and the impact was cut to the speed of that short drop.
- **The rule, from physics** (`pbd_core::survival::fall::FallTracker`):
  - Damage comes from the downward speed at impact.
  - Water ends a fall at once.
  - The ground ends a fall once contact has held `SETTLE_S` (0.1 s). A
    shorter touch with more falling after it (a ledge's corner, a bank's
    lip) does not reset the fall. The fall goes on from its own top and is
    judged once, on the fastest speed seen.
  - Leaving a touch rising (faster than 0.5 m/s, a jump) makes that touch
    the landing.
  - A slide that keeps contact is not a fall. A drop after the walker has
    settled is a fall of its own.
  - A jump's own rise comes back as its own speed, so it is taken off in
    energy, not in height: the impact is `sqrt(v^2 - 2 g rise)`, where `v`
    is capped by the whole drop from the apex. A jump that lands where it
    left is judged at nothing. A jump off a ledge lands as a fall from the
    takeoff. The run-6 case (12 m/s up, landing 0.5 m low in 20 m/s²)
    still comes out at 4.5 m/s, unhurt.
  - `SURVIVAL_LANDING` now gives the whole drop and the part below the
    takeoff. It is logged when the part below the takeoff passes 2 m, or
    when the landing hurts.
  Tests: `a_straight_drop_is_judged_once_on_its_whole_height`,
  `a_drop_onto_a_slope_then_a_slide_in_contact_is_judged_on_the_drop`,
  `a_second_drop_after_settling_is_a_fall_of_its_own`,
  `a_mid_fall_ledge_touch_does_not_end_the_fall`,
  `a_jump_drifted_off_a_pillar_is_judged_from_its_takeoff`,
  `a_jump_off_a_touch_ends_the_fall_there` and `water_ends_a_fall_at_once`
  (`pbd-core`).
- **The 8.7 m drop judged on 5.0 m.** This came up once more, in the first
  pass on this build. It was before the trace, and before the jump rule
  above. It did not come up in the four passes with the trace. There the
  dry falls were one clean drop each: 4.0, 8.9, 14.0 and 2.8 m, with no
  touch on the way down. Under the new rule a touch shorter than 0.1 s no
  longer splits a fall. A walker that settles and then slides down in
  contact is judged on its first drop, as the rule says. If the split
  shows again, the trace will say which of the two it was. Left open until
  it does.
- **Falls from `landing-03-deep-shore`** (gravity about 25 m/s², safe speed 13.2 m/s):

  | Fall | Drop | Impact | Hurt |
  | --- | ---: | ---: | ---: |
  | Dry | 2.8 / 4.0 / 8.9 / 14.0 m | 11.2 / 13.7 / 20.8 / 26.2 m/s | 0 / 2.2 / 33.0 / 56.6 |
  | Into 2 layers | 7.0 / 15.2 m | 18.3 / 27.1 m/s | 0 / 0 |
  | Into 3 layers | 9.1 / 10.2 m | 20.8 / 22.1 m/s | 0 / 0 |

  The bot's pillar and its step-off direction differ between passes (the
  pillar stood 3 to 8 m), so the heights differ. One pass's step-off "into
  water" reached dry ground at the bank's foot, 10.0 m, and hurt 51.5.
- **A broken tool with a full pack, played.** The new showcase is
  `phase-4-survival-broken-drop`, on a copy of the checkpoint. The copy's
  log was given a pack full of goods and a pickaxe two uses from breaking;
  the bot's own room-making drops only loose ground. The pickaxe broke on
  its second stone. The log shows `pack full, broken dropped at the feet`
  (drop 31). Three roast meats were eaten, and the drop was pulled into the
  freed slot. The save's line is `pick 31 ... gbroken-stone-pickaxe,1`. A
  repro record at the drop is beside the shots.

## Heat and cold build over time (owner, 2026-11-30)

The owner: "Heat stroke is caused by hot temp and low water content. So
behind dehydrated in a desert long enough and body temp will rise". And on
the cold: "Cold barely registers? We'll make it register".

**The finding.** Design 13's body heads for a target set by the feel alone
(`target_c`, a 240 s time constant). A stroke needs a target of 40 C, which
is a feel of 51 C watered or 41 C dry; the generated desert's day feels
19-20 C (run 7) and the tundra's dusk 8 C (run 6), so the body never left
37 C. Nothing built up with time: an hour dry in the sun was the same as a
minute.

**The model.** Two strains, each in deg C, are kept in the player's vitals
and added to design 13's target (`target = feel target + heat strain - cold
strain`); the body still approaches its target with the same time constant.

- *Heat strain* rises at `heat_strain.rise_c_per_h` (per game hour, 120 s of
  play) x dryness x hotness x (1 + `exertion_mult` while sprinting or
  swimming hard). Dryness is 0 at `dry_from` water and above, 1 at an empty
  bar. Hotness is `(feel - warm_from_c) / span_c`, 0 to `max_hotness`. With
  either at 0 (a drink above `dry_from`, shade, the evening) it falls at
  `recover_c_per_h`, or `recover_watered_c_per_h` once watered. A heat stroke
  takes the strain down to `after_stroke_c`, so staying dry in the sun brings
  the next one sooner than the first but not at once. Capped at `max_c`.
- *Cold strain* rises at `cold_strain.fall_c_per_h` x coldness x (1 +
  `wet_add` while wet + `hungry_add` while food is below
  `health.hungry_below_fp` + `still_add` while standing still -
  `exertion_sub` while sprinting or swimming hard), never below
  `min_mult`. Coldness is `(cold_from_c - feel) / span_c`, 0 to
  `max_coldness`. Within a fire's reach, under a shelter, or with no
  coldness, it falls at `recover_c_per_h`. Capped at `max_c`.

**Rates (recommendation taken, ask only with screenshots).** Desert day
(feel 19.3 C, hotness 0.88), water bar empty: the strain grows about
1.06 C an hour, so the body is hot (38 C) in about an hour, exhausted
(39.5 C) after about two and a half, and has its stroke within about
three and a half game hours (about 7 minutes of play). Watered (at or above
30 of 100) it stays at 37 C. Tundra night (feel 3 C, coldness 0.9), wet
from a swim, hungry and standing still: 0.5 x 0.9 x 2.9 = 1.3 C an hour,
cold (35.5 C) in about an hour and a half and hypothermia (34.5 C) in
about two and a half. Fed, dry and walking there: 0.45 C an hour, about
six hours to hypothermia. Beside a fire or in a shelter it falls back at
3 C an hour. Tunables in `assets/config/survival.ron`, `body.heat_strain`
and `body.cold_strain`; saves from before load with both strains at 0
(serde defaults).

Left for later: warm food as a warmer (it is not a separate food state in
the core yet).

### Run 13 (2026-11-30): heat and cold over time, played

Shots, positions and numbers in `docs/screenshots/2026-11-30-survival-heat/`.
The desert (feel 17-19 C) dry from 10:00 reached heat stroke at about 14:40
(4.7 game hours); the trunk's start (feel 23-26 C) at 2.8 hours. The tundra
at night measured air 8.2 C, feel 7.7 C (not run 6's assumed -18 C), so
`cold_strain.cold_from_c` was set to 15 C over a span of 8 C (recommendation
taken): wet for the first minute, hungry and still, hypothermia at 3.2
hours. A fed, walking player there loses about 0.45 C an hour, so a whole
night in the open is cold but survivable; a fire or a shelter turns it back.

- **Game bug found and fixed: the stroke left the body in exhaustion.**
  Held at 39.8 C after passing out (the out-cold target is reached with the
  240 s time constant), the exhaustion drain and the empty water bar killed
  the player before it could reach water. The stroke now drops the body to
  `pass_out.cool_to_c` at once.
- **State notes** (engagement): "Too hot", "Cold", "Freezing" and "Hungry"
  show once as the body or the food crosses into the state
  (`survival.note.*`).
- Open: the drink-and-recover leg and the warm-up at a fire were not seen in
  play (the bot died first in both); they are pinned by
  `drinking_and_the_night_bring_a_hot_body_back` and
  `wet_hungry_and_still_on_the_tundra_night_reaches_hypothermia`. Warm food
  is not a warmer yet.

## Engagement pass (2026-11-30 night)

The owner: "Fix up what you can to make it engaging and interesting for
human players and try playtesting again, and run through survival
missions". Played by the bot (run 13): the trunk from a new Survival world
to "Drink water", then `04-straw` through to "Wake up and fetch the dropped
pack". Shots in `docs/screenshots/2026-11-30-survival-night/`. Judged as a
player would:

- **Silent states (fixed).** The body went hot, cold or hypothermic and the
  food ran low with no word; only thirst had a note. Now "Too hot", "Cold",
  "Freezing" and "Hungry" show once on the crossing.
- **A tool broke without warning (fixed).** The bar turns red at a tenth;
  now "{tool} nearly broken" shows once as it does.
- **A heat stroke led straight to death (fixed).** See run 13: the stroke
  now cools the body to 39 C and leaves 0.5 C of strain (was 1.5), and
  hotness is capped at 1 (was 1.5), so after waking a dry player in 26 C
  feel has about two game hours (four minutes) to find water, not one.
- **Survival's paths paid nothing (fixed).** Each Survival path mission now
  pays 3 coins, or 5 for the harder ones (the hunt, the first night, the
  still, the long swim, the bow, the long shot, the sword, the hunting axe,
  fending off a predator), toward the town trader; paid once, with the coin
  notice. The starter trunk still pays none (`town-missions-tree` design 2).
  Recommendation taken (ask only with screenshots).
- **Two missions called "Into the water" (fixed).** The soft landing is now
  "A soft landing".
- **Fresh water is far from the trunk's start (eased).** The bot walked ten
  minutes without finding a river or lake and stalled. The world stays as
  generated (saves); the drink mission's help now says the map (M) shows
  lakes.
- Open, bot only: the hunt stalled climbing out under a quarry on a ledge
  (shot "Cook meat", 12.86 S 25.10 W); the hold-breath shot ended with its
  queued `Revive` never playing, and the last shot waited on it. A player is
  not blocked by either.
- Open, look (for the survey with screenshots): none this pass.
- Open: the in-game drink-and-recover leg. From the trunk start the bot died
  of the stroke's aftermath before reaching water (before the fix), and on
  `04-straw` the player at the lake's edge drowned in place; the recovery is
  pinned by unit tests.
- **Drowning came with no word (fixed, overnight 3).** Twice the player
  drowned with full bars, standing in a river after a drink and held under
  a ledge on a swim; the bubbles ran down with nothing said. "Low on air"
  now shows once as a third of the breath is left, as the other bars warn.
- **Warm food warms, and says so (played, overnight 3).** Two roast meat
  on the tundra night took a cold body from 35.1 to 36.1 C and its strain
  to nothing, with "Warmer" on screen: a reason to carry a cooked meal.

### Overnight pass (2026-12-01): the lake's edge, warm food, the bot's water

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight/`.
Recommendations taken (ask only with screenshots):

- **Drowned at a lake's edge while drinking (a game bug, fixed).** Run 13's
  `heat-lake` player stood on the bed at 11.408 S 24.194 W, water 2.00 m
  to the bed, feet 3.4 m under the bank, still, and drowned three times
  over. Wading water is up to `water_wade_depth` (two layers, 2.1 m) over
  the feet, and wading keeps the walker grounded and out of the swim; the
  eyes are at 1.6 m. Between 1.6 and 2.1 m a player stood on the bed with
  the eyes under, not swimming, not floating, and the breath ran out. A
  human who walked to the edge of a lake to drink and stood there would
  drown without pressing anything wrong. Now the walker **treads**: stood
  on the bed in wading water with the eyes under, it is taken off the
  ground and rises head out as a winded swimmer floats (design 12), and
  holds there; it ends with the feet down and the head out (walked to a
  shallower bed), out of the water, or over a bed deeper than wading
  depth, where the reference's sinking returns, so a dive still sinks.
  Treading water two layers deep costs no stamina. Test:
  `walking::tests::a_walker_on_the_bed_with_its_eyes_under_treads_until_its_head_is_out`.
- **Warm food warms.** A hot dish off the fire (`body.cold_strain.warm_foods`
  in `survival.ron`: grilled and chili fish, roast meat, the stews, baked
  potato, roast turnip, fried egg, steamed mussels) takes `warm_meal_c`
  (2 C) of cold strain off and lifts a body under 37 C by
  `warm_meal_body_c` (0.5 C) at once, never past 37 C; "Warmer" shows when
  it did. Raw food does neither. Two degrees of strain is about an hour and
  a half of a wet, hungry, still night on the tundra (1.3 C an hour), so a
  stew is worth cooking before the night, not a cure. A cold drink cooling
  heat strain is not added: water above `dry_from` already turns heat
  strain back at `recover_watered_c_per_h`. Test:
  `body::tests::a_hot_dish_warms_a_cold_body_and_raw_food_does_not`.
- **The bot finds fresh water off the map.** `Fresh` with no river or
  lake in the loaded ground now reads the nearest river or lake water the
  map (M) paints (`pbd_core::map::river_water`, rings 25 m apart to 4 km,
  72 bearings), and each walk on heads for it, up to twenty walks (was five
  walks straight away from the start, which walked ten minutes and found
  none).
- **The hunt gives up a quarry it cannot climb to.** Forty seconds
  climbing toward one animal above it and it is skipped, as one not
  reached in `HUNT_GIVE_UP_S` is: under a quarry on a ledge its distance
  across the ground kept falling as it wandered, so the old guard never
  fired.
- **The revive reaches a bag in the water.** A walk to the dropped bag no
  nearer in 45 s goes straight at it for 30 s, swimming (W, Space a third
  of each second), then plans again: the hold-breath shot's death left the
  bag on the sea floor off a bank, and the planned walk circled the bank
  for the rest of the run.
- **The cold leg carries its fire.** `phase-4-survival-cold-night` makes
  the campfire first, while warm, and sets it down once cold.
- **Played (overnight).** `heat-lake` from `04-straw`, dry: no death in
  13 minutes at the lake's edge (three before), body 38.87 C at its peak,
  strain 3.77 to 0 within 40 s of the drink and the body 37.93 C five
  minutes on. `cold-night` with `--intro-done` (the kit's campfire):
  body 35.09 C and strain 3.0 when the fire went down, strain 0 in 80 s,
  body 36.24 C five minutes on. The full trunk from `after-intro-03-drink`
  to the end passed every shot with no stall; checkpoints 04 to 15
  refreshed from it. Numbers and shots in the README.

Engagement, continued (as a player would find it; fixed unless marked):

- **A campfire 4 m off barely warmed (fixed).** Stood 4 m from a campfire
  on the tundra night the feel rose 7.7 to 10.5 C: under `cold_from_c`,
  so the player stayed Cold for two minutes beside a fire. The campfire's
  warmth now reaches 8 m (was 5), so 4 m off is + 9 C; and the fires near
  the player are looked for out to that reach, not a fixed 6 m
  (`fires_near`).
- **The bars emptied silently (fixed).** "Hungry" and "Very thirsty" came
  at a quarter, then nothing as health began to drain. "Starving" and
  "Dehydrated" now show once as the food or water bar empties, before the
  first point is lost. Test `the_bars_emptying_are_said_once`.
- **Two "FRIED EGG" buttons at the campfire (fixed).** The fertile egg's
  recipe now reads "FRY FERTILE EGG".
- Open, look (for the survey with screenshots): the tundra spawn puts the
  player in a tree's crown (shot 03, and run 13's shot 05).
- Open: the heat comes back slowly after a drink (about a degree in five
  minutes, the body's 240 s time constant); the "Too hot" state stays up
  a while after the bars are full. Left as it is: it reads as the body
  cooling, and the thermometer's arrow shows it falling.

### Overnight pass 2 (2026-12-01): open-ground starts, a drink is felt

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight-2/`.
Recommendations taken (ask only with screenshots):

- **A start in a tree is a spawn bug (fixed).** The tundra start stood the
  player in a crown (overnight shot 03): the start stood four metres off
  the cell's centre to miss the trunk, but a conifer's boughs reach about
  five metres out and the taiga's trunks stand closer than that. A new
  world's start (`walking::new_world_up`, and a Survival world's start
  near fresh water after it) now takes the open ground nearest it:
  `walking::trunk_clearance` measures the nearest trunk over three rings
  of finest cells, from the drawn fine records where the tier is resident
  and from the generator (each cell's tree roll and surface word) where it
  is not; `open_ground_near` keeps the start with no trunk within
  `CROWN_CLEAR_M` (6.5 m), else walks rings three metres apart out to
  60 m to the first dry point with none, else the dry point furthest from
  any trunk. A world already played keeps its spawn. The tundra start
  (`--walk --spawn tundra`) moved 51 m, 64.559 S 28.444 E to 64.030 S
  29.140 E, into a snow clearing; the jungle start kept its place. Test:
  `walking::tests::a_start_beside_a_tree_moves_to_open_ground` (the
  tundra start and four anchors, against the streamed records).
- **A drink is felt (changed, replaces "Open: the heat comes back
  slowly").** About a degree in five minutes after drinking was too slow
  for a player to tie the relief to the drink. A watered body (water at
  or over `heat_strain.dry_from`) cooling from over 37 C now heads for its
  target on `body.cool_watered_time_constant_s` (120 s, was the body's
  240 s); a dry body, a warming body and a cold one are unchanged, so the
  tundra's hypothermia timing stands. Two degrees over now fall about 1.5
  C in three minutes (was 1.1). Test:
  `temperature::tests::a_watered_body_cools_faster_than_a_dry_one`.

### Overnight pass 3 (2026-12-01): warm food played, drowning at a drink, the tier image

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight-3/`.
Desktop (RTX 3070), `target/fast`, 1440x900 windowed, `--frame-log
--frame-graph --no-audio`. Recommendations taken (ask only with
screenshots):

- **The trunk, frame by frame.** `phase-4-survival-from-fire` from
  `after-intro-03-drink` (`--showcase-from 3`). Shots 5 to 15 p99 19-23 ms
  (p50 16.7). Shots 3 and 4 had p99 160 and 341 ms on the first launch of
  the sitting: a burst of 60-590 ms main-thread frames for two minutes
  after `READY` that did not come back in two further launches from the
  same checkpoint (one plain, one `system-times`; shots 3-4 p99 21-22 ms
  there), so it is put down to a cold launch (disk and driver caches), not
  a system; left open for a cold-start measurement. What did repeat: in
  the straw shot a dig opened a pit below the water line and it flooded
  for about 40 s, one water tick a second, each tick a 25-36 ms frame
  (shot 4 p99 30.2 ms). `system-times` with `PBD_SLOW_US=1500` (the
  `SYSTEM_SLOW` threshold, now settable) puts each tick's main thread at
  `pack_fine_gpu` 5-7 ms (the tier image's delta), `tick_water` 4-5 ms
  (the set's clone 2 ms, the contact 3 ms; the rule itself 0), and
  `rebuild_water` 4-8 ms (the water's remesh).
- **The tier image skips levels a change left shared (perf, picture
  unchanged).** `TierImage::update` compared all four levels' records, tens
  of MB, on every version; a level still the same `Arc` (written through
  `Arc::make_mut`) has nothing to compare. Same sitting, the same flooding
  pit from the same checkpoint: the delta p50 5.59 -> 5.20 ms, p90 6.17 ->
  5.68, max 7.80 -> 5.99 (54 and 29 ticks). A small cut: most of the 5 ms
  is the light and record passes over every slot; moving the image and the
  water's remesh off the main thread is the next step, written up, not
  made.
- **Warm food on the tundra at night, played.** `phase-4-survival-warm-food`
  with `PBD_SURVIVAL_STATE=cold-meal` (cold-start plus two roast meat in
  the pack, a capture instrument), 64.030 S 29.140 E, 21:00: after four and
  a half minutes still, body 35.14 C, cold strain 3.33; the first meat
  35.58 C / 1.40, the second 36.10 C / 0.05, and "Warmer" on screen with
  the meal's own note. Two minutes later 36.22 C, strain back to 0.63 (the
  night still cools). The `--intro-done` path picker opened over the world
  on joining and the bot ate only once it was shut: a player shuts it
  first.
- **The forest start (the tree-clearance fix).** There is no `fields/forest`
  spawn; the taiga start (`--spawn tundra`) is the forest one: moved 51 m
  to open ground, trees from about seven metres (shot 02). `fields` and
  `jungle` kept their starts (no trunk within 6.5 m).
- **Drinking at a river drowned the player (fixed, bot; warned, game).**
  The heat-and-drink leg (`phase-4-survival-heat-drink`, `dry`): body 39.85
  C, heat strain 5.0, water 0; ten sips at the river, strain 0 at once,
  and the body fell 38.81 -> 38.41 -> 38.10 C in a minute (about 0.7 C a
  minute at first, felt). Then the player died with water 98: the drink
  walked off the bank into the river and stood on its bed, "surfaced after
  82 s under", and nothing said the air was running out (shot 03). The
  swim out in the trunk drowned the same way, held under a ledge for a
  minute. The bot now comes up for air after 20 s under unless diving or
  sinking to a bag (`showcase::Bot::surface`), and the game says "Low on
  air" once when a third of the breath is left (`Note::LowAir`; test
  `body::tests::low_air_is_said_once_on_a_dive`).
- **The map-guided water search could not be staged.** Thirteen exact
  starts (`--at`, which a Survival start does not move) over deserts,
  hills and coasts all had fresh water loaded within 270 m, so "Drink
  water" found it in the ground and never read the map; one start in the
  sea read no map water within 4 km. `phase-4-survival-map-water` is kept
  for a dry start when one is found.
- Open, bot only: the pack dropped by the swim's drowning was never
  reached (600 s, "could not reach bag 0"), so "Wake up and fetch the
  dropped pack" stalled (local repro `repro/2026-12-01-082235.txt`).

### Overnight pass 4 (2026-12-01): the drink's walk, the tier image and the water mesh on tasks

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight-4/`.
Desktop (RTX 3070), `target/fast`, 1440x900 windowed, `--frame-log
--frame-graph --no-audio`. Recommendations taken (ask only with
screenshots):

- **Drinking at a river (found: the bot, not the game).** The drink itself
  never moves the player (`survival_play::drink` reads the aim and sips).
  What drowned overnight 3's player was the bot's `Drink` act: it held W
  with the eye pitched down until F would drink, and from a bank higher
  than the reach it walked off into the channel and stood on the bed with
  its eyes under while it sipped. Now (`showcase::drink_step`) the walk on
  stops while the eyes are under, the body holds up (Space) and sips only
  head out (stopping on wet feet was tried: the bot's cell read wet feet on
  a shore where F found no water, and it stood still). Not yet confirmed in
  play: three runs of the heat-drink leg from shot 2 were led by `Fresh` to
  a dry hollow at 11.323 S 23.029 W instead of the river, and stalled there. Test
  `a_drink_never_walks_into_the_river_and_drinks_head_out`. A steeper look
  (-1.2) was tried and met the bank at the feet, never the water; the
  pitch stays -0.6. The game keeps today's swim rule: deeper than wading
  water a player still holds Space to stay up (treading covers only
  wading-deep water, survival run 14).
- **The pack under a ledge (bot).** `revive` now reaches a bag lying more
  than 1.5 m below and within 10 m from the water, not the bank over it:
  off the bank into the open water (`shore`), then W at the bag pitched
  down with no rise, and up for air after 25 s under
  (`showcase::revive_under`; test `a_bag_under_a_ledge_is_reached_from_the_water`).
- **The tier image's delta on a task (perf, picture unchanged).**
  `pack_fine_gpu` worked the delta out on the main thread, 5-7 ms on each
  water tick of a flooding pit. With `TierImageJob` present (the planet
  plugin) the delta is made on the async compute pool from the image the
  GPU holds, and published whole the frame it is done; nothing else is
  started while one runs, so every published delta's base is the version
  the GPU holds (`publish complete generations`). A landing's prepared
  image and a whole rebuild stay in the frame. The terrain's tier image
  follows a tick a frame or two later. Test
  `a_delta_on_a_task_is_published_whole_on_its_base` (equal to the image
  made in the frame).
- **The water's remesh on a task (perf, picture unchanged).**
  `rebuild_water` made the mesh on the main thread, 4-8 ms a tick. The mesh
  (`liquid_mesh_from`, from the set and the set it eases from) is now made
  on the async compute pool; the eases in flight are carried on to it, and
  the lanes, falls' feet and arrows set, the frame it is published
  (`publish_water`). The ease's clock starts at publication, so a tick's
  ease begins a frame or two after the tick.
- **Left: the tick's copy.** `run_ticks` clones the fine set (2 ms) and
  `contact.set_fine` (3 ms) stays on the main thread; the set is shared by
  the tier image and the water mesh, so `Arc::make_mut` would copy it all
  the same. Cutting it needs the columns' water arrays behind their own
  `Arc`s; written up, not made.

### Overnight pass 5 (2026-12-01): the drink found, the cut measured

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight-5/`.
Desktop (RTX 3070), `target/fast`, `--no-audio --frame-graph --frame-log`.
Recommendations taken (ask only with screenshots):

- **Why the drink stalled (found: the launch, not the river).** `--new-world`
  made an Explorer world whatever the showcase asked, so in every overnight 4
  drink run F was never offered (`offer_drink` answers only in Survival) and
  `Drink` timed out. A Survival showcase's `--new-world` is now a Survival
  world, as its memory world already was. `Fresh` also reads only water the
  live columns hold (a column not loaded fell back to the generated river's
  height) and a bank within 1.5 m of it, and `Drink` walks toward the water
  `Fresh` found rather than on along the heading. Played: the heat-drink leg
  drank fresh water at 11.42 S 24.19 W (14 sips; the body came up for air
  every 20 s and did not drown). It still drank with its eyes under: the walk
  slid into the pool. Not yet head-out, left open. `PBD_SURVIVAL_STATE=dry`
  looks to be applied before `--new-world` switches worlds, so that world
  starts nearly full (the first sip was +2; not traced): the heat half of the leg is not shown
  this way.
- **The dropped bag (checkpoint 14): passed in play.** Died holding breath,
  woke, fetched bag 0, then shot 15 and the end of the run.
- **The tier image and water mesh on tasks (measured).** `04-straw`'s
  flooding pit (`heat-lake`, dry), `system-times` builds of `cc985610`
  (before) and the branch (after), one after the other, 235 s each, frames
  after the first 60 s: frame p50 16.6/16.7 ms, p95 26.1 -> 23.5, p99 217 ->
  160; main thread p95 18.3 -> 15.9 ms. Neither the old `pack_fine_gpu` nor
  `rebuild_water` call crossed the 14 ms slow-call log, so their own times
  are not in the summary. The cut stays. The p99 in both builds is made of
  stalls of 100 ms to 1.5 s in unrelated systems (`tiles`, `log_path`,
  `survival::tick`), about one a second. They are also in the plain `fast`
  build from `08-cook-meat` (294 frames over 50 ms in 110 s). Overnight 4
  saw none on a warm launch. Other programs were open on the desktop. Not
  explained yet, and left open.
- **Picture.** A still of the flooding pit after the cut showed water and
  ground in place. Gaps lasting one frame were not checked frame by frame.
- **Cold start.** With the driver's Vulkan shader cache
  (`%LOCALAPPDATA%\NVIDIA\GLCache`) moved aside and then put back: READY at
  27.8 s, 110 pipelines warmed, no `LATE_PIPELINE`. The slow frames after
  READY were the same stalls as above, not compiles. The game keeps no
  pipeline cache of its own.

### Overnight pass 6 (2026-12-01): the stalls were the desktop, the drink head out

Shots and numbers in `docs/screenshots/2026-12-01-survival-overnight-6/`.
Desktop (RTX 3070), `target/fast`, `--no-audio --frame-graph --frame-log`.
Recommendations taken (ask only with screenshots):

- **The 0.1-1.5 s stalls (not the game).** With the desktop quiet (the
  busiest other process under 3% CPU over 5 s; Steam, Discord, Chrome and a
  solitaire game open but idle), the same `08-cook-meat` run, 110 s after
  READY: p50 16.7, p95 18.7, p99 21.7, max 48 ms, no frame over 50 ms (pass
  5: p99 194 ms, 294 frames over 50 ms). The `04-straw` flooding pit, 560 s:
  p99 21.2 ms, 4 frames over 50 ms. So pass 5's stalls came with what else
  the desktop was doing, not from logging, the frame log or the disk. No
  change made.
- **`PBD_SURVIVAL_STATE` lost with `--new-world` (fixed).** The instrument
  set its state once, on the memory world, and `--new-world` then replaced
  that world a third of the way in. It now watches the save's serial and
  sets the state again on a world opened later in the run (four seconds
  after the switch). Played: `heat-drink` with `--new-world`, water 5 -> 0,
  body 37.0 -> 39.1 C. That world's start (11.60 S 25.94 W) had no river
  in reach, so the drink half was played on `04-straw` (`heat-lake`, dry):
  water 5, body 37.00 -> 38.86 C, sixteen sips to water 98, then 37.44 C
  four minutes later. The leg dry -> hot -> drink -> cools is shown.
- **The drink keeps the head out (fixed, played).** `Drink` now looks at
  the water the shore act found and steps on only while that water is more
  than 1.6 m off along the ground and the feet are dry; with the eyes under
  it backs out (S and jump) before it sips (`drink_step`, test
  `a_drink_never_walks_into_the_river_and_drinks_head_out`). Played on
  `04-straw` at 11.42 S 24.21 W: F offered from where it stood, sixteen
  sips, eyes above the water (shot 01).
- **Frame by frame after the async tier-image and water cut (checked).** A
  measurement act, `Burst(n)`, holds the work button and takes a still on
  each of n frames. In `04-straw`'s flooding pit, under water, a stone cell
  in the pit's wall was broken (frame 45 of 150). No frame showed a hole
  with sky or void through it, and no frame showed water hanging where the
  cell had been: the hole reads dark from the frame it opens until water
  flows in, and the water's top is in place once it has. The underwater
  haze switches between a clear and a bright look over runs of 15 to 40
  frames as the treading eye moves between water and air; that is not a
  one-frame gap. Nothing to fix from this.
- **Engagement, from `08-cook-meat` (about 15 minutes of play):**
  - *Cook meat asked for two, a hunt gives one (fixed).* A hen or a hare
    drops one raw meat and the hunt mission ends at one kill, so a player
    opened the campfire with "1/1" against "0 of 2" and no word why. The
    mission's help now says a hen or a hare gives one and to hunt again.
  - *The hunt ran 230 m from the camp's fire: answered (owner,
    2026-12-01: "Use waypoints to get back to campfire, that's what
    they're for").* See overnight pass 7.
  - *Drowned on the long swim (bot, open).* The swim held at 36 m "toward
    deeper water" under a shaded overhang for 30 s and drowned (bag 0). The
    swim then drowned a second time (bag 1), and the queued `Revive`
    walked toward the bags for over five minutes without reaching one, so
    the shot never ended (as in the engagement pass). A player swimming
    would surface; the bot's swim steering and its bag walk are the cause.
  - The night (rate 240) and the coins on each path mission (3 and 5)
    came as before.

### Overnight pass 7 (2026-12-01): waypoints to the fire, no such thing as stuck

Owner's answers, 2026-12-01 (verbatim), applied:

1. "Use waypoints to get back to campfire, that's what they're for." The
   bot puts a waypoint on its campfire from the map (M, right click on the
   fire, as `Mark` does; act `MarkFire`) the first time it uses one, and
   from past 25 m it follows that waypoint (the compass's pin, `to_mark`)
   back to the fire instead of building a new one (`fire_way`, test
   `the_campfire_is_marked_and_found_again_by_its_waypoint`). The
   "campfire not on the compass" item is closed: a waypoint is what puts
   it there.
2. "No such thing as stuck in this game. Place down blocks to rescue
   self". The bot's put-ashore rescue (`bot-rescue`, which moved the
   walker by the game's rule) is removed. In its place one unstick
   routine, checked every frame outside every act: under water asking for
   air with no rise in 4 s (a roof over the head) it digs up and builds
   up; going for a place over 5 m off with no 3 m made in 40 s (a pit, a
   ledge, a bank, the revive's walk to its bag) it builds a pillar under
   itself, cuts a step and digs over its head, 45 s a go. Before an act
   that can strand it (swims, the dive, hunts, seeks, shores) it digs a
   stack of ground blocks when it carries under 8. Pure parts tested in
   `the_unstick_digs_and_builds_its_way_out`.
3. "I didn't have problems with how weapons look. That's a you problem. A
   broken tool cannot be held". The shovel/spear icon item and the
   "broken tool looks broken while held" item are closed. A broken tool
   leaves the tool slot (`a_broken_tool_in_its_slot_moves_to_the_pack_and_mends_back`),
   and no broken good is drawn as a weapon
   (`a_broken_tool_or_weapon_is_never_held_as_one`).

Played from the checkpoints (`docs/screenshots/2026-12-01-survival-unstick/`):
the long swim done in 423 s with no drowning, hold breath and the dropped
pack fetched (the revive's walk built itself out four times), to
`SHOWCASE_END`. One fix from play: a shot whose mission lands the frame
after its acts end now has 5 s of grace (`ACTS_END_GRACE_S`). The roof case
was not met in play; its detector is pinned on synthetic tracks (pit,
overhang, water, ledge) in `the_unstick_digs_and_builds_its_way_out`.

### Day pass (2026-12-01): the waypoint walk back, drinks in gorges, holes and bags

Played from the checkpoints on the desktop (RTX 3070, `target/fast`,
1440x900, `--no-audio --frame-graph --frame-log`; capture worlds copied from
`assets/checkpoints/survival/*`, not the owner's). Shots and numbers in
`docs/screenshots/2026-12-01-survival-day/`.

The waypoint return (task 1) is played with `phase-4-survival-waypoint`, the
trunk with "Cook meat" sent 70 m off after its first roast
(`--showcase-from 8`): the fire marked from the map, followed back by W1
from 145 m and from 164 m, both roasts cooked, passed.

Bot fixes from play (each a stall or a loop seen, the repro key pressed):
- **A fire placed before waypoints were set is marked from the map** at any
  distance (`fire_way`); it was rebuilt 118 m from the real one.
- **A walk back that gets no nearer gives up for a fire made here**
  (`follow_progress`, 30 s with no 3 m gained): the owner, watching, "why is
  bot spining back and forth" (the walk's first step replanned every 2 s,
  the fire 99 m off for minutes). Also the pack left open by a climb is
  shut before following.
- **Water is no pit** (`pit_below`): a drink in a river's gorge was built
  out of before its third sip.
- **The map's river search samples every 2 m** (`ring_samples`): 72
  bearings a ring missed a river 665 m long ("the map's nearest none"), and
  with none on the map the bot walks to the live ground's water behind a
  high bank (`live_fresh_water`).
- **A drink whose shore water is out of reach after 10 s looks at water by
  the feet** (`live_water_near`): a swamp pool a metre off was passed by.
- **A hunt's climb with no rise hands over to the unstick**
  (`climb_no_rise`), a quarry more than 8 m up a cliff from level ground is
  passed by (`hunt_too_high`), and **held, the unstick frees only out of
  the hole** (`unstick_freed` takes how far down the feet still are): a hole
  5.4 m deep was "freed" at 2.5 m three times and walked back into.
- **No digging into a bed under water below the feet outside a dig**
  (`under_water_bed`): a waypoint walk across a shallow sea dug its route
  two layers into the sand and drowned in the pit.
- **A full hotbar waits a frame for its dropped junk** before failing the
  empty hand, and **a drink empties the hand first** (the unstick's build
  left a block in hand; F drinks only with nothing held).
- **A far bag is walked to in 60 m legs** (`BAG_LEG_M`), and a bag on a
  shallow bed is walked onto while sinking (a revive stood 2 m off it for
  minutes).

Engagement (judged as a player from the bot's play):
- **Death said nothing of the pack (fixed).** The death screen now says
  "Your pack is where you fell. The map (M) shows it." A player can wake
  235 m from it.
- **The fire is easy to lose on a hunt (eased).** "Cook meat" help: "Mark
  the fire on the map (M, right click) to find it again."
- **The throw was not explained (fixed).** "Hunt" help: "Hunt with the
  spear. Hold the right button and let go to throw it."
- **A river in a gorge cannot be drunk from (eased).** "Drink water" help:
  "from a low bank".
- Open: waking far from the bag is a long, empty walk; a compass pin for
  the newest bag would help (a look change, for the survey with
  screenshots).

A final pass from shot 3 ran to `SHOWCASE_END` in one go with no stall;
checkpoints 04-15 were refreshed from it.

Frame time: every shot's p50 16.7 ms; p99 20.7-27.0 ms on the first clean
pass (the final pass also had desktop stalls of 0.3-2.6 s in shots 3-5), over 25 ms only in shots 6-8 (spear, hunt, cook) and the idle end.
Without the bot's own time (`bot_ms`, its route planning, about 15 ms a
plan) shots 7 and 8 are 23.9 and 21.6 ms; shot 6 (chop, dig, pick up) is
25.2 ms, its spikes spread over digging's remesh and unrelated systems
(`system-times`: no one system owns the tail). No same-picture cut was
found in reach; the bot's plan cost is open.

### Day pass 2 (2026-12-01): the first night in normal time, "A night's sleep", the bedroll

Owner's scope for this pass: mechanics validation only; performance is
noted, not fixed ("performance work IS TO BE NOTED ... AND saved for
PERFORMANCE RUN"), in `docs/benchmarks/perf-backlog.md`. Shots and numbers
in `docs/screenshots/2026-12-01-survival-day-2/`.

- **The first night, played in normal time (no sped clock), then removed.**
  From checkpoint 10 at 15:00, the bot standing by its campfire: water 78
  to 0 in 17 minutes (about 4.4 a minute at feel 40 C), and at midnight
  "Heat stroke" beside the fire on a 26 C evening. Two finds: a player
  must drink through the night (the bot now does), and **a hearth heated
  a warm evening into heat stroke (fixed)**: a campfire, brazier or torch
  now warms the feel only up to comfort's top (26 C); a wildfire still
  heats past it (`temperature::feel`, test
  `a_campfire_warms_to_comfort_but_a_wildfire_burns_past_it`). After the
  fix, the same evening by the fire read feel 25-27 C and water lasted.
  Then the owner: "remove see dawn mission please", "that mission
  pointless". `first-night` is gone from `missions.ron` and the locale;
  `warm-up`, `cool-down` and `relight` hang off the night's sleep. The
  `dawn` kind stays so an old save's counts parse; a save on or past
  `first-night` loads and plays (test). The night shot is out of the
  survival showcases; checkpoints 11-15 are renumbered 10-14 to match.
- **"A night's sleep" (owner: "we actually have bedroll mission right
  after bon fire mission", "just make the change to add that mission
  there").** The trunk after "Make a fire": make a bedroll (6 fibre, by
  hand, both modes; recommendation taken, ask only with screenshots), lay
  it (right button), sleep in it (F at night, 19:00 to 05:30, sleeps to
  06:00: the clock moves, and in Survival the bars run on over the slept
  hours as standing still in the night's air, `places::sleep_through`).
  New kind `sleep` (`bedroll`). Every branch that hung off the fire hangs
  off it (`PATHS_FROM` is `night-sleep`); a saved world past the fire (a
  path picked, or a mission off it begun) is given the sleep on open so
  its branches stay open (`Progress::migrate`, test); `--intro-done`
  marks it with the fire. By day F on the laid bedroll takes it up.
  This is the only mission that teaches sleeping and the dawn; no other
  mission did once `first-night` went. The abduction cutscene the
  intro-cutscene change hangs on it is not part of this (owner: "you dont
  need to worry about the cutscene"); that change is not in this
  repository yet, so its tasks are marked when it lands.
- **The bedroll is baked** (CLAUDE.md, "Models are baked"):
  `tools/art/bedroll_model.py` writes `assets/models/props/bedroll.glb`
  from the same height field the code built, smooth normals, the
  settlement `bedroll` texture (`tools/art/bedroll_texture.py`), lit by the
  field as the ground (`LitByField`, `LitLikeTerrain`). The game only reads
  and places it.
- **Bot (from the night's play):** an empty hand with a full hotbar of
  non-junk and room in the pack moves the hotbar's last stack into the pack
  (it dropped pack junk for two minutes while the hotbar stayed full), and
  `Hour` shuts an open pack while it waits.

Day pass 2, mechanics in play (table and numbers in the README):
thirst, hunger, heat (fixed above), cold cooling (wet, hungry: 37.0 to
34.78 C in 9 minutes; the fire's warming not reached, the tundra spawn put
the player in water where the campfire cannot be set down), falls (ground
5 m: 9.4, water 3 layers from 5.3 m: 0, water 1 layer from 7.9 m: 10.4),
breath and death, the dropped pack fetched, the cactus straw, the spear,
the hunt, the long swim, the sleep. Tool wear and repair and the still
were not run this pass. More bot fixes from play: a station walk shuts an
open panel first (stuck a minute with the pack open), and `--intro-done`
gives its kit to each world it opens (a `--new-world` start's second world
had no campfire).

Perf noted (not fixed; `docs/benchmarks/perf-backlog.md` items 1-6): the
first day pass's 0.3-2.6 s stalls in shots 3-5 did not come back (p99
21.4-24.3 ms); bot route planning 15 ms a plan (`PLAN_TIME 15.1`); shot 6
p99 24.3 ms; the flooding pit's water tick; the tundra night in water p99
55-167 ms with frames to 1 s (not split yet); shot 8 single frames of
240-250 ms around a new fire.

### Validation pass 3 (2026-12-01): the temperature HUD (owner)

Owner, watching the cold leg: "if body temp is going down we should see that
on the ui", then "can you show outside temp next to the compass? and instad
of a vertical slider, its a sillohette of a guy?". The plan, built in this
pass:

- **The body's temperature shows while it moves off normal.** The
  thermometer row shows whenever the body is more than 0.3 C from 37 C
  (`NORMAL_BODY_C`, `THERMOMETER_OFF_C`), not only once it is cold or hot,
  with its rising or falling arrow; it hides again near 37. Test
  `the_thermometer_shows_while_the_body_cools_and_hides_at_normal`.
- **A silhouette of a person in place of the vertical tube.** A 16 x 20 px
  pixel-art figure (`assets/ui/survival/body.png`, drawn by
  `tools/art/survival_body_icon.py` in the UI kit's palette, with the UI's
  1 px outline: it is a UI icon, not the world), sampled nearest and
  tinted by the body's temperature: blue at 34 C and under, the neutral
  figure at 37 C, red at 40 C and over, blended between. The number and
  the arrow stand beside it, in the left stack and in the pack's stats
  panel.
- **The outside temperature beside the compass.** The feel temperature
  (what the body meets: air, sun, wind, wet, a fire) as "8 C" right of the
  compass bar, in Survival only (recommendation taken, ask only with
  screenshots: Explorer has no body to keep warm, so the number would be
  a note without a use there).
- **Every start keeps out of a tree's crown.** An exact start (a capture's
  or showcase's `at`) now goes through `walking::open_ground_near` like
  every other start; the tundra start stood in a crown (test
  `a_start_beside_a_tree_moves_to_open_ground` covers the exact start).
- **Hypothermia warned, and a temperature unit.** Owner: "if body temp
  drops to a certain amount, show the hypothermia warning", and "also have
  an option to toggle between celcius and farentheit, default to F for
  now". "Hypothermia" shows above the hotbar while the body is below
  `hypothermia_c`, as "Heat stroke" does in the heat (`Shown::cold_warning`,
  tests). A FAHRENHEIT check on the settings page (settings file version
  14; an older file reads Fahrenheit), on by default; every shown
  temperature goes through `settings::temp_text` (the body figure's
  number, the pack's stats, the compass readout); the rules stay in C.

Validation pass 3, mechanics in play (table and numbers in
`docs/screenshots/2026-12-02-survival-validation/README.md`):

- **Tool wear, break, repair: pass.** The stone shovel broke within one
  run of digs (60 uses, harder blocks 2), went to the pack broken (or to
  the feet with a full pack), and was repaired at the workbench. The rest
  showcase's second `Hand("shovel")` met no shovel; one run of 70 digs now.
- **The still: pass after a fix.** Sea water poured (4 salt), beside a lit
  fire a fresh sip each 60 s. F with an empty bucket in hand showed "Use
  still" and did nothing; any hand now drinks (the sea bucket still
  pours). A still only boils with a fire in reach (2 cells, a layer); the
  bot set them far apart on resume, so the new `phase-4-survival-still`
  sets both side by side.
- **Cold, then warm, on dry ground: pass.** The tundra showcases start at
  run 6's dry tundra (64.56 S 28.44 E), moved out of a tree's crown by the
  open-ground rule. 37.00 to 35.41 C in four minutes wet and hungry; by the
  fire strain 3.05 to 0 and the body rising.
- **A night's sleep: pass after fixes.** Laid (now under the feet when a
  step ahead has no ground; it was refused at a ledge), F at 19:06, woke
  06:00, mission done, the path picker opened. Finding (punishing, for the
  next pass): from water 53 the night left water 9 and the body 38.5 C,
  39.2 C an hour later; a player who sleeps without drinking wakes into
  heat stress. Recommendation: the slept hours at a resting rate.
- **Bot fixes:** waiting (`Wait`, `Hour`) is not stuck; a drink's F only
  while F would drink; a `Place` and a `UseAt` shut an open pack first; an
  evening `Hour` is reached later that night too (a checkpoint at 21:00
  waited for 19:30 the next day); `--survival-kit` once a world and topped
  up, not piled on every resume.
- **Not done this pass:** warm food (covered by Overnight pass 3) and the
  15 minutes of human-style play across the paths.

### Validation pass 4 (2026-12-02): resting sleep, "Heat stroke is only 90 + low water", the bank

Table, shots and numbers in
`docs/screenshots/2026-12-02-survival-validation-4/README.md`. Mechanics
only; frame times noted (p50 16.6-16.7 ms, p99 19-20 ms in every run;
nothing new for `docs/benchmarks/perf-backlog.md`).

- **A night's sleep rests the body (fixed).** Pass 3's night (19:06 to
  06:00, 10.9 h = 1308 s of play) ran the bars as standing awake: water
  53 -> 9, food 53 -> 23, body 37.0 -> 38.5 C, 39.2 C an hour after. Now
  `places::sleep_through` sets `Conditions::asleep`, and the core ticks it
  at the resting rate (`survival.ron` `sleep`): water drain x0.3, food burn
  x0.5, no effort and no dry-rate heating, and the feel pulled toward 18 C
  (half way in a bedroll in the open, all the way with a fire in reach or
  under a roof; the F handler now passes the fires near). Played: 21:05 to
  06:00 (8.9 h) "water 53 -> 42, food 53 -> 41, body 37.00 -> 37.00 C".
  Test `a_night_asleep_runs_at_the_resting_rate` (pass 3's night: water
  >= 35, body within 0.5 C; a 2 C night by a fire: body within 0.5 C).
- **Heat stroke only at 90 F and low water (owner).** The owner, on a
  screenshot of an overcast desert at 67 F with an empty water bar and the
  body at 103.5 F, "HEAT STROKE": "Temp days 67f why is body temp going up
  higher?", then the rule, "Heat stroke is only 90 + low water." Heat
  strain rose with hotness (feel - 14 C) / 6 whenever water was under 30,
  so a thirsty player heated at 19 C. Now `heat_strain.warm_from_c` is
  32.2 C (90 F) and `span_c` 1 C: below a 90 F feel no strain whatever the
  water, and above it none with water at or over `dry_from` (30). Mild
  weather with low water is thirst and the empty bar's health drain, not
  heat. Tests `heat_stroke_is_only_90_f_and_low_water` (67 F water 0, 89 F
  water 0, 95 F water 50: no strain, no stroke; 95 F water 10: a stroke
  within 30 minutes) and the desert tests re-pinned: the generated desert
  day as measured in run 7 (air 14.4 C, sun 820 W/m^2, feel 19.3 C) no
  longer strokes in 8 hours; a 90 F+ noon (air 31 C, sun 820, feel past
  32.2 C) does within 2 to 5 hours dry. Cloud cuts the sun already
  (`atmosphere::step`: sunlight x (1 - cloud_albedo x cover)), so overcast
  lowers the feel. **Finding: the world's measured feels stay under 90 F**
  (hottest logged this pass 26.0 C at a 10:00 coast; run 7's desert day
  19.3 C; a 34 C feel in 800 W/m^2 sun was reported from earlier logs and
  is not in this pass's), so heat stroke does not happen on today's planet
  until a hotter climate or exertion in sun pushes the feel past 90 F. The
  body's hot target (37 C + 0.12 per C over 26 C) still warms a body a
  little above 26 C feel without a stroke. A fresh world starts with no
  debug state: `instrument` returns at once without `PBD_SURVIVAL_STATE`.
- **The bot's walk along a bank (fixed).** The ground watch counted any
  1.5 m of movement as progress, so sliding back and forth under a 2-block
  bank on the walk back to a far still or fire reset it every few seconds
  and the pillar never started. Progress is now distance closed toward the
  place or height gained (`ground_gain`, test in `stuck_detection`), so
  the bank trips the shared get-out (pillar, step, dig up) after 8 s.
- **Still with anything in hand: pass in play** (a shovel in hand: "drink
  Still: +8.5", water 92 -> 100). **Hypothermia warning: pass in play**
  (tundra, wet and hungry, feel 7.8 C: body 37.0 -> 35.4 C in 4 min, 33.6 C
  by 8 min, "HYPOTHERMIA" above the hotbar, readout 92.7 F; stood on,
  the player died of the cold at 12 min). **Fahrenheit/Celsius: pass** by
  a settings file with `fahrenheit: false` (compass 26 C, body 34.8 C);
  the menu's click itself is not played by the bot (no settings act), its
  write is unit-tested.
- **Warm food: pass in play** on dry tundra (64.56 S 28.44 E, 21:00, wet,
  food 10): body 35.26 C, cold strain 3.21 before; two roast meat: 36.21 C,
  strain 0.01, "Warmer" and the stride on screen.
- **15 minutes of human-style play: not done this pass**; the time went to
  the owner's heat rule. Feel items seen in the runs, for the Engagement
  pass: with a tool held (G) the hand shows the shovel while the hotbar
  highlights the bucket, so what F uses is unclear (drinking works with
  either); a cold start on the trunk shows "Gather by hand" over the
  hypothermia leg, which a new player would read as the thing to do first.

### Desert heat (2026-12-02): "90 degrees should be reachable on a desert near the equator during the day time"

The owner, 2026-12-02: "90 degrees should be reachable on a desert near
the equator during the day time". This answers the survey's open point
from validation pass 4 (the world's feels stayed under 90 F, so heat
stroke never happened on today's planet).

- **Measured first** with a measurement instrument,
  `atmosphere::tests::equator_desert_noon` (ignored; `cargo test -p
  pbd-app --profile fast --lib equator_desert_noon -- --ignored
  --nocapture`): a new world's shipped settled climate (level 5), stepped
  hour by hour over two days from 09:00, sampling every 1 degree of
  equatorial desert (|lat| <= 15) and of temperate fields (35 to 55
  degrees) with the sun within 25 degrees of overhead, the feel computed by
  the body's own `temperature::feel`. Cloud session, CPU only; no frame
  numbers involved.
- **Before:** equatorial desert near noon, 1742 samples: air mostly 15 to
  27 C, sun about 760 to 820 W/m^2, feel median **24.3 C (75.7 F)**,
  hottest 35.7 C. A desert noon rarely passed 90 F. Temperate fields: feel
  median 17.2 C, hottest 26.7 C.
- **Tuning:** the atmosphere's coarse grid stays as it is (its settled
  climate is shipped and matched by its settings, and changing its physics
  would move weather, rain and snow everywhere). Instead the feel gains a
  desert term: on desert ground the sun counts
  `body.feel.desert_sun_c_at_1000_wm2` (12 C at 1000 W/m^2) more on top of
  `sun_c_at_1000_wm2` (6), for the sand's glare and the heat off it. Shade,
  a roof, cloud (which already cuts the sunlight) and a hat's `sun_mult`
  take it away as they take the sun. The biome is read with the world's own
  rule (`survival::on_desert`, `planet_gen::biome_at` on the world's
  terrain config), so nothing about terrain or biomes changes and this is
  not a generator version: climate is derived and nothing is saved.
- **After:** equatorial desert near noon feel median **33.7 C (92.7 F)**,
  hottest 45.2 C (113 F); temperate fields unchanged, median 17.2 C. A
  thirsty player in the equatorial desert sun now reaches the 90 F heat
  stroke rule (validation pass 4); in the shade, under a roof or watered,
  they do not.
- **Pinned** by `an_equatorial_desert_noon_reaches_90_f_and_a_temperate_one_does_not`
  (8 hours of noons: desert median >= 32.2 C, the temperate median more
  than 6 C under it). The game's look is unchanged; the playtest in the
  desert is the desktop session's.

### The bedroll lies centred on its hex (owner, 2026-12-03)

The owner: "bedroll needs to be centered on a hex". Laying the bedroll
keeps the ground point found a step ahead, then moves it along the
ground to the centre of the finest cell under it, at the same height, so
it sits on a hex as a station does. Its heading still faces away from
the player. Where the fine tier is not resident the point is left as
found.

### Sleep at any hour, the hours picker, the first night to midnight (owner, 2026-12-02)

The owner: "F should sleep in bedroll", "any time I can sleep not just
night", "when i press to sleep I get to choose how many hours, but for this
first night, we just fast forward to midnight", and "I should be able to hit
the bed roll to pick it up".

- **F sleeps, at any hour.** F on a laid bedroll always offers Sleep, by day
  as by night. Taking it up is no longer F's (it was by day): see below.
  `places::sleep_secs` keeps its night rule (to 06:00) and gives a daytime
  rest of `DAY_SLEEP_H` (8 h); it is what "Until morning" reads.
- **The hours picker.** F opens a small stone-kit panel (`Screen::Sleep`,
  which frees the pointer as every panel does) (owner: "give the player a
  various amount of hours to sleep, +/- buttons to change amount of
  hours"): one readout ("8 H") with - and + beside it, a press (or a wheel
  notch) moving it 1 h within 1 to 12 h (`places::step_sleep_hours`). It
  opens at the hours left until 06:00, clamped to that range (by day, the
  8 h rest; `places::sleep_hours_start`). No list of choices and no
  separate "until morning". SLEEP or Enter sleeps; BACK or Esc closes it
  with nothing slept. The hours run through the one sleep path F used
  before: the bars at the resting rate (`sleep_through`), the clock moved
  on, the `sleep` deed counted, the intro's hook. That path is now one
  system fed by a `SleepFor(secs)` message, so the picker and the first
  night share it.
- **The first night runs to midnight, at any hour** (owner: "first night
  the player can sleep at ANY time and wake at midnight!"). While "A
  night's sleep" is not done (its `sleep` objective still open), F sleeps
  at once, by day or night, with no panel and no refusal, and the clock
  runs to the NEXT 00:00 (`places::first_sleep_secs`). Between 00:00 and
  06:00 that would be most of a day, so a first sleep begun after midnight
  wakes at 06:00 instead (owner, 2026-12-03, "do it", on the 1 a.m. case):
  from 00:30 that is 5.5 h, from 03:00 3 h; from 06:00 on it is midnight
  again. A sleep always moves the clock. It
  is the hook for the planned abduction cutscene (`intro-cutscene`); no
  cutscene is built here. The world's first-sleep intro, where it plays,
  takes the same seconds. Every later sleep uses the picker.
- **Hit the bedroll to take it up.** A left click (the dig and strike
  button) with the eye on a laid bedroll, with any tool or none, puts it back
  in the pack through `places::take_up_bedroll`. It runs before
  `dig_and_place` and takes the click, so the cell under the bedroll is not
  dug by the same swing. Shift+F is dropped; the help line says "Hit it to
  take it up".
- **Saves.** Nothing stored changes shape: the bedroll record, the missions
  record and the clock are as before.
- **Bedroll playtest, 2026-12-03 (the desktop).** A bot played the first
  night from the evening and from after midnight, two later nights through
  the picker, and the take-up (`phase-4-survival-sleep-evening.ron`,
  `phase-4-survival-sleep-late.ron`). Two findings, fixed:
  - every launch panicked at start ("the UI kit has no well"): the town
    growth tree, merged from main, asked for a stone `well` piece the kit
    has never had. It draws the stone `frame`, as the mission tree's side
    panel does;
  - the bot could not press the picker's - and +: the showcase's panel
    clicks gain the picker's buttons (`Tap("Less")`, `Tap("More")`),
    pressed as every other control is. The wheel and Enter stay as they
    were.
  The capture start that lays a bedroll (`PBD_SURVIVAL_STATE=bedroll`)
  cannot finish "A night's sleep": its craft and place objectives are
  never counted, so F keeps taking the first-night sleep. The playtest
  crafts and lays its bedroll instead, as a player does.
  A shown showcase caption now carries the world clock (`[hh:mm]`), so a
  sleep's start and wake hours read off the video. Measured: the evening
  first night 21:07 -> 00:00 and the mission done; the after-midnight
  first night 02:07 -> 06:00; picker sleeps 00:05 + 7 h -> 07:05 and
  07:10 + 6 h -> 13:10; the hit put the bedroll back in the hotbar.
