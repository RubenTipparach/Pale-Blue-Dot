//! Blocks as scaffolding (`building-planner`, "Blocks as scaffolding";
//! owner, 2026-12-04: "all blocks should be treated as scaffolding for when
//! building stuff, once construction is done ... the scaffolding crumbles",
//! "that way, no matter the size of structures player can always climb in
//! any direction").
//!
//! A block the player places in an active site's footprint, or within
//! [`MARGIN_CELLS`] cells of it, is marked as that site's scaffolding: a
//! record per block, written with the placement. When the site completes,
//! every mark still standing crumbles and its block goes back to the player.
//! The rule is here; the world's edits are the app's.

use serde::{Deserialize, Serialize};

/// The record kind of a scaffold mark.
pub const KIND: &str = "block-scaffold";
/// Its body's schema.
pub const SCHEMA: u32 = 1;
/// How far round a footprint a placed block counts, in cells.
pub const MARGIN_CELLS: f32 = 2.0;

/// One block of scaffolding: the site it belongs to, where it stands, what
/// it is, and whether it is still to crumble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub site: u64,
    pub cell: u32,
    pub layer: u16,
    /// The block's material code (`terrain::material_code`).
    pub material: u8,
    pub standing: bool,
}

/// A mark's record id: its cell and layer.
pub fn id(cell: u32, layer: u16) -> u64 {
    (u64::from(cell) << 16) | u64::from(layer)
}

/// Whether a block placed at `at` (a unit direction) is in or near a
/// footprint whose cells' directions are `footprint`, on a body of
/// `radius_m` whose cells are `cell_m` across: within `MARGIN_CELLS` cells
/// and a half of any footprint cell's centre.
pub fn near<'a>(
    at: glam::Vec3,
    footprint: impl IntoIterator<Item = &'a glam::Vec3>,
    radius_m: f32,
    cell_m: f32,
) -> bool {
    let reach = (MARGIN_CELLS + 0.5) * cell_m / radius_m;
    footprint.into_iter().any(|c| c.angle_between(at) <= reach)
}

/// The marks of `site` still standing, from a world's records.
pub fn standing_of(records: &crate::records::Records, site: u64) -> Vec<Mark> {
    records
        .of_kind(KIND)
        .filter_map(|r| r.read::<Mark>())
        .filter(|m| m.standing && m.site == site)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn a_block_in_or_beside_a_footprint_is_scaffolding_and_one_far_off_is_not() {
        let r = 4800.0;
        let cell = 2.833;
        let foot = [Vec3::Y];
        let step = |cells: f32| {
            let a = cells * cell / r;
            Vec3::new(a.sin(), a.cos(), 0.0)
        };
        assert!(near(Vec3::Y, &foot, r, cell), "in the footprint");
        assert!(near(step(2.0), &foot, r, cell), "two cells off");
        assert!(!near(step(4.0), &foot, r, cell), "four cells off");
    }

    #[test]
    fn a_mark_id_is_its_cell_and_layer() {
        assert_eq!(id(5, 7), (5 << 16) | 7);
        assert_ne!(id(5, 7), id(5, 8));
    }
}
