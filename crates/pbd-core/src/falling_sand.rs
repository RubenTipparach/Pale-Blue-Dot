//! Falling sand (`falling-sand`): sand with nothing solid under it falls,
//! but only when an edit disturbs it.
//!
//! The owner, 2026-12-03: "1 is subject to game design, we'll discus this
//! more later, at least do it for sand". So the rule is for sand alone
//! ([`Material::is_sand`]: beach and desert sand); gravel and the general
//! dislodged fragments wait for that design.
//!
//! A cell falls straight down its own column, so the rule reads one column
//! and nothing else: it is a pure function of the column's materials and the
//! layer an edit changed, the same on every process that holds the column.
//!
//! - **Triggered, never scanned.** Only the run of sand resting on an edited
//!   layer moves: the sand placed there, or the sand standing on a layer
//!   dug out from under it. Generated ground is never searched, so a natural
//!   overhang of sand, and sand already hanging in an old save, stays where
//!   it is until a player's edit in its column reaches it.
//! - **Through air and water.** The run falls through air and sinks through
//!   water, and stops on anything else (a light included: it is not solid,
//!   but sand left standing on a torch is better than a torch the sand ate).
//!   What it falls through rises, in order, into the space the run left:
//!   air stays air, and water keeps its volume.
//! - **Bounded.** At most [`MAX_FALL_WRITES`] layers are written for one
//!   edit. A run whose fall would write more is shortened from its top, and
//!   what is left stands until it is disturbed again.

use crate::terrain::Material;

/// The most layers one edit's fall may write.
pub const MAX_FALL_WRITES: usize = 64;

/// Whether a run of sand falls into this: air or any water.
pub fn falls_through(material: Material) -> bool {
    material == Material::Air || material.is_water()
}

/// The layers to write after an edit at layer `edited` of a column of
/// `layers` layers whose materials (after the edit) are `material`, bottom
/// to top: each `(layer, material)` once, by layer ascending. Empty when
/// nothing falls.
pub fn settle(
    material: impl Fn(usize) -> Material,
    layers: usize,
    edited: usize,
) -> Vec<(u16, Material)> {
    if edited >= layers {
        return Vec::new();
    }
    // The run's foot: the edited layer if it now holds sand, else the layer
    // over it if the edit opened the ground under that.
    let foot = if material(edited).is_sand() {
        edited
    } else if falls_through(material(edited))
        && edited + 1 < layers
        && material(edited + 1).is_sand()
    {
        edited + 1
    } else {
        return Vec::new();
    };
    // Where it lands: down through air and water to the first other layer.
    let mut floor = foot;
    while floor > 0 && falls_through(material(floor - 1)) {
        floor -= 1;
    }
    if floor == foot {
        return Vec::new();
    }
    let mut top = foot;
    while top + 1 < layers && material(top + 1).is_sand() {
        top += 1;
    }
    // Shortened from its top until the writes fit.
    loop {
        let writes = shifted(&material, floor, foot, top);
        if writes.len() <= MAX_FALL_WRITES || top == foot {
            return if writes.len() <= MAX_FALL_WRITES {
                writes
            } else {
                Vec::new()
            };
        }
        top -= 1;
    }
}

