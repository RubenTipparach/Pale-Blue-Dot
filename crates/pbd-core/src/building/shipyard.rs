//! The shipyard, built in three stages (`vehicle-yards` design 10; the
//! owner, 2026-12-03: "stage 1: clear out the dig site, stage 2: build the
//! ship yard structure, stage 3: build scaffolding"). A fixed blueprint
//! (`blueprints.ron`, `yards`) set out by the ocean rule
//! (`vehicle::hex_ship::site`) and built piece by piece as a well is
//! (`building::well`): its basin dug one cell a piece with the pick, then
//! the dock's walls, floor, caisson gate, keel blocks, crane rails, pump
//! house and office from the pack, then the staging down both long sides.
//!
//! The blueprint is drawn on a plan grid: the basin `basin_cells` along a
//! row and `basin_rows` rows, its seaward end at plan `+x` (side 0), a ring
//! of coping round it but for the mouth, where the gate stands. Turned and
//! laid onto the planet's cells by [`PlanCells`], as a house's plan is.
//!
//! What stage a site is at is read from its pieces ([`super::yard::stage`]),
//! never stored beside them.

use super::plan::{Hex, PlanCells, middle, step};
use super::presets::{Footprint, cells_of};
use super::scaffold::Bay;
use super::yard::{Stage, YardKind};
use super::{Piece, Shape};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The kit every shipyard piece is recorded with: the costs' `yards` row
/// is read by the piece's part, and the cut draws each part in its own
/// textures.
pub const YARD_KIT: &str = "yard";

/// A shipyard piece. Ids never renamed once shipped: they are in a piece's
/// slot, and so in its record id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Part {
    /// One cell of earth dug out of the basin or the coping (stage 1).
    Dig,
    /// One cell of the seaward bank, dug only once the gate stands
    /// (stage 2).
    SeaCut,
    /// The dock's stone floor in a basin cell (stage 2).
    DockFloor,
    /// The stepped stone dock wall on the edge between a basin cell and the
    /// coping (stage 2), from the floor up to the coping.
    DockWall,
    /// The caisson gate across the basin's mouth (stage 2, a baked model).
    Gate,
    /// The timber keel blocks on the floor (stage 2, a baked model).
    KeelBlock,
    /// A length of the gantry crane's rail along a coping (stage 2).
    CraneRail,
    /// The pump house that empties the dock (stage 2, a baked model).
    PumpHouse,
    /// The yard office where the ship builder opens (stage 2, a baked
    /// model).
    Office,
    /// A bay of staging down a long side, floor to coping (stage 3).
    Scaffold,
    /// The gantry crane on its rails (stage 2, a baked model, after every
    /// rail: design 11).
    Gantry,
    // ---- A hangar's (design 13), appended: a part's id is saved.
    /// A flag on a cell of the bay or the apron.
    HangarFloor,
    /// A bay of wall: stone base, boards, timber post and cap.
    HangarWall,
    /// The timber header over the doors.
    HangarHeader,
    /// An iron rib of the barrel roof.
    RoofRib,
    /// The iron sheeting between two ribs, one side of the ridge.
    RoofSheet,
    /// A boarded gable, back or front.
    Gable,
    /// A sliding door leaf (baked).
    HangarDoor,
    /// The workbench at the back (baked).
    HangarBench,
    /// The airship hangar's mooring mast (baked).
    MooringMast,
    /// A lamp (the shipyard's baked coping lamp).
    HangarLamp,
}

impl Part {
    pub const ALL: [Part; 21] = [
        Part::Dig,
        Part::SeaCut,
        Part::DockFloor,
        Part::DockWall,
        Part::Gate,
        Part::KeelBlock,
        Part::CraneRail,
        Part::PumpHouse,
        Part::Office,
        Part::Scaffold,
        Part::Gantry,
        Part::HangarFloor,
        Part::HangarWall,
        Part::HangarHeader,
        Part::RoofRib,
        Part::RoofSheet,
        Part::Gable,
        Part::HangarDoor,
        Part::HangarBench,
        Part::MooringMast,
        Part::HangarLamp,
    ];

