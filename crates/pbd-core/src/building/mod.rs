//! The player builds (`player-building`, design "As built in phase 3"): the
//! town's own pieces, put on the planet's real cells one at a time, checked
//! by one set of rules ([`rules`]), cut into the same meshes and solids a
//! town's buildings are ([`cut`]), and kept as `piece` records in the
//! world's journal.
//!
//! A piece names cells by their exact key and layers by the column's own
//! index (counted from `column::BASE_M`, which never moves), so a saved piece
//! means the same place in every build. An edge is the pair of cells either
//! side of it, sorted, so the same edge seen from either cell is one slot.

pub mod block_scaffold;
pub mod blueprint;
pub mod costs;
pub mod cut;
pub mod dock;
pub mod door;
pub mod gantry;
pub mod hammer;
pub mod hangar;
pub mod plan;
pub mod planner;
pub mod presets;
pub mod rules;
pub mod scaffold;
pub mod shipyard;
pub mod site;
pub mod wall;
pub mod well;
pub mod yard;

/// The planner's plan recipes (`infrastructure-missions` 3.3): a code a
/// mission unlocks, and the presets it opens in the planner. A preset no
/// code names is open; one a code names is shut until a mission naming the
/// code is done, by the one lock rule every station's recipe uses
/// (`missions::recipe_open_in`), or the world already has a site of it.
pub const PLAN_RECIPES: &[(&str, &[&str])] = &[
    ("bp-palisade", &["palisade"]),
    ("bp-stone-wall", &["stone-wall"]),
    ("bp-stone-wall-towers", &["stone-wall-towers"]),
    ("bp-market", &["shop", "trading-post"]),
    ("bp-well", &["well", "well-house"]),
];

/// A plan recipe a mission of the town tree also holds open, by that
/// mission's id: the town tree's well mission asks for a well before the
/// infrastructure tree (whose `plot` unlocks `bp-well`) is open, so the
/// well preset is open from the moment that mission is, and stays open.
pub const PLAN_RECIPE_TOWN_MISSIONS: &[(&str, &str)] = &[("bp-well", "well")];

/// Whether plan recipe `code` is held open whatever its unlocking mission:
/// the world has a site of one of its presets (`sited`), or the town
/// tree's mission that asks for one is open or done (`town_reached`).
pub fn plan_recipe_held(
    code: &str,
    sited: &dyn Fn(&str) -> bool,
    town_reached: &dyn Fn(&str) -> bool,
) -> bool {
    let presets = PLAN_RECIPES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or(&[][..], |(_, p)| *p);
    presets.iter().any(|p| sited(p))
        || PLAN_RECIPE_TOWN_MISSIONS
            .iter()
            .any(|(c, m)| *c == code && town_reached(m))
}

/// The plan recipe that opens `preset`, if one does.
pub fn plan_recipe_of(preset: &str) -> Option<&'static str> {
    PLAN_RECIPES
        .iter()
        .find(|(_, presets)| presets.contains(&preset))
        .map(|(code, _)| *code)
}

#[cfg(test)]
mod planner_tests;
#[cfg(test)]
mod tests;

use crate::records::Record;
use crate::settlement::chart::Patch;
use crate::topology::DualCell;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The record kind a piece is kept as, and its schema.
pub const PIECE_RECORD: &str = "piece";
pub const PIECE_SCHEMA: u32 = 1;
/// Layers in a storey: a storey is three metres.
pub const STOREY: u16 = 3;
/// How far from a plot's anchor a piece is cut in the plot's frame, metres.
pub const PLOT_M: f32 = 24.0;

/// What is in a wall's middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Opening {
    None,
    Door,
    Window,
}

/// How a roof is fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum RoofShape {
    Gable,
    Cone,
    Flat,
}

