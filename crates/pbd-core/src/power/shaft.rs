//! Shaft networks (`early-power` design 15.3 to 15.5 and 16.3): wooden
//! shafts and gearboxes carrying a windmill's or a water wheel's turning to
//! what it drives.
//!
//! ONE rule for single player and the server, as the line's is. A shaft
//! network is derived from the blocks that make it, never saved, and never
//! joins an electric network: it is a separate union-find over separate
//! pieces.
//!
//! - **Sides.** A cell's sides are its neighbours in turn
//!   (`roads::ring`), side `k` toward `ring[k]`. A level shaft's axis `a`
//!   (0 to 2) offers sides `a` and `a + 3`; a gearbox, a source and a
//!   consumer offer every side. A pentagon has no opposite sides, so no
//!   level shaft lies in one.
//! - **Joins.** Two pieces in neighbouring cells join when each offers the
//!   side toward the other at one layer and one of them is a shaft or a
//!   gearbox. An upright shaft joins the shaft or gearbox above and below
//!   it. Two gearboxes in one cell, two layers apart or more with no piece
//!   between them, join by the upper one's upright axle (the drop).
//! - **Supports.** A level shaft rests on a solid block under it, or on a
//!   supported shaft, a gearbox, a source or a consumer within `span_cells`
//!   along its run. A shaft with no support joins nothing.
//! - **Loss and cap.** A network's efficiency is
//!   `(1 - loss_per_cell) ^ shafts * (1 - loss_per_gearbox) ^ gearboxes`
//!   over every piece in it, and it delivers at most `cap_kw`.

use super::{PowerSettings, Refused, ShaftSettings, share_of};
use crate::terrain::Material;
use std::collections::{BTreeMap, BTreeSet};

/// What a piece of a shaft network is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PieceKind {
    /// A level shaft along axis 0, 1 or 2.
    Shaft(u8),
    /// An upright shaft.
    Upright,
    Gearbox,
    /// A windmill, a water wheel, or a water mill on its clutch's shaft.
    Source,
    /// A station, a saw bench, a belt's drive or the dock's pump house.
    Consumer,
}

impl PieceKind {
    /// A shaft or a gearbox: what carries the turning.
    pub fn is_link(self) -> bool {
        matches!(
            self,
            PieceKind::Shaft(_) | PieceKind::Upright | PieceKind::Gearbox
        )
    }
}

/// One piece: its record id (its cell and layer), where it stands, and
/// the layers it takes a shaft at (its own, for a shaft or a gearbox).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Piece {
    pub id: u64,
    pub cell: u32,
    pub layer: u16,
    pub kind: PieceKind,
    /// The lowest and highest layer its socket takes a shaft at.
    pub lo: u16,
    pub hi: u16,
}

impl Piece {
    /// A piece taking a shaft at its own layer.
    pub fn new(cell: u32, layer: u16, kind: PieceKind) -> Self {
        Self::socketed(cell, layer, kind, layer, layer)
    }

    /// A piece taking a shaft anywhere from layer `lo` to `hi`.
    pub fn socketed(cell: u32, layer: u16, kind: PieceKind, lo: u16, hi: u16) -> Self {
        Self {
            id: crate::station::record_id(cell, layer),
            cell,
            layer,
            kind,
            lo,
            hi,
        }
    }

    /// The piece a block is, if it is one (design 16.3's sockets): a
    /// windmill takes its shaft one layer above its foot, everything else
    /// at its own layer.
    pub fn of_block(material: Material, cell: u32, layer: u16) -> Option<Self> {
        use Material as M;
        Some(match material {
            M::WoodenShaft0 | M::WoodenShaft1 | M::WoodenShaft2 => {
                Self::new(cell, layer, PieceKind::Shaft(material.shaft_axis()?))
            }
            M::WoodenShaftUp => Self::new(cell, layer, PieceKind::Upright),
            M::Gearbox => Self::new(cell, layer, PieceKind::Gearbox),
            M::Windmill => Self::socketed(
                cell,
                layer,
                PieceKind::Source,
                layer.saturating_add(1),
                layer.saturating_add(1),
            ),
            M::WaterWheel | M::WaterMill | M::SteamEngine => {
                Self::new(cell, layer, PieceKind::Source)
            }
            M::Grinder
            | M::Mixer
            | M::SawBench
            | M::BeltDrive
            | M::RollingMill
            | M::AdvancedBlastFurnace => Self::new(cell, layer, PieceKind::Consumer),
            _ => return None,
        })
    }