    /// Its id in slots and in the locale file's `build.piece.*`.
    pub fn id(self) -> &'static str {
        match self {
            Part::Dig => "yard-dig",
            Part::SeaCut => "yard-sea-cut",
            Part::DockFloor => "dock-floor",
            Part::DockWall => "dock-wall",
            Part::Gate => "caisson-gate",
            Part::KeelBlock => "keel-block",
            Part::CraneRail => "crane-rail",
            Part::PumpHouse => "pump-house",
            Part::Office => "yard-office",
            Part::Scaffold => "yard-scaffold",
            Part::Gantry => "gantry-crane",
            Part::HangarFloor => "hangar-floor",
            Part::HangarWall => "hangar-wall",
            Part::HangarHeader => "hangar-header",
            Part::RoofRib => "roof-rib",
            Part::RoofSheet => "roof-sheet",
            Part::Gable => "gable",
            Part::HangarDoor => "hangar-door",
            Part::HangarBench => "hangar-bench",
            Part::MooringMast => "mooring-mast",
            Part::HangarLamp => "hangar-lamp",
        }
    }

    /// The stage it is built in.
    pub fn stage(self) -> Stage {
        match self {
            Part::Dig => Stage::Clear,
            Part::Scaffold => Stage::Scaffold,
            Part::HangarFloor => Stage::Floor,
            Part::HangarWall | Part::HangarHeader => Stage::Walls,
            Part::RoofRib | Part::RoofSheet | Part::Gable => Stage::Roof,
            Part::HangarDoor | Part::HangarBench | Part::MooringMast => Stage::Fittings,
            Part::HangarLamp => Stage::Lamps,
            _ => Stage::Structure,
        }
    }

    /// Whether it is dug rather than built: struck with the pick, its
    /// cell's goods to the pack, paid for with nothing.
    pub fn dug(self) -> bool {
        matches!(self, Part::Dig | Part::SeaCut)
    }
}

/// A yard preset (`blueprints.ron`, `yards`): its id is saved in a site's
/// record and never renamed; its name is `blueprint.preset.<id>`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct YardPreset {
    pub id: String,
    pub kind: YardKind,
    /// The basin: cells along a row, and rows (odd, so the keel blocks
    /// have a middle row).
    #[serde(default)]
    pub basin_cells: i32,
    #[serde(default)]
    pub basin_rows: i32,
    /// How far the basin's floor is below the sea, layers.
    #[serde(default)]
    pub basin_layers: u16,
    /// How far the coping stands over the sea, layers.
    #[serde(default)]
    pub coping_layers: u16,
    /// The staging's board walks: one every this many layers up from the
    /// floor.
    #[serde(default)]
    pub walk_layers: u16,
    /// Water cells the pump takes out of the basin a second with a
    /// mechanical source's whole share (design 11, design 16).
    #[serde(default)]
    pub pump_cells_per_s: f32,
    /// Strokes of the hand pump that lift one basin layer of water out
    /// over the gate (design 17): each stroke moves a layer's cells over
    /// this many.
    #[serde(default)]
    pub hand_strokes_per_layer: u32,
    /// The hand pump's lever, seconds: pushed down with F held, and rising
    /// back up when F is let go (design 17).
    #[serde(default)]
    pub lever_down_s: f32,
    #[serde(default)]
    pub lever_rise_s: f32,
    /// Water cells the gate's sluices let in a second while flooding
    /// (design 16).
    #[serde(default)]
    pub fill_cells_per_s: f32,
    /// A coping lamp every this many rail cells along each long coping.
    #[serde(default)]
    pub lamp_every_cells: u16,
    /// The gantry crane's speed along its rails, and its trolley's across
    /// the dock, metres a second.
    #[serde(default)]
    pub gantry_along_m_s: f32,
    #[serde(default)]
    pub gantry_across_m_s: f32,
    /// The hook's speed up and down, metres a second, and the highest the
    /// hook's platform rises above the basin's floor, metres, under the girders (design 21:
    /// the crane carries the builder up to a mast's layers).
    #[serde(default)]
    pub gantry_hook_m_s: f32,
    #[serde(default)]
    pub gantry_hook_top_m: f32,
    /// The aerial view it is set out from (design 8): how high over the
    /// player, how far along the ground from them at most, and how steeply
    /// it looks down.
    pub aerial_height_m: f32,
    pub aerial_reach_m: f32,
    pub aerial_pitch_deg: f32,
    /// A hangar's own numbers (design 13); none on a shipyard. The
    /// shipyard's numbers above default, and are checked, only on one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hangar: Option<super::hangar::HangarSpec>,
}

