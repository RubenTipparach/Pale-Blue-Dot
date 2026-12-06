//! A shipyard's pieces cut (`vehicle-yards` design 10): the dock's stone
//! floor and its stepped walls, the crane rails on their sleepers (a rail
//! spans two points, so it is generated), and the baked caisson gate, keel
//! blocks, pump house and office placed as props. A dug cell is the
//! ground's own hole, and the staging is the planner's scaffold, cut where
//! the site's scaffolding is.

use super::{Cutter, FLOOR_LIFT_M, ccw};
use crate::building::shipyard::{self, Part};
use crate::settlement::pieces::{Solid, Surface};
use glam::{Vec2, Vec3};

/// The baked caisson gate (`assets/models/props/wall_props.glb`), standing
/// on its foot across the mouth, its front toward the basin; stretched to
/// the dock's height.
pub const CAISSON_GATE: &str = "caisson_gate";
/// The baked keel blocks: a timber stack a hull's keel rests on.
pub const KEEL_BLOCK: &str = "keel_block";
/// The baked pump house and yard office.
pub const PUMP_HOUSE: &str = "pump_house";
pub const YARD_OFFICE: &str = "yard_office";
/// The baked gantry crane and coping lamp (`vehicle-yards` design 11),
/// drawn by the app where they stand: the crane moves.
pub const GANTRY_CRANE: &str = "gantry_crane";
pub const COPING_LAMP: &str = "coping_lamp";

/// A dock wall's steps into the basin, metres, from its foot up: the
/// stepped altars of a drydock, each a third of its height.
const STEPS_M: [f32; 3] = [0.45, 0.25, 0.05];
/// How far a dock wall reaches back into the coping, metres.
const WALL_BACK_M: f32 = 0.6;
/// How far under a dock wall's or a gate's drawn top its solid stops,
/// metres: the band a walker steps up through onto the top, as a terrain
/// ledge is stepped up (design 10, "Walking the dock walls"). Under it the
/// face is a wall.
const TOP_STEP_UP_M: f32 = 0.1;
/// A rail's half width and height, and its sleepers' half length, half
/// width, height and spacing, metres.
const RAIL_HALF_M: f32 = 0.07;
const RAIL_M: f32 = 0.14;
const SLEEPER_HALF_M: f32 = 0.6;
const SLEEPER_HALF_W_M: f32 = 0.11;
const SLEEPER_M: f32 = 0.1;
const SLEEPER_EVERY_M: f32 = 0.9;
/// The pump house's and the office's half footprint, metres: their solids,
/// across their fronts and front to back (the baked pump house is 2.2 by
/// 2.4 m; the office's porch and sign stand out past its solid, walked
/// on and under).
const PUMP_HALF_M: (f32, f32) = (1.1, 1.2);
const OFFICE_HALF_M: (f32, f32) = (1.3, 1.3);

