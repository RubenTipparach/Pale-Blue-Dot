//! locale: dev
//! The plan's dry run (vehicle-yards, "The plan's dry run"): every step of a
//! site plan checked against the loaded world before the bot's first input.
//! For each piece, in the plan's order, with the digs before it taken out of
//! the world:
//! - a stand point exists: an open cell with head room and ground under it;
//! - F from there reaches the piece, height included;
//! - a route of walks, steps up and drops leads there from the last stand;
//! - the game's rule allows the piece at that step.
//!
//! The world is a closure, so the check is the same in a test as in the game.

use super::{Act, Plan};
use crate::building::Piece;
use crate::building::site::is_built;
use crate::building::yard;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A cell and a layer.
pub type Block = (u32, u16);

/// What the dry run reads of the world.
pub struct World<'a> {
    /// Whether a block is solid ground now (`None`: not loaded, read as
    /// solid).
    pub solid: &'a dyn Fn(Block) -> Option<bool>,
    /// Whether a block is water: a swimmer floats at its top and never
    /// drops through it.
    pub water: &'a dyn Fn(Block) -> bool,
    /// A cell's neighbours.
    pub neighbours: &'a dyn Fn(u32) -> Vec<u32>,
    /// The ground distance between two neighbouring cells' centres, m.
    pub across_m: &'a dyn Fn(u32, u32) -> f32,
    /// How far F reaches from the eye, m.
    pub reach_m: f32,
    /// The built pieces, as the walk meets them.
    pub pieces: &'a PieceBlocks,
    /// How long the breath lasts under water, s (`survival.ron`
    /// `breath.under_s`); 0 where no plan needs it (a walk's route).
    pub breath_s: f32,
    /// How long striking a piece takes, s (its strokes on the beat).
    pub strike_s: &'a dyn Fn(&Piece) -> f32,
    /// Whether the walker itself carries a body standing in the first block
    /// into the second (bot-pathfinding 9.8): the game's own sweep over the
    /// terrain and every piece it collides with. Every move between cells
    /// is asked, so the route model plans no move the walk refuses.
    pub passes: &'a dyn Fn(Block, Block) -> bool,
}

/// The built pieces as the route model meets them (bot-pathfinding 9): the
/// blocks they fill, solid, and the edges they wall off. One definition for
/// the dry run, the stands and the walk's route.
#[derive(Clone, Debug, Default)]
pub struct PieceBlocks {
    solid: BTreeSet<Block>,
    /// (lower cell, higher cell) to the layers walled between them.
    walls: BTreeMap<(u32, u32), BTreeSet<u16>>,
    /// Blocks a body may hang in on a shipyard staging's upright ladder
    /// (`vehicle-yards` design 10, "The staging's ladder"): a climb between
    /// two of them is asked of the walker's own grip, through `passes`.
    ladder: BTreeSet<Block>,
}

impl PieceBlocks {
    pub fn of<'p>(built: impl IntoIterator<Item = &'p Piece>) -> Self {
        use crate::building::Shape;
        use crate::building::shipyard::Part;
        let mut out = Self::default();
        // A dock wall and a gate stand from their layer to the coping, as
        // `cut_yard` cuts them.
        let coping =
            crate::building::shipyard::shipped().map_or(8, |p| p.basin_layers + p.coping_layers);
        let built: Vec<&Piece> = built.into_iter().collect();
        // The staging's ladder: from over its bay's block to the coping.
        if let Some((cell, layer)) =
            crate::building::scaffold::staging_ladder_bay(built.iter().copied())
        {
            out.ladder
                .extend((layer + 1..=layer + coping).map(|l| (cell, l)));
        }
        for p in built {
            out.solid.extend(p.shape.filled_blocks());
            let (a, b, from, to) = match p.shape {
                Shape::Yard {
                    cell,
                    layer,
                    part: Part::Scaffold,
                    ..
                } => {
                    // Staging is stood on.
                    out.solid.insert((cell, layer));
                    continue;
                }
                Shape::Yard {
                    cell,
                    across,
                    layer,
                    part: Part::DockWall | Part::Gate,
                } if across != cell => (cell, across, layer, layer + coping),
                // A doorway is walked through; a door hung in it opens.
                Shape::Wall {
                    a,
                    b,
                    layer,
                    opening,
                } if opening != crate::building::Opening::Door => {
                    (a, b, layer, layer + crate::building::STOREY - 1)
                }
                _ => continue,
            };
            out.walls
                .entry((a.min(b), a.max(b)))
                .or_default()
                .extend(from..=to);
        }
        out
    }

    pub fn solid(&self, b: Block) -> bool {
        self.solid.contains(&b)
    }

    /// Whether a body may hang in `b` on a ladder.
    pub fn ladder(&self, b: Block) -> bool {
        self.ladder.contains(&b)
    }

    /// Whether a body with its feet at `layer` is walled off between `a`
    /// and `b` (the feet's or the head's layer).
    pub fn walled(&self, a: u32, b: u32, layer: u16) -> bool {
        self.walls
            .get(&(a.min(b), a.max(b)))
            .is_some_and(|ls| ls.contains(&layer) || ls.contains(&(layer + 1)))
    }
}

/// A failing step and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub step: usize,
    pub why: String,
}

/// Eye height over the feet, m; a layer is a metre.
const EYE_M: f32 = 1.6;

/// What a move into or on water costs over a dry one (bot-pathfinding 9).
const SWIM_COST: u32 = 4;

/// How many cells out from the site a route may go.
const ROUTE_RINGS: usize = 2;

struct Sim<'a, 'w> {
    world: &'a World<'w>,
    dug: BTreeSet<Block>,
    /// Scaffold blocks the plan has placed by this step.
    placed: BTreeSet<Block>,
    /// The walker's answers so far, by move.
    passed: std::cell::RefCell<BTreeMap<(Block, Block), bool>>,
}

