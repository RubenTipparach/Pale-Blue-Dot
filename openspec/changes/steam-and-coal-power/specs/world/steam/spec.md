# World: steam

## ADDED Requirements

### Requirement: Fuel has its own heat

A log, charcoal, coal and coke SHALL each fire a boiler for a time set by
its own heat, read from one validated config file, and the same rule SHALL
serve every boiler in the game.

#### Scenario: Coke outlasts wood

- **WHEN** one boiler is fired with 4 coke and another with 4 logs
- **THEN** the coke fire burns longer than the log fire, by their heats

### Requirement: A steam boiler is fired with fuel and water

A steam boiler SHALL take a charge of fuel and a bucket of water, give the
empty bucket back, and steam only while a charge burns.

#### Scenario: Firing with coal

- **WHEN** the player queues a coal fire at a steam boiler with 4 coal and a
  bucket of water in the pack
- **THEN** they are taken, the boiler steams until the charge is burnt, and
  an empty bucket comes back

#### Scenario: No water

- **WHEN** the player has coal and no bucket of water
- **THEN** the boiler takes no fire

### Requirement: A steam engine turns a shaft without wind or a river

A steam engine beside a steaming boiler SHALL be a source on the shaft
network that reaches it, giving its rated power whatever the wind and the
water do, and SHALL give nothing while no boiler beside it steams. It SHALL
join no electric line.

#### Scenario: Steam on a shaft

- **WHEN** a boiler burns a charge, an engine stands beside it and a shaft
  joins the engine to a saw bench with a job
- **THEN** the saw bench works at its network's share

#### Scenario: The fire goes out

- **WHEN** the charge is burnt and nothing else drives the network
- **THEN** the engine gives nothing and the shafts stand still

#### Scenario: Two engines on one boiler

- **WHEN** two engines stand beside one steaming boiler
- **THEN** each gives half of what the boiler's steam is worth

### Requirement: The rolling mill and the advanced blast furnace run from a shaft

A rolling mill and an advanced blast furnace SHALL work at the share of the
shaft network that reaches them, whatever drives it, and their recipes SHALL
NOT take a motor. One on an electric line with no shaft SHALL keep working
on the line as it did.

#### Scenario: A mill on a steam engine

- **WHEN** a shaft joins a running steam engine to a rolling mill with 2
  steel ingots queued for plate
- **THEN** 1 steel plate comes out when it finishes

#### Scenario: A mill with no drive

- **WHEN** a rolling mill has steel queued and no shaft or line reaches it
- **THEN** it rolls nothing and shows that it has no power

#### Scenario: An old save's motor-driven mill

- **WHEN** a world from before this change has a rolling mill on a water
  mill's line
- **THEN** it rolls as it did

### Requirement: Steam leaves electricity shelved

Adding steam SHALL NOT offer any electric recipe or mission in a new world.

#### Scenario: A new world with a steam engine

- **WHEN** a player in a new world has built a boiler and an engine
- **THEN** the workbench still does not offer copper wire, the dynamo or the
  motor
