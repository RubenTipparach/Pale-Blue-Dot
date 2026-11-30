//! The town walls' and wells' pieces cut (`building-planner` design 14, 17,
//! 18): a stone run's courses merged into one masonry column per cell and
//! cut by the world's own [`masonry_column`], a palisade's bank and its
//! baked logs, a tower of the `tower` kit, and a well's lining, parapet,
//! windlass and roof.

use super::{Cutter, FLOOR_LIFT_M, POST_HALF_M, ccw, wall_of};
use crate::automation::aqueduct::{
    Part as AqueductPart, STONE_KIT as AQUEDUCT_STONE_KIT, WOOD_KIT as AQUEDUCT_WOOD_KIT,
};
use crate::building::wall::{BANK_KIT, PALISADE_KIT, RAMPART_KIT};
use crate::building::well::Part;
use crate::building::{Piece, RoofShape, STOREY, Shape};
use crate::column::layer_altitude;
use crate::settlement::pieces::{
    Frame, SLAB_M, Sink, Solid, Surface, masonry_column, masonry_frame,
};
use crate::settlement::{Kit, MasonryMaterial};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

/// The baked palisade logs (`assets/models/props/wall_props.glb`), three
/// variants, each a metre tall standing on its foot.
pub const PALISADE_LOGS: [&str; 3] = ["palisade_log_a", "palisade_log_b", "palisade_log_c"];
/// The well's baked posts, windlass and bucket.
pub const WINDLASS: &str = "windlass";
/// A wooden aqueduct's baked trestle, a metre tall, stretched to its height.
pub const TRESTLE: &str = "aqueduct_trestle";
/// Metres between a palisade's logs, along its line.
pub const LOG_SPACING_M: f32 = 0.32;
/// A palisade log's half thickness, metres: its solid's.
pub const LOG_HALF_M: f32 = 0.17;
/// Layers a ghost's lining is drawn up when the ground is not known.
const GHOST_DEPTH: u16 = 4;
/// How far a log is sunk into its bank, metres.
const LOG_SINK_M: f32 = 0.2;

/// A baked model a plot places: its name in `wall_props`, its foot
/// (planet-centred, metres: a query, read into the floating origin where it
/// is drawn), its up and front (unit), and the height it is stretched to,
/// metres, or none to stand as baked.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub model: &'static str,
    pub at: Vec3,
    pub up: Vec3,
    pub front: Vec3,
    pub tall_m: Option<f32>,
}

/// Each town wall cell's merged courses, by kit and cell: their foot, top
/// and the top course's merlons.
pub(super) type Columns = BTreeMap<(String, u32), Vec<(u16, u16, Vec<u8>)>>;

/// Every town wall cell's courses among `pieces`, merged where one stands
/// on the next, by kit and cell: each column's foot, top and its top
/// course's merlons.
pub(super) fn columns(pieces: &[&Piece]) -> Columns {
    let mut by: Columns = BTreeMap::new();
    for p in pieces {
        if let Shape::Rampart {
            cell,
            base,
            top,
            merlons,
        } = &p.shape
        {
            by.entry((p.kit.clone(), *cell))
                .or_default()
                .push((*base, *top, merlons.clone()));
        }
        // An aqueduct's stone piers, arches and runs are one masonry column
        // a cell, as a wall's courses are; a wooden run is a plank one, its
        // trestles baked props (`early-automation` design 16.5).
        if let Shape::Aqueduct {
            cell,
            base,
            top,
            part,
        } = &p.shape
        {
            let wood = p.kit == AQUEDUCT_WOOD_KIT;
            if !(wood && *part == AqueductPart::Pier) {
                by.entry((p.kit.clone(), *cell))
                    .or_default()
                    .push((*base, *top, Vec::new()));
            }
        }
    }
    for list in by.values_mut() {
        list.sort();
        let mut merged: Vec<(u16, u16, Vec<u8>)> = Vec::new();
        for (b, t, m) in list.drain(..) {
            match merged.last_mut() {
                Some(last) if last.1 == b => {
                    last.1 = t;
                    last.2 = m;
                }
                _ => merged.push((b, t, m)),
            }
        }
        *list = merged;
    }
    by
}

/// A small seeded roll in 0..1 (a log's lean and height), stable for a
/// cell and a number.
fn roll(cell: u32, k: u32) -> f32 {
    let h = crate::river_cache::fnv(&[cell.to_le_bytes(), k.to_le_bytes()].concat());
    (h % 10_000) as f32 / 10_000.0
}

