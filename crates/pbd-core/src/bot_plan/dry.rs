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
}

/// The built pieces as the route model meets them (bot-pathfinding 9): the
/// blocks they fill, solid, and the edges they wall off. One definition for
/// the dry run, the stands and the walk's route.
#[derive(Clone, Debug, Default)]
pub struct PieceBlocks {
    solid: BTreeSet<Block>,
    /// (lower cell, higher cell) to the layers walled between them.
    walls: BTreeMap<(u32, u32), BTreeSet<u16>>,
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

/// How many cells out from the site a route may go.
const ROUTE_RINGS: usize = 2;

struct Sim<'a, 'w> {
    world: &'a World<'w>,
    dug: BTreeSet<Block>,
    /// Scaffold blocks the plan has placed by this step.
    placed: BTreeSet<Block>,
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

    fn moves(&self, (c, l): Block, area: &BTreeSet<u32>) -> Vec<Block> {
        let mut next = Vec::new();
        for n in (self.world.neighbours)(c) {
            if !area.contains(&n) || self.world.pieces.walled(c, n, l) {
                continue;
            }
            if self.standable((n, l)) {
                next.push((n, l));
            }
            if self.open((c, l + 2)) && self.standable((n, l + 1)) {
                next.push((n, l + 1));
            }
            if self.open((n, l)) && self.open((n, l + 1)) {
                let mut d = l;
                while d > 0 && self.open((n, d - 1)) && l - d < 24 {
                    d -= 1;
                }
                if self.standable((n, d)) {
                    next.push((n, d));
                }
            }
        }
        next
    }

    fn route(&self, from: Block, to: &BTreeSet<Block>, area: &BTreeSet<u32>) -> bool {
        if to.contains(&from) {
            return true;
        }
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some((c, l)) = queue.pop_front() {
            for n in (self.world.neighbours)(c) {
                if !area.contains(&n) || self.world.pieces.walled(c, n, l) {
                    continue;
                }
                let mut next = Vec::new();
                if self.standable((n, l)) {
                    next.push((n, l));
                }
                if self.open((c, l + 2)) && self.standable((n, l + 1)) {
                    next.push((n, l + 1));
                }
                if self.open((n, l)) && self.open((n, l + 1)) {
                    let mut d = l;
                    while d > 0 && self.open((n, d - 1)) && l - d < 24 {
                        d -= 1;
                    }
                    if self.standable((n, d)) {
                        next.push((n, d));
                    }
                }
                for b in next {
                    if to.contains(&b) {
                        return true;
                    }
                    if seen.insert(b) {
                        queue.push_back(b);
                    }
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
);

fn pass(
    plan: &Plan,
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
    start: Option<Block>,
    world: &World,
) -> Pass {
    let mut stand_at = BTreeMap::new();
    let by_id: BTreeMap<u64, &Piece> = pieces.iter().map(|p| (p.id(), p)).collect();
    let mut area: BTreeSet<u32> = pieces.iter().flat_map(|p| p.shape.cells()).collect();
    for _ in 0..ROUTE_RINGS {
        let ring: Vec<u32> = area.iter().flat_map(|&c| (world.neighbours)(c)).collect();
        area.extend(ring);
    }
    let mut sim = Sim {
        world,
        dug: BTreeSet::new(),
        placed: BTreeSet::new(),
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
                && !sim.route(f, &to, &area)
            {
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
                    // The stand the walk reaches nearest: the first one routed.
                    last = Some(
                        stands
                            .iter()
                            .copied()
                            .find(|b| sim.route(from, &BTreeSet::from([*b]), &area))
                            .unwrap_or(stands[0]),
                    );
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
    (out, first_unrouted, stand_at)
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
    };
    let mut parent: BTreeMap<Block, Block> = BTreeMap::new();
    let mut queue = VecDeque::from([from]);
    parent.insert(from, from);
    while let Some(b) = queue.pop_front() {
        if b == to {
            let mut path = vec![b];
            let mut at = b;
            while at != from {
                at = parent[&at];
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for n in sim.moves(b, &area) {
            if let std::collections::btree_map::Entry::Vacant(e) = parent.entry(n) {
                e.insert(b);
                queue.push_back(n);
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
        let (_, first, _) = pass(plan, pieces, built, start, world);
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
        };
        assert!(walk_path(&world(&none), (0, 5), (5, 5), &[0], 9).is_some());
        assert!(walk_path(&world(&built), (0, 5), (5, 5), &[0], 9).is_none());
        // The floor fills 7/5: nothing stands in it, and its top is stood on.
        assert!(walk_path(&world(&built), (6, 5), (7, 5), &[6], 9).is_none());
        assert!(walk_path(&world(&built), (6, 5), (7, 6), &[6], 9).is_some());
    }
}