impl YardPreset {
    pub fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if !(20.0..=89.0).contains(&self.aerial_pitch_deg)
            || !(self.aerial_height_m > 0.0 && self.aerial_reach_m > 0.0)
        {
            return Err(format!("yard {id}: the aerial view's numbers"));
        }
        if self.kind != YardKind::Shipyard {
            return match &self.hangar {
                Some(h) => h.validate(id),
                None => Err(format!("yard {id}: a hangar needs its hangar numbers")),
            };
        }
        if self.hangar.is_some() {
            return Err(format!("yard {id}: a shipyard has no hangar numbers"));
        }
        if self.basin_cells < 4 || self.basin_rows < 3 || self.basin_rows % 2 == 0 {
            return Err(format!(
                "yard {id}: a basin is at least 4 cells by 3 rows, the rows odd"
            ));
        }
        if self.basin_layers == 0 || self.coping_layers == 0 {
            return Err(format!(
                "yard {id}: basin_layers and coping_layers above zero"
            ));
        }
        if self.walk_layers < 2 {
            return Err(format!("yard {id}: walk_layers at least 2, for headroom"));
        }
        let positive = [
            ("pump_cells_per_s", self.pump_cells_per_s),
            ("fill_cells_per_s", self.fill_cells_per_s),
            ("lever_down_s", self.lever_down_s),
            ("lever_rise_s", self.lever_rise_s),
            ("gantry_along_m_s", self.gantry_along_m_s),
            ("gantry_across_m_s", self.gantry_across_m_s),
            ("gantry_hook_m_s", self.gantry_hook_m_s),
            ("gantry_hook_top_m", self.gantry_hook_top_m),
            ("aerial_height_m", self.aerial_height_m),
            ("aerial_reach_m", self.aerial_reach_m),
        ];
        for (name, v) in positive {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("yard {id}: {name} above zero"));
            }
        }
        if self.hand_strokes_per_layer == 0 {
            return Err(format!("yard {id}: hand_strokes_per_layer above zero"));
        }
        if self.lamp_every_cells == 0 {
            return Err(format!("yard {id}: lamp_every_cells above zero"));
        }
        if !(20.0..=89.0).contains(&self.aerial_pitch_deg) {
            return Err(format!("yard {id}: aerial_pitch_deg 20 to 89"));
        }
        Ok(())
    }

    /// The pump's rates (design 16).
    pub fn pump_rates(&self) -> super::dock::PumpRates {
        super::dock::PumpRates {
            hand_strokes_per_layer: self.hand_strokes_per_layer,
            powered: self.pump_cells_per_s,
        }
    }

    /// The basin's floor (its lowest dug layer) under a sea whose first air
    /// layer is `sea`.
    pub fn floor(&self, sea: u16) -> u16 {
        sea.saturating_sub(self.basin_layers)
    }

    /// The coping's layer: the yard's ground, where its walls end.
    pub fn top(&self, sea: u16) -> u16 {
        sea + self.coping_layers
    }

    /// The layers the staging's board walks are on, floor up, under the
    /// coping.
    pub fn walks(&self, sea: u16) -> Vec<u16> {
        let (floor, top) = (self.floor(sea), self.top(sea));
        (1..)
            .map(|k| floor + k * self.walk_layers)
            .take_while(|&l| l < top)
            .collect()
    }
}

/// The shipped shipyard preset (`blueprints.ron`), read once: what the cut
/// stands the dock's walls and gate up to.
pub fn shipped() -> Option<&'static YardPreset> {
    static SHIPPED: std::sync::OnceLock<super::presets::Presets> = std::sync::OnceLock::new();
    SHIPPED
        .get_or_init(super::presets::Presets::shipped)
        .yards
        .iter()
        .find(|y| y.kind == YardKind::Shipyard)
}

/// A shipyard set out on a site (the `building-site` record's `shipyard`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ShipyardPlan {
    /// The preset, `shipyard`.
    pub preset: String,
    /// The first air layer over the sea when it was set out.
    pub sea: u16,
    /// The first air layer over the ground in each cell of the footprint
    /// when it was set out: what is dug.
    pub ground: BTreeMap<u32, u16>,
}

