//! The hangar and the airship hangar (`vehicle-yards` design 13; the owner,
//! 2026-12-03, on M6's Yards tab: "Looks good. Build it in game").
//!
//! A hangar is a fixed blueprint (a `yards` row with its `hangar` numbers)
//! set out on dry, level-enough land from the aerial view. Its pieces are
//! `Shape::Yard` pieces of the appended hangar parts, built in five stages
//! in the Yards tab's order (`docs/mockups/building/yards.js`): floor and
//! apron, walls, roof, doors and bench (and the mooring mast), lamps.
//!
//! Its bay is a rectangle on the plan's offset grid, its walls straight
//! lines along the rectangle, as the tab draws them; a hex row's cells do
//! not line up with a straight wall, so the walls and the barrel roof are
//! cut here ([`structure`]) in the bay's own frame, laid on the planet
//! through the site's cells, and not by the per-plot cut, which knows only
//! a piece's cells. A piece's place in the bay (a wall's side, a rib's or a
//! door leaf's index) is its position in [`bits`], the one list both the
//! pieces and the cut come from.

use super::plan::{Hex, PlanCells, middle};
use super::shipyard::{Part, YardPreset, cell_radius_m};
use super::{Piece, Shape};
use crate::locale::{Localized, tr};
use crate::settlement::pieces::{BuildingSolids, Frame, MeshBuf, Meshes, Solid, Surface};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The kit a hangar's pieces are drawn with: its own textures, by part.
pub const HANGAR_KIT: &str = "yard";

/// A hangar's own numbers (`blueprints.ron`, a `yards` row's `hangar`).
/// Cells are the plan's offset cells `(column, row)`: rows count toward
/// the doors, and an odd row sits half a cell along, as the Yards tab's.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HangarSpec {
    /// The bay: columns `c0..=c1`, rows `r0..=r1`; the doors on row `r1`'s
    /// front.
    pub bay: (i32, i32, i32, i32),
    /// Its walls' height and how far the barrel roof rises over them, m.
    pub wall_m: f32,
    pub roof_rise_m: f32,
    /// The apron's rectangles before the doors, as `bay`.
    pub apron: Vec<(i32, i32, i32, i32)>,
    /// The mooring mast's cell, for an airship hangar.
    #[serde(default)]
    pub mast: Option<(i32, i32)>,
    /// A roof rib about every this many metres of the bay's depth (three
    /// at least).
    pub rib_every_m: f32,
    /// How far any cell's ground may stand from the doors' cell's, layers.
    pub level_layers: u16,
    /// The mooring mast's height, m.
    #[serde(default)]
    pub mast_m: f32,
}

impl HangarSpec {
    pub fn validate(&self, id: &str) -> Result<(), String> {
        let (c0, c1, r0, r1) = self.bay;
        if c1 - c0 < 3 || r1 - r0 < 2 {
            return Err(format!("yard {id}: a hangar's bay is at least 4 by 3"));
        }
        let positive = [
            ("wall_m", self.wall_m),
            ("roof_rise_m", self.roof_rise_m),
            ("rib_every_m", self.rib_every_m),
        ];
        for (name, v) in positive {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("yard {id}: {name} above zero"));
            }
        }
        if self.mast.is_some() && !(self.mast_m.is_finite() && self.mast_m > 0.0) {
            return Err(format!("yard {id}: a mast needs its mast_m"));
        }
        if self
            .apron
            .iter()
            .any(|a| a.1 < a.0 || a.3 < a.2 || a.2 <= r1)
        {
            return Err(format!("yard {id}: an apron lies before the doors"));
        }
        Ok(())
    }
}

/// A plan offset cell as an axial one: the presets' rule.
pub fn axial(c: i32, r: i32) -> Hex {
    (c - (r - (r & 1)) / 2, r)
}

fn rect(c0: i32, c1: i32, r0: i32, r1: i32) -> Vec<Hex> {
    (r0..=r1)
        .flat_map(|r| (c0..=c1).map(move |c| axial(c, r)))
        .collect()
}

/// A hangar's blueprint on the plan, before it is laid: its cells, and
/// its bay's rectangle in plan cell radii (`x` along the doors, `z` toward
/// them).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub bay: Vec<Hex>,
    pub apron: Vec<Hex>,
    pub mast: Option<Hex>,
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
}

impl Layout {
    /// The cells it stands on: the bay, then the apron.
    pub fn footprint(&self) -> Vec<Hex> {
        let mut seen = BTreeSet::new();
        self.bay
            .iter()
            .chain(&self.apron)
            .chain(&self.mast)
            .copied()
            .filter(|c| seen.insert(*c))
            .collect()
    }

