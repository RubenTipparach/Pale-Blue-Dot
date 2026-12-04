//! The column tier's handover at a landing (`lod-handover`).
//!
//! A landing dissolves the old partition into the new one out of two sets of
//! records, each in its own half of the fine regions (`two-set-dissolve`). A
//! cell both partitions draw ALIKE is listed once, from the new set, because
//! its position, corners and owners are the same floats in every set that
//! lays it. What is not the same in every set is what the column tier
//! writes into a finest record: a cell entering or leaving the tier (it is
//! rebuilt round each anchor) has its surface reconciled from its column
//! (`column::reconcile_surface`: the cap's height and material, its
//! neighbours' walls, its tree) in one set and not the other. Listed once,
//! from the new set, that cell switched in one frame: the last one-frame
//! switch of a landing (`two-set-dissolve` task 5.1).
//!
//! The rule: at a landing, every finest cell both sets lay whose drawn record
//! differs between them is handed over, marked in BOTH halves with the
//! landing's handover bit. The visibility pass treats a marked cell as drawn
//! differently by the two partitions, so it is listed once from each set,
//! NEW and OLD, and dissolves with the rest; and lists its column faces NEW,
//! so the faces of a cell entering the tier dissolve in with its cap.
//!
//! Two bits alternate landing by landing, and the uniform names the one the
//! running dissolve uses. A half is written whole at every other landing, so
//! a bit left in it by the landing before is the other bit and reads as
//! nothing.

use super::GpuCell;
use super::lod::FineSet;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use std::sync::Arc;

/// The two handover bits of a finest record's `spare[2]`; a landing uses one
/// and the next the other. No other flag of that word reaches bit 30.
pub const HANDOVER_BITS: [u32; 2] = [1 << 30, 1 << 31];
pub const HANDOVER_MASK: u32 = HANDOVER_BITS[0] | HANDOVER_BITS[1];

/// One finest cell handed over at a landing: its index in the old set's
/// finest level and the old record's `spare[2]` (without either bit), and
/// its index in the new set's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handed {
    pub old: u32,
    pub old_spare: u32,
    pub new: u32,
}

/// The cells the landing of fine-set `version` hands over; extracted to the
/// render world, which marks them as it uploads that version.
#[derive(Resource, Clone, Default, ExtractResource)]
pub struct LodHandover {
    pub version: u64,
    pub cells: Arc<Vec<Handed>>,
}

/// Whether two records of one cell draw differently: everything a finest
/// record carries that the column tier writes or the surface pass draws from,
/// except the slot itself (a column's slot is renumbered in every tier; only
/// whether it has one counts), the floors and the owners' floor lanes (the
/// finer neighbour's floors, read only by a coarser cell's partition walls)
/// and the handover bits.
pub fn drawn_differently(a: &GpuCell, b: &GpuCell) -> bool {
    let has_column = |c: &GpuCell| c.metadata[2] >> 16 != 0;
    if a.direction_height != b.direction_height
        || a.metadata[0] != b.metadata[0]
        || a.metadata[1] != b.metadata[1]
        || a.metadata[2] & 0xffff != b.metadata[2] & 0xffff
        || has_column(a) != has_column(b)
        || a.spare[0] != b.spare[0]
        || a.spare[2] & !HANDOVER_MASK != b.spare[2] & !HANDOVER_MASK
        || a.spare[3] != b.spare[3]
    {
        return true;
    }
    let degree = a.degree().min(6);
    (0..degree).any(|side| a.corners[side] != b.corners[side])
}

/// The finest cells `new` hands over from `old` at a landing, in the new
/// set's order. Only records the GPU holds (inside `capacity`) count.
pub fn handover(old: &FineSet, new: &FineSet, capacity: usize) -> Vec<Handed> {
    let (from, to) = (&old.levels[3], &new.levels[3]);
    to.iter()
        .take(capacity)
        .enumerate()
        .filter_map(|(n, cell)| {
            let o = old.finest_index_of(cell.key())?;
            let was = from.get(o).filter(|_| o < capacity)?;
            drawn_differently(was, cell).then_some(Handed {
                old: o as u32,
                old_spare: was.spare[2] & !HANDOVER_MASK,
                new: n as u32,
            })
        })
        .collect()
}

