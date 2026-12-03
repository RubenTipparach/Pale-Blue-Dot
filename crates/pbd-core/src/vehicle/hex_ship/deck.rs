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
use crate::settlement::pieces::{MeshBuf, Meshes, Solid, Surface};
use glam::{Vec2, Vec3};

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

/// How a block is drawn: its texture, its plan radius (of a cell's), how
/// much of that across the ship it keeps (a sail is thin), and its height
/// in its layer, from and to (`vehicle-yards` 11.2). The hull's solid cells
/// fill their cells; fittings stand smaller in them; open spaces are the
/// room the hull round them makes, and are not drawn.
fn look(block: super::Block) -> Option<(&'static str, f32, f32, f32, f32)> {
    use super::Block::*;
    Some(match block {
        Keel => ("timber", 1.0, 1.0, 0.0, 1.0),
        Hull => ("plank", 1.0, 1.0, 0.0, 1.0),
        Ballast => ("stone", 1.0, 1.0, 0.0, 1.0),
        Bulkhead => ("timber", 1.0, 1.0, 0.0, 1.0),
        Deck => ("boards", 1.0, 1.0, 0.0, 1.0),
        Shielding => ("iron", 1.0, 1.0, 0.0, 1.0),
        Hold | Cabin | Hatch => return None,
        Mast => ("timber", 0.18, 1.0, 0.0, 1.0),
        Funnel => ("iron", 0.45, 1.0, 0.0, 1.0),
        Sail => ("cloth", 0.95, 0.06, 0.05, 0.95),
        Rudder => ("timber", 0.6, 0.15, 0.0, 1.0),
        Propeller => ("iron", 0.45, 0.3, 0.2, 0.8),
        Helm => ("timber", 0.3, 1.0, 0.0, 1.0),
        Capstan => ("timber", 0.35, 1.0, 0.0, 0.9),
        Rail => ("timber", 0.85, 0.08, 0.0, 1.0),
        Lantern => ("iron", 0.14, 1.0, 0.6, 1.0),
        OarBench => ("plank", 0.55, 0.5, 0.0, 0.45),
        Gangway => ("boards", 0.9, 0.5, 0.0, 0.08),
        Boiler | Turbine | CoalBunker | Diesel | OilTank | Reactor | Battery | Motor => {
            ("iron", 0.85, 1.0, 0.0, 0.95)
        }
    })
}

/// The six corners of a cell's prism `r` of its radius, `squash` of that
/// across the ship (x), about the cell's middle, in plan (x, z),
/// counter-clockwise.
fn corners(c: ShipCell, r: f32, squash: f32) -> [Vec2; 6] {
    let centre = reference(c.x(), c.z(), 0.0);
    let mid = Vec2::new(centre.x as f32, centre.z as f32);
    let out = outline(c);
    let mut k = [Vec2::ZERO; 6];
    for (i, p) in out.iter().enumerate() {
        let d = (*p - mid) * r;
        k[i] = mid + Vec2::new(d.x * squash, d.y);
    }
    k
}

/// Push one triangle, its normal from its winding (counter-clockwise seen
/// from outside).
fn tri(buf: &mut MeshBuf, p: [Vec3; 3], uv: [[f32; 2]; 3]) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
    for (q, t) in p.iter().zip(uv) {
        buf.positions.push(q.to_array());
        buf.normals.push(n.to_array());
        buf.uvs.push(t);
    }
}

