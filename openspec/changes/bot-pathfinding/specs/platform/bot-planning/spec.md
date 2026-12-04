## ADDED Requirements

### Requirement: The plan is deterministic and complete before the first step
The bot SHALL compute its whole plan from the game's rules and the world state (piece prerequisites, stage order, materials, trees, terrain, reachability) before its first input, and the same world and goal SHALL give the identical plan on every run: stable ordering, no randomness, no hash-order iteration.

#### Scenario: Same input, same plan
- **WHEN** the shipyard is planned twice on the same fixture world
- **THEN** the two numbered plans are identical, line for line

### Requirement: Execution follows the plan; the unexpected is a stall, not a trigger
The bot SHALL execute the plan exactly and SHALL NOT react to prompts or refusals. Stuck detectors SHALL fire on no progress toward the step's target, being off route, a prompt or refusal the plan did not predict, an action that did not change what the plan expected, and a resource short. Each SHALL produce a diagnosis naming the step, what was expected, what was observed and the likely cause, written to the readout, the log as `BOT_STUCK` and a file. After a stall the bot SHALL stop and report; a test MAY opt in to one replan from the current state with the diagnosis kept, and there SHALL be no silent retry.

#### Scenario: A seeded mismatch
- **WHEN** the plan expects the gate built and the game shows the refusal key `shipyard.refused.gate_first`
- **THEN** a `BOT_STUCK` diagnosis names the step, the expected and observed state, and the cause "prerequisite missing from the plan's rules"

### Requirement: The F prompt is verified against the plan
Each step that uses F SHALL carry the prompt the plan predicts, by locale key, and a different prompt SHALL be a stuck detector's finding, not an input to the bot's choices.

#### Scenario: Wrong prompt
- **WHEN** a step predicts `interact.act.build` and F offers another act
- **THEN** the bot stops the step with a prompt-mismatch diagnosis

### Requirement: One command plans the whole task up front
A single goal command such as `Build("shipyard")` SHALL produce the bot's whole plan before its first step: where the site is set out, the cells to level, the trees to fell, every piece in a buildable order, the materials to deposit and when, the tools, the scaffolding to place, the route to each work spot and the final hammer. The plan SHALL be shown as a numbered list in the bot readout and written to a file so it can be checked before the run. The bot SHALL execute it step by step and SHALL replan only on a real surprise (a refusal, a change to the world on the plan, a blocked route), from that point, logging what changed.

#### Scenario: Build a shipyard
- **WHEN** the bot is given `Build("shipyard")` on a fixture world
- **THEN** the numbered plan exists before any input is sent, and simulated against the game's own site rules it draws no refusal

#### Scenario: A surprise
- **WHEN** a planned tree has already been felled by someone else
- **THEN** the bot replans from that step and the readout and file show the steps that changed

### Requirement: The plan names every resource and its source
The plan SHALL list every resource it needs with its source (crate, pack, gathered or crafted), and SHALL issue a `Request` of goods only for goods on a test run's declared allowance, sized to the shortfall, logged and shown as a plan step; with no allowance every good SHALL be gathered or crafted.

#### Scenario: A test with an allowance
- **WHEN** a shipyard test allows stone and the crate is 656 stone short
- **THEN** the plan has a step "REQUEST 656 stone into the crate (test allowance)" and the log shows it

#### Scenario: A gameplay demo
- **WHEN** no allowance is declared
- **THEN** the plan has no `Request` step

### Requirement: The bot acts only through the player's inputs
The bot SHALL act only by walking, looking, clicking, F and the hotbar, as a player does; it MAY read game state a client sees (terrain, the site's plan, rules, refusal keys) to plan, and SHALL never set world state, inventory or position directly.

#### Scenario: Placing scaffolding
- **WHEN** the plan places a scaffolding block
- **THEN** the bot selects it on the hotbar, aims and clicks; no block appears any other way

### Requirement: The bot's route search owns every move with a cost
The showcase bot SHALL find routes with one search over cell and layer on the hex sphere's explicit 5 and 6 neighbour tables, in which walking, stepping up one block, dropping up to three, jumping a one-cell gap, digging through, bridging, pillaring and swimming are moves with costs, and SHALL never dig or place into a site's plan cells, its own scaffolding in a site, or a station.

#### Scenario: Out of a pit with blocks in the pack
- **WHEN** the bot stands in a pit four blocks deep with dirt in its pack
- **THEN** the route pillars up and walks out

#### Scenario: Around a pentagon
- **WHEN** a route crosses one of the twelve pentagon cells
- **THEN** it steps only between real neighbours of that cell

#### Scenario: Scaffolding kept
- **WHEN** the bot's own scaffolding in a site stands between it and its goal
- **THEN** the route goes round or over it and digs none of it

### Requirement: The search never holds a frame
The route search SHALL expand a bounded number of states per frame and SHALL give the bot a partial route toward the goal to walk while it continues.

#### Scenario: A long search
- **WHEN** a route needs more states than one frame's budget
- **THEN** the bot walks the best partial route and the search resumes next frame