/// Where a piece is and what kind it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Shape {
    /// On the edge between cells `a < b`, a storey up from `layer`.
    Wall {
        a: u32,
        b: u32,
        layer: u16,
        opening: Opening,
    },
    /// In `cell`, its top on the line under `layer`.
    Floor { cell: u32, layer: u16 },
    /// From `foot` to `head`, the cell across one of the foot's sides,
    /// climbing a storey from `layer`.
    Stair { foot: u32, head: u32, layer: u16 },
    /// At the corner the three `cells` (sorted) share, a storey high.
    Post { cells: [u32; 3], layer: u16 },
    /// A lantern standing in `cell` at `layer`.
    Lantern { cell: u32, layer: u16 },
    /// A door hung in the doorway of the wall on the edge between `a < b`,
    /// a storey up from `layer` (design B8). Its own slot, so the wall and
    /// its door are two records; whether it stands open is the towns' own
    /// `door` record at [`door_state_id`].
    Door { a: u32, b: u32, layer: u16 },
    /// Over `cells` (sorted), its eaves on the line under `layer`.
    Roof {
        cells: Vec<u32>,
        layer: u16,
        shape: RoofShape,
    },
    /// A piece of furniture in `cell` on `layer`, its back to the cell's side
    /// `side` (0 to 5), or in its middle (`furniture::MIDDLE`): `furniture`
    /// design 3.
    Furniture {
        cell: u32,
        layer: u16,
        side: u8,
        kind: crate::furniture::Kind,
    },
    /// A ridge beam across the tops of the posts at the corners `a < b`,
    /// both standing on `layer` (`coop-missions` design 5): it needs a post
    /// at each end.
    Beam {
        a: [u32; 3],
        b: [u32; 3],
        layer: u16,
    },
    /// A course of a town wall's run in `cell` (`building-planner` design
    /// 14, 19): a masonry column from `base` up to `top`, cut as a world
    /// town's masonry cell is, its merlons on the cell's sides `merlons`
    /// (sorted) when it is the walk's course. A palisade's bank and logs are
    /// courses too, told apart by the piece's kit.
    Rampart {
        cell: u32,
        base: u16,
        top: u16,
        merlons: Vec<u8>,
    },
    /// A wall's one-cell tower in `cell`, the `tower` kit's, its walls from
    /// `base` up to `top` under a cone (design 14).
    Tower { cell: u32, base: u16, top: u16 },
    /// A part of a well in `cell` at `layer` (design 18): a layer of its
    /// shaft, the lining at its foot, the parapet, the windlass, or the well
    /// house's roof, on the ground's layer.
    Well {
        cell: u32,
        layer: u16,
        part: well::Part,
    },
    /// A piece of an aqueduct in `cell` from `base` up to `top`
    /// (`early-automation` design 16.5): its run (the channel, its bed the
    /// layer `base`), a pier or trestle from the ground to the bed, or a
    /// stone arch's spandrel under the bed. Wood or stone by the piece's kit.
    Aqueduct {
        cell: u32,
        base: u16,
        top: u16,
        part: crate::automation::aqueduct::Part,
    },
    /// A shipyard's piece in `cell` on `layer` (`vehicle-yards` design 10):
    /// a dug cell, a dock wall on the edge to `across`, the gate across the
    /// mouth toward `across`, a rail toward `across`, or a piece in the cell
    /// itself (`across` the cell).
    Yard {
        cell: u32,
        across: u32,
        layer: u16,
        part: shipyard::Part,
    },
}

/// A piece's class: what the slot rule and the palette speak of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Wall,
    Floor,
    Stair,
    Post,
    Lantern,
    Roof,
    Door,
    Furniture,
    Beam,
    Rampart,
    Tower,
    Well,
    Aqueduct,
    Yard,
}

impl Class {
    /// Its id in the locale file's `build.piece.*`.
    pub fn id(self) -> &'static str {
        match self {
            Class::Wall => "wall",
            Class::Floor => "floor",
            Class::Stair => "stair",
            Class::Post => "post",
            Class::Lantern => "lantern",
            Class::Roof => "roof",
            Class::Door => "door",
            Class::Furniture => "furniture",
            Class::Beam => "beam",
            Class::Rampart => "rampart",
            Class::Tower => "tower",
            Class::Well => "well",
            Class::Aqueduct => "aqueduct",
            Class::Yard => "yard",
        }
    }
}

