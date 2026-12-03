# World: smelting

## ADDED Requirements

### Requirement: Steel is made from iron and coke, in two rungs

A coke oven SHALL bake coal into coke, and a blast furnace SHALL make steel
ingots from iron ingots and coke without power. An advanced blast furnace
SHALL make steel in larger charges on power.

#### Scenario: Coke at the oven

- **WHEN** the player queues coke at a coke oven with 2 coal in the pack
- **THEN** they are taken and 1 coke comes out when it finishes

#### Scenario: Steel at the blast furnace

- **WHEN** the player queues steel at a blast furnace with 2 iron ingots and
  1 coke in the pack
- **THEN** they are taken and 2 steel ingots come out when it finishes

### Requirement: The rolling mill needs hydro power

A rolling mill SHALL roll steel ingots into steel bars and steel plates only
while it is powered from a hydro dam, and a coal plant SHALL need steel bar
and steel plate to build.

#### Scenario: A mill with no power

- **WHEN** a rolling mill has steel ingots queued and no power reaches it
- **THEN** it rolls nothing and shows that it has no power

#### Scenario: A powered mill

- **WHEN** power from a hydro dam reaches the mill and 2 steel ingots are
  queued for plate
- **THEN** they are taken and 1 steel plate comes out when it finishes

### Requirement: Glass is made from sand

A glass kiln SHALL make glass from sand and coal.

#### Scenario: Glass at the kiln

- **WHEN** the player queues glass with 2 sand and 1 coal in the pack
- **THEN** they are taken and 1 glass comes out when it finishes