    /// How far from the origin its cells reach, cells.
    pub fn reach(&self) -> i32 {
        self.footprint()
            .iter()
            .map(|&c| super::plan::distance(c))
            .max()
            .unwrap_or(0)
            + 2
    }

    /// The doors' cell: the front row's middle.
    pub fn doors(&self) -> Hex {
        let front = self.bay.iter().map(|c| c.1).max().unwrap_or(0);
        let row: Vec<Hex> = self.bay.iter().copied().filter(|c| c.1 == front).collect();
        row[row.len() / 2]
    }

    /// The bay's middle across, and its depth and width, plan cell radii.
    pub fn centre_x(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
}

/// The blueprint's cells (the Yards tab's `hangarPieces` rectangle).
pub fn layout(spec: &HangarSpec) -> Layout {
    let (c0, c1, r0, r1) = spec.bay;
    let w = 3f32.sqrt();
    let apron: Vec<Hex> = spec
        .apron
        .iter()
        .flat_map(|&(a0, a1, b0, b1)| rect(a0, a1, b0, b1))
        .collect();
    Layout {
        bay: rect(c0, c1, r0, r1),
        apron,
        mast: spec.mast.map(|(c, r)| axial(c, r)),
        x0: w * c0 as f32 - w * 0.5,
        x1: w * c1 as f32 + w * 0.5,
        z0: 1.5 * r0 as f32 - 0.5,
        z1: 1.5 * r1 as f32 + 0.5,
    }
}

/// A hangar set out on a site (the `building-site` record's `hangar`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HangarPlan {
    /// The preset, `hangar` or `airship_hangar`.
    pub preset: String,
    /// The first air layer over the doors' cell when it was set out: the
    /// floor's.
    pub floor: u16,
}

/// Why a hangar is not set out here (design 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A cell of its footprint is water, or off the land.
    Wet,
    /// A cell's ground stands more than `level_layers` from the doors'.
    Uneven,
}

impl Refused {
    pub fn key(self) -> &'static str {
        match self {
            Refused::Wet => "hangar.refused.wet",
            Refused::Uneven => "hangar.refused.uneven",
        }
    }

    pub fn text(self) -> Localized {
        tr(self.key())
    }
}

/// Whether a hangar is set out where `ground` reads each plan cell: its
/// first air layer over the ground, and whether water stands there (`None`
/// is a cell not on the land). The floor is the doors' cell's.
pub fn site(
    spec: &HangarSpec,
    ground: &dyn Fn(Hex) -> Option<(u16, bool)>,
) -> Result<u16, Refused> {
    let l = layout(spec);
    let (floor, wet) = ground(l.doors()).ok_or(Refused::Wet)?;
    if wet {
        return Err(Refused::Wet);
    }
    for c in l.footprint() {
        let (g, wet) = ground(c).ok_or(Refused::Wet)?;
        if wet {
            return Err(Refused::Wet);
        }
        if g.abs_diff(floor) > spec.level_layers {
            return Err(Refused::Uneven);
        }
    }
    Ok(floor)
}

/// What a piece is in the bay, for the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bit {
    Floor(Hex),
    /// A wall from `a` to `b` on the plan (cell radii), the bay inside on
    /// its left.
    Wall(Vec2, Vec2),
    Header,
    Rib(f32),
    /// The roof between two ribs, `left` or right of the ridge.
    Sheet(f32, f32, bool),
    Gable(bool),
    Door(u8),
    Bench,
    Mast,
    /// A lamp at a plan point, facing along the plan direction.
    Lamp(Vec2, Vec2),
}

/// The ribs' places along the bay's depth, back to front, plan cell radii.
pub fn ribs(l: &Layout, spec: &HangarSpec) -> Vec<f32> {
    let r = cell_radius_m();
    let depth_m = (l.z1 - l.z0) * r;
    let n = ((depth_m / spec.rib_every_m).round() as usize + 1).max(3);
    (0..n)
        .map(|i| l.z0 + (l.z1 - l.z0) * i as f32 / (n - 1) as f32)
        .collect()
}

