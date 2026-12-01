## Why

The owner, 2026-11-30: "after make a fire add node to make a bed roll from
plant fiber, then sleep in it. You can then see the night time transition as
you sleep. If night already then play cutscene. Your character is awoken by a
flying saucer light at night you are sucked up in to the saucer and meet some
aliens who take you on a ride. You should be able to see out the window and
see the world as the saucer flies away. They take you to three different star
systems. Showing you a dead world, a prosperous ecumenopolis world, and a
solar punk world just to give you a taste of what's coming up ahead. Then
they ask what path will you take? And shoot beams of knowledge into your
brain. You then see flashes of technology models fly past you in a vortex.
You wake up back on the planet next to your bed and given options on what
branch to continue in the tech tree. Mock all this up for me".

The starter trunk ends at the campfire and then simply opens every branch.
A moment between the trunk and the branches gives the player the game's
long road (dead worlds, city worlds, green worlds) before they pick their
first path.

## What Changes

- One trunk mission after **Fire**, **A night's sleep**: craft a bedroll from
  plant fibre, set it down, and sleep in it (owner, 2026-11-30: "Sleep and
  bedroll should be one mission").
- Sleeping runs the clock to night, seen as it turns; already night, the
  scene starts at once.
- The intro cutscene: the saucer's light, the lift, the aliens, the planet
  falling away through the window, three star systems (a dead world, an
  ecumenopolis, a solarpunk world), "What path will you take?", the beams,
  the vortex of technology, waking by the bedroll.
- On waking, the branch picker: the player chooses the branch to follow
  first. Every branch stays open; the choice is the one the missions screen
  and the compass point at.
- Mocked up first (M41); the game changes after the owner approves it.

## Impact

- `assets/config/missions.ron`: one mission appended, `sleep` (ids are
  append-only); the branches' `needs` move from `fire` to `sleep`. A world
  that already finished Fire has it opened, and its branches
  stay open (a branch open in a saved world is never closed).
- A bedroll block and recipe; the cutscene as a scripted scene of its own.
- Saves: one record that the intro was seen, so it plays once per world.