impl Cutter<'_> {
    /// The cells of the mouth's two corner edges (design 23) by key: the
    /// shipped yard's [`shipyard::Layout::corner_edges`], found on the
    /// planet from the gate's cell (`gate`, centred at `centre`) and the
    /// mouth cell across its face (`across`): each plan cell's place laid
    /// on the plane those two span, and the nearest patch cell within four
    /// steps of the gate taken, if one is within half a cell of it. The
    /// corners are mirror images across the gate's row, so a chart's mirror
    /// finds the same two.
    fn mouth_corners(&self, gate: u32, across: u32, centre: Vec2, layer: u16) -> Vec<(u32, u32)> {
        let (Some(preset), Some(a)) = (shipyard::shipped(), self.cells.cell(across)) else {
            return Vec::new();
        };
        let layout = shipyard::layout(preset);
        let ahead = self.plan_y(a.direction, layer).0 - centre;
        let spacing = ahead.length();
        if spacing < 1e-3 {
            return Vec::new();
        }
        let ex = ahead / spacing;
        let ez = Vec2::new(-ex.y, ex.x);
        let g = crate::building::plan::middle(layout.gate);
        let place = |h| {
            let (x, z) = crate::building::plan::middle(h);
            let k = spacing / 3f32.sqrt();
            centre + ex * ((x - g.0) * k) + ez * ((z - g.1) * k)
        };
        let mut near = vec![gate];
        let mut seen = std::collections::BTreeSet::from([gate]);
        for _ in 0..4 {
            let ring: Vec<u32> = near
                .iter()
                .flat_map(|&k| self.cells.neighbours(k))
                .flatten()
                .filter(|k| seen.insert(*k))
                .collect();
            near.extend(ring);
        }
        let find = |h| {
            let want = place(h);
            near.iter()
                .filter_map(|&k| {
                    let c = self.cells.cell(k)?;
                    Some((k, self.plan_y(c.direction, layer).0.distance(want)))
                })
                .filter(|&(_, d)| d < spacing * 0.5)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k)
        };
        layout
            .corner_edges()
            .into_iter()
            .filter_map(|(c, n)| {
                let (c, n) = (find(c)?, find(n)?);
                self.cells.adjacent(c, n).then_some((c, n))
            })
            .collect()
    }

    pub(super) fn yard(&mut self, cell: u32, across: u32, layer: u16, part: Part) {
        let Some(here) = self.cells.cell(cell) else {
            return;
        };
        let (centre, y) = self.plan_y(here.direction, layer);
        // The dock's coping, from the shipped preset's numbers.
        let preset = shipyard::shipped();
        let top = layer + preset.map_or(8, |p| p.basin_layers + p.coping_layers);
        let toward = |c: &Self| {
            c.cells
                .cell(across)
                .map(|a| (c.plan_y(a.direction, layer).0 - centre).normalize_or(Vec2::X))
                .unwrap_or(Vec2::X)
        };
        match part {
            // The ground's own hole, the planner's scaffold, and the gantry
            // crane, which moves and is drawn where it stands by the app.
            Part::Dig | Part::SeaCut | Part::Scaffold | Part::Gantry => {}
            // A hangar's: cut with its bay's frame by `hangar::structure`,
            // which knows the bay's lines (design 13).
            Part::HangarFloor
            | Part::HangarWall
            | Part::HangarHeader
            | Part::RoofRib
            | Part::RoofSheet
            | Part::Gable
            | Part::HangarDoor
            | Part::HangarBench
            | Part::MooringMast
            | Part::HangarLamp => {}
            Part::DockFloor => {
                let outline: Vec<Vec2> = here
                    .corners
                    .iter()
                    .map(|&k| self.plan_y(k, layer).0)
                    .collect();
                let top_y = y + FLOOR_LIFT_M;
                self.prism(&outline, top_y - 0.25, top_y, "stone", "flag", true);
                self.surfaces.push(Surface::Floor {
                    outline: ccw(outline),
                    top: top_y,
                    bottom: top_y - 0.25,
                });
            }
            Part::DockWall => {
                let Some((e0, e1)) = self.cells.edge(cell, across) else {
                    return;
                };
                let (a, b) = (self.plan_y(e0, layer).0, self.plan_y(e1, layer).0);
                let out = ((a + b) * 0.5 - centre).normalize_or(Vec2::X);
                let (_, y_top) = self.plan_y(here.direction, top);
                let rise = (y_top - y) / STEPS_M.len() as f32;
                // Run a little past both corners, so walls meeting at an
                // angle close.
                let along = (b - a).normalize_or_zero() * 0.3;
                for (k, step) in STEPS_M.iter().enumerate() {
                    let y0 = y + rise * k as f32;
                    // The top step's top reaches WALL_BACK_M into the
                    // coping, whose ground's top is exactly `y_top`: lifted
                    // as the dock floor is, so the two faces never share a
                    // plane and fight (the owner's "z fighting", 2026-12-04).
                    let y1 = if k + 1 == STEPS_M.len() {
                        y_top + FLOOR_LIFT_M
                    } else {
                        y + rise * (k + 1) as f32
                    };
                    let quad = [
                        a - along - out * step,
                        b + along - out * step,
                        b + along + out * WALL_BACK_M,
                        a - along + out * WALL_BACK_M,
                    ];
                    // Drawn to its top; walked on at its top (a floor the
                    // walker and the bot's route model both stand on), and
                    // a solid face up to just under it.
                    self.prism(&quad, y0 - 0.2, y1, "stone", "stone", false);
                    let outline = ccw(quad.to_vec());
                    self.solids.push(Solid {
                        outline: outline.clone(),
                        y0: y0 - 0.2,
                        y1: y1 - TOP_STEP_UP_M,
                    });
                    self.surfaces.push(Surface::Floor {
                        outline,
                        top: y1,
                        bottom: y0 - 0.2,
                    });
                }
                self.reach(a);
                self.reach(b);
            }
            Part::Gate => {
                let Some((e0, e1)) = self.cells.edge(cell, across) else {
                    return;
                };
                let (a, b) = (self.plan_y(e0, layer).0, self.plan_y(e1, layer).0);
                let mid = (a + b) * 0.5;
                let inward = (centre - mid).normalize_or(Vec2::X);
                let (_, y_top) = self.plan_y(here.direction, top);
                self.prop(CAISSON_GATE, mid, y, inward, Some(y_top - y));
                let across_m = Vec2::new(-inward.y, inward.x) * 6.4;
                let quad = [
                    mid - across_m - inward * 0.4,
                    mid + across_m - inward * 0.4,
                    mid + across_m + inward * 0.4,
                    mid - across_m + inward * 0.4,
                ];
                // Its solid: a wall across the mouth as wide as the gate,
                // and its top walked on, as a dock wall's is.
                let outline = ccw(quad.to_vec());
                self.solids.push(Solid {
                    outline: outline.clone(),
                    y0: y,
                    y1: y_top - TOP_STEP_UP_M,
                });
                self.surfaces.push(Surface::Floor {
                    outline,
                    top: y_top,
                    bottom: y,
                });
                self.reach(mid + across_m);
                self.reach(mid - across_m);
                // The mouth's corners (design 23): the slanted gate edges
                // behind the gate's face, which the straight gate does not
                // reach, take a dock wall's steps, so the basin's end meets
                // its sides in stone. Drawn with the gate, not as pieces of
                // their own, so no yard gains a piece to build.
                for (c, n) in self.mouth_corners(cell, across, centre, layer) {
                    self.yard(c, n, layer, Part::DockWall);
                }
            }
            Part::KeelBlock => {
                let front = toward(self);
                self.prop(KEEL_BLOCK, centre, y + FLOOR_LIFT_M, front, None);
            }
            Part::PumpHouse | Part::Office => {
                let front = toward(self);
                let (model, half) = if part == Part::PumpHouse {
                    (PUMP_HOUSE, PUMP_HALF_M)
                } else {
                    (YARD_OFFICE, OFFICE_HALF_M)
                };
                self.prop(model, centre, y, front, None);
                let side = Vec2::new(-front.y, front.x) * half.0;
                let fore = front * half.1;
                self.solids.push(Solid {
                    outline: ccw(vec![
                        centre - side - fore,
                        centre + side - fore,
                        centre + side + fore,
                        centre - side + fore,
                    ]),
                    y0: y,
                    y1: y + 2.4,
                });
                self.reach(centre + side + fore);
            }
            Part::CraneRail => {
                let Some(there) = self.cells.cell(across) else {
                    return;
                };
                let mut end = self.plan_y(there.direction, layer).0;
                // The last length stops at the coping's edge, never out over
                // the mouth.
                if !self.rails.contains(&across) {
                    end = (centre + end) * 0.5;
                }
                let dir = (end - centre).normalize_or(Vec2::X);
                let len = centre.distance(end);
                let side = Vec2::new(-dir.y, dir.x);
                // The sleepers across, then the rail along them.
                let mut u = SLEEPER_EVERY_M * 0.5;
                while u < len {
                    let p = centre + dir * u;
                    self.slab(
                        p - side * SLEEPER_HALF_M,
                        p + side * SLEEPER_HALF_M,
                        SLEEPER_HALF_W_M,
                        y,
                        y + SLEEPER_M,
                        "timber",
                        "timber",
                    );
                    u += SLEEPER_EVERY_M;
                }
                self.slab(
                    centre,
                    end,
                    RAIL_HALF_M,
                    y + SLEEPER_M,
                    y + SLEEPER_M + RAIL_M,
                    "iron",
                    "iron",
                );
                self.reach(end);
            }
        }
    }

    /// A baked prop at plan point `at` on height `y`, its front along plan
    /// `front`.
    fn prop(&mut self, model: &'static str, at: Vec2, y: f32, front: Vec2, tall_m: Option<f32>) {
        let f = self.frame;
        let world_front = (f.x * front.x + f.z * front.y).normalize_or(f.x);
        self.props.push(super::Prop {
            model,
            at: f.world(Vec3::new(at.x, y, at.y)),
            up: f.y,
            front: world_front,
            tall_m,
        });
        self.reach(at);
    }
}