impl Shape {
    pub fn class(&self) -> Class {
        match self {
            Shape::Wall { .. } => Class::Wall,
            Shape::Floor { .. } => Class::Floor,
            Shape::Stair { .. } => Class::Stair,
            Shape::Post { .. } => Class::Post,
            Shape::Lantern { .. } => Class::Lantern,
            Shape::Roof { .. } => Class::Roof,
            Shape::Door { .. } => Class::Door,
            Shape::Furniture { .. } => Class::Furniture,
            Shape::Beam { .. } => Class::Beam,
            Shape::Rampart { .. } => Class::Rampart,
            Shape::Tower { .. } => Class::Tower,
            Shape::Well { .. } => Class::Well,
            Shape::Aqueduct { .. } => Class::Aqueduct,
            Shape::Yard { .. } => Class::Yard,
        }
    }

    /// The layer it stands on.
    pub fn layer(&self) -> u16 {
        match self {
            Shape::Wall { layer, .. }
            | Shape::Floor { layer, .. }
            | Shape::Stair { layer, .. }
            | Shape::Post { layer, .. }
            | Shape::Lantern { layer, .. }
            | Shape::Roof { layer, .. }
            | Shape::Door { layer, .. }
            | Shape::Beam { layer, .. }
            | Shape::Well { layer, .. }
            | Shape::Yard { layer, .. } => *layer,
            Shape::Furniture { layer, .. } => *layer,
            Shape::Rampart { base, .. }
            | Shape::Tower { base, .. }
            | Shape::Aqueduct { base, .. } => *base,
        }
    }

    /// The cell blocks (cell, layer) the piece fills solid once built: what
    /// a body may not stand in when it is built, and what a plan may not put
    /// a stand in after it. A floor fills the block under its line; a
    /// rampart, tower or aqueduct its column; a shipyard's own-cell piece
    /// that is not dug, the scaffolding or the moving gantry its block (a
    /// dock or hangar floor's top is just over its layer's line). Edge pieces (walls, doors, posts, beams,
    /// a yard's dock wall), stairs, roofs, lanterns, wells and furniture
    /// fill none: they are stood beside, on or under.
    pub fn filled_blocks(&self) -> Vec<(u32, u16)> {
        match self {
            Shape::Floor { cell, layer } if *layer > 0 => vec![(*cell, layer - 1)],
            Shape::Rampart {
                cell, base, top, ..
            }
            | Shape::Tower { cell, base, top }
            | Shape::Aqueduct {
                cell, base, top, ..
            } => (*base..=*top).map(|l| (*cell, l)).collect(),
            Shape::Yard {
                cell,
                across,
                layer,
                part,
            } if across == cell
                && !part.dug()
                && !matches!(part, shipyard::Part::Scaffold | shipyard::Part::Gantry) =>
            {
                vec![(*cell, *layer)]
            }
            _ => Vec::new(),
        }
    }

    /// Every cell it touches.
    pub fn cells(&self) -> Vec<u32> {
        match self {
            Shape::Wall { a, b, .. } | Shape::Door { a, b, .. } => vec![*a, *b],
            Shape::Floor { cell, .. }
            | Shape::Lantern { cell, .. }
            | Shape::Furniture { cell, .. }
            | Shape::Rampart { cell, .. }
            | Shape::Tower { cell, .. }
            | Shape::Well { cell, .. }
            | Shape::Aqueduct { cell, .. } => vec![*cell],
            Shape::Stair { foot, head, .. } => vec![*foot, *head],
            Shape::Post { cells, .. } => cells.to_vec(),
            Shape::Yard { cell, across, .. } if across == cell => vec![*cell],
            Shape::Yard { cell, across, .. } => vec![*cell, *across],
            Shape::Roof { cells, .. } => cells.clone(),
            Shape::Beam { a, b, .. } => {
                let mut cells: Vec<u32> = a.iter().chain(b).copied().collect();
                cells.sort_unstable();
                cells.dedup();
                cells
            }
        }
    }