/// Every piece of a hangar with what it is, in its stages' order: the one
/// list its pieces ([`pieces`]) and its cut ([`structure`]) come from.
/// A piece's `across` and `layer` past the floor tell apart pieces in the
/// same cell (a rib's, a sheet's, a door leaf's index).
pub fn bits(spec: &HangarSpec, plan: &HangarPlan, laid: &Laid) -> Vec<(Piece, Bit)> {
    let l = &laid.layout;
    let (c0, c1, r0, r1) = spec.bay;
    let floor = plan.floor;
    let key = |c: Hex| laid.key(c);
    let mut out = Vec::new();
    let mut push = |cell: Hex, across: Hex, index: u16, part: Part, bit: Bit| {
        out.push((
            Piece::new(
                HANGAR_KIT,
                Shape::Yard {
                    cell: key(cell),
                    across: key(across),
                    layer: floor + index,
                    part,
                },
            ),
            bit,
        ));
    };
    // Floor and apron: a flag a cell, nearest the doors first.
    let front = Vec2::new(l.centre_x(), l.z1);
    let mut cells = l.footprint();
    cells.sort_by(|a, b| {
        let d = |c: &Hex| Vec2::from(middle(*c)).distance(front);
        d(a).total_cmp(&d(b)).then(a.cmp(b))
    });
    for c in cells {
        push(c, c, 0, Part::HangarFloor, Bit::Floor(c));
    }
    // Walls: down the left side, across the back, up the right; a bay of
    // wall a row or a column; then the doors' header.
    let nz = r1 - r0 + 1;
    let nx = c1 - c0 + 1;
    let (x0, x1, z0, z1) = (l.x0, l.x1, l.z0, l.z1);
    let at_z = |i: i32| z0 + (z1 - z0) * i as f32 / nz as f32;
    let at_x = |i: i32| x0 + (x1 - x0) * i as f32 / nx as f32;
    for i in (0..nz).rev() {
        push(
            axial(c0, r0 + i),
            axial(c0 + 1, r0 + i),
            0,
            Part::HangarWall,
            Bit::Wall(Vec2::new(x0, at_z(i + 1)), Vec2::new(x0, at_z(i))),
        );
    }
    for i in 0..nx {
        push(
            axial(c0 + i, r0),
            axial(c0 + i, r0 + 1),
            0,
            Part::HangarWall,
            Bit::Wall(Vec2::new(at_x(i), z0), Vec2::new(at_x(i + 1), z0)),
        );
    }
    for i in 0..nz {
        push(
            axial(c1, r0 + i),
            axial(c1 - 1, r0 + i),
            0,
            Part::HangarWall,
            Bit::Wall(Vec2::new(x1, at_z(i)), Vec2::new(x1, at_z(i + 1))),
        );
    }
    push(
        axial(c0, r1),
        axial(c1, r1),
        0,
        Part::HangarHeader,
        Bit::Header,
    );
    // The roof: the ribs back to front, the sheets between them, each side
    // of the ridge, then the two gables.
    let zs = ribs(l, spec);
    let row_at = |z: f32| ((z / 1.5).round() as i32).clamp(r0, r1);
    for (i, &z) in zs.iter().enumerate().rev() {
        push(
            axial(c0, row_at(z)),
            axial(c1, row_at(z)),
            i as u16,
            Part::RoofRib,
            Bit::Rib(z),
        );
    }
    for i in 0..zs.len() - 1 {
        for left in [true, false] {
            let (a, b) = (axial(c0, row_at(zs[i])), axial(c1, row_at(zs[i])));
            let (cell, across) = if left { (a, b) } else { (b, a) };
            push(
                cell,
                across,
                i as u16,
                Part::RoofSheet,
                Bit::Sheet(zs[i], zs[i + 1], left),
            );
        }
    }
    push(
        axial(c0, r0),
        axial(c1, r0),
        0,
        Part::Gable,
        Bit::Gable(true),
    );
    push(
        axial(c1, r1),
        axial(c0, r1),
        0,
        Part::Gable,
        Bit::Gable(false),
    );
    // The doors (six leaves), the bench at the back, the mooring mast.
    for i in 0..6u8 {
        push(
            axial(c0, r1),
            axial(c1, r1),
            u16::from(i),
            Part::HangarDoor,
            Bit::Door(i),
        );
    }
    let back_mid = axial((c0 + c1) / 2, r0);
    push(back_mid, back_mid, 0, Part::HangarBench, Bit::Bench);
    if let Some(m) = l.mast {
        push(m, m, 0, Part::MooringMast, Bit::Mast);
    }
    // The lamps: either side of the doors, on the apron, two inside at the
    // back, and by the mast.
    let w = 3f32.sqrt();
    let r = cell_radius_m();
    let m = |v: f32| v / r;
    let mut lamps = vec![
        (Vec2::new(x0 + m(1.2), z1 + m(1.4)), Vec2::Y),
        (Vec2::new(x1 - m(1.2), z1 + m(1.4)), Vec2::Y),
    ];
    let apron_front = l
        .apron
        .iter()
        .map(|c| middle(*c).1)
        .fold(z1, f32::max)
        .min(z1 + m(6.0));
    lamps.push((Vec2::new(l.centre_x() + w * 1.5, apron_front), Vec2::Y));
    lamps.push((Vec2::new(x0 + m(1.6), z0 + m(1.6)), Vec2::new(1.0, 1.0)));
    lamps.push((Vec2::new(x1 - m(1.6), z0 + m(1.6)), Vec2::new(-1.0, 1.0)));
    if let Some(mc) = l.mast {
        let p = Vec2::from(middle(mc));
        lamps.push((p + Vec2::new(m(3.0), -m(2.0)), Vec2::Y));
    }
    let foot = laid.layout.footprint();
    for (i, (p, face)) in lamps.into_iter().enumerate() {
        // Its cell: the footprint's nearest.
        let cell = foot
            .iter()
            .copied()
            .min_by(|a, b| {
                Vec2::from(middle(*a))
                    .distance(p)
                    .total_cmp(&Vec2::from(middle(*b)).distance(p))
            })
            .unwrap_or(l.doors());
        push(cell, cell, i as u16, Part::HangarLamp, Bit::Lamp(p, face));
    }
    out
}

