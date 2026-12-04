//! Where a shipyard may stand (`vehicle-yards` design 7; the owner,
//! 2026-12-02: "shipyards are required for building ships, and must be built
//! next to the ocean (or on that elevation next to ocean"). The app samples
//! the ground and the water round the footprint and hands them in.

use crate::fauna::WaterClass;
use crate::locale::{Localized, tr};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct YardSpec {
    /// Sea within this many cells of the footprint.
    pub sea_reach_cells: u16,
    /// The footprint's ground at most this many layers above the sea.
    pub shore_layers: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YardRefused {
    /// No sea within reach: a river or a lake is not the ocean.
    NoOcean,
    /// The ground stands too far above the sea to float a ship out.
    TooHigh,
    /// Part of the footprint is under the sea.
    UnderWater,
}

impl YardRefused {
    /// Its words' key in the locale file.
    pub fn key(self) -> &'static str {
        match self {
            YardRefused::NoOcean => "shipyard.needs_ocean",
            YardRefused::TooHigh => "shipyard.too_high",
            YardRefused::UnderWater => "shipyard.under_water",
        }
    }

    pub fn text(self) -> Localized {
        tr(match self {
            YardRefused::NoOcean => "shipyard.needs_ocean",
            YardRefused::TooHigh => "shipyard.too_high",
            YardRefused::UnderWater => "shipyard.under_water",
        })
    }
}

/// Whether the ocean's water is this class: the sea at any depth, never a
/// river's channel.
pub fn is_ocean(class: Option<WaterClass>) -> bool {
    matches!(
        class,
        Some(WaterClass::Shallows | WaterClass::Shelf | WaterClass::Deep)
    )
}

/// Whether a shipyard may stand on a footprint whose cells' ground layers
/// are `ground` (the layer of each cell's top), with the sea's surface at
/// layer `sea`, and `around` the cells beside it: each one's distance from the
/// footprint in cells and its water's class (none over dry ground).
pub fn yard_site(
    spec: &YardSpec,
    sea: i32,
    ground: impl IntoIterator<Item = i32>,
    around: impl IntoIterator<Item = (u16, Option<WaterClass>)>,
) -> Result<(), YardRefused> {
    let mut any = false;
    for g in ground {
        any = true;
        if g < sea {
            return Err(YardRefused::UnderWater);
        }
        if g > sea + spec.shore_layers {
            return Err(YardRefused::TooHigh);
        }
    }
    if !any {
        return Err(YardRefused::NoOcean);
    }
    let ocean = around
        .into_iter()
        .any(|(d, class)| d <= spec.sea_reach_cells && is_ocean(class));
    if ocean {
        Ok(())
    } else {
        Err(YardRefused::NoOcean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::hex_ship::ShipConfig;

    fn spec() -> YardSpec {
        ShipConfig::shipped().unwrap().yard
    }

    const SEA: i32 = 200;

    #[test]
    fn a_sea_shore_at_the_seas_height_is_allowed() {
        let shore = [
            (1, Some(WaterClass::Shallows)),
            (1, None),
            (2, Some(WaterClass::Deep)),
        ];
        assert_eq!(
            yard_site(&spec(), SEA, [SEA, SEA + 1, SEA + 2], shore),
            Ok(())
        );
    }

    #[test]
    fn a_lake_or_river_shore_is_not_the_ocean() {
        let river = [(1, Some(WaterClass::River)), (1, None)];
        assert_eq!(
            yard_site(&spec(), SEA, [SEA + 1], river),
            Err(YardRefused::NoOcean)
        );
        // A lake standing above the sea is dry ground to the sea's classes.
        assert_eq!(
            yard_site(&spec(), SEA, [SEA + 1], [(1, None)]),
            Err(YardRefused::NoOcean)
        );
        // Sea, but out of reach.
        assert_eq!(
            yard_site(&spec(), SEA, [SEA], [(2, Some(WaterClass::Shelf))]),
            Err(YardRefused::NoOcean)
        );
    }

    #[test]
    fn a_cliff_top_over_the_sea_is_too_high() {
        let sea = [(1, Some(WaterClass::Deep))];
        assert_eq!(
            yard_site(&spec(), SEA, [SEA + 1, SEA + 3], sea),
            Err(YardRefused::TooHigh)
        );
    }

    #[test]
    fn a_footprint_under_the_sea_is_refused() {
        let sea = [(1, Some(WaterClass::Shallows))];
        assert_eq!(
            yard_site(&spec(), SEA, [SEA, SEA - 1], sea),
            Err(YardRefused::UnderWater)
        );
    }

    #[test]
    fn every_refusal_has_its_words() {
        for r in [
            YardRefused::NoOcean,
            YardRefused::TooHigh,
            YardRefused::UnderWater,
        ] {
            assert!(!r.text().to_string().is_empty());
        }
    }
}