    /// The dock's pump house, its foot at `(cell, layer)`: it takes a shaft
    /// 1 to 3 layers over its foot (design 15.4, 16.3).
    pub fn pump_house(cell: u32, layer: u16) -> Self {
        Self::socketed(
            cell,
            layer,
            PieceKind::Consumer,
            layer.saturating_add(1),
            layer.saturating_add(3),
        )
    }

    /// Whether it offers side `k` of a cell with `sides` sides.
    fn offers(&self, k: usize, sides: usize) -> bool {
        match self.kind {
            PieceKind::Shaft(a) => sides == 6 && k % 3 == usize::from(a),
            PieceKind::Upright => false,
            PieceKind::Gearbox | PieceKind::Source | PieceKind::Consumer => true,
        }
    }

    /// Whether it takes a shaft at `layer`.
    fn takes(&self, layer: u16) -> bool {
        self.lo <= layer && layer <= self.hi
    }
}

/// Every shaft piece an edit placed, in record-id order.
pub fn pieces_of(edits: &crate::edits::Edits) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = edits
        .all()
        .into_iter()
        .filter_map(|e| Piece::of_block(e.material, e.cell, e.layer))
        .collect();
    pieces.sort();
    pieces
}

/// The marks [`ShaftNets::sides`] uses for a join above and below.
pub const SIDE_UP: u8 = 6;
pub const SIDE_DOWN: u8 = 7;

/// Every piece's shaft network: derived, never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShaftNets {
    /// Each joined piece's network id, by piece id. A network's id is the
    /// smallest id of its shafts and gearboxes, which are never nodes of an
    /// electric network, so the two kinds' ids never meet.
    pub of: BTreeMap<u64, u64>,
    /// Each network's shaft cells (a drop's layers between its gearboxes
    /// among them) and gearboxes, for its efficiency.
    pub shafts: BTreeMap<u64, u32>,
    pub gearboxes: BTreeMap<u64, u32>,
    /// The sides each piece is joined on (0 to 5, [`SIDE_UP`],
    /// [`SIDE_DOWN`]): a gearbox has a pinion on each.
    pub sides: BTreeMap<u64, BTreeSet<u8>>,
    /// The shafts with nothing to rest on: they join nothing.
    pub unsupported: BTreeSet<u64>,
}

impl ShaftNets {
    /// The network a piece is on.
    pub fn network(&self, piece: u64) -> Option<u64> {
        self.of.get(&piece).copied()
    }

    /// Every network id, in order.
    pub fn ids(&self) -> BTreeSet<u64> {
        self.of.values().copied().collect()
    }
}

/// The side of `cell` that faces `other`, by `ring`.
fn side_toward(ring: &impl Fn(u32) -> Vec<u32>, cell: u32, other: u32) -> Option<(usize, usize)> {
    let r = ring(cell);
    r.iter().position(|c| *c == other).map(|k| (k, r.len()))
}

/// Whether the level shaft `p` rests on something (design 15.3): a solid
/// block under it, or, within `span` cells either way along its run, a
/// shaft of its run with a solid block under it, a gearbox, a source or a
/// consumer it meets.
fn supported(
    p: &Piece,
    at: &BTreeMap<u32, Vec<usize>>,
    pieces: &[Piece],
    span: u16,
    ring: &impl Fn(u32) -> Vec<u32>,
    solid: &impl Fn(u32, u16) -> bool,
) -> bool {
    let PieceKind::Shaft(axis) = p.kind else {
        return true;
    };
    let under = |cell: u32| p.layer > 0 && solid(cell, p.layer - 1);
    if under(p.cell) {
        return true;
    }
    for start in [usize::from(axis), usize::from(axis) + 3] {
        let (mut cell, mut out) = (p.cell, start);
        for _ in 0..span {
            let here = ring(cell);
            if here.len() != 6 {
                break;
            }
            let next = here[out];
            let Some((back, sides)) = side_toward(ring, next, cell) else {
                break;
            };
            let there = at.get(&next).map(Vec::as_slice).unwrap_or(&[]);
            // A gearbox, a source or a consumer the run meets holds it.
            if there.iter().map(|&i| &pieces[i]).any(|q| {
                !matches!(q.kind, PieceKind::Shaft(_) | PieceKind::Upright)
                    && q.offers(back, sides)
                    && q.takes(p.layer)
            }) {
                return true;
            }
            // The run goes on through a shaft lying the same way.
            let runs_on = sides == 6
                && there.iter().map(|&i| &pieces[i]).any(|q| {
                    matches!(q.kind, PieceKind::Shaft(_))
                        && q.layer == p.layer
                        && q.offers(back, sides)
                });
            if !runs_on {
                break;
            }
            if under(next) {
                return true;
            }
            cell = next;
            out = (back + 3) % 6;
        }
    }
    false
}