/// The blueprint on the plan grid, before it is turned and laid down.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub basin: Vec<Hex>,
    /// The basin's cells at its seaward end: the bank dug behind the gate.
    pub seaward: BTreeSet<Hex>,
    /// The ring round the basin but for the mouth.
    pub coping: Vec<Hex>,
    /// The coping's two long rows, where the crane rails run.
    pub long: BTreeSet<Hex>,
    /// The cells beyond the mouth: the sea the yard opens onto.
    pub mouth: Vec<Hex>,
    /// The middle row's seaward cell, where the gate stands.
    pub gate: Hex,
    pub pump_house: Hex,
    pub office: Hex,
    pub keel: Vec<Hex>,
}

/// A plan cell's distance seaward, for the yard's order.
fn x_of(c: Hex) -> f32 {
    middle(c).0
}

/// The blueprint's cells (design 8 and 10).
pub fn layout(p: &YardPreset) -> Layout {
    let basin = cells_of(Footprint::Rect(p.basin_cells, p.basin_rows));
    let inside: BTreeSet<Hex> = basin.iter().copied().collect();
    let (r0, r1) = (
        basin.iter().map(|c| c.1).min().unwrap_or(0),
        basin.iter().map(|c| c.1).max().unwrap_or(0),
    );
    let mid_row = (r0 + r1) / 2;
    let seaward: BTreeSet<Hex> = basin
        .iter()
        .copied()
        .filter(|&c| !inside.contains(&step(c, 0)))
        .collect();
    let ring: BTreeSet<Hex> = basin
        .iter()
        .flat_map(|&c| (0..6u8).map(move |d| step(c, d)))
        .filter(|c| !inside.contains(c))
        .collect();
    // A ring cell is the mouth when every basin cell beside it is at the
    // seaward end.
    let is_mouth = |n: Hex| {
        (0..6u8)
            .map(|d| step(n, d))
            .filter(|c| inside.contains(c))
            .all(|c| seaward.contains(&c))
    };
    let mut mouth: Vec<Hex> = ring.iter().copied().filter(|&n| is_mouth(n)).collect();
    let mut coping: Vec<Hex> = ring.iter().copied().filter(|&n| !is_mouth(n)).collect();
    let by_x = |a: &Hex, b: &Hex| x_of(*a).total_cmp(&x_of(*b)).then(a.cmp(b));
    mouth.sort_by(by_x);
    coping.sort_by(by_x);
    let long: BTreeSet<Hex> = coping
        .iter()
        .copied()
        .filter(|c| c.1 < r0 || c.1 > r1)
        .collect();
    let row = |r: i32| {
        let mut cells: Vec<Hex> = basin.iter().copied().filter(|c| c.1 == r).collect();
        cells.sort_by(by_x);
        cells
    };
    let middle_row = row(mid_row);
    let gate = *middle_row.last().unwrap_or(&(0, 0));
    let landward = *middle_row.first().unwrap_or(&(0, 0));
    let pump_house = step(landward, 3);
    let office = coping
        .iter()
        .copied()
        .filter(|c| c.1 == r0 - 1)
        .min_by(by_x)
        .unwrap_or(step(landward, 4));
    let keel = middle_row
        .iter()
        .copied()
        .filter(|c| !seaward.contains(c))
        .collect();
    let mut basin = basin;
    basin.sort_by(by_x);
    Layout {
        basin,
        seaward,
        coping,
        long,
        mouth,
        gate,
        pump_house,
        office,
        keel,
    }
}

/// A plan cell's radius in metres: the planet's cells are 2.833 m across
/// their flats on every body (CLAUDE.md, "Hex size is fixed").
/// How far a coping lamp stands off its rail, away from the basin, metres
/// (the coordinator, 2026-12-03: not on the rail).
pub const LAMP_OFF_RAIL_M: f32 = 1.0;

pub fn cell_radius_m() -> f32 {
    crate::sites::FINE_SPACING_M / 3f32.sqrt()
}

impl Layout {
    /// The long coping row away from the office: where the gantry stands
    /// and the lamps' first row.
    pub fn far_row(&self) -> i32 {
        let r = self.office.1;
        let rows: BTreeSet<i32> = self.long.iter().map(|c| c.1).collect();
        rows.into_iter().find(|&q| q != r).unwrap_or(r)
    }

