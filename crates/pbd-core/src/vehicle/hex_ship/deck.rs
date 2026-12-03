//! A hex ship's decks as the walker meets them (`vehicle-yards` 11.4): its
//! cells cut into the walker's solids and floors, in the ship's reference
//! frame (x starboard, y up from layer 0's foot, z aft), so they move
//! rigidly with the ship and nothing is cut again.
//!
//! Every solid cell is a wall to the walker and a floor on its top; a pole
//! or machinery cell (a mast, a boiler) is a wall; a clear cell (a cabin,
//! a hold, a helm, a rail) is open. A fin or a sail is neither.

use super::float::reference;
use super::{BlockKind, CELL_R, ShipCell, ShipConfig, ShipDesign};
use crate::settlement::pieces::{Solid, Surface};
use glam::Vec2;

/// A cell's outline in plan, (x, z) of the reference frame,
/// counter-clockwise.
pub fn outline(c: ShipCell) -> Vec<Vec2> {
    let centre = reference(c.x(), c.z(), 0.0);
    let mut corners: Vec<Vec2> = (0..6)
        .map(|i| {
            let a = std::f64::consts::FRAC_PI_6 + i as f64 * std::f64::consts::FRAC_PI_3;
            let p = centre + reference(a.cos(), a.sin(), 0.0) * CELL_R;
            Vec2::new(p.x as f32, p.z as f32)
        })
        .collect();
    let mid = Vec2::new(centre.x as f32, centre.z as f32);
    corners.sort_by(|a, b| {
        let (a, b) = (*a - mid, *b - mid);
        a.y.atan2(a.x).total_cmp(&b.y.atan2(b.x))
    });
    corners
}

/// The ship's walls, floors and plan reach, in its reference frame.
pub fn solids(config: &ShipConfig, design: &ShipDesign) -> (Vec<Solid>, Vec<Surface>, f32) {
    let mut walls = Vec::new();
    let mut floors = Vec::new();
    let mut reach: f32 = 0.0;
    for (&c, &b) in &design.cells {
        let kind = config.kind(b);
        let shape = outline(c);
        for p in &shape {
            reach = reach.max(p.length());
        }
        let (y0, y1) = (c.layer as f32, c.layer as f32 + 1.0);
        match kind {
            BlockKind::Solid => {
                walls.push(Solid {
                    outline: shape.clone(),
                    y0,
                    y1,
                });
                let covered = design
                    .at(c.up(1))
                    .is_some_and(|above| config.kind(above).solid());
                if !covered {
                    floors.push(Surface::Floor {
                        outline: shape,
                        top: y1,
                        bottom: y0,
                    });
                }
            }
            BlockKind::Pole | BlockKind::Machine => walls.push(Solid {
                outline: shape,
                y0,
                y1,
            }),
            _ => {}
        }
    }
    (walls, floors, reach)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::hex_ship::Block;

    #[test]
    fn the_deck_cut_floors_the_helm_and_walls_the_hull() {
        let c = ShipConfig::shipped().unwrap();
        for id in ["sloop", "steam", "threemaster"] {
            let d = c.preset(id).unwrap();
            let (walls, floors, reach) = solids(&c, &d);
            assert!(reach > 5.0);
            let (helm, _) = d.cells.iter().find(|(_, b)| **b == Block::Helm).unwrap();
            let plan = reference(helm.x(), helm.z(), 0.0);
            let p = Vec2::new(plan.x as f32, plan.z as f32);
            let mut spans = Vec::new();
            for f in &floors {
                f.intervals(p, &mut spans);
            }
            let top = spans.iter().map(|s| s.1).fold(f32::MIN, f32::max);
            assert_eq!(top, helm.layer as f32, "{id}: the helm stands on a floor");
            // A walker standing at the helm is in no wall; one sunk into the
            // deck under it is.
            let y = helm.layer as f32;
            assert!(!walls.iter().any(|w| w.holds(p.x, p.y, y, y + 1.8, 0.3)));
            assert!(
                walls
                    .iter()
                    .any(|w| w.holds(p.x, p.y, y - 0.5, y + 1.3, 0.3))
            );
        }
    }

    #[test]
    fn a_cells_outline_is_counter_clockwise_and_holds_its_middle() {
        let c = ShipCell::new(2, -1, 0);
        let o = outline(c);
        let area: f32 = (0..6).map(|i| o[i].perp_dot(o[(i + 1) % 6])).sum::<f32>() / 2.0;
        assert!(
            (area - super::super::CELL_AREA as f32).abs() < 0.01,
            "{area}"
        );
        let m = reference(c.x(), c.z(), 0.0);
        let s = Solid {
            outline: o,
            y0: 0.0,
            y1: 1.0,
        };
        assert!(s.covers(m.x as f32, m.z as f32, 0.0));
    }
}