/// The shaft networks of `pieces` (design 15.5): a union-find in record-id
/// order, its result the same whatever order the pieces are given in.
/// `ring` gives a cell's neighbours in turn (`roads::ring`); `solid` says
/// whether the block at a cell's layer holds a shaft up.
pub fn networks(
    pieces: &[Piece],
    s: &ShaftSettings,
    ring: impl Fn(u32) -> Vec<u32>,
    solid: impl Fn(u32, u16) -> bool,
) -> ShaftNets {
    let mut sorted: Vec<Piece> = pieces.to_vec();
    sorted.sort();
    sorted.dedup_by_key(|p| p.id);
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, p) in sorted.iter().enumerate() {
        at.entry(p.cell).or_default().push(i);
    }
    let unsupported: BTreeSet<u64> = sorted
        .iter()
        .filter(|p| !supported(p, &at, &sorted, s.span_cells, &ring, &solid))
        .map(|p| p.id)
        .collect();
    let live = |p: &Piece| !unsupported.contains(&p.id);
    let mut parent: Vec<usize> = (0..sorted.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut sides: BTreeMap<u64, BTreeSet<u8>> = BTreeMap::new();
    let mut joined: Vec<(usize, usize)> = Vec::new();
    // Each drop's layers between its two gearboxes, counted as shaft cells.
    let mut drops: Vec<(usize, u32)> = Vec::new();
    for (i, p) in sorted.iter().enumerate() {
        if !live(p) {
            continue;
        }
        // Level joins, each pair once.
        let here = ring(p.cell);
        for (k, &next) in here.iter().enumerate() {
            if !p.offers(k, here.len()) {
                continue;
            }
            let Some((back, n)) = side_toward(&ring, next, p.cell) else {
                continue;
            };
            for &j in at.get(&next).map(Vec::as_slice).unwrap_or(&[]) {
                let q = &sorted[j];
                if j <= i || !live(q) || !q.offers(back, n) {
                    continue;
                }
                let meets = match (p.kind.is_link(), q.kind.is_link()) {
                    (true, true) => p.layer == q.layer,
                    (true, false) => q.takes(p.layer),
                    (false, true) => p.takes(q.layer),
                    (false, false) => false,
                };
                if meets {
                    joined.push((i, j));
                    sides.entry(p.id).or_default().insert(k as u8);
                    sides.entry(q.id).or_default().insert(back as u8);
                }
            }
        }
        // An upright shaft joins the shaft or gearbox over and under it.
        let same = at.get(&p.cell).map(Vec::as_slice).unwrap_or(&[]);
        if p.kind == PieceKind::Upright {
            for &j in same {
                let q = &sorted[j];
                let upright_or_box = matches!(q.kind, PieceKind::Upright | PieceKind::Gearbox);
                if !upright_or_box || !live(q) {
                    continue;
                }
                let (over, below) = (q.layer == p.layer + 1, q.layer + 1 == p.layer);
                // Two uprights meet once, from the lower one.
                if (over || below) && !(q.kind == PieceKind::Upright && below) {
                    joined.push((i, j));
                    let (mine, theirs) = if over {
                        (SIDE_UP, SIDE_DOWN)
                    } else {
                        (SIDE_DOWN, SIDE_UP)
                    };
                    sides.entry(p.id).or_default().insert(mine);
                    sides.entry(q.id).or_default().insert(theirs);
                }
            }
        }
        // The drop: the next gearbox up this cell, two layers off or more
        // with no piece between.
        if p.kind == PieceKind::Gearbox {
            let above = same
                .iter()
                .map(|&j| (j, &sorted[j]))
                .filter(|(_, q)| q.layer > p.layer)
                .min_by_key(|(_, q)| q.layer);
            if let Some((j, q)) = above
                && q.kind == PieceKind::Gearbox
                && q.layer >= p.layer + 2
                && live(q)
            {
                joined.push((i, j));
                drops.push((i, u32::from(q.layer - p.layer - 1)));
                sides.entry(p.id).or_default().insert(SIDE_UP);
                sides.entry(q.id).or_default().insert(SIDE_DOWN);
            }
        }
    }
    for (a, b) in joined {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        if ra != rb {
            let (lo, hi) = (ra.min(rb), ra.max(rb));
            parent[hi] = lo;
        }
    }
    // A network's id: the smallest id of its shafts and gearboxes.
    let mut id_of: BTreeMap<usize, u64> = BTreeMap::new();
    for (i, p) in sorted.iter().enumerate() {
        if p.kind.is_link() && live(p) {
            let r = root(&mut parent, i);
            let e = id_of.entry(r).or_insert(p.id);
            *e = (*e).min(p.id);
        }
    }
    let mut nets = ShaftNets {
        sides,
        unsupported: unsupported.clone(),
        ..ShaftNets::default()
    };
    for (i, p) in sorted.iter().enumerate() {
        let r = root(&mut parent, i);
        let Some(&net) = id_of.get(&r) else {
            continue;
        };
        if !live(p) {
            continue;
        }
        // A source or a consumer no shaft reaches is on no network.
        if !p.kind.is_link() && !nets.sides.contains_key(&p.id) {
            continue;
        }
        nets.of.insert(p.id, net);
        match p.kind {
            PieceKind::Shaft(_) | PieceKind::Upright => *nets.shafts.entry(net).or_default() += 1,
            PieceKind::Gearbox => *nets.gearboxes.entry(net).or_default() += 1,
            _ => {}
        }
    }
    for (i, layers) in drops {
        if let Some(net) = nets.network(sorted[i].id) {
            *nets.shafts.entry(net).or_default() += layers;
        }
    }
    nets
}

