# Proposal: steam and coal power, and the steel ladder on a shaft

## Why

The owner, 2026-12-04: "next up train stations, train tracks, advancved
smelting, steam power, and coal power", then "implemenrt it", and the same
day, on what kind of power this is: "no electrical stuff yet, still
mechanical, but steam adds a layer of efficiency to that which is dependent
of water or wind".

Today a new world's power is a windmill and a water wheel on wooden shafts
(`early-power` design 15 and 16). Both wait on the weather or a river.
Nothing burns coal for work, and the steel ladder's second rung
(`advanced-smelting` design 1: the advanced blast furnace and the rolling
mill) takes a motor to make and an electric line to run, so no new world can
use it while electricity waits behind the phase gate.

## What Changes

- **A fuel rule**, `pbd_core::steam` with `assets/config/steam.ron`: what a
  log, charcoal, coal and coke are worth in a firebox, and how long a
  bucket of water lasts. One rule for the boiler here and for the trains'
  locomotive (`land-transport`), which keeps its coal and water in a tender.
- **A steam boiler**: a station block fired with fuel and a bucket of water.
- **A steam engine**: a block beside a fired boiler that turns a shaft. It
  joins the shaft network as a source beside the windmill and the water
  wheel, and needs neither wind nor a river.
- **Coal power is that boiler fired with coal or coke.** Coal is already in
  every world's ground (one ore cell in three), so no generator version is
  added and old worlds steam as new ones do.
- **The rolling mill and the advanced blast furnace run from a shaft**, and
  their recipes no longer take a motor. One already on a line keeps running
  on it.
- **No electricity.** The phase gate stays at `now: 4`; every electric
  recipe and mission stays shelved. Steam, coal firing and the steel ladder
  are mechanical and are not gated.
- **A Steam branch** of the infrastructure mission tree: steel, a fired
  boiler, a steam engine on a shaft, the rolling mill and a full charge.
- **Baked models** for the boiler (with its chimney) and the engine (with
  its flywheel), and a smoke puff sprite.

## Capabilities

### New Capabilities

- `world/steam`: fuel, the steam boiler, the steam engine on a shaft
  network, and the shaft-driven rolling mill and advanced blast furnace.

### Modified Capabilities

None in `openspec/specs/` (power and smelting are unarchived changes).
`advanced-smelting`'s "The rolling mill needs hydro power" is replaced by
this change's shaft requirement; its design gains a pointer here.

## Impact

- New blocks (the next free material codes after 103), one new station row,
  new recipes, no new goods. Append only: an old save names none of them and
  opens unchanged.
- `Piece::of_block` gains one source and two consumers; `power.ron` gains
  two shaft rows; `steam.ron` is new.
- No protocol change: firing is a station queue, and a shaft network's share
  is already published.
- Frame cost is not measured in a cloud session; how it looks and plays is
  the desktop session's playtest.