    /// The slot it takes: one piece of a class per slot. A wall's opening
    /// is not part of it (a door and a wall on one edge are one slot), nor a
    /// roof's shape.
    pub fn slot(&self) -> String {
        match self {
            Shape::Wall { a, b, layer, .. } => format!("wall:{a}:{b}:{layer}"),
            Shape::Floor { cell, layer } => format!("floor:{cell}:{layer}"),
            Shape::Stair { foot, layer, .. } => format!("stair:{foot}:{layer}"),
            Shape::Post { cells, layer } => {
                format!("post:{}:{}:{}:{layer}", cells[0], cells[1], cells[2])
            }
            Shape::Lantern { cell, layer } => format!("lantern:{cell}:{layer}"),
            Shape::Roof { cells, layer, .. } => {
                format!("roof:{}:{layer}", cells.first().copied().unwrap_or(0))
            }
            Shape::Door { a, b, layer } => format!("door:{a}:{b}:{layer}"),
            Shape::Furniture {
                cell, layer, side, ..
            } => format!("furniture:{cell}:{side}:{layer}"),
            Shape::Beam { a, b, layer } => format!(
                "beam:{}:{}:{}:{}:{}:{}:{layer}",
                a[0], a[1], a[2], b[0], b[1], b[2]
            ),
            // A course's slot is its cell and its foot: its top and merlons
            // are not part of it, so a course re-cut taller is one slot.
            Shape::Rampart { cell, base, .. } => format!("rampart:{cell}:{base}"),
            Shape::Tower { cell, base, .. } => format!("tower:{cell}:{base}"),
            Shape::Well { cell, layer, part } => {
                format!("well:{cell}:{}:{layer}", part.id())
            }
            // A run's slot is its cell and bed; a pier's or an arch's its
            // cell and foot.
            Shape::Aqueduct {
                cell, base, part, ..
            } => format!("aqueduct:{cell}:{}:{base}", part.id()),
            Shape::Yard {
                cell,
                across,
                layer,
                part,
            } => format!("yard:{cell}:{across}:{}:{layer}", part.id()),
        }
    }

    /// Its record id: its slot hashed (design decision 4: the same place
    /// and kind is the same id).
    pub fn id(&self) -> u64 {
        crate::river_cache::fnv(self.slot().as_bytes())
    }

    /// A wall on the edge between `a` and `b`, the pair sorted.
    pub fn wall(a: u32, b: u32, layer: u16, opening: Opening) -> Self {
        Shape::Wall {
            a: a.min(b),
            b: a.max(b),
            layer,
            opening,
        }
    }

    /// A door on the edge between `a` and `b`, the pair sorted.
    pub fn door(a: u32, b: u32, layer: u16) -> Self {
        Shape::Door {
            a: a.min(b),
            b: a.max(b),
            layer,
        }
    }

    /// A roof over `cells`, sorted.
    pub fn roof(mut cells: Vec<u32>, layer: u16, shape: RoofShape) -> Self {
        cells.sort_unstable();
        cells.dedup();
        Shape::Roof {
            cells,
            layer,
            shape,
        }
    }

    /// A beam between the posts at corners `a` and `b`, each sorted and
    /// the pair in order.
    pub fn beam(mut a: [u32; 3], mut b: [u32; 3], layer: u16) -> Self {
        a.sort_unstable();
        b.sort_unstable();
        Shape::Beam {
            a: a.min(b),
            b: a.max(b),
            layer,
        }
    }

    /// A wall's course in `cell` from `base` to `top`, its merlons sorted.
    pub fn rampart(cell: u32, base: u16, top: u16, mut merlons: Vec<u8>) -> Self {
        merlons.sort_unstable();
        merlons.dedup();
        Shape::Rampart {
            cell,
            base,
            top,
            merlons,
        }
    }