/// The shaft networks of pieces on the planet's own cells.
pub fn networks_on_planet(
    pieces: &[Piece],
    s: &ShaftSettings,
    solid: impl Fn(u32, u16) -> bool,
) -> ShaftNets {
    networks(pieces, s, crate::roads::ring, solid)
}

/// Whether `new` may be set among `pieces` (design 15.3, 16.3): a level
/// shaft not in a pentagon, not across the end of another shaft, and with
/// something to rest on within its span; an upright shaft on a block, a
/// shaft or a gearbox.
pub fn may_set(
    pieces: &[Piece],
    new: &Piece,
    s: &ShaftSettings,
    ring: impl Fn(u32) -> Vec<u32>,
    solid: impl Fn(u32, u16) -> bool,
) -> Result<(), Refused> {
    let mut all: Vec<Piece> = pieces.iter().copied().filter(|p| p.id != new.id).collect();
    all.push(*new);
    all.sort();
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, p) in all.iter().enumerate() {
        at.entry(p.cell).or_default().push(i);
    }
    match new.kind {
        PieceKind::Shaft(_) => {
            let here = ring(new.cell);
            if here.len() != 6 {
                return Err(Refused::NeedsGearbox);
            }
            // A shaft whose end points at this cell from a side this one
            // does not offer: a turn needs a gearbox.
            for (k, &next) in here.iter().enumerate() {
                if new.offers(k, 6) {
                    continue;
                }
                let Some((back, n)) = side_toward(&ring, next, new.cell) else {
                    continue;
                };
                let turns = at.get(&next).into_iter().flatten().any(|&j| {
                    let q = &all[j];
                    matches!(q.kind, PieceKind::Shaft(_))
                        && q.layer == new.layer
                        && q.offers(back, n)
                });
                if turns {
                    return Err(Refused::NeedsGearbox);
                }
            }
            if !supported(new, &at, &all, s.span_cells, &ring, &solid) {
                return Err(Refused::NeedsSupport);
            }
            Ok(())
        }
        PieceKind::Upright => {
            let rests = new.layer > 0
                && (solid(new.cell, new.layer - 1)
                    || at
                        .get(&new.cell)
                        .into_iter()
                        .flatten()
                        .any(|&j| all[j].layer + 1 == new.layer && all[j].kind.is_link()));
            if rests {
                Ok(())
            } else {
                Err(Refused::NeedsSupport)
            }
        }
        _ => Ok(()),
    }
}