/// The run `foot..=top` moved down to `floor`, and the gap `floor..foot`
/// moved up over it in its own order: the layers that change.
fn shifted(
    material: &impl Fn(usize) -> Material,
    floor: usize,
    foot: usize,
    top: usize,
) -> Vec<(u16, Material)> {
    let run = (foot..=top).map(material);
    let gap = (floor..foot).map(material);
    run.chain(gap)
        .enumerate()
        .map(|(n, m)| (floor + n, m))
        .filter(|&(layer, m)| material(layer) != m)
        .map(|(layer, m)| (layer as u16, m))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Material::{Air, DesertSand, Sand, Stone, Torch, Water};

    fn column(bottom_up: &[Material]) -> impl Fn(usize) -> Material + '_ {
        move |l| bottom_up.get(l).copied().unwrap_or(Air)
    }

    fn after(bottom_up: &[Material], writes: &[(u16, Material)]) -> Vec<Material> {
        let mut out = bottom_up.to_vec();
        for &(l, m) in writes {
            out[usize::from(l)] = m;
        }
        out
    }

    /// Digging the cell under a stack of sand drops the whole stack one
    /// layer, written as two layers whatever its height.
    #[test]
    fn a_dug_cell_under_sand_lets_the_stack_down() {
        let before = [Stone, Air, Sand, Sand, Sand, Air];
        let writes = settle(column(&before), before.len(), 1);
        assert_eq!(writes, vec![(1, Sand), (4, Air)]);
        assert_eq!(after(&before, &writes), [Stone, Sand, Sand, Sand, Air, Air]);
    }

    /// Sand placed over a shaft falls to its floor, the mixed run keeping
    /// its order.
    #[test]
    fn sand_placed_over_air_falls_to_the_floor() {
        let before = [Stone, Air, Air, Air, DesertSand, Sand, Air];
        let writes = settle(column(&before), before.len(), 4);
        assert_eq!(
            after(&before, &writes),
            [Stone, DesertSand, Sand, Air, Air, Air, Air]
        );
    }

    /// Through water it sinks, and the water rises into the room it left:
    /// no water made or lost.
    #[test]
    fn sand_sinks_through_water_and_keeps_its_volume() {
        let before = [Stone, Water, Water, Air, Sand, Air];
        let writes = settle(column(&before), before.len(), 4);
        let now = after(&before, &writes);
        assert_eq!(now, [Stone, Sand, Water, Water, Air, Air]);
        let water = |c: &[Material]| c.iter().filter(|m| m.is_water()).count();
        assert_eq!(water(&now), water(&before));
    }

    /// Only an edit moves sand: anything not sand on the edited layer or
    /// just over it leaves the column alone, so a natural or old save's
    /// overhang higher up stands.
    #[test]
    fn an_edit_that_disturbs_no_sand_moves_nothing() {
        let hanging = [Stone, Air, Stone, Air, Air, Sand, Air];
        // A stone placed at layer 2 (already there), a dig at layer 3: the
        // sand at 5 is two layers up and is not on either.
        assert!(settle(column(&hanging), hanging.len(), 2).is_empty());
        assert!(settle(column(&hanging), hanging.len(), 3).is_empty());
        // The layer right under it, dug or placed into: now it falls.
        let writes = settle(column(&hanging), hanging.len(), 4);
        assert_eq!(
            after(&hanging, &writes),
            [Stone, Air, Stone, Sand, Air, Air, Air]
        );
    }

    /// Sand on solid ground, or on a light, stays.
    #[test]
    fn sand_on_something_stays() {
        assert!(settle(column(&[Stone, Sand]), 2, 1).is_empty());
        assert!(settle(column(&[Stone, Torch, Sand]), 3, 2).is_empty());
        assert!(
            settle(column(&[Sand, Air]), 2, 0).is_empty(),
            "the column's foot"
        );
    }

    /// A fall never writes more than its bound: a run whose fall would is
    /// shortened from the top, and what is left stands.
    #[test]
    fn the_writes_are_bounded() {
        // Alternating sands write every layer they pass.
        let mut tall = vec![Stone, Air];
        for n in 0..200 {
            tall.push(if n % 2 == 0 { Sand } else { DesertSand });
        }
        let writes = settle(column(&tall), tall.len(), 1);
        assert!(!writes.is_empty());
        assert!(writes.len() <= MAX_FALL_WRITES);
        // Same input, same answer: one rule on every process.
        assert_eq!(writes, settle(column(&tall), tall.len(), 1));
        let ascending = writes.windows(2).all(|w| w[0].0 < w[1].0);
        assert!(ascending);
    }
}