    /// The rail cells of each long coping row, landward first: a rail on
    /// every long coping cell but the office's.
    pub fn rails(&self) -> Vec<Vec<Hex>> {
        let rows: BTreeSet<i32> = self.long.iter().map(|c| c.1).collect();
        rows.into_iter()
            .map(|r| {
                let mut row: Vec<Hex> = self
                    .long
                    .iter()
                    .copied()
                    .filter(|c| c.1 == r && *c != self.office)
                    .collect();
                row.sort_by(|a, b| x_of(*a).total_cmp(&x_of(*b)).then(a.cmp(b)));
                row
            })
            .collect()
    }

    /// Where the gantry's two feet can both stand, on the plan, in cell
    /// radii along the dock (`x`): from the landward end of the shorter
    /// row to the seaward end of the shorter. The rows do not start level
    /// (the office takes the near row's landward rail cell), so the crane
    /// is paired across by its place along the dock, never by its cell's
    /// index in each row, and runs square across it.
    pub fn rail_span(&self) -> (f32, f32) {
        let mut lo = f32::MIN;
        let mut hi = f32::MAX;
        for row in self.rails() {
            let (Some(&a), Some(&b)) = (row.first(), row.last()) else {
                continue;
            };
            lo = lo.max(x_of(a));
            hi = hi.min(x_of(b));
        }
        if lo <= hi { (lo, hi) } else { (0.0, 0.0) }
    }

    /// The gantry crane's cell: the landward rail cell of the far row.
    pub fn gantry_cell(&self) -> Hex {
        let far = self.far_row();
        self.rails()
            .into_iter()
            .flatten()
            .find(|c| c.1 == far)
            .unwrap_or(self.office)
    }

    /// The coping lamps' cells: every `every`th rail cell of each long row,
    /// landward first, and each row's seaward end.
    pub fn lamps(&self, every: u16) -> Vec<Hex> {
        let every = usize::from(every.max(1));
        let mut out = Vec::new();
        for row in self.rails() {
            for (i, &c) in row.iter().enumerate() {
                if i % every == 0 || i + 1 == row.len() {
                    out.push(c);
                }
            }
        }
        out
    }

    /// The gate's edges: each seaward basin cell and a mouth cell beside
    /// it, the edges the gate stands across (design 11).
    pub fn gate_edges(&self) -> Vec<(Hex, Hex)> {
        let mouth: BTreeSet<Hex> = self.mouth.iter().copied().collect();
        let mut out = Vec::new();
        for &c in &self.seaward {
            for d in 0..6u8 {
                let n = step(c, d);
                if mouth.contains(&n) {
                    out.push((c, n));
                }
            }
        }
        out
    }

    /// The dock walls' edges: each basin cell and a coping cell beside it,
    /// where a `DockWall` stands (design 11, "The dock's walls hold its
    /// water"). With [`Self::gate_edges`], every edge round the basin.
    pub fn wall_edges(&self) -> Vec<(Hex, Hex)> {
        let coping: BTreeSet<Hex> = self.coping.iter().copied().collect();
        let mut out = Vec::new();
        for &c in &self.basin {
            for d in 0..6u8 {
                let n = step(c, d);
                if coping.contains(&n) {
                    out.push((c, n));
                }
            }
        }
        out
    }

    /// The mouth's corners (design 23): the gate's edges that stand back
    /// from its face, where the end cell of a long side meets the mouth on
    /// a slant. The gate is one straight slab across the mouth and does not
    /// reach them, so the gate's piece draws a dock wall's steps on each
    /// (`cut_yard`); they stay the gate's edges for the water.
    pub fn corner_edges(&self) -> Vec<(Hex, Hex)> {
        let face = x_of(self.gate) + 3f32.sqrt() / 2.0;
        self.gate_edges()
            .into_iter()
            .filter(|&(c, n)| (x_of(c) + x_of(n)) / 2.0 < face - 0.1)
            .collect()
    }

    /// The cells a site's ground is read in: the basin and its coping.
    pub fn footprint(&self) -> Vec<Hex> {
        self.basin.iter().chain(&self.coping).copied().collect()
    }

    /// How far from the plan's origin the blueprint reaches, cells.
    pub fn reach(&self) -> i32 {
        self.basin
            .iter()
            .chain(&self.coping)
            .chain(&self.mouth)
            .map(|&c| super::plan::distance(c))
            .max()
            .unwrap_or(0)
            + 1
    }