/// A network's efficiency (design 15.5): what is left after the rubbing
/// of `shafts` shaft cells and `gearboxes` gearboxes.
pub fn efficiency(s: &ShaftSettings, shafts: u32, gearboxes: u32) -> f32 {
    (1.0 - f64::from(s.loss_per_cell)).powi(shafts as i32) as f32
        * (1.0 - f64::from(s.loss_per_gearbox)).powi(gearboxes as i32) as f32
}

/// One shaft network after a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaftState {
    /// What its sources make, kW.
    pub made_kw: f32,
    pub efficiency: f32,
    /// What reaches its machines: `min(made * efficiency, cap_kw)`.
    pub sent_kw: f32,
    pub demand_kw: f32,
    /// In `share_steps`.
    pub share: u8,
}

impl ShaftState {
    /// Whether its shafts and gears turn: something drives them, loaded or
    /// not.
    pub fn turns(&self) -> bool {
        self.made_kw > 0.005
    }
}

/// One tick (design 15.5, the line's 13.3 unchanged): each network's
/// supply from its sources (`supply`, kW by piece id), less its rubbing,
/// capped; its demand from its working consumers (`loads`); and its share.
/// A piece on no network is ignored.
pub fn tick(
    nets: &ShaftNets,
    supply: &BTreeMap<u64, f32>,
    loads: &BTreeMap<u64, f32>,
    s: &PowerSettings,
) -> BTreeMap<u64, ShaftState> {
    let mut out: BTreeMap<u64, ShaftState> = nets
        .ids()
        .into_iter()
        .map(|id| {
            let eff = efficiency(
                &s.shaft,
                nets.shafts.get(&id).copied().unwrap_or(0),
                nets.gearboxes.get(&id).copied().unwrap_or(0),
            );
            (
                id,
                ShaftState {
                    made_kw: 0.0,
                    efficiency: eff,
                    sent_kw: 0.0,
                    demand_kw: 0.0,
                    share: 0,
                },
            )
        })
        .collect();
    for (piece, kw) in supply {
        if let Some(n) = nets.network(*piece).and_then(|n| out.get_mut(&n)) {
            n.made_kw += kw.max(0.0);
        }
    }
    for (piece, kw) in loads {
        if let Some(n) = nets.network(*piece).and_then(|n| out.get_mut(&n)) {
            n.demand_kw += kw.max(0.0);
        }
    }
    for n in out.values_mut() {
        n.sent_kw = (n.made_kw * n.efficiency).min(s.shaft.cap_kw);
        n.share = share_of(
            n.sent_kw,
            n.demand_kw,
            s.shaft.cap_kw,
            s.network.share_steps,
        );
    }
    out
}

/// Whether a shaft's end or a gearbox meets the block at `(cell, layer)`
/// from a neighbouring cell at that layer (design 16.2): what drives a
/// station set beside one. `block` is the block an edit placed there.
pub fn reaches(
    cell: u32,
    layer: u16,
    ring: &impl Fn(u32) -> Vec<u32>,
    block: &impl Fn(u32, u16) -> Option<Material>,
) -> bool {
    ring(cell).into_iter().any(|next| {
        let Some(piece) = block(next, layer).and_then(|m| Piece::of_block(m, next, layer)) else {
            return false;
        };
        piece.kind.is_link()
            && side_toward(ring, next, cell).is_some_and(|(back, n)| piece.offers(back, n))
    })
}

/// The row a `material` station draws by on a shaft (design 16.2).
pub fn shaft_code(material: Material) -> Option<&'static str> {
    match material {
        Material::Grinder => Some(super::SHAFT_GRINDER),
        Material::Mixer => Some(super::SHAFT_MIXER),
        Material::SawBench => Some(super::SHAFT_SAW),
        Material::Windmill => Some(super::MILLSTONES),
        Material::RollingMill => Some(super::SHAFT_ROLLING_MILL),
        Material::AdvancedBlastFurnace => Some(super::SHAFT_BLAST_FURNACE),
        _ => None,
    }
}

/// The mission name a shaft-driven piece counts under (`drive <name>`).
pub fn drive_name(material: Material) -> Option<&'static str> {
    match material {
        Material::Grinder => Some("shaft-grinder"),
        Material::Mixer => Some("shaft-mixer"),
        Material::SawBench => Some("saw"),
        Material::RollingMill => Some("rolling-mill"),
        Material::AdvancedBlastFurnace => Some("shaft-furnace"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