impl Sim<'_, '_> {
    fn open(&self, b: Block) -> bool {
        !self.placed.contains(&b)
            && !self.world.pieces.solid(b)
            && (self.dug.contains(&b) || (self.world.solid)(b) == Some(false))
    }

    /// Feet at `b`: open there and over the head, ground under it.
    fn standable(&self, b: Block) -> bool {
        let wet = |b: Block| !self.dug.contains(&b) && (self.world.water)(b);
        // Ground under the feet, or water under them (swimming at its top).
        b.1 > 0
            && self.open(b)
            && self.open((b.0, b.1 + 1))
            && (!self.open((b.0, b.1 - 1)) || wet((b.0, b.1 - 1)) || wet(b))
    }

    /// Where F can be pressed on the piece at `at` from: the feet's block.
    fn stands(&self, cells: &[u32], at: Block) -> Vec<Block> {
        let mut out = Vec::new();
        let mut near: BTreeSet<u32> = cells.iter().copied().collect();
        for &c in cells {
            near.extend((self.world.neighbours)(c));
        }
        for c in near {
            let h = if cells.contains(&c) {
                0.0
            } else {
                cells
                    .iter()
                    .map(|&p| (self.world.across_m)(c, p))
                    .fold(f32::MAX, f32::min)
            };
            for l in at.1.saturating_sub(4)..=at.1 + 2 {
                let b = (c, l);
                if !self.standable(b) {
                    continue;
                }
                let up = (f32::from(at.1) + 0.5) - (f32::from(l) + EYE_M);
                if (h * h + up * up).sqrt() <= self.world.reach_m {
                    out.push(b);
                }
            }
        }
        out
    }

