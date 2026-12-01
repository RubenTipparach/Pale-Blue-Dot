# Survival unstick pass (overnight 7, 2026-12-01)

Desktop (RTX 3070), `target/fast`, `claude/phase-2-1`, 1440x900 windowed,
`--no-audio --frame-graph --frame-log`. Capture worlds: a copy of
`assets/checkpoints/survival/13-long-swim` as `saves/us7-ckpt-13` and the
checkpoints it wrote, not the owner's. Write-up:
`openspec/changes/survival-mode/design.md`, "Overnight pass 7".

| # | What | Verdict |
| - | ---- | ------- |
| 01 | Shot 20 (long swim) start: under 8 ground blocks carried, a stack dug on the bank before swimming (`blocks_to_gather`) | Pass |
| 02 | Shot 21 (hold breath) start: the same top-up before the dive, "Stone shovel nearly broken" shown | Pass |
| 03 | After the drowning: the bag picked up, at the surface by the shore | Pass |
| 04 | Shot 22 (fetch the pack): the bag already back in the pack, `SHOWCASE_END` | Pass (ends with the swimmer still under, breath full) |

Runs:
- From 13: shots 13-19 done; shot 20 (long swim) failed on one frame, the mission done the frame after the shot ended. Fixed: 5 s of grace after a shot's acts end (`ACTS_END_GRACE_S`).
- From 20: the long swim done in 423 s with no drowning (the overhang of pass 6 not met again; the unstick built out five times on the wade, `UNSTICK held`, each freed by height). Hold breath died as asked.
- From 21: hold breath, the revive's walk to the bag built itself out four times (`UNSTICK held` then freed), bag 0 picked up, shot 22 done, `SHOWCASE_END`. Frame p99 about 19-25 ms on the graph.

The roof case (under water, no rise while asking for air) was not met in these runs; it is pinned by `the_unstick_digs_and_builds_its_way_out`.