    /// A post at `cells`' corner, sorted.
    pub fn post(mut cells: [u32; 3], layer: u16) -> Self {
        cells.sort_unstable();
        Shape::Post { cells, layer }
    }
}

/// A piece: where and what, and the kit it is made of.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Piece {
    pub kit: String,
    pub shape: Shape,
}

impl Piece {
    pub fn new(kit: &str, shape: Shape) -> Self {
        Self {
            kit: kit.into(),
            shape,
        }
    }

    pub fn id(&self) -> u64 {
        self.shape.id()
    }
}

/// A `piece` record's body: the piece, or none once it is taken away.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PieceBody {
    pub piece: Option<Piece>,
    /// The players who co-own it (`coop-missions` design 5): a house the
    /// crew built names every player who built it. Absent from a record
    /// written before, which is no one's in particular.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<u32>,
}

/// The id of a player's door's open-or-shut record (design B8): the towns'
/// own `door` record kind (`settlement::record::door_record`), at the
/// door piece's id with the top bit set. A town's door id is its building's
/// record id (a site under 2^32 over a number under 2^16) times 16 and its
/// door's number, so under 2^52, and never has that bit.
pub fn door_state_id(piece: u64) -> u64 {
    piece | 1 << 63
}

/// The record that places `piece`.
pub fn placed(piece: &Piece) -> Record {
    Record::of(
        PIECE_RECORD,
        piece.id(),
        PIECE_SCHEMA,
        &PieceBody {
            piece: Some(piece.clone()),
            owners: Vec::new(),
        },
    )
}

/// The record that takes `piece` away.
pub fn removed(piece: &Piece) -> Record {
    Record::of(
        PIECE_RECORD,
        piece.id(),
        PIECE_SCHEMA,
        &PieceBody {
            piece: None,
            owners: Vec::new(),
        },
    )
}

/// Every piece the records hold, by id. A body this build cannot read (a
/// later schema) is left in the records as it was and not built.
pub fn from_records(records: &crate::records::Records) -> BTreeMap<u64, Piece> {
    records
        .of_kind(PIECE_RECORD)
        .filter(|r| r.schema == PIECE_SCHEMA)
        .filter_map(|r| r.read::<PieceBody>()?.piece.map(|p| (r.id, p)))
        .collect()
}

/// The finest cells round a plot, by key: what the rules and the cut ask of
/// the planet's topology.
pub struct Cells<'a> {
    pub patch: &'a Patch,
    index: HashMap<u32, usize>,
}

impl<'a> Cells<'a> {
    pub fn new(patch: &'a Patch) -> Self {
        let index = patch
            .keys
            .iter()
            .enumerate()
            .map(|(i, &k)| (k, i))
            .collect();
        Self { patch, index }
    }

    pub fn index(&self, key: u32) -> Option<usize> {
        self.index.get(&key).copied()
    }