/// A hangar's pieces where it stands.
pub fn pieces(spec: &HangarSpec, plan: &HangarPlan, laid: &Laid) -> Vec<Piece> {
    bits(spec, plan, laid).into_iter().map(|(p, _)| p).collect()
}

/// The blueprint laid on the planet: the plan cells by key.
pub struct Laid {
    pub layout: Layout,
    pub keys: BTreeMap<Hex, u32>,
}

impl Laid {
    pub fn key(&self, c: Hex) -> u32 {
        self.keys[&c]
    }
}

/// Lay `spec` with `cells` (the site's origin and turn): every cell it
/// names, and the bay's next column and row its walls' pieces name.
pub fn lay(spec: &HangarSpec, cells: &PlanCells) -> Result<Laid, String> {
    let layout = layout(spec);
    let (c0, c1, r0, r1) = spec.bay;
    let mut want: BTreeSet<Hex> = layout.footprint().into_iter().collect();
    for r in r0..=r1 {
        want.insert(axial(c0 + 1, r));
        want.insert(axial(c1 - 1, r));
    }
    for c in c0..=c1 {
        want.insert(axial(c, r0 + 1));
    }
    let mut keys = BTreeMap::new();
    for c in want {
        keys.insert(c, cells.key(c)?);
    }
    Ok(Laid { layout, keys })
}

/// The `PlanCells` a hangar site is laid with, on `patch`.
pub fn plan_cells<'a>(
    patch: &'a crate::settlement::chart::Patch,
    spec: &HangarSpec,
    origin: u32,
    turn: u8,
) -> Option<PlanCells<'a>> {
    let at = patch.keys.iter().position(|&k| k == origin)?;
    Some(PlanCells::new(
        patch,
        at,
        usize::from(turn % 6),
        layout(spec).reach(),
    ))
}

/// A hangar site's record body, set out with `yard` on it.
pub fn site_body(
    preset: &YardPreset,
    plan: HangarPlan,
    origin: u32,
    turn: u8,
) -> super::site::SiteBody {
    let floor = plan.floor;
    super::site::SiteBody {
        name: format!("blueprint.preset.{}", preset.id),
        preset: None,
        plan: super::plan::Plan::new(HANGAR_KIT),
        chart: super::site::SiteChart {
            origin,
            turn,
            base: floor,
        },
        marked: BTreeMap::new(),
        scaffold: BTreeSet::new(),
        cleared: false,
        wall: None,
        well: None,
        aqueduct: None,
        yard: Some(preset.kind),
        shipyard: None,
        hangar: Some(plan),
        bill: super::site::BILL_CEMENT,
    }
}

/// A hangar site's pieces where it stands, with the patch its origin is on.
pub fn site_pieces(
    body: &super::site::SiteBody,
    presets: &super::presets::Presets,
    patch: &crate::settlement::chart::Patch,
) -> Option<Vec<Piece>> {
    let plan = body.hangar.as_ref()?;
    let preset = presets.yard(&plan.preset)?;
    let spec = preset.hangar.as_ref()?;
    let cells = plan_cells(patch, spec, body.chart.origin, body.chart.turn)?;
    let laid = lay(spec, &cells).ok()?;
    Some(pieces(spec, plan, &laid))
}

// ------------------------------------------------------------------ the cut

/// The baked props a hangar places (`tools/art/hangar_props.py`).
pub const HANGAR_DOOR: &str = "hangar_door";
/// The airship hangar's leaf: a sixth of its doorway, as tall as its doors.
pub const AIRSHIP_DOOR: &str = "airship_door";
pub const HANGAR_LAMP: &str = "hangar_lamp";
pub const HANGAR_BENCH: &str = "hangar_bench";
pub const MOORING_MAST: &str = "mooring_mast";