impl Cutter<'_> {
    /// Every town wall column of the plot: stone and bank cut as masonry,
    /// a palisade's logs placed and made solid.
    pub(super) fn ramparts(&mut self) {
        let columns = std::mem::take(&mut self.columns);
        for ((kit, cell), list) in &columns {
            for (base, top, merlons) in list {
                match kit.as_str() {
                    PALISADE_KIT => self.logs(&columns, *cell, *base, *top),
                    k => self.column(&columns, k, *cell, (*base, *top), merlons),
                }
            }
        }
        self.columns = columns;
    }

    /// A wooden aqueduct's trestle in `cell` from `base` up to its bed
    /// `top` (design 16.5): the baked trestle stood on the ground,
    /// stretched to the bed, and a solid post through it.
    pub(super) fn trestle(&mut self, cell: u32, base: u16, top: u16) {
        let Some(here) = self.cells.cell(cell) else {
            return;
        };
        let (centre, y0) = self.plan_y(here.direction, base);
        let (_, y1) = self.plan_y(here.direction, top);
        let up = here.direction.normalize();
        let front = here.corners[0] - here.direction;
        let at = self.frame.world(Vec3::new(centre.x, y0, centre.y));
        self.props.push(Prop {
            model: TRESTLE,
            at,
            up,
            front: (front - up * front.dot(up)).normalize_or_zero(),
            tall_m: Some((y1 - y0).max(0.1)),
        });
        let h = 0.2;
        self.solids.push(Solid {
            outline: ccw(vec![
                centre + Vec2::new(-h, -h),
                centre + Vec2::new(h, -h),
                centre + Vec2::new(h, h),
                centre + Vec2::new(-h, h),
            ]),
            y0,
            y1,
        });
        self.reach(centre);
    }

    /// The masonry frame of `cell` with its origin on the layer `ground`,
    /// and its six corners in it, edge `d` the cell's side `d`.
    fn cell_frame(&self, cell: u32, ground: u16) -> Option<(Frame, [Vec2; 6])> {
        let here = self.cells.cell(cell)?;
        if here.corners.len() != 6 {
            return None;
        }
        let frame = masonry_frame(here, 0, self.radius_m + layer_altitude(usize::from(ground)));
        let mut corners = [Vec2::ZERO; 6];
        for (d, c) in corners.iter_mut().enumerate() {
            *c = frame.plane(here.corners[d]);
        }
        Some((frame, corners))
    }

    /// A point of a cell's frame read in the plot's.
    fn to_plot(&self, frame: &Frame, p: Vec3) -> Vec3 {
        self.frame.local(frame.world(p))
    }

    /// A course column of stone (or a palisade's bank of earth) from `base`
    /// to `top` in `cell`: the world's masonry cut, its meshes as they are,
    /// its solids and floors read into the plot's frame.
    fn column(
        &mut self,
        columns: &Columns,
        kit: &str,
        cell: u32,
        (base, top): (u16, u16),
        merlons: &[u8],
    ) {
        let ground = (self.ground)(cell).filter(|&g| g <= base).unwrap_or(base);
        let Some((frame, corners)) = self.cell_frame(cell, ground) else {
            return;
        };
        let origin = layer_altitude(usize::from(ground));
        let y = |l: u16| layer_altitude(usize::from(l)) - origin;
        let neighbours = self.cells.neighbours(cell);
        let against = |d: usize| {
            let n = neighbours.get(d).copied().flatten()?;
            let list = columns.get(&(kit.to_string(), n))?;
            let lo = list.iter().map(|c| c.0).min()?;
            let hi = list.iter().map(|c| c.1).max()?;
            Some((y(lo), y(hi)))
        };
        let material = if kit == BANK_KIT {
            MasonryMaterial {
                wall: "dirt".into(),
                top: "turf".into(),
            }
        } else if kit == AQUEDUCT_WOOD_KIT {
            MasonryMaterial {
                wall: "plank".into(),
                top: "boards".into(),
            }
        } else if kit == AQUEDUCT_STONE_KIT {
            MasonryMaterial {
                wall: "stone".into(),
                top: "flag".into(),
            }
        } else {
            MasonryMaterial::default()
        };
        let merlons: Vec<usize> = merlons.iter().map(|&m| usize::from(m) % 6).collect();
        let (solids, surfaces) = {
            let mut sink = Sink::new(&mut self.meshes, self.repeat, frame);
            masonry_column(
                &mut sink,
                corners,
                (y(base), y(top)),
                &merlons,
                &against,
                self.radius_m + origin,
                &material,
            );
            (sink.solids, sink.surfaces)
        };
        for s in solids {
            let solid = self.solid_in_plot(&frame, &s.outline, s.y0, s.y1);
            self.solids.push(solid);
        }
        for s in surfaces {
            if let Surface::Floor {
                outline,
                top,
                bottom,
            } = s
            {
                let r = self.solid_in_plot(&frame, &outline, bottom, top);
                self.surfaces.push(Surface::Floor {
                    outline: r.outline,
                    top: r.y1,
                    bottom: r.y0,
                });
            }
        }
        for c in corners {
            let p = self.to_plot(&frame, Vec3::new(c.x, 0.0, c.y));
            self.reach(Vec2::new(p.x, p.z));
        }
    }

    /// A prism of a cell's frame read into the plot's: its outline at its
    /// middle height, its bottom and top at its centre.
    fn solid_in_plot(&self, frame: &Frame, outline: &[Vec2], y0: f32, y1: f32) -> Solid {
        let mid = (y0 + y1) * 0.5;
        let centre = outline.iter().fold(Vec2::ZERO, |s, p| s + *p) / outline.len().max(1) as f32;
        let plot: Vec<Vec2> = outline
            .iter()
            .map(|p| {
                let q = self.to_plot(frame, Vec3::new(p.x, mid, p.y));
                Vec2::new(q.x, q.z)
            })
            .collect();
        let lo = self.to_plot(frame, Vec3::new(centre.x, y0, centre.y)).y;
        let hi = self.to_plot(frame, Vec3::new(centre.x, y1, centre.y)).y;
        Solid {
            outline: ccw(plot),
            y0: lo,
            y1: hi,
        }
    }

    /// A palisade's logs from `base` to `top` in `cell` (design 17): baked
    /// logs [`LOG_SPACING_M`] apart along the line through the cell (to the
    /// edges it shares with the palisade's other cells, else straight
    /// across), each with a seeded lean and height, and a solid along them.
    fn logs(&mut self, columns: &Columns, cell: u32, base: u16, top: u16) {
        let Some(here) = self.cells.cell(cell) else {
            return;
        };
        let n = here.corners.len();
        let neighbours = self.cells.neighbours(cell);
        let walled = |c: u32| {
            [PALISADE_KIT, BANK_KIT]
                .iter()
                .any(|k| columns.contains_key(&(k.to_string(), c)))
        };
        let mut sides: Vec<usize> = (0..n)
            .filter(|&d| neighbours.get(d).copied().flatten().is_some_and(walled))
            .collect();
        if sides.is_empty() {
            sides = vec![0, 3 % n];
        } else if sides.len() == 1 {
            sides.push((sides[0] + n / 2) % n);
        }
        let (centre, y0) = self.plan_y(here.direction, base);
        let (_, y1) = self.plan_y(here.direction, top);
        let up = here.direction.normalize();
        let mut k = 0u32;
        for d in sides {
            let mid = (here.corners[d] + here.corners[(d + 1) % n]) * 0.5;
            let (edge, _) = self.plan_y(mid, base);
            // Solid along the logs; the logs themselves are the look.
            let across2 =
                Vec2::new(-(edge - centre).y, (edge - centre).x).normalize_or_zero() * LOG_HALF_M;
            self.solids.push(Solid {
                outline: ccw(vec![
                    centre - across2,
                    edge - across2,
                    edge + across2,
                    centre + across2,
                ]),
                y0,
                y1,
            });
            self.reach(edge);
            let len = centre.distance(edge);
            let along = (edge - centre).normalize_or_zero();
            let mut t = if k == 0 { 0.0 } else { LOG_SPACING_M };
            while t <= len {
                let p = centre + along * t;
                let lean = (roll(cell, k) - 0.5) * 0.08;
                let tall = (y1 - y0) + LOG_SINK_M + roll(cell, k + 1000) * 0.35;
                let foot = self.frame.world(Vec3::new(p.x, y0 - LOG_SINK_M, p.y));
                let across = (self.frame.x * -along.y + self.frame.z * along.x).normalize_or_zero();
                let lean_up = (up + across * lean).normalize();
                self.props.push(Prop {
                    model: PALISADE_LOGS[(roll(cell, k + 2000) * 3.0) as usize % 3],
                    at: foot,
                    up: lean_up,
                    front: (self.frame.x * along.x + self.frame.z * along.y).normalize_or_zero(),
                    tall_m: Some(tall),
                });
                t += LOG_SPACING_M;
                k += 1;
            }
        }
    }

    /// A wall's tower in `cell` (design 14): the `tower` kit's walls round
    /// the cell from `base` to `top`, a doorway onto each walk that meets it
    /// with a floor across at the walk, and a cone over it.
    pub(super) fn tower(&mut self, kit: &Kit, cell: u32, base: u16, top: u16) {
        let Some(here) = self.cells.cell(cell) else {
            return;
        };
        let faces = wall_of(kit, 0).clone();
        let n = here.corners.len();
        let neighbours = self.cells.neighbours(cell);
        let half = faces.thickness_m * 0.5;
        let (dw, dh) = kit.door_m;
        let mut walk: Option<u16> = None;
        for d in 0..n {
            let (e0, e1) = (here.corners[d], here.corners[(d + 1) % n]);
            let (p0, _) = self.plan_y(e0, base);
            let (p1, _) = self.plan_y(e1, base);
            let (_, y0) = self.plan_y((e0 + e1) * 0.5, base);
            let (_, y1) = self.plan_y((e0 + e1) * 0.5, top);
            let along = (p1 - p0).normalize_or_zero();
            let (p0, p1) = (p0 - along * half * 0.6, p1 + along * half * 0.6);
            let len = p0.distance(p1);
            let at = |u: f32| p0 + along * u;
            // The walk a neighbouring run brings to this side.
            let meets = neighbours
                .get(d)
                .copied()
                .flatten()
                .and_then(|nb| self.columns.get(&(RAMPART_KIT.to_string(), nb)))
                .and_then(|list| list.iter().map(|c| c.1).max())
                .filter(|&t| t > base && t < top);
            let (side, cap) = (faces.outside.clone(), faces.edge.clone());
            match meets {
                Some(t) => {
                    walk = Some(walk.map_or(t, |w| w.max(t)));
                    let (_, yt) = self.plan_y((e0 + e1) * 0.5, t);
                    let (u0, u1) = ((len - dw) * 0.5, (len + dw) * 0.5);
                    self.slab(at(0.0), at(len), half, y0, yt, &side, &cap);
                    self.slab(at(0.0), at(u0), half, yt, y1, &side, &cap);
                    self.slab(at(u1), at(len), half, yt, y1, &side, &cap);
                    self.slab(at(u0), at(u1), half, yt + dh, y1, &side, &cap);
                }
                None => self.slab(p0, p1, half, y0, y1, &side, &cap),
            }
        }
        if let Some(t) = walk {
            let (_, y) = self.plan_y(here.direction, t);
            let outline: Vec<Vec2> = here.corners.iter().map(|&k| self.plan_y(k, t).0).collect();
            self.prism(&outline, y - SLAB_M, y, &faces.edge, &kit.floor, false);
            self.surfaces.push(Surface::Floor {
                outline: ccw(outline),
                top: y,
                bottom: y - SLAB_M,
            });
        }
        self.roof(kit, &[cell], top, RoofShape::Cone);
    }

    /// A part of a well (design 18) in `cell` at `layer`.
    pub(super) fn well(&mut self, kit: &Kit, cell: u32, layer: u16, part: Part) {
        let Some(here) = self.cells.cell(cell) else {
            return;
        };
        let n = here.corners.len();
        let (centre, y) = self.plan_y(here.direction, layer);
        // A corner `f` of the way from the centre out.
        let ring = |c: &Self, f: f32, l: u16| -> Vec<Vec2> {
            (0..n)
                .map(|k| {
                    let p = c.plan_y(here.corners[k], l).0;
                    centre + (p - centre) * f
                })
                .collect()
        };
        match part {
            // Dug: the ground's own cells are the hole.
            Part::Shaft => {}
            // The fieldstone lining from the shaft's foot up to the ground,
            // and the water standing at its foot.
            Part::Lining => {
                // Up to the ground; a ghost, with no ground known, to the
                // shipped depth.
                let up_to = (self.ground)(cell)
                    .filter(|&g| g > layer)
                    .unwrap_or(layer + GHOST_DEPTH);
                let inner = ring(self, 0.96, layer);
                let (_, top) = self.plan_y(here.direction, up_to);
                let rep = (self.repeat)("fieldstone").max(0.1);
                for k in 0..n {
                    let (a, b) = (inner[k], inner[(k + 1) % n]);
                    let inward = (centre - (a + b) * 0.5).normalize_or_zero();
                    let len = a.distance(b);
                    self.quad(
                        "fieldstone",
                        [
                            Vec3::new(a.x, y, a.y),
                            Vec3::new(b.x, y, b.y),
                            Vec3::new(b.x, top, b.y),
                            Vec3::new(a.x, top, a.y),
                        ],
                        [
                            Vec2::new(0.0, -y / rep),
                            Vec2::new(len / rep, -y / rep),
                            Vec2::new(len / rep, -top / rep),
                            Vec2::new(0.0, -top / rep),
                        ],
                        Vec3::new(inward.x, 0.0, inward.y),
                    );
                }
                let still = (self.repeat)("still_water").max(0.1);
                let water = y + 0.4;
                for k in 1..n - 1 {
                    let ps = [inner[0], inner[k], inner[k + 1]];
                    self.tri(
                        "still_water",
                        ps.map(|p| Vec3::new(p.x, water, p.y)),
                        ps.map(|p| p / still),
                        Vec3::Y,
                    );
                }
            }
            // The fieldstone ring round the top, one form: its outer face,
            // a coping rounded over its top and its inner face down into the
            // shaft; solid all round.
            Part::Parapet => {
                let profile: [(f32, f32); 7] = [
                    (0.80, 0.0),
                    (0.80, 0.66),
                    (0.76, 0.78),
                    (0.68, 0.84),
                    (0.60, 0.78),
                    (0.56, 0.66),
                    (0.56, -0.2),
                ];
                let rep = (self.repeat)("fieldstone").max(0.1);
                for w in profile.windows(2) {
                    let ((f0, h0), (f1, h1)) = (w[0], w[1]);
                    let r0 = ring(self, f0, layer);
                    let r1 = ring(self, f1, layer);
                    for k in 0..n {
                        let j = (k + 1) % n;
                        let p = [
                            Vec3::new(r0[k].x, y + h0, r0[k].y),
                            Vec3::new(r0[j].x, y + h0, r0[j].y),
                            Vec3::new(r1[j].x, y + h1, r1[j].y),
                            Vec3::new(r1[k].x, y + h1, r1[k].y),
                        ];
                        let radial = ((r0[k] + r0[j]) * 0.5 - centre).normalize_or_zero();
                        // The profile's normal, away from the ring's middle.
                        let (df, dh) = (f1 - f0, h1 - h0);
                        let mut nrm = Vec2::new(dh, -df).normalize_or_zero();
                        let mid = Vec2::new((f0 + f1) * 0.5 - 0.68, (h0 + h1) * 0.5 - 0.4);
                        if nrm.dot(mid) < 0.0 {
                            nrm = -nrm;
                        }
                        let want = Vec3::new(radial.x * nrm.x, nrm.y, radial.y * nrm.x);
                        let run = r0[k].distance(r0[j]) / rep;
                        self.quad(
                            "fieldstone",
                            p,
                            [
                                Vec2::new(0.0, -h0 / rep),
                                Vec2::new(run, -h0 / rep),
                                Vec2::new(run, -h1 / rep),
                                Vec2::new(0.0, -h1 / rep),
                            ],
                            want.normalize_or_zero(),
                        );
                    }
                }
                let outer = ring(self, 0.80, layer);
                let inner = ring(self, 0.56, layer);
                for k in 0..n {
                    let j = (k + 1) % n;
                    self.solids.push(Solid {
                        outline: ccw(vec![outer[k], outer[j], inner[j], inner[k]]),
                        y0: y - 0.2,
                        y1: y + 0.84,
                    });
                }
            }
            // The baked posts, windlass and bucket, stood on the parapet.
            Part::Windlass => {
                let up = here.direction.normalize();
                let toward = here.corners[0] - up * here.corners[0].dot(up);
                self.props.push(Prop {
                    model: WINDLASS,
                    at: self.frame.world(Vec3::new(centre.x, y, centre.y)),
                    up,
                    front: toward.normalize_or(up.any_orthonormal_vector()),
                    tall_m: None,
                });
            }
            // A well house: four timber posts and a shingle cone over them.
            Part::Roof => {
                let posts = ring(self, 0.82, layer);
                let (_, y1) = self.plan_y(here.direction, layer + STOREY);
                let edge = wall_of(kit, 0).edge.clone();
                for k in [0, 1, 3, 4].into_iter().filter(|&k| k < n) {
                    let p = posts[k];
                    let h = POST_HALF_M;
                    let square = [
                        p + Vec2::new(-h, -h),
                        p + Vec2::new(h, -h),
                        p + Vec2::new(h, h),
                        p + Vec2::new(-h, h),
                    ];
                    self.prism(&square, y + FLOOR_LIFT_M, y1, &edge, &edge, true);
                }
                self.roof(kit, &[cell], layer + STOREY, RoofShape::Cone);
            }
        }
    }
}
