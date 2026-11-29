## ADDED Requirements

### Requirement: A model in the world is a baked file

A creature, fish, prop, tool, crop, plant, cart, boat or craft in the world
SHALL be drawn from a baked glTF file under `assets/models/`, and the game
SHALL NOT build or rewrite its mesh at run time. Its motion SHALL be joints or
transforms, and its variation a baked variant, a tint or a scale.

#### Scenario: A moving herd builds no mesh

- **WHEN** a herd walks, grazes and lies down for 120 frames after load
- **THEN** no mesh asset is added or modified

#### Scenario: A stale bake fails

- **WHEN** a builder changes and its baked file is not rebaked
- **THEN** the bake test fails