/// A hangar's walls and roof cut where it stands: its meshes by texture
/// (planet-local), its solids and floors for the walker in its frame, and
/// its baked props. Only the pieces `built` says stand are cut.
pub struct HangarCut {
    pub meshes: Meshes,
    pub solids: BuildingSolids,
    pub props: Vec<super::cut::Prop>,
    /// Its lamps: a cell and layer each, for the cell light field.
    pub lamps: Vec<(u32, u16)>,
}

/// The bay's frame on the planet: its origin on the floor at the bay's
/// front middle, `x` along the doors, `y` up, `z` toward the doors; plan
/// points in cell radii map through it in metres.
pub struct BayFrame {
    pub frame: Frame,
    /// The plan point at the frame's origin.
    pub origin: Vec2,
}

impl BayFrame {
    /// From the laid cells' middles: `x` along the bay's front row, `z`
    /// from its back row to its front, up the planet's there, the origin
    /// at the floor's height `radius` from the centre.
    pub fn of(
        spec: &HangarSpec,
        laid: &Laid,
        direction: &dyn Fn(u32) -> Option<Vec3>,
        radius: f32,
    ) -> Option<Self> {
        let (c0, c1, r0, r1) = spec.bay;
        let p = |c: Hex| direction(laid.key(c)).map(|d| d.normalize() * radius);
        let (a, b) = (p(axial(c0, r1))?, p(axial(c1, r1))?);
        let back = p(axial(c0, r0))?;
        let l = &laid.layout;
        let (pa, pb) = (
            Vec2::from(middle(axial(c0, r1))),
            Vec2::from(middle(axial(c1, r1))),
        );
        // The plan point at the front row's middle, its place between a and b.
        let origin_plan = Vec2::new(l.centre_x(), l.z1);
        let t = (origin_plan.x - pa.x) / (pb.x - pa.x);
        let up = a.lerp(b, t).normalize();
        let x = ((b - a) - up * (b - a).dot(up)).normalize_or_zero();
        let toward = a - back;
        let z = (toward - up * toward.dot(up) - x * toward.dot(x)).normalize_or_zero();
        if x == Vec3::ZERO || z == Vec3::ZERO {
            return None;
        }
        // The front row's middles are half a cell radius behind the bay's
        // front, where the origin is.
        let origin = up * radius + z * (0.5 * cell_radius_m());
        Some(BayFrame {
            frame: Frame {
                origin,
                x,
                y: up,
                z,
            },
            origin: origin_plan,
        })
    }

    /// A plan point (cell radii) at height `y` over the floor, in the
    /// frame's metres.
    pub fn local(&self, p: Vec2, y: f32) -> Vec3 {
        let r = cell_radius_m();
        Vec3::new((p.x - self.origin.x) * r, y, (p.y - self.origin.y) * r)
    }
}

/// Triangles into one texture's buffer, in the frame, made planet-local.
struct Buf<'a> {
    frame: &'a Frame,
    meshes: &'a mut Meshes,
    repeat: &'a dyn Fn(&str) -> f32,
}

