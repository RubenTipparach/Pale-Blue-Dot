//! Town land (`town-growth` design 13): the owner, 2026-12-02, "the player
//! cannot explicitly start a town themselves, but they can build as many
//! strucutures as they'd like ... surrounding blocks should not modifiable
//! if it belongs to a town". A cell in a town's claim is refused for dig
//! and place to every player, except in a plot the town planner gave that
//! player. Outside every claim nothing is refused.
//!
//! One rule, read by the server for every edit (single player's in-process
//! server and a host's guests alike) and by the game to say why.

use super::{CELL_M, TownPlan};
use glam::Vec3;

/// What a cell is to the player asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Land {
    /// In no town's claim: free to build.
    Open,
    /// In the claim of the town `site`, and not the player's plot: refused.
    Town(u64),
    /// In the town `site`'s claim, in a plot the planner gave the player.
    Plot(u64),
}

impl Land {
    /// Whether the player may dig or place here.
    pub fn allows(self) -> bool {
        !matches!(self, Land::Town(_))
    }
}

/// Whether `cell` (an exact cell key) lies in `plan`'s claim on a planet of
/// `radius_m`: within the claim's radius of its centre, plus half a cell so
/// the claim's own edge cells are in.
pub fn in_claim(plan: &TownPlan, cell: u32, radius_m: f32) -> bool {
    let (Some(centre), Some(at)) = (
        u32::try_from(plan.centre)
            .ok()
            .and_then(crate::cell_key::key_direction),
        crate::cell_key::key_direction(cell),
    ) else {
        return false;
    };
    within(centre, at, plan.radius, radius_m)
}

fn within(centre: Vec3, at: Vec3, radius_cells: u32, radius_m: f32) -> bool {
    centre.angle_between(at) * radius_m <= (radius_cells as f32 + 0.5) * CELL_M
}

/// What `cell` is to `player`, over every town's plan (`(site, plan)`, in
/// any order): the first claim it lies in decides.
pub fn land_at<'a>(
    plans: impl IntoIterator<Item = (u64, &'a TownPlan)>,
    cell: u32,
    player: u32,
    radius_m: f32,
) -> Land {
    for (site, plan) in plans {
        if !in_claim(plan, cell, radius_m) {
            continue;
        }
        let own = plan
            .plots
            .iter()
            .any(|p| p.by == Some(player) && p.cells.contains(&u64::from(cell)));
        return if own {
            Land::Plot(site)
        } else {
            Land::Town(site)
        };
    }
    Land::Open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_key::{Address, key};
    use crate::town_growth::{GROWTH_LAYOUT, Plot, PlotKind};

    const R: f32 = 4_800.0;

    fn cell(i: u32, j: u32) -> u32 {
        key(Address {
            face: 3,
            level: crate::roads::LEVEL,
            i,
            j,
        })
        .expect("a cell")
    }

    fn plan(plots: Vec<Plot>) -> TownPlan {
        TownPlan {
            centre: u64::from(cell(500, 500)),
            radius: 6,
            plots,
            streets: Vec::new(),
            growth_layout: GROWTH_LAYOUT,
        }
    }

    #[test]
    fn a_town_cell_is_refused_an_own_plot_allowed_and_outside_free() {
        let mine = cell(502, 500);
        let theirs = cell(500, 502);
        let world = cell(499, 501);
        let p = plan(vec![
            Plot {
                cells: vec![u64::from(mine)],
                kind: PlotKind::House,
                by: Some(0),
            },
            Plot {
                cells: vec![u64::from(theirs)],
                kind: PlotKind::House,
                by: Some(1),
            },
            Plot {
                cells: vec![u64::from(world)],
                kind: PlotKind::Field,
                by: None,
            },
        ]);
        let plans = [(73u64, &p)];
        // The centre and an unplotted cell inside: town land.
        assert_eq!(land_at(plans, cell(500, 500), 0, R), Land::Town(73));
        assert_eq!(land_at(plans, cell(504, 500), 0, R), Land::Town(73));
        // The world's own plot, and another player's: town land too.
        assert_eq!(land_at(plans, world, 0, R), Land::Town(73));
        assert_eq!(land_at(plans, theirs, 0, R), Land::Town(73));
        // The planner's plot for this player: theirs to build on.
        assert_eq!(land_at(plans, mine, 0, R), Land::Plot(73));
        assert!(land_at(plans, mine, 0, R).allows());
        assert_eq!(land_at(plans, theirs, 1, R), Land::Plot(73));
        // Well outside the claim: free.
        assert_eq!(land_at(plans, cell(540, 500), 0, R), Land::Open);
        assert_eq!(land_at([], cell(500, 500), 0, R), Land::Open);
        assert!(!land_at(plans, cell(500, 500), 0, R).allows());
    }

    #[test]
    fn the_claims_edge_is_in_and_the_next_rings_out() {
        let p = plan(Vec::new());
        let centre = crate::cell_key::key_direction(cell(500, 500)).unwrap();
        let mut inside = 0;
        let mut outside = 0;
        for i in 480..520 {
            for j in 480..520 {
                let c = cell(i, j);
                let d = crate::cell_key::key_direction(c).unwrap();
                let metres = centre.angle_between(d) * R;
                let land = land_at([(1, &p)], c, 0, R);
                if metres <= 6.0 * CELL_M {
                    assert_eq!(land, Land::Town(1), "{metres} m from the centre");
                    inside += 1;
                } else if metres > 7.0 * CELL_M {
                    assert_eq!(land, Land::Open, "{metres} m from the centre");
                    outside += 1;
                }
            }
        }
        assert!(inside > 50 && outside > 100);
    }
}
