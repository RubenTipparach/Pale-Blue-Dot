## ADDED Requirements

### Requirement: The moons light the night from where they stand
Each moon of the planet over a point's horizon SHALL light it as a directional
light from the moon's on-rails position at the world's time, seen from the
eye, with a strength set by its phase, its angular size and its albedo, in a
cool silver-blue dimmed by the air near the horizon. By day the moons SHALL
light nothing.

#### Scenario: A moon under the horizon
- **WHEN** a moon stands below the eye's horizon
- **THEN** it gives no light there

#### Scenario: Full against crescent
- **WHEN** the same moon is seen full and as a crescent from the same height
- **THEN** the full moon gives more light than the crescent

#### Scenario: Noon
- **WHEN** the sun is up
- **THEN** the moons' light is zero

#### Scenario: An offset planet
- **WHEN** the planet's centre and the eye are moved together by any offset
- **THEN** each moon's direction and light are unchanged

### Requirement: One shadow caster at a time
The sun's cascades SHALL be fitted to one light at a time: the sun by day,
the brighter moon over the eye's horizon at night, and the shaders SHALL read
them only for that light. The caster SHALL change only where the light that
gains or loses its shadows gives none.

#### Scenario: Night with Lantern up
- **WHEN** the sun is well under the horizon and a moon gives light over the eye
- **THEN** the cascades are aimed at that moon and the sun reads none

#### Scenario: Day
- **WHEN** the sun is up
- **THEN** the cascades are aimed at the sun and no moon casts a shadow