impl Buf<'_> {
    fn tri(&mut self, texture: &str, p: [Vec3; 3], uv: [Vec2; 3]) {
        let f = *self.frame;
        let buf: &mut MeshBuf = self.meshes.entry(texture.to_string()).or_default();
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let wn = (f.x * n.x + f.y * n.y + f.z * n.z).normalize_or_zero();
        for (q, t) in p.iter().zip(uv) {
            buf.positions.push(f.world(*q).to_array());
            buf.normals.push(wn.to_array());
            buf.uvs.push(t.to_array());
        }
    }

    /// A quad `a b c d`, counter-clockwise seen from outside, its texture
    /// laid by world metres along `u` and `v` from `a`.
    fn quad(&mut self, texture: &str, q: [Vec3; 4]) {
        let rep = (self.repeat)(texture).max(0.25);
        let u = (q[1] - q[0]).normalize_or_zero();
        let v = (q[3] - q[0]).normalize_or_zero();
        let uv = |p: Vec3| Vec2::new((p - q[0]).dot(u), -(p - q[0]).dot(v)) / rep;
        self.tri(texture, [q[0], q[1], q[2]], [uv(q[0]), uv(q[1]), uv(q[2])]);
        self.tri(texture, [q[0], q[2], q[3]], [uv(q[0]), uv(q[2]), uv(q[3])]);
    }

    /// A box from `lo` to `hi` in the frame, all six faces.
    fn cuboid(&mut self, texture: &str, lo: Vec3, hi: Vec3) {
        let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let (a, b) = (lo, hi);
        // -x, +x, -z, +z, top, bottom
        self.quad(
            texture,
            [
                c(a.x, a.y, b.z),
                c(a.x, a.y, a.z),
                c(a.x, b.y, a.z),
                c(a.x, b.y, b.z),
            ],
        );
        self.quad(
            texture,
            [
                c(b.x, a.y, a.z),
                c(b.x, a.y, b.z),
                c(b.x, b.y, b.z),
                c(b.x, b.y, a.z),
            ],
        );
        self.quad(
            texture,
            [
                c(a.x, a.y, a.z),
                c(b.x, a.y, a.z),
                c(b.x, b.y, a.z),
                c(a.x, b.y, a.z),
            ],
        );
        self.quad(
            texture,
            [
                c(b.x, a.y, b.z),
                c(a.x, a.y, b.z),
                c(a.x, b.y, b.z),
                c(b.x, b.y, b.z),
            ],
        );
        self.quad(
            texture,
            [
                c(a.x, b.y, a.z),
                c(b.x, b.y, a.z),
                c(b.x, b.y, b.z),
                c(a.x, b.y, b.z),
            ],
        );
        self.quad(
            texture,
            [
                c(a.x, a.y, b.z),
                c(b.x, a.y, b.z),
                c(b.x, a.y, a.z),
                c(a.x, a.y, a.z),
            ],
        );
    }
}

/// The barrel's half width (to the walls' outer faces, eaves past them)
/// and rise, m, and its point at angle `t` (0 at the right wall, pi at the
/// left), `inset` in from its outer face.
fn arch(half: f32, rise: f32, wall: f32, t: f32, inset: f32) -> (f32, f32) {
    let a = half - inset;
    let b = rise - inset * rise / half;
    (a * t.cos(), wall + b * t.sin())
}