/// A design's cells meshed for drawing, by texture, in its reference
/// frame (x starboard, y up from layer 0's foot, z aft): code-built, as a
/// player-built craft is (CLAUDE.md, "Models are baked", its exceptions).
/// A face between two full cells is left out. Texture coordinates are in
/// repeats of each texture's `repeat` metres.
pub fn mesh(config: &ShipConfig, design: &ShipDesign, repeat: &dyn Fn(&str) -> f32) -> Meshes {
    let mut out = Meshes::new();
    let full = |c: ShipCell| {
        design
            .at(c)
            .is_some_and(|b| config.kind(b).solid() && look(b).is_some_and(|l| l.1 >= 1.0))
    };
    for (&c, &b) in &design.cells {
        let Some((texture, r, squash, from, to)) = look(b) else {
            continue;
        };
        let rep = repeat(texture).max(0.25);
        let buf = out.entry(texture.to_string()).or_default();
        let k = corners(c, r, squash);
        let (y0, y1) = (c.layer as f32 + from, c.layer as f32 + to);
        let whole = full(c);
        let mid = k.iter().copied().sum::<Vec2>() / 6.0;
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let plan_uv = |p: Vec2| [p.x / rep, p.y / rep];
        // The top and the bottom, as fans from the middle.
        if !(whole && full(c.up(1))) {
            for i in 0..6 {
                let (a, b2) = (k[i], k[(i + 1) % 6]);
                tri(
                    buf,
                    [at(mid, y1), at(b2, y1), at(a, y1)],
                    [plan_uv(mid), plan_uv(b2), plan_uv(a)],
                );
            }
        }
        if !(whole && full(c.up(-1))) {
            for i in 0..6 {
                let (a, b2) = (k[i], k[(i + 1) % 6]);
                tri(
                    buf,
                    [at(mid, y0), at(a, y0), at(b2, y0)],
                    [plan_uv(mid), plan_uv(a), plan_uv(b2)],
                );
            }
        }
        // The sides, each left out where a full cell stands beside it.
        let centre = reference(c.x(), c.z(), 0.0);
        for i in 0..6 {
            let (a, b2) = (k[i], k[(i + 1) % 6]);
            if whole {
                let face = (a + b2) * 0.5 - Vec2::new(centre.x as f32, centre.z as f32);
                let beside = c.around().into_iter().find(|n| {
                    let m = reference(n.x(), n.z(), 0.0) - centre;
                    Vec2::new(m.x as f32, m.z as f32)
                        .normalize_or_zero()
                        .dot(face.normalize_or_zero())
                        > 0.95
                });
                if beside.is_some_and(full) {
                    continue;
                }
            }
            let len = a.distance(b2) / rep;
            let (v0, v1) = (y0 / rep, y1 / rep);
            tri(
                buf,
                [at(a, y0), at(b2, y1), at(b2, y0)],
                [[0.0, v0], [len, v1], [len, v0]],
            );
            tri(
                buf,
                [at(a, y0), at(a, y1), at(b2, y1)],
                [[0.0, v0], [0.0, v1], [len, v1]],
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::hex_ship::Block;
    use glam::Vec3;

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

    /// `vehicle-yards` 11.2: every drawn face looks out of its block, and
    /// the faces between two full cells are left out.
    #[test]
    fn the_mesh_faces_outward_and_drops_inner_faces() {
        let c = ShipConfig::shipped().unwrap();
        let d = c.preset("steam").unwrap();
        let m = mesh(&c, &d, &|_| 2.0);
        assert!(m.contains_key("plank") && m.contains_key("iron"));
        let mut tris = 0;
        for (texture, buf) in &m {
            assert_eq!(buf.positions.len() % 3, 0);
            assert_eq!(buf.uvs.len(), buf.positions.len());
            for t in buf.positions.chunks(3) {
                let p: Vec<Vec3> = t.iter().map(|q| Vec3::from(*q)).collect();
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                let mid = (p[0] + p[1] + p[2]) / 3.0;
                // Out of the prism it is a face of: the nearest prism
                // middle behind it.
                let middle = |a: &ShipCell| {
                    let l = look(d.cells[a]).unwrap();
                    let r = reference(a.x(), a.z(), 0.0);
                    Vec3::new(r.x as f32, a.layer as f32 + (l.3 + l.4) * 0.5, r.z as f32)
                };
                let behind = mid - n.normalize() * 0.01;
                // The prism the point just behind the face is in.
                let inside = |a: &&ShipCell| {
                    let Some(l) = look(d.cells[*a]) else {
                        return false;
                    };
                    let y = behind.y - a.layer as f32;
                    let m = middle(a);
                    let plan = Vec2::new(behind.x - m.x, behind.z - m.z);
                    (l.3..=l.4).contains(&y) && plan.length() <= l.1 * CELL_R as f32 + 1e-3
                };
                let cell = d.cells.keys().find(inside).unwrap_or_else(|| {
                    panic!("{texture}: a face of nothing at {mid}");
                });
                let centre = middle(cell);
                assert!(
                    n.dot(mid - centre) > -1e-4,
                    "{texture}: a face looks in: {p:?}, n {n}, cell {cell:?} {:?}",
                    d.cells[cell]
                );
                tris += 1;
            }
        }
        // Inner faces gone: far fewer than every full cell's 24 triangles.
        let full = d.cells.values().filter(|b| c.kind(**b).solid()).count();
        assert!(tris < full * 24, "{tris} triangles for {full} full cells");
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