    /// A walk from `from` to any of `to`: along a layer, a step up of one
    /// with head room, or a drop to the first ground below, within `area`.
    /// A climb is never assumed: it is a planned `Scaffold` step.
    /// Every block the walk reaches from `from` within `area`.
    fn reachable(&self, from: Block, area: &BTreeSet<u32>) -> BTreeSet<Block> {
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(b) = queue.pop_front() {
            for n in self.moves(b, area) {
                if seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// The walker's own answer for a move between cells, asked once each.
    fn passes(&self, a: Block, b: Block) -> bool {
        // The walker answers for the world as it stands now. Where the plan
        // has dug or placed a block of either column near the move by this
        // step, the world it walks then is not that one, and the block
        // model, which holds the plan's own digs, answers instead
        // (bot-pathfinding 9.9).
        let (lo, hi) = (a.1.min(b.1).saturating_sub(1), a.1.max(b.1) + 2);
        let changed =
            |c: u32| (lo..=hi).any(|l| self.dug.contains(&(c, l)) || self.placed.contains(&(c, l)));
        if changed(a.0) || changed(b.0) {
            return true;
        }
        self.asked(a, b)
    }

    /// The walker's answer for a move, cached, whatever the plan has dug.
    fn asked(&self, a: Block, b: Block) -> bool {
        if let Some(&p) = self.passed.borrow().get(&(a, b)) {
            return p;
        }
        let p = (self.world.passes)(a, b);
        self.passed.borrow_mut().insert((a, b), p);
        p
    }

    /// Whether a block is water (a dug block is not).
    fn wet(&self, b: Block) -> bool {
        !self.dug.contains(&b) && (self.world.water)(b)
    }

    /// Whether the feet at `b` are in or on water: a swimmer.
    fn swimming(&self, b: Block) -> bool {
        self.wet(b) || (b.1 > 0 && self.wet((b.0, b.1 - 1)))
    }

    fn moves(&self, b: Block, area: &BTreeSet<u32>) -> Vec<Block> {
        self.moves_costed(b, area)
            .into_iter()
            .map(|(b, _)| b)
            .collect()
    }

    /// Every move from `(c, l)` with its cost: a walk, a step up of one, a
    /// drop to the first ground below or to the water's surface (a swimmer
    /// floats; it never falls through water), and a swim down or up one
    /// layer through water. Anything in water costs [`SWIM_COST`] more, so
    /// a dry way round is taken where there is one (bot-pathfinding 9).
    fn moves_costed(&self, (c, l): Block, area: &BTreeSet<u32>) -> Vec<(Block, u32)> {
        let mut next = Vec::new();
        let cost = |b: Block| if self.swimming(b) { 1 + SWIM_COST } else { 1 };
        for n in (self.world.neighbours)(c) {
            if !area.contains(&n) || self.world.pieces.walled(c, n, l) {
                continue;
            }
            // The walker is asked only of a move the blocks allow.
            let open_along = self.open((n, l)) && self.open((n, l + 1));
            let along = open_along && self.passes((c, l), (n, l));
            if along && self.standable((n, l)) {
                next.push((n, l));
            }
            if self.open((c, l + 2))
                && self.standable((n, l + 1))
                && self.passes((c, l), (n, l + 1))
            {
                next.push((n, l + 1));
            }
            if along && self.open((n, l)) && self.open((n, l + 1)) {
                let mut d = l;
                while d > 0 && self.open((n, d - 1)) && !self.wet((n, d - 1)) && l - d < 24 {
                    d -= 1;
                }
                if self.standable((n, d)) {
                    next.push((n, d));
                }
            }
        }
        // Up or down a ladder a layer at a time, where the walker's own grip
        // holds a body at both (asked of the walker itself, never of the
        // plan's digs: a ladder is a piece, not a hole).
        for m in [l.checked_add(1), l.checked_sub(1)].into_iter().flatten() {
            let to = (c, m);
            if self.world.pieces.ladder((c, l))
                && self.world.pieces.ladder(to)
                && self.open(to)
                && self.open((c, m + 1))
                && self.asked((c, l), to)
            {
                next.push(to);
            }
        }
        // Down through water, one layer at a time: a dive.
        if l > 0 && self.wet((c, l - 1)) && self.standable((c, l - 1)) {
            next.push((c, l - 1));
        }
        // Up through water to its surface.
        if self.wet((c, l)) && self.standable((c, l + 1)) {
            next.push((c, l + 1));
        }
        next.into_iter().map(|b| (b, cost(b))).collect()
    }

    /// The walk from `from` to the nearest of `to`, block by block: the
    /// same moves as [`Sim::route`], kept as a path (bot-pathfinding 9.10).
    fn path(&self, from: Block, to: &BTreeSet<Block>, area: &BTreeSet<u32>) -> Option<Vec<Block>> {
        let mut parent: BTreeMap<Block, Block> = BTreeMap::from([(from, from)]);
        let mut queue = VecDeque::from([from]);
        while let Some(b) = queue.pop_front() {
            if to.contains(&b) {
                let mut path = vec![b];
                let mut at = b;
                while at != from {
                    at = parent[&at];
                    path.push(at);
                }
                path.reverse();
                return Some(path);
            }
            for n in self.moves(b, area) {
                if let std::collections::btree_map::Entry::Vacant(e) = parent.entry(n) {
                    e.insert(b);
                    queue.push_back(n);
                }
            }
        }
        None
    }

    fn route(&self, from: Block, to: &BTreeSet<Block>, area: &BTreeSet<u32>) -> bool {
        if to.contains(&from) {
            return true;
        }
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(b) = queue.pop_front() {
            for n in self.moves(b, area) {
                if to.contains(&n) {
                    return true;
                }
                if seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        false
    }
}

/// One pass over the plan: every failing step, and the first "no route"
/// as (step index, from, the stands it could not reach).
type Pass = (
    Vec<Failure>,
    Option<(usize, Block, Vec<Block>)>,
    BTreeMap<usize, Block>,
    BTreeMap<usize, Vec<Block>>,
);

fn pass(
    plan: &Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> Pass {
    let mut stand_at = BTreeMap::new();
    let mut paths: BTreeMap<usize, Vec<Block>> = BTreeMap::new();
    let by_id: BTreeMap<u64, &Piece> = pieces.iter().map(|p| (p.id(), p)).collect();
    let mut area: BTreeSet<u32> = pieces.iter().flat_map(|p| p.shape.cells()).collect();
    if let Some(s) = start {
        area.insert(s.0);
    }
    for _ in 0..ROUTE_RINGS {
        let ring: Vec<u32> = area.iter().flat_map(|&c| (world.neighbours)(c)).collect();
        area.extend(ring);
    }
    let mut sim = Sim {
        world,
        dug: BTreeSet::new(),
        placed: BTreeSet::new(),
        passed: Default::default(),
    };
    let mut built = built.clone();
    let mut last = start;
    let mut out = Vec::new();
    let mut first_unrouted = None;
    for (i, s) in plan.steps.iter().enumerate() {
        if let Act::Scaffold { cell, from, blocks } = s.act {
            let to = BTreeSet::from([(cell, from)]);
            if !sim.standable((cell, from)) {
                out.push(Failure {
                    step: s.n,
                    why: format!("scaffold base {cell}/{from} is not open ground with head room"),
                });
            } else if let Some(f) = last
                && let Some(p) = sim.path(f, &to, &area)
            {
                paths.insert(s.n, p);
            } else if let Some(f) = last {
                out.push(Failure {
                    step: s.n,
                    why: format!(
                        "no route from {}/{} to the scaffold at {cell}/{from}",
                        f.0, f.1
                    ),
                });
            }
            let top = from + u16::try_from(blocks).unwrap_or(0);
            if !sim.open((cell, top + 1)) {
                out.push(Failure {
                    step: s.n,
                    why: format!("no head room over the scaffold at {cell}/{top}"),
                });
            }
            for l in from..top {
                sim.placed.insert((cell, l));
            }
            last = Some((cell, top));
            stand_at.insert(s.n, (cell, from));
            continue;
        }
        let (id, dug) = match s.act {
            Act::Dig { piece, .. } => (piece, true),
            Act::Build { piece, .. } => (piece, false),
            _ => continue,
        };
        let Some(&p) = by_id.get(&id) else {
            out.push(Failure {
                step: s.n,
                why: format!("piece {id:x} not on the site"),
            });
            continue;
        };
        if let Err(r) = yard::may_build(pieces.iter(), &built, p) {
            out.push(Failure {
                step: s.n,
                why: format!("refused at this step: {}", r.key()),
            });
        }
        let at = (
            p.shape.cells().first().copied().unwrap_or(0),
            p.shape.layer(),
        );
        let cells = p.shape.cells();
        // Never a stand whose body the piece would be built through: the
        // walker was left inside a slab that way at `yard-cp` (2026-12-04).
        let fills = p.shape.filled_blocks();
        let stands: Vec<Block> = sim
            .stands(&cells, at)
            .into_iter()
            .filter(|&(c, l)| !fills.contains(&(c, l)) && !fills.contains(&(c, l + 1)))
            .collect();
        // A dry stand first: a stand in water only where no dry one reaches
        // (bot-pathfinding 9).
        let mut stands = stands;
        stands.sort_by_key(|&b| sim.swimming(b));
        if stands.is_empty() {
            out.push(Failure {
                step: s.n,
                why: format!(
                    "no stand point: no open block with head room and ground within {:.1} m of {}/{}",
                    world.reach_m, at.0, at.1
                ),
            });
        } else {
            let to: BTreeSet<Block> = stands.iter().copied().collect();
            match last {
                Some(from) if !sim.route(from, &to, &area) => {
                    out.push(Failure {
                        step: s.n,
                        why: format!(
                            "no route from {}/{} to a stand point ({} of them, first {}/{})",
                            from.0,
                            from.1,
                            stands.len(),
                            stands[0].0,
                            stands[0].1
                        ),
                    });
                    if first_unrouted.is_none() {
                        first_unrouted = Some((i, from, stands.clone()));
                    }
                    last = Some(stands[0]);
                }
                Some(from) => {
                    // The stand the walk reaches nearest: the first one
                    // routed, and the path to it kept for the walk.
                    let routed = stands
                        .iter()
                        .copied()
                        .find_map(|b| sim.path(from, &BTreeSet::from([b]), &area).map(|p| (b, p)));
                    match routed {
                        Some((b, p)) => {
                            paths.insert(s.n, p);
                            last = Some(b);
                        }
                        None => last = Some(stands[0]),
                    }
                }
                None => last = Some(stands[0]),
            }
        }
        if let Some(l) = last {
            stand_at.insert(s.n, l);
        }
        if dug {
            sim.dug.insert(at);
        }
        if !is_built(&built, p) {
            built.insert(p.id(), p.clone());
        }
        // What it fills is solid for every later step's stand and route.
        if !dug {
            sim.placed.extend(p.shape.filled_blocks());
        }
    }
    (out, first_unrouted, stand_at, paths)
}

/// Each walking step's path, block by block, from where the bot is before
/// it (the last stand, or `start`) to its stand: what the walk follows,
/// exactly, with no search of its own (bot-pathfinding 9.10).
pub fn paths(
    plan: &Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> BTreeMap<usize, Vec<Block>> {
    pass(plan, pieces, built, start, world).3
}

/// Where the walk is on its path (bot-pathfinding 9.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    /// Head for this waypoint (its index in the path).
    Next(usize),
    /// Sink in this cell to the waypoint under the feet (after a breath).
    Sink(usize),
    /// At the path's end: the stand.
    There,
    /// Off the path: the waypoint it should be at or heading for.
    Off(usize),
}

/// The walk's one rule over a planned path: `at` is the waypoint it was
/// heading for. The feet's block may read a layer off a waypoint (a ramp
/// between layers). Being over the waypoint in its own cell, in water, is a
/// sink back down to it (a planned breath came up from there). Anything
/// else is off the path: the walk never searches for another.
pub fn along(path: &[Block], at: usize, here: Block, wet: bool) -> Along {
    let near = |w: Block| w.0 == here.0 && w.1.abs_diff(here.1) <= 1;
    let last = path.len().saturating_sub(1);
    // The furthest waypoint from `at` on that the feet are at.
    if let Some(k) = (at..path.len()).rev().find(|&k| near(path[k])) {
        return if k >= last {
            Along::There
        } else {
            Along::Next(k + 1)
        };
    }
    // Still on the way from the waypoint before `at`.
    if at > 0 && near(path[at - 1]) {
        return Along::Next(at);
    }
    if let Some(&w) = path.get(at.saturating_sub(1).max(0))
        && wet
        && w.0 == here.0
        && here.1 > w.1
    {
        return Along::Sink(at.saturating_sub(1));
    }
    Along::Off(at)
}

/// What the bot may dig on a site (bot-pathfinding 9.4): in the cells of
/// any of the site's pieces, only the blocks that are the site's own dig
/// pieces (a basin's `Dig`, the bank's `SeaCut`). Anything else there is the
/// site's ground (a bank, a coping, a floor's bed), and a hole in it can let
/// the sea in before the plan cuts the bank: the old reactive tunnelling dug
/// a shaft in a bank cell of `yard-cp` and flooded the basin.
#[derive(Clone, Debug, Default)]
pub struct DigGuard {
    cells: BTreeSet<u32>,
    digs: BTreeSet<Block>,
}

impl DigGuard {
    pub fn of<'p>(pieces: impl IntoIterator<Item = &'p Piece>) -> Self {
        use crate::building::Shape;
        let mut out = Self::default();
        for p in pieces {
            out.cells.extend(p.shape.cells());
            if let Shape::Yard {
                cell, layer, part, ..
            } = p.shape
                && part.dug()
            {
                out.digs.insert((cell, layer));
            }
        }
        out
    }

    /// Whether the bot may dig `block`.
    pub fn may_dig(&self, block: Block) -> bool {
        !self.cells.contains(&block.0) || self.digs.contains(&block)
    }
}

/// The stand the dry run chose for each piece step, by step number: where
/// the act walks before it strikes.
pub fn stands(
    plan: &Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> BTreeMap<usize, Block> {
    pass(plan, pieces, built, start, world).2
}

/// The walk from `from` to `to` on the world as it is now, block by block
/// (walks, steps up of one, drops), within `rings` of `near`'s cells.
pub fn walk_path(
    world: &World,
    from: Block,
    to: Block,
    near: &[u32],
    rings: usize,
) -> Option<Vec<Block>> {
    let mut area: BTreeSet<u32> = near.iter().copied().collect();
    area.insert(from.0);
    area.insert(to.0);
    for _ in 0..rings {
        let ring: Vec<u32> = area.iter().flat_map(|&c| (world.neighbours)(c)).collect();
        area.extend(ring);
    }
    let sim = Sim {
        world,
        dug: BTreeSet::new(),
        placed: BTreeSet::new(),
        passed: Default::default(),
    };
    // The cheapest walk (a swim costs more), ties broken by the block, so
    // the same world gives the same path.
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let mut best: BTreeMap<Block, (u32, Block)> = BTreeMap::from([(from, (0, from))]);
    let mut heap = BinaryHeap::from([Reverse((0u32, from))]);
    while let Some(Reverse((cost, b))) = heap.pop() {
        if best.get(&b).is_some_and(|(c, _)| *c < cost) {
            continue;
        }
        if b == to {
            let mut path = vec![b];
            let mut at = b;
            while at != from {
                at = best[&at].1;
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for (n, step) in sim.moves_costed(b, &area) {
            let c = cost + step;
            if best.get(&n).is_none_or(|(had, _)| c < *had) {
                best.insert(n, (c, b));
                heap.push(Reverse((c, n)));
            }
        }
    }
    None
}

/// Every failing step of `plan` for a site of `pieces`, from `built`, with
/// the bot's feet at `start`.
pub fn dry_run(
    plan: &Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> Vec<Failure> {
    pass(plan, pieces, built, start, world).0
}

/// Seconds kept in hand under the breath (bot-pathfinding 9.7).
pub const BREATH_MARGIN_S: f32 = 8.0;
/// Seconds a block of the walk or swim takes, for the breath's sums.
const BLOCK_S: f32 = 0.8;
/// Seconds to line the aim up on a piece before the first stroke.
const AIM_S: f32 = 1.0;

/// Plan the breaths (bot-pathfinding 9.7): walking the plan's stands in
/// order, the seconds under water add up (the swim between stands, the aim
/// and the strike); before a piece whose work would run past the breath less
/// [`BREATH_MARGIN_S`], a `Surface` step from the stand the bot is at is
/// inserted, and the count starts again from the surface. Returns how many.
pub fn plan_breaths(
    plan: &mut Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> usize {
    if world.breath_s <= 0.0 {
        return 0;
    }
    let budget = world.breath_s - BREATH_MARGIN_S;
    let stands = stands(plan, pieces, built, start, world);
    let by_id: BTreeMap<u64, &Piece> = pieces.iter().map(|p| (p.id(), p)).collect();
    let under = |(c, l): Block| (world.water)((c, l + 1));
    // Layers of water over a stand: the swim from the air to it.
    let depth = |(c, l): Block| {
        let mut d = 0u16;
        while (world.water)((c, l + 1 + d)) && d < 64 {
            d += 1;
        }
        d
    };
    let mut inserts: Vec<(usize, Act)> = Vec::new();
    let mut air = budget;
    let mut last: Option<Block> = start;
    for (i, s) in plan.steps.iter().enumerate() {
        let piece = match s.act {
            Act::Dig { piece, .. } | Act::Build { piece, .. } => piece,
            _ => continue,
        };
        let Some(&b) = stands.get(&s.n) else { continue };
        if !under(b) {
            air = budget;
            last = Some(b);
            continue;
        }
        let work = AIM_S + by_id.get(&piece).map_or(0.0, |p| (world.strike_s)(p));
        let swim = match last {
            Some(from) if under(from) => {
                walk_path(world, from, b, &[from.0, b.0], 2).map_or(10.0, |p| p.len() as f32)
                    * BLOCK_S
            }
            _ => f32::from(depth(b)) * BLOCK_S,
        };
        if swim + work > air {
            // Up from where the bot is (the last stand, or this one), then
            // back down to this stand.
            let from = last.filter(|f| under(*f)).unwrap_or(b);
            let at = if i > 0 && matches!(plan.steps[i - 1].act, Act::Reach { .. }) {
                i - 1
            } else {
                i
            };
            inserts.push((
                at,
                Act::Surface {
                    cell: from.0,
                    layer: from.1,
                },
            ));
            air = budget - f32::from(depth(b)) * BLOCK_S - work;
        } else {
            air -= swim + work;
        }
        last = Some(b);
    }
    let n = inserts.len();
    for (at, act) in inserts.into_iter().rev() {
        plan.steps.insert(
            at,
            super::Step {
                n: 0,
                act,
                expect: super::Expect::default(),
            },
        );
    }
    for (k, s) in plan.steps.iter_mut().enumerate() {
        s.n = k + 1;
    }
    n
}

/// Plan the climbs out of pits: for each step the walk cannot reach from a
/// lower floor, one scaffold stair (heights 1, 2 .. n on a line of floor
/// cells leading to the wall under the stand), inserted before it and
/// reused by every later step it serves. Returns the stairs planned.
pub fn plan_climbs(
    plan: &mut Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> usize {
    let mut stairs = 0;
    for _ in 0..8 {
        let (_, first, _, _) = pass(plan, pieces, built, start, world);
        let Some((i, from, stands)) = first else {
            break;
        };
        let steps = match stair(plan, i, from, &stands, pieces, built, start, world) {
            Ok(steps) => steps,
            Err(why) => {
                plan.goal = format!("{} [no stair at step {}: {why}]", plan.goal, i + 1);
                break;
            }
        };
        for (k, act) in steps.into_iter().enumerate() {
            plan.steps.insert(
                i + k,
                super::Step {
                    n: 0,
                    act,
                    expect: super::Expect::default(),
                },
            );
        }
        for (n, s) in plan.steps.iter_mut().enumerate() {
            s.n = n + 1;
        }
        stairs += 1;
    }
    stairs
}

/// Grow `line` to `n` floor cells, each a neighbour of the last.
fn extend(sim: &Sim, world: &World, line: &mut Vec<u32>, n: usize, floor: u16, avoid: u32) -> bool {
    if line.len() >= n {
        return true;
    }
    let last = *line.last().unwrap_or(&avoid);
    for c in (world.neighbours)(last) {
        if c == avoid || line.contains(&c) || !sim.standable((c, floor)) {
            continue;
        }
        line.push(c);
        if extend(sim, world, line, n, floor, avoid) {
            return true;
        }
        line.pop();
    }
    false
}

/// A stair from the floor at `from` up to the lowest of `stands` above it.
#[allow(clippy::too_many_arguments)]
fn stair(
    plan: &Plan,
    i: usize,
    from: Block,
    stands: &[Block],
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> Result<Vec<Act>, String> {
    // The world as it is at step i: replay the steps before it.
    let head = Plan {
        goal: plan.goal.clone(),
        steps: plan.steps[..i].to_vec(),
        needs: plan.needs.clone(),
        tools: plan.tools.clone(),
    };
    let mut sim = Sim {
        world,
        dug: BTreeSet::new(),
        placed: BTreeSet::new(),
        passed: Default::default(),
    };
    for s in &head.steps {
        match s.act {
            Act::Dig { cell, layer, .. } => {
                sim.dug.insert((cell, layer));
            }
            Act::Scaffold { cell, from, blocks } => {
                for l in from..from + u16::try_from(blocks).unwrap_or(0) {
                    sim.placed.insert((cell, l));
                }
            }
            _ => {}
        }
    }
    let area: BTreeSet<u32> = pieces.iter().flat_map(|p| p.shape.cells()).collect();
    let reached = sim.reachable(from, &area);
    let mut targets: Vec<&Block> = stands.iter().collect();
    targets.sort_by_key(|b| (b.1, b.0));
    let mut found = None;
    'targets: for target in targets {
        for first in (world.neighbours)(target.0) {
            // The stair's foot: a block of this cell the walk reaches, under
            // the stand, the highest first (the shortest stair).
            let mut floors: Vec<u16> = reached
                .iter()
                .filter(|b| b.0 == first && b.1 < target.1)
                .map(|b| b.1)
                .collect();
            floors.sort_unstable_by(|a, b| b.cmp(a));
            for floor in floors {
                let n = usize::from(target.1 - floor);
                let mut line = vec![first];
                if extend(&sim, world, &mut line, n, floor, target.0) {
                    found = Some((line, floor));
                    break 'targets;
                }
            }
        }
    }
    // No line of floor for a stair: one scaffold column beside a stand,
    // from a block the walk reaches, up to the stand's layer.
    if found.is_none() {
        let mut ts: Vec<&Block> = stands.iter().collect();
        ts.sort_by_key(|b| (b.1, b.0));
        for t in ts {
            for c in (world.neighbours)(t.0) {
                let mut fs: Vec<u16> = reached
                    .iter()
                    .filter(|b| b.0 == c && b.1 < t.1)
                    .map(|b| b.1)
                    .collect();
                fs.sort_unstable_by(|a, b| b.cmp(a));
                if let Some(&f) = fs.first()
                    && (f..=t.1 + 1).all(|l| sim.open((c, l)))
                {
                    return Ok(vec![Act::Scaffold {
                        cell: c,
                        from: f,
                        blocks: u32::from(t.1 - f),
                    }]);
                }
            }
        }
    }
    let Some((line, floor)) = found else {
        let near: Vec<String> = stands
            .iter()
            .flat_map(|t| (world.neighbours)(t.0))
            .filter_map(|c| {
                let ls: Vec<u16> = reached.iter().filter(|b| b.0 == c).map(|b| b.1).collect();
                (!ls.is_empty()).then(|| format!("{c}@{ls:?}"))
            })
            .collect();
        return Err(format!(
            "from {}/{}: {} blocks reached; beside the stands reached {:?}",
            from.0,
            from.1,
            reached.len(),
            near
        ));
    };
    // Built from the low end: heights 1 .. n, the tallest beside the stand.
    Ok(line
        .iter()
        .rev()
        .enumerate()
        .map(|(k, &cell)| Act::Scaffold {
            cell,
            from: floor,
            blocks: u32::try_from(k + 1).unwrap_or(1),
        })
        .collect())
}

#[cfg(test)]
mod stand_clear_tests {
    use super::*;
    use crate::building::Shape;
    use crate::building::shipyard::Part;

    fn build(n: usize, p: &Piece) -> super::super::Step {
        super::super::Step {
            n,
            act: Act::Build {
                piece: p.id(),
                part: Part::DockFloor,
                cell: p.shape.cells()[0],
                layer: p.shape.layer(),
                tool: "hammer",
            },
            expect: Default::default(),
        }
    }

    /// The stand for a piece is never inside the block the piece fills, and
    /// a built piece's block is solid for the steps after it: the walker
    /// was left inside a slab at `yard-cp` (2026-12-04).
    #[test]
    fn a_stand_is_never_inside_the_piece_it_builds_or_one_built_before() {
        let solid = |(_, l): Block| Some(l < 5);
        let water = |_: Block| false;
        let neighbours = |c: u32| {
            let mut n = Vec::new();
            if c > 0 {
                n.push(c - 1);
            }
            if c < 9 {
                n.push(c + 1);
            }
            n
        };
        let across = |_: u32, _: u32| 2.8;
        let world = World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 4.5,
            pieces: &PieceBlocks::default(),
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &|_, _| true,
        };
        // A floor whose block is layer 5, the layer a walker stands in on
        // the ground; then a second floor over it.
        let low = Piece::new("timber", Shape::Floor { cell: 3, layer: 6 });
        let high = Piece::new("timber", Shape::Floor { cell: 3, layer: 7 });
        let plan = Plan {
            goal: "test".into(),
            steps: vec![build(1, &low), build(2, &high)],
            needs: BTreeMap::new(),
            tools: BTreeSet::new(),
        };
        let pieces = vec![low.clone(), high.clone()];
        let stands = stands(&plan, &pieces, &BTreeMap::new(), Some((0, 5)), &world);
        for (step, piece) in [(1, &low), (2, &high)] {
            let (c, l) = stands[&step];
            let fills = piece.shape.filled_blocks();
            assert!(
                !fills.contains(&(c, l)) && !fills.contains(&(c, l + 1)),
                "step {step} stands at {c}/{l}, inside its own piece"
            );
        }
        // The second's stand is not inside the first floor's block.
        let (c, l) = stands[&2];
        assert!(
            !low.shape.filled_blocks().contains(&(c, l))
                && !low.shape.filled_blocks().contains(&(c, l + 1))
        );
    }

    /// bot-pathfinding 9: a built wall between two cells stops the route
    /// model's walk, and a built piece's block is solid to it.
    #[test]
    fn a_route_never_crosses_a_built_wall_and_stands_on_a_built_floor() {
        let solid = |(_, l): Block| Some(l < 5);
        let water = |_: Block| false;
        let neighbours = |c: u32| {
            let mut n = Vec::new();
            if c > 0 {
                n.push(c - 1);
            }
            if c < 9 {
                n.push(c + 1);
            }
            n
        };
        let across = |_: u32, _: u32| 2.8;
        let wall = Piece::new(
            "timber",
            Shape::Wall {
                a: 3,
                b: 4,
                layer: 5,
                opening: crate::building::Opening::None,
            },
        );
        let floor = Piece::new("timber", Shape::Floor { cell: 7, layer: 6 });
        let none = PieceBlocks::default();
        let built = PieceBlocks::of([&wall, &floor]);
        let world = |pieces| World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 4.5,
            pieces,
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &|_, _| true,
        };
        assert!(walk_path(&world(&none), (0, 5), (5, 5), &[0], 9).is_some());
        assert!(walk_path(&world(&built), (0, 5), (5, 5), &[0], 9).is_none());
        // The floor fills 7/5: nothing stands in it, and its top is stood on.
        assert!(walk_path(&world(&built), (6, 5), (7, 5), &[6], 9).is_none());
        assert!(walk_path(&world(&built), (6, 5), (7, 6), &[6], 9).is_some());
    }

    /// A rim of ground (cells 5 to 9, solid under layer 10) beside a flooded
    /// basin (cells 0 to 4: a floor under layer 5, water from 5 to 9).
    fn basin() -> (
        impl Fn(Block) -> Option<bool>,
        impl Fn(Block) -> bool,
        impl Fn(u32) -> Vec<u32>,
        impl Fn(u32, u32) -> f32,
    ) {
        (
            |(c, l): Block| Some(if c >= 5 { l < 10 } else { l < 5 }),
            |(c, l): Block| c < 5 && (5..10).contains(&l),
            |c: u32| {
                let mut n = Vec::new();
                if c > 0 {
                    n.push(c - 1);
                }
                if c < 9 {
                    n.push(c + 1);
                }
                n
            },
            |_: u32, _: u32| 2.8,
        )
    }

    /// bot-pathfinding 9: off the rim into the basin the walk stops at the
    /// water's surface and swims down a layer at a time; it never drops
    /// through water, and comes back up a layer at a time.
    #[test]
    fn a_route_into_water_stops_at_the_surface_and_swims_a_layer_at_a_time() {
        let (solid, water, neighbours, across) = basin();
        let pieces = PieceBlocks::default();
        let world = World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 4.5,
            pieces: &pieces,
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &|_, _| true,
        };
        let down = walk_path(&world, (5, 10), (3, 5), &[5], 9).expect("a way down");
        assert!(down.contains(&(4, 10)), "onto the surface first: {down:?}");
        for w in down.windows(2) {
            if water(w[1]) || water((w[1].0, w[1].1 - 1)) {
                assert!(
                    w[0].1.abs_diff(w[1].1) <= 1,
                    "a drop through water from {:?} to {:?}",
                    w[0],
                    w[1]
                );
            }
        }
        let up = walk_path(&world, (3, 5), (5, 10), &[5], 9).expect("a way back up");
        assert!(up.windows(2).all(|w| w[1].1 <= w[0].1 + 1), "{up:?}");
    }

    /// `vehicle-yards` design 10, "The staging's ladder": out of a dry
    /// basin whose walls no step climbs, the route goes up the staging's
    /// ladder a layer at a time onto the coping, and only where the walker
    /// itself grips the ladder (`passes` on one cell).
    #[test]
    fn a_route_climbs_out_of_the_basin_by_the_staging_ladder() {
        let coping =
            crate::building::shipyard::shipped().map_or(8, |p| p.basin_layers + p.coping_layers);
        let top = 5 + coping;
        let solid = move |(c, l): Block| Some(if c >= 5 { l < top } else { l < 5 });
        let water = |_: Block| false;
        let (_, _, neighbours, across) = basin();
        let bay = Piece::new(
            crate::building::shipyard::YARD_KIT,
            Shape::Yard {
                cell: 4,
                across: 4,
                layer: 5,
                part: Part::Scaffold,
            },
        );
        let laddered = PieceBlocks::of([&bay]);
        let none = PieceBlocks::default();
        macro_rules! world {
            ($pieces:expr, $passes:expr) => {
                World {
                    solid: &solid,
                    water: &water,
                    neighbours: &neighbours,
                    across_m: &across,
                    reach_m: 4.5,
                    pieces: $pieces,
                    breath_s: 0.0,
                    strike_s: &|_| 0.0,
                    passes: $passes,
                }
            };
        }
        let any = |_: Block, _: Block| true;
        let no_grip = |a: Block, b: Block| a.0 != b.0;
        let path =
            walk_path(&world!(&laddered, &any), (2, 5), (6, top), &[4], 9).expect("up the ladder");
        let climbs = path
            .windows(2)
            .filter(|w| w[0].0 == 4 && w[1].0 == 4 && w[1].1 == w[0].1 + 1)
            .count();
        // Up the ladder from over the bay's block to the coping's lip (the
        // last layer may be a step up onto it).
        assert!(climbs + 2 >= usize::from(coping), "{path:?}");
        // No ladder, no way out; and none where the walker does not grip it.
        assert!(walk_path(&world!(&none, &any), (2, 5), (6, top), &[4], 9).is_none());
        assert!(walk_path(&world!(&laddered, &no_grip), (2, 5), (6, top), &[4], 9).is_none());
    }

    /// bot-pathfinding 9: a piece reached from a dry stand on the rim and
    /// from one in the water is struck from the rim.
    #[test]
    fn a_dry_stand_is_taken_over_one_in_water() {
        let (solid, water, neighbours, across) = basin();
        let pieces = PieceBlocks::default();
        let world = World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 4.5,
            pieces: &pieces,
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &|_, _| true,
        };
        // Over the basin's edge cell: stands at 3/10 (on the water) and
        // 5/10 (the rim) both reach it.
        let edge = Piece::new("timber", Shape::Floor { cell: 4, layer: 11 });
        let plan = Plan {
            goal: "test".into(),
            steps: vec![build(1, &edge)],
            needs: BTreeMap::new(),
            tools: BTreeSet::new(),
        };
        let stands = stands(
            &plan,
            &[edge.clone()],
            &BTreeMap::new(),
            Some((5, 10)),
            &world,
        );
        assert_eq!(stands[&1], (5, 10));
    }

    /// bot-pathfinding 9.4: on a site, only its dig pieces may be dug; a
    /// bank cell beside the basin is refused, and ground off the site is not
    /// the guard's.
    #[test]
    fn the_bot_digs_only_the_sites_dig_pieces() {
        use crate::building::shipyard::Part;
        let yard = |cell, across, layer, part| {
            Piece::new(
                "stone",
                Shape::Yard {
                    cell,
                    across,
                    layer,
                    part,
                },
            )
        };
        let dig = yard(10, 10, 140, Part::Dig);
        let wall = yard(10, 11, 140, Part::DockWall);
        let guard = DigGuard::of([&dig, &wall]);
        assert!(guard.may_dig((10, 140)), "the basin's own dig");
        assert!(!guard.may_dig((10, 139)), "under the dig: the floor's bed");
        assert!(!guard.may_dig((11, 144)), "the bank cell by the dock wall");
        assert!(guard.may_dig((50, 144)), "off the site");
    }

    /// bot-pathfinding 9.7: strikes on the flooded floor that add up past
    /// the breath get a planned surface before the piece that would run
    /// over, and none while the work fits.
    #[test]
    fn breaths_are_planned_when_the_work_under_water_runs_past_the_breath() {
        let (solid, water, neighbours, across) = basin();
        let pieces_none = PieceBlocks::default();
        // Three floor pieces in the basin, each struck from its own cell's
        // floor at layer 5 (5 layers of water over it).
        let floors: Vec<Piece> = (1..=3)
            .map(|c| Piece::new("timber", Shape::Floor { cell: c, layer: 7 }))
            .collect();
        let plan = |pieces: &[Piece]| Plan {
            goal: "test".into(),
            steps: pieces
                .iter()
                .enumerate()
                .map(|(i, p)| build(i + 1, p))
                .collect(),
            needs: BTreeMap::new(),
            tools: BTreeSet::new(),
        };
        let world = |strike: &'static dyn Fn(&Piece) -> f32| World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 3.0,
            pieces: &pieces_none,
            breath_s: 30.0,
            strike_s: strike,
            passes: &|_, _| true,
        };
        let mut quick = plan(&floors);
        assert_eq!(
            plan_breaths(
                &mut quick,
                &floors,
                &BTreeMap::new(),
                Some((2, 5)),
                &world(&|_| 2.0)
            ),
            0
        );
        let mut slow = plan(&floors);
        let n = plan_breaths(
            &mut slow,
            &floors,
            &BTreeMap::new(),
            Some((2, 5)),
            &world(&|_| 9.0),
        );
        assert!(n >= 1, "{:?}", slow.lines());
        assert!(
            slow.steps
                .iter()
                .any(|s| matches!(s.act, Act::Surface { .. }))
        );
        // Numbered again from 1.
        assert!(slow.steps.iter().enumerate().all(|(k, s)| s.n == k + 1));
    }

    /// bot-pathfinding 9.10: the walk consumes the plan's path, waypoint by
    /// waypoint: on it, it heads for the next; at the end it is there; over
    /// a waypoint in water it sinks back to it; anywhere else it is off the
    /// path (never a new search).
    #[test]
    fn the_walk_consumes_the_plans_path() {
        let path = vec![(1, 10), (2, 10), (3, 11), (4, 11)];
        assert_eq!(along(&path, 1, (1, 10), false), Along::Next(1));
        assert_eq!(along(&path, 1, (2, 10), false), Along::Next(2));
        // A ramp: the feet read a layer under the waypoint.
        assert_eq!(along(&path, 2, (3, 10), false), Along::Next(3));
        assert_eq!(along(&path, 3, (4, 11), false), Along::There);
        // Up from a breath over the first waypoint: sink back to it.
        assert_eq!(along(&path, 1, (1, 14), true), Along::Sink(0));
        // A cell not on the path.
        assert_eq!(along(&path, 2, (9, 10), false), Along::Off(2));
        // And the dry run keeps the path it routed for a step.
        let (solid, water, neighbours, across) = basin();
        let pieces_none = PieceBlocks::default();
        let world = World {
            solid: &solid,
            water: &water,
            neighbours: &neighbours,
            across_m: &across,
            reach_m: 3.0,
            pieces: &pieces_none,
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &|_, _| true,
        };
        let floor = Piece::new("timber", Shape::Floor { cell: 2, layer: 7 });
        let plan = Plan {
            goal: "test".into(),
            steps: vec![build(1, &floor)],
            needs: BTreeMap::new(),
            tools: BTreeSet::new(),
        };
        let p = paths(
            &plan,
            &[floor.clone()],
            &BTreeMap::new(),
            Some((4, 10)),
            &world,
        );
        let walk = &p[&1];
        assert_eq!(walk[0], (4, 10));
        assert!(walk.windows(2).all(|w| w[0] != w[1]));
    }
}