/// What an upload does about the handover: the bit the dissolve names, the
/// cells it marks, and which halves it writes them into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marking {
    pub bit: u32,
    pub cells: Arc<Vec<Handed>>,
    pub old_half: bool,
    pub new_half: bool,
}

/// The handover for an upload of kind `how`, the bit the GPU holds now, this
/// version's handed cells if the landing made any, and the cells the running
/// dissolve marked.
///
/// A dissolving landing takes the other bit and marks both halves; a version
/// written in place keeps the running dissolve's bit and re-marks the half it
/// rewrote; a landing at once marks nothing.
pub(crate) fn marking(
    how: super::Landing,
    bit: u32,
    landed: Option<Arc<Vec<Handed>>>,
    running: Arc<Vec<Handed>>,
) -> Marking {
    match how {
        super::Landing::Dissolve => {
            let bit = if bit == HANDOVER_BITS[0] {
                HANDOVER_BITS[1]
            } else {
                HANDOVER_BITS[0]
            };
            let cells = landed.unwrap_or_default();
            let any = !cells.is_empty();
            Marking {
                bit,
                cells,
                old_half: any,
                new_half: any,
            }
        }
        super::Landing::InPlace => Marking {
            bit,
            new_half: bit != 0 && !running.is_empty(),
            cells: running,
            old_half: false,
        },
        super::Landing::AtOnce => Marking {
            bit: 0,
            cells: Arc::default(),
            old_half: false,
            new_half: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> GpuCell {
        GpuCell {
            direction_height: [0.0, 0.0, 1.0, 12.0],
            corners: [[0.5, 0.0, 0.8, 12.0]; 6],
            metadata: [6 | 11 << 8, 3, 7, 0],
            owner_a: [0.0; 4],
            owner_b: [0.0; 4],
            floors: [0.0; 4],
            spare: [0, 42, 0, 0],
        }
    }

    #[test]
    fn a_cell_entering_the_tier_is_drawn_differently() {
        let off = record();
        let mut on = off;
        // Its column's slot, and the cap the reconcile lowered to a cave
        // mouth.
        on.metadata[2] |= 17 << 16;
        on.direction_height[3] = 9.0;
        assert!(drawn_differently(&off, &on));
        // A neighbour's wall down to it.
        let mut wall = off;
        wall.corners[2][3] = 9.0;
        assert!(drawn_differently(&off, &wall));
    }

    #[test]
    fn what_no_pixel_shows_is_not_a_difference() {
        let a = record();
        let mut b = a;
        // Another tier's slot number for the same column.
        let (mut sa, mut sb) = (a, a);
        sa.metadata[2] |= 3 << 16;
        sb.metadata[2] |= 900 << 16;
        assert!(!drawn_differently(&sa, &sb));
        // The floors of another partition, and a handover bit.
        b.floors = [5.0; 4];
        b.owner_a[3] = 4.0;
        b.spare[2] |= HANDOVER_BITS[1];
        assert!(!drawn_differently(&a, &b));
        // A side past the degree.
        let mut five = a;
        five.metadata[0] = 5 | 11 << 8;
        let mut other = five;
        other.corners[5] = [9.0; 4];
        assert!(!drawn_differently(&five, &other));
    }

    /// On real fine sets laid round two anchors a step on foot apart, the
    /// handover lists exactly the cells both sets lay whose records differ,
    /// and the column tier's edge is among them.
    #[test]
    fn a_step_on_foot_hands_over_the_tier_edge() {
        use super::super::lod;
        use super::super::terrain::planet_radius;
        let a = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let tangent = Vec3::Y.cross(a).normalize();
        let axis = a.cross(tangent).normalize();
        let b = Quat::from_axis_angle(axis, 41.0 / planet_radius()) * a;
        let columns = crate::config::ColumnSettings::default();
        let edits = pbd_core::edits::Edits::new();
        let lay = |anchor: Vec3, replacing| {
            lod::generate_fine_live(
                anchor,
                lod::live_bands_m(planet_radius() + 2.0, planet_radius()),
                lod::regen_m(2.0),
                &columns,
                &edits,
                4,
                replacing,
                0.3,
            )
        };
        let old = lay(a, None);
        let new = lay(b, Some(old.replaced()));
        let capacity = lod::FINE_CAPACITY as usize;
        let handed = handover(&old, &new, capacity);
        let listed: std::collections::HashSet<u32> = handed.iter().map(|h| h.new).collect();
        let mut shared = 0;
        let mut tier_edge = 0;
        for (n, cell) in new.levels[3].iter().enumerate().take(capacity) {
            let Some(o) = old.finest_index_of(cell.key()) else {
                continue;
            };
            shared += 1;
            let was = &old.levels[3][o];
            assert_eq!(
                listed.contains(&(n as u32)),
                drawn_differently(was, cell),
                "cell {n}"
            );
            if (was.metadata[2] >> 16 != 0) != (cell.metadata[2] >> 16 != 0) {
                tier_edge += 1;
                assert!(
                    listed.contains(&(n as u32)),
                    "a cell crossing the tier's edge"
                );
            }
        }
        eprintln!(
            "a step on foot: {shared} shared finest cells, {} handed over, {tier_edge} crossed the tier",
            handed.len()
        );
        assert!(tier_edge > 0, "the step moves the tier");
        assert!(handed.len() < shared / 4, "most cells are drawn alike");
    }

    #[test]
    fn the_handover_rule_is_in_the_visibility_pass() {
        let shader = include_str!("../../../assets/shaders/planet_visibility.wgsl");
        assert!(shader.contains("(cell.spare.z & params.lod_offsets.w) != 0u"));
        assert!(shader.contains("draws_before && !handed && same_in_both"));
        assert!(shader.contains("entry(id.x, select(PART_BOTH, PART_NEW, handed))"));
    }

    #[test]
    fn landings_alternate_the_bit_and_mark_both_halves() {
        use super::super::Landing;
        let cells = Arc::new(vec![Handed {
            old: 1,
            old_spare: 0,
            new: 2,
        }]);
        let first = marking(Landing::Dissolve, 0, Some(cells.clone()), Arc::default());
        assert_eq!(first.bit, HANDOVER_BITS[0]);
        assert!(first.old_half && first.new_half);
        let second = marking(
            Landing::Dissolve,
            first.bit,
            Some(cells.clone()),
            cells.clone(),
        );
        assert_eq!(second.bit, HANDOVER_BITS[1], "the other bit");
        let third = marking(Landing::Dissolve, second.bit, None, cells.clone());
        assert_eq!(third.bit, HANDOVER_BITS[0]);
        assert!(!third.old_half && !third.new_half, "nothing handed");
        // An edit during the dissolve re-marks only the half it rewrote.
        let edit = marking(Landing::InPlace, second.bit, None, cells.clone());
        assert_eq!(edit.bit, second.bit);
        assert!(edit.new_half && !edit.old_half);
        assert_eq!(*edit.cells, *cells);
        let at_once = marking(Landing::AtOnce, second.bit, Some(cells), Arc::default());
        assert_eq!(at_once.bit, 0);
    }

    #[test]
    fn the_handover_bits_are_free_in_spare_z() {
        use super::super::column::*;
        for flag in [
            GLOW_FLOWER_BIT,
            DRY_SHEET_BIT,
            SEA_REACH_BIT,
            GLOW_PICKED_BIT,
            MARK_BIT,
            0xf << SHEET_SHADE_SHIFT,
            0x7f << MARK_SIDE_IN_SHIFT.min(16),
        ] {
            assert_eq!(flag & HANDOVER_MASK, 0, "{flag:#x}");
        }
    }
}