/// Cut a hangar's built pieces (see [`HangarCut`]). `corners` gives a
/// cell's corner directions; `repeat` a texture's metres.
pub fn structure(
    spec: &HangarSpec,
    plan: &HangarPlan,
    laid: &Laid,
    bay: &BayFrame,
    corners: &dyn Fn(u32) -> Option<Vec<Vec3>>,
    built: &dyn Fn(&Piece) -> bool,
    repeat: &dyn Fn(&str) -> f32,
) -> HangarCut {
    let frame = bay.frame;
    let r = cell_radius_m();
    let l = &laid.layout;
    let half = (l.x1 - l.x0) * r * 0.5;
    let cx = bay.local(Vec2::new(l.centre_x(), l.z1), 0.0).x;
    let wall = spec.wall_m;
    let rise = spec.roof_rise_m;
    let mut meshes = Meshes::new();
    let mut solids = Vec::new();
    let mut surfaces = Vec::new();
    let mut props = Vec::new();
    let mut lamps = Vec::new();
    let mut reach: f32 = 1.0;
    {
        let mut buf = Buf {
            frame: &frame,
            meshes: &mut meshes,
            repeat,
        };
        for (piece, bit) in bits(spec, plan, laid) {
            if !built(&piece) {
                continue;
            }
            let Shape::Yard { cell, .. } = piece.shape else {
                continue;
            };
            match bit {
                Bit::Floor(_) => {
                    let Some(dirs) = corners(cell) else {
                        continue;
                    };
                    let outline: Vec<Vec2> = dirs.iter().map(|d| frame.plane(*d)).collect();
                    let n = outline.len();
                    let mid = outline.iter().copied().sum::<Vec2>() / n as f32;
                    let rep = repeat("flag").max(0.25);
                    for i in 0..n {
                        let (a, b) = (outline[i], outline[(i + 1) % n]);
                        let p = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y);
                        let uv = |v: Vec2| v / rep;
                        let t = [p(mid, 0.04), p(b, 0.04), p(a, 0.04)];
                        let (n0, n1) = ((t[1] - t[0]).cross(t[2] - t[0]), Vec3::Y);
                        if n0.dot(n1) >= 0.0 {
                            buf.tri("flag", t, [uv(mid), uv(b), uv(a)]);
                        } else {
                            buf.tri("flag", [t[0], t[2], t[1]], [uv(mid), uv(a), uv(b)]);
                        }
                        reach = reach.max(a.length());
                    }
                    surfaces.push(Surface::Floor {
                        outline: ccw(outline),
                        top: 0.04,
                        bottom: -0.2,
                    });
                }
                Bit::Wall(a, b) => {
                    let (a, b) = (bay.local(a, 0.0), bay.local(b, 0.0));
                    let along = (b - a).normalize_or_zero();
                    // Outward: the bay is on the wall's left.
                    let out = Vec3::new(along.z, 0.0, -along.x);
                    let slab =
                        |buf: &mut Buf, tex: &str, inner: f32, outer: f32, y0: f32, y1: f32| {
                            let i0 = a - out * inner;
                            let i1 = b - out * inner;
                            let o0 = a + out * outer;
                            let o1 = b + out * outer;
                            let y = |v: Vec3, h: f32| Vec3::new(v.x, h, v.z);
                            buf.quad(tex, [y(o0, y0), y(o1, y0), y(o1, y1), y(o0, y1)]);
                            buf.quad(tex, [y(i1, y0), y(i0, y0), y(i0, y1), y(i1, y1)]);
                            buf.quad(tex, [y(o0, y1), y(o1, y1), y(i1, y1), y(i0, y1)]);
                            buf.quad(tex, [y(i0, y0), y(o0, y0), y(o0, y1), y(i0, y1)]);
                            buf.quad(tex, [y(o1, y0), y(i1, y0), y(i1, y1), y(o1, y1)]);
                        };
                    slab(&mut buf, "fieldstone", 0.3, 0.3, 0.0, 1.2);
                    slab(&mut buf, "boards", 0.2, 0.2, 1.2, wall - 0.3);
                    slab(&mut buf, "timber", 0.35, 0.35, wall - 0.3, wall);
                    // A post at the segment's start, inside.
                    let post = a - out * 0.4 + along * 0.2;
                    buf.cuboid(
                        "timber",
                        Vec3::new(post.x - 0.16, 1.2, post.z - 0.16),
                        Vec3::new(post.x + 0.16, wall - 0.3, post.z + 0.16),
                    );
                    let foot = |v: Vec3| Vec2::new(v.x, v.z);
                    solids.push(Solid {
                        outline: ccw(vec![
                            foot(a - out * 0.3),
                            foot(b - out * 0.3),
                            foot(b + out * 0.3),
                            foot(a + out * 0.3),
                        ]),
                        y0: -0.2,
                        y1: wall,
                    });
                    reach = reach.max(foot(a).length()).max(foot(b).length());
                }
                Bit::Header => {
                    let z = 0.0;
                    buf.cuboid(
                        "timber",
                        Vec3::new(cx - half - 0.2, wall - 0.7, z - 0.5),
                        Vec3::new(cx + half + 0.2, wall, z + 0.1),
                    );
                    for k in 0..3 {
                        let zz = z + 0.27 + k as f32 * 0.22;
                        buf.cuboid(
                            "iron",
                            Vec3::new(cx - half, wall - 0.8, zz - 0.03),
                            Vec3::new(cx + half, wall - 0.72, zz + 0.03),
                        );
                    }
                }
                Bit::Rib(zp) => {
                    let z = bay.local(Vec2::new(0.0, zp), 0.0).z;
                    let n = 24;
                    let (a0, a1) = (half + 0.4, half + 0.4 - 0.33);
                    for i in 0..n {
                        let t0 = std::f32::consts::PI * i as f32 / n as f32;
                        let t1 = std::f32::consts::PI * (i + 1) as f32 / n as f32;
                        let o = |t: f32| arch(a0, rise, wall, t, 0.0);
                        let w = |t: f32| arch(a1, rise - 0.33, wall, t, 0.0);
                        let p = |(x, y): (f32, f32), z: f32| Vec3::new(cx + x, y, z);
                        let (za, zb) = (z - 0.16, z + 0.16);
                        buf.quad(
                            "iron",
                            [p(o(t1), za), p(o(t0), za), p(o(t0), zb), p(o(t1), zb)],
                        );
                        buf.quad(
                            "iron",
                            [p(w(t0), za), p(w(t1), za), p(w(t1), zb), p(w(t0), zb)],
                        );
                        buf.quad(
                            "iron",
                            [p(o(t0), za), p(o(t1), za), p(w(t1), za), p(w(t0), za)],
                        );
                        buf.quad(
                            "iron",
                            [p(o(t1), zb), p(o(t0), zb), p(w(t0), zb), p(w(t1), zb)],
                        );
                    }
                }
                Bit::Sheet(za, zb, left) => {
                    let (za, zb) = (
                        bay.local(Vec2::new(0.0, za), 0.0).z,
                        bay.local(Vec2::new(0.0, zb), 0.0).z,
                    );
                    let half_pi = std::f32::consts::FRAC_PI_2;
                    let (t0, t1) = if left {
                        (half_pi, std::f32::consts::PI)
                    } else {
                        (0.0, half_pi)
                    };
                    let n = 12;
                    for i in 0..n {
                        let ta = t0 + (t1 - t0) * i as f32 / n as f32;
                        let tb = t0 + (t1 - t0) * (i + 1) as f32 / n as f32;
                        let p = |t: f32, z: f32| {
                            let (x, y) = arch(half + 0.4, rise, wall, t, 0.0);
                            Vec3::new(cx + x, y, z)
                        };
                        // Outside and in.
                        buf.quad("iron", [p(tb, za), p(ta, za), p(ta, zb), p(tb, zb)]);
                        buf.quad("iron", [p(ta, za), p(tb, za), p(tb, zb), p(ta, zb)]);
                    }
                }
                Bit::Gable(back) => {
                    let z = if back {
                        bay.local(Vec2::new(0.0, l.z0), 0.0).z + 0.1
                    } else {
                        -0.1
                    };
                    let n = 24;
                    let rep = repeat("boards").max(0.25);
                    for i in 0..n {
                        let ta = std::f32::consts::PI * i as f32 / n as f32;
                        let tb = std::f32::consts::PI * (i + 1) as f32 / n as f32;
                        let (xa, ya) = arch(half + 0.1, rise - 0.3, wall, ta, 0.0);
                        let (xb, yb) = arch(half + 0.1, rise - 0.3, wall, tb, 0.0);
                        let c = Vec3::new(cx, wall - 0.05, z);
                        let pa = Vec3::new(cx + xa, ya, z);
                        let pb = Vec3::new(cx + xb, yb, z);
                        let uv = |v: Vec3| Vec2::new(v.x, -v.y) / rep;
                        // Both faces.
                        buf.tri("boards", [c, pa, pb], [uv(c), uv(pa), uv(pb)]);
                        buf.tri("boards", [c, pb, pa], [uv(c), uv(pb), uv(pa)]);
                    }
                }
                Bit::Door(i) => {
                    // Three leaves a side on their tracks, slid to the
                    // corners: a baked leaf each.
                    let w = half * 2.0 / 6.0;
                    let side = if i < 3 { -1.0 } else { 1.0 };
                    let k = f32::from(i % 3);
                    let x = cx + side * (half - w * 0.5 - 0.25 - k * 0.12);
                    let at = Vec3::new(x, 0.05, 0.05 + k * 0.22);
                    // The airship hangar's doorway is twice the hangar's:
                    // its own leaf, baked to its size.
                    let model = if l.mast.is_some() {
                        AIRSHIP_DOOR
                    } else {
                        HANGAR_DOOR
                    };
                    props.push(prop(&frame, model, at, Vec3::Z, None));
                }
                Bit::Bench => {
                    let z = bay.local(Vec2::new(0.0, l.z0), 0.0).z + 1.8;
                    props.push(prop(
                        &frame,
                        HANGAR_BENCH,
                        Vec3::new(cx - 1.2, 0.04, z),
                        Vec3::Z,
                        None,
                    ));
                }
                Bit::Mast => {
                    if let Some(m) = l.mast {
                        let p = bay.local(Vec2::from(middle(m)), 0.0);
                        props.push(prop(&frame, MOORING_MAST, p, Vec3::Z, Some(spec.mast_m)));
                        reach = reach.max(Vec2::new(p.x, p.z).length());
                    }
                }
                Bit::Lamp(p, face) => {
                    let at = bay.local(p, 0.04);
                    let f = Vec3::new(face.x, 0.0, face.y).normalize_or(Vec3::Z);
                    props.push(prop(&frame, HANGAR_LAMP, at, f, None));
                    lamps.push((cell, plan.floor));
                }
            }
        }
    }
    HangarCut {
        meshes,
        solids: BuildingSolids {
            frame,
            reach_m: reach + 2.0,
            solids,
            roof_plan: Vec::new(),
            surfaces,
            doors: Vec::new(),
            rooms: Meshes::new(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        },
        props,
        lamps,
    }
}

/// Counter-clockwise as `Surface` and `Solid` read it.
fn ccw(mut outline: Vec<Vec2>) -> Vec<Vec2> {
    let n = outline.len();
    let area: f32 = (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum();
    if area < 0.0 {
        outline.reverse();
    }
    outline
}

fn prop(
    frame: &Frame,
    model: &'static str,
    at: Vec3,
    front: Vec3,
    tall_m: Option<f32>,
) -> super::cut::Prop {
    super::cut::Prop {
        model,
        at: frame.world(at),
        up: frame.y,
        front: (frame.x * front.x + frame.z * front.z).normalize_or(frame.z),
        tall_m,
    }
}

#[cfg(test)]
mod tests;