    pub fn cell(&self, key: u32) -> Option<&'a DualCell> {
        self.index(key).map(|i| &self.patch.cells[i])
    }

    pub fn has(&self, key: u32) -> bool {
        self.index.contains_key(&key)
    }

    /// The key of the patch cell at `index`, if it is one.
    fn key_at(&self, index: usize) -> Option<u32> {
        self.patch.keys.get(index).copied()
    }

    /// A cell's neighbours' keys, by side; `None` for one off the patch.
    pub fn neighbours(&self, key: u32) -> Vec<Option<u32>> {
        self.cell(key)
            .map(|c| c.neighbors.iter().map(|&n| self.key_at(n)).collect())
            .unwrap_or_default()
    }

    /// Whether a cell is a pentagon. A cell off the patch is not known to be
    /// one, and the rules refuse it as off the plot.
    pub fn pentagon(&self, key: u32) -> bool {
        self.cell(key).is_some_and(|c| c.corners.len() != 6)
    }

    /// The side of `a` that `b` is across.
    pub fn side(&self, a: u32, b: u32) -> Option<usize> {
        self.neighbours(a).iter().position(|&n| n == Some(b))
    }

    /// Whether two cells share an edge.
    pub fn adjacent(&self, a: u32, b: u32) -> bool {
        self.side(a, b).is_some()
    }

    /// The cell straight on from `from` through `head`: across the side of
    /// `head` opposite the one `from` is across. Hexagons only.
    pub fn straight_on(&self, from: u32, head: u32) -> Option<u32> {
        let cell = self.cell(head)?;
        if cell.corners.len() != 6 {
            return None;
        }
        let s = self.side(head, from)?;
        self.neighbours(head)[(s + 3) % 6]
    }

    /// The three cells that meet at corner `k` of `key`: the cell, and the
    /// neighbours across the sides either side of the corner.
    pub fn corner_cells(&self, key: u32, k: usize) -> Option<[u32; 3]> {
        let n = self.neighbours(key);
        let m = n.len();
        if m == 0 {
            return None;
        }
        let before = n[(k + m - 1) % m]?;
        let after = n[k % m]?;
        let mut cells = [key, before, after];
        cells.sort_unstable();
        Some(cells)
    }

    /// The two corners (unit directions) of the edge between `a` and `b`,
    /// counter-clockwise about `a`.
    pub fn edge(&self, a: u32, b: u32) -> Option<(glam::Vec3, glam::Vec3)> {
        let cell = self.cell(a)?;
        let s = self.side(a, b)?;
        let n = cell.corners.len();
        Some((cell.corners[s], cell.corners[(s + 1) % n]))
    }

    /// The corner (a unit direction) the three cells share.
    pub fn corner(&self, cells: [u32; 3]) -> Option<glam::Vec3> {
        let cell = self.cell(cells[0])?;
        (0..cell.corners.len())
            .find(|&k| self.corner_cells(cells[0], k) == Some(cells))
            .map(|k| cell.corners[k])
    }
}

/// What the rules are asked about: the cells, and where the ground is.
pub struct Site<'a> {
    pub cells: &'a Cells<'a>,
    /// The first layer over the ground in a cell: the layer a ground-storey
    /// floor stands on. `None` where it is not known, which holds nothing up.
    pub ground: &'a dyn Fn(u32) -> Option<u16>,
}

impl Site<'_> {
    /// Whether a piece at `layer` in `cell` stands on the ground.
    pub fn on_ground(&self, cell: u32, layer: u16) -> bool {
        (self.ground)(cell).is_some_and(|g| layer <= g)
    }
}

/// The pieces grouped into plots: each plot's anchor cell and the ids of the
/// pieces cut in its frame. Pieces are taken by their lowest cell key, so the
/// same pieces always make the same plots; a piece joins the first plot
/// whose anchor is within [`PLOT_M`] (`radius_m` is the planet's), else it
/// anchors a plot of its own. `direction` is a cell's centre by its key
/// (`cell_key::key_direction` in the game).
pub fn plots(
    pieces: &BTreeMap<u64, Piece>,
    radius_m: f32,
    direction: impl Fn(u32) -> Option<glam::Vec3>,
) -> Vec<(u32, Vec<u64>)> {
    let mut order: Vec<(u32, u64)> = pieces
        .iter()
        .map(|(&id, p)| (p.shape.cells().into_iter().min().unwrap_or(0), id))
        .collect();
    order.sort_unstable();
    let reach = (PLOT_M / radius_m.max(1.0)).cos();
    let mut out: Vec<(u32, glam::Vec3, Vec<u64>)> = Vec::new();
    for (cell, id) in order {
        let Some(d) = direction(cell) else {
            continue;
        };
        match out.iter_mut().find(|(_, a, _)| a.dot(d) > reach) {
            Some(plot) => plot.2.push(id),
            None => out.push((cell, d, vec![id])),
        }
    }
    out.into_iter().map(|(a, _, ids)| (a, ids)).collect()
}