    /// The sides of basin cell `c` that face a long coping row.
    pub fn long_sides(&self, c: Hex) -> Vec<u8> {
        (0..6u8)
            .filter(|&d| self.long.contains(&step(c, d)))
            .collect()
    }
}

/// The blueprint's cells laid on the planet: the plan cells by key.
pub struct Laid {
    pub layout: Layout,
    pub keys: BTreeMap<Hex, u32>,
}

/// Lay `layout` with `cells` (the site's origin and turn): every cell it
/// names, the mouth and the cells across its walls and rails among them.
pub fn lay(preset: &YardPreset, cells: &PlanCells) -> Result<Laid, String> {
    let layout = layout(preset);
    let mut keys = BTreeMap::new();
    let mut want: BTreeSet<Hex> = layout.footprint().into_iter().collect();
    want.extend(layout.mouth.iter().copied());
    want.extend(layout.coping.iter().map(|&c| step(c, 0)));
    for c in want {
        keys.insert(c, cells.key(c)?);
    }
    Ok(Laid { layout, keys })
}

impl Laid {
    /// A plan cell's key (every cell the blueprint names is laid).
    pub fn key(&self, c: Hex) -> u32 {
        self.keys[&c]
    }

    /// The footprint's keys, for the ground read at set-out.
    pub fn footprint(&self) -> Vec<u32> {
        self.layout
            .footprint()
            .into_iter()
            .map(|c| self.key(c))
            .collect()
    }

    /// The gate's edges by key (design 11): the pairs the water rule sees
    /// no neighbour across while the gate holds.
    pub fn gate_edges(&self) -> Vec<(u32, u32)> {
        self.layout
            .gate_edges()
            .into_iter()
            .map(|(a, b)| (self.key(a), self.key(b)))
            .collect()
    }

    /// The dock walls' edges by key: the pairs the water rule sees no
    /// neighbour across once the dock stands.
    pub fn wall_edges(&self) -> Vec<(u32, u32)> {
        self.layout
            .wall_edges()
            .into_iter()
            .map(|(a, b)| (self.key(a), self.key(b)))
            .collect()
    }

    /// The basin's cells by key.
    pub fn basin(&self) -> Vec<u32> {
        self.layout.basin.iter().map(|&c| self.key(c)).collect()
    }

    /// The mouth's keys: the cells whose water must be the ocean.
    pub fn mouth(&self) -> Vec<u32> {
        self.layout.mouth.iter().map(|&c| self.key(c)).collect()
    }

    /// The staging's bays for the scaffold piece in basin cell `cell`:
    /// one on each of its edges to a long coping row, the coping inside
    /// and the basin outside, so the boards stand out from the dock wall.
    pub fn bays(&self, cell: u32) -> Vec<Bay> {
        let Some((&c, _)) = self.keys.iter().find(|&(_, &k)| k == cell) else {
            return Vec::new();
        };
        self.layout
            .long_sides(c)
            .into_iter()
            .map(|d| Bay {
                inside: self.key(step(c, d)),
                outside: cell,
            })
            .collect()
    }
}

fn piece(cell: u32, across: u32, layer: u16, part: Part) -> Piece {
    Piece::new(
        YARD_KIT,
        Shape::Yard {
            cell,
            across,
            layer,
            part,
        },
    )
}

