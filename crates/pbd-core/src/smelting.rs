//! Advanced smelting (`advanced-smelting` design 1 to 3): the stations
//! balloons and boats need, as one list for whatever treats them alike.
//!
//! Each is an ordinary station ([`crate::station::STATIONS`]) whose recipes
//! are in `assets/config/recipes.ron`; the advanced blast furnace and the
//! rolling mill are appliances on the line ([`crate::power::node_kind`]),
//! whose queues run on their work clocks and so stand still with no power.

use crate::terrain::Material;

/// The seven station blocks, in code order.
pub const BLOCKS: [Material; 7] = [
    Material::CokeOven,
    Material::BlastFurnace,
    Material::AdvancedBlastFurnace,
    Material::RollingMill,
    Material::GlassKiln,
    Material::Loom,
    Material::TarKiln,
];

/// The ones that run only on power from the line.
pub const POWERED: [Material; 2] = [Material::AdvancedBlastFurnace, Material::RollingMill];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every block is a station, modelled, and only the two of rung 2 are
    /// on the line.
    #[test]
    fn the_blocks_are_stations_and_rung_two_is_powered() {
        for m in BLOCKS {
            assert!(crate::station::station_of(m).is_some(), "{m:?}");
            assert!(m.modelled(), "{m:?}");
            assert_eq!(
                crate::power::appliance_code(m).is_some(),
                POWERED.contains(&m),
                "{m:?}"
            );
        }
    }
}
