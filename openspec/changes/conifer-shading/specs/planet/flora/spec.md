## ADDED Requirements

### Requirement: A conifer's crown is shaded as a rounded crown
A conifer's needle cards SHALL carry normals bent outward from the crown's
axis, so the side of the crown toward the sun takes more of the sun than
the side away from it, and SHALL carry an occlusion that is darker toward
the trunk and toward the bottom of the crown than at the outer tips. The
needle texture SHALL hold distinct darker base and lighter tip tones in the
game's palette. The crown SHALL be lit only by the terrain's sun, its
shadows and the cell light field, with no outline.

#### Scenario: A conifer at twilight
- **WHEN** the sun is low beside a conifer
- **THEN** the crown's side toward the sun is lighter than the side away
  from it
- **AND** the inside of the crown near the trunk is darker than its tips

#### Scenario: A stand of conifers
- **WHEN** several conifers of one species stand together
- **THEN** they differ slightly in the value and hue of their needles