/// The pieces of a shipyard, in the order they are built (design 10):
/// stage 1's dig pieces from the top layer down, landward first; then the
/// gate, the seaward bank behind it from the top down, the floor, the
/// walls, the keel blocks, the rails, the pump house and the office; then
/// the staging's bays. A cell whose ground is not known digs nothing.
pub fn pieces(preset: &YardPreset, plan: &ShipyardPlan, laid: &Laid) -> Vec<Piece> {
    let l = &laid.layout;
    let (floor, top) = (preset.floor(plan.sea), preset.top(plan.sea));
    let ground = |c: Hex| plan.ground.get(&laid.key(c)).copied();
    // Stage 1: the basin but its seaward end down to the floor, the coping
    // down to its layer.
    let mut dig: Vec<(u16, f32, Hex)> = Vec::new();
    for &c in &l.basin {
        if l.seaward.contains(&c) {
            continue;
        }
        for layer in floor..ground(c).unwrap_or(floor) {
            dig.push((layer, x_of(c), c));
        }
    }
    for &c in &l.coping {
        for layer in top..ground(c).unwrap_or(top) {
            dig.push((layer, x_of(c), c));
        }
    }
    dig.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut out: Vec<Piece> = dig
        .into_iter()
        .map(|(layer, _, c)| {
            let k = laid.key(c);
            piece(k, k, layer, Part::Dig)
        })
        .collect();
    // Stage 2: the gate first, then the bank behind it.
    let gate = laid.key(l.gate);
    out.push(piece(gate, laid.key(step(l.gate, 0)), floor, Part::Gate));
    let mut bank: Vec<(u16, Hex)> = l
        .seaward
        .iter()
        .flat_map(|&c| (floor..ground(c).unwrap_or(floor)).map(move |layer| (layer, c)))
        .collect();
    bank.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out.extend(bank.into_iter().map(|(layer, c)| {
        let k = laid.key(c);
        piece(k, k, layer, Part::SeaCut)
    }));
    for &c in &l.basin {
        let k = laid.key(c);
        out.push(piece(k, k, floor, Part::DockFloor));
    }
    let coping: BTreeSet<Hex> = l.coping.iter().copied().collect();
    for &c in &l.basin {
        for d in 0..6u8 {
            let n = step(c, d);
            if coping.contains(&n) {
                out.push(piece(laid.key(c), laid.key(n), floor, Part::DockWall));
            }
        }
    }
    for &c in &l.keel {
        let k = laid.key(c);
        out.push(piece(k, k, floor, Part::KeelBlock));
    }
    for &c in &l.coping {
        if l.long.contains(&c) && c != l.office {
            out.push(piece(
                laid.key(c),
                laid.key(step(c, 0)),
                top,
                Part::CraneRail,
            ));
        }
    }
    // The gantry crane on its rails, after them (design 11).
    let g = l.gantry_cell();
    out.push(piece(laid.key(g), laid.key(step(g, 0)), top, Part::Gantry));
    let pump = laid.key(l.pump_house);
    out.push(piece(
        pump,
        laid.key(step(l.pump_house, 0)),
        top,
        Part::PumpHouse,
    ));
    let office = laid.key(l.office);
    out.push(piece(
        office,
        laid.key(step(l.office, 0)),
        top,
        Part::Office,
    ));
    // Stage 3: a bay down each long side's basin cell.
    for &c in &l.basin {
        if !l.long_sides(c).is_empty() {
            let k = laid.key(c);
            out.push(piece(k, k, floor, Part::Scaffold));
        }
    }
    out
}

/// A shipyard site's record body, set out with `yard` on it.
pub fn site_body(
    preset: &YardPreset,
    plan: ShipyardPlan,
    origin: u32,
    turn: u8,
) -> super::site::SiteBody {
    super::site::SiteBody {
        name: format!("blueprint.preset.{}", preset.id),
        preset: None,
        plan: super::plan::Plan::new(YARD_KIT),
        chart: super::site::SiteChart {
            origin,
            turn,
            base: preset.top(plan.sea),
        },
        marked: BTreeMap::new(),
        scaffold: BTreeSet::new(),
        cleared: false,
        wall: None,
        well: None,
        aqueduct: None,
        yard: Some(preset.kind),
        shipyard: Some(plan),
        hangar: None,
        bill: super::site::BILL_CEMENT,
    }
}

/// The `PlanCells` a shipyard site is laid with, on `patch`.
pub fn plan_cells<'a>(
    patch: &'a crate::settlement::chart::Patch,
    preset: &YardPreset,
    origin: u32,
    turn: u8,
) -> Option<PlanCells<'a>> {
    let at = patch.keys.iter().position(|&k| k == origin)?;
    Some(PlanCells::new(
        patch,
        at,
        usize::from(turn % 6),
        layout(preset).reach(),
    ))
}

/// A shipyard site's pieces where it stands, with the patch its origin is
/// on: `None` where its preset is unknown or it does not chart.
pub fn site_pieces(
    body: &super::site::SiteBody,
    presets: &super::presets::Presets,
    patch: &crate::settlement::chart::Patch,
) -> Option<Vec<Piece>> {
    let plan = body.shipyard.as_ref()?;
    let preset = presets.yard(&plan.preset)?;
    let cells = plan_cells(patch, preset, body.chart.origin, body.chart.turn)?;
    let laid = lay(preset, &cells).ok()?;
    Some(pieces(preset, plan, &laid))
}

#[cfg(test)]
mod tests;
