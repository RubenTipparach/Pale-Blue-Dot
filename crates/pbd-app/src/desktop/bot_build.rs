//! locale: dev
//! The bot's `Build(goal)` (`bot-pathfinding` design 4.0, 4.0a, 4.0b): the
//! whole job planned from the live site before the first input, written as
//! a numbered list to the readout, the log and `target/bot/plan-<goal>.txt`;
//! the test allowance's goods requested once, sized to the shortfall; then
//! watched step by step. Whatever the plan did not predict stops the run
//! with a `BOT_STUCK` diagnosis, also written to `target/bot/stuck-<goal>.txt`.
//! The bot's own act (`showcase::build`) does the steps by the player's
//! inputs; nothing here builds, places or moves the player.

use super::slots::Hotbar;
use bevy::prelude::*;
use pbd_core::bot_plan::stuck::{Detector, Diagnosis};
use pbd_core::bot_plan::{Act, Allowance, Plan, SiteJob, Store, describe, plan_site};
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Stack, Tool};
use pbd_core::terrain::Material;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// What the act asked for, and what the planner made of it.
#[derive(Default)]
pub struct Run {
    /// The goal the act runs ("shipyard"); `None` when no Build act runs.
    pub goal: Option<String>,
    /// Whether the test may be supplied (`PBD_BOT_ALLOWANCE=yard`).
    pub plan: Option<Plan>,
    /// The stall that stopped the run.
    pub stall: Option<Diagnosis>,
    /// Every planned piece built.
    pub done: bool,
    /// The plan's step the run is on, and since when, s.
    pub at: (usize, f32),
    /// The dry run's stand for each piece step.
    pub stands: BTreeMap<usize, pbd_core::bot_plan::dry::Block>,
    /// The planned breaths taken, by step (bot-pathfinding 9.7).
    pub breathed: BTreeSet<usize>,
    /// Each walking step's path, block by block (bot-pathfinding 9.10).
    pub paths: BTreeMap<usize, Vec<pbd_core::bot_plan::dry::Block>>,
}

pub static RUN: Mutex<Run> = Mutex::new(Run {
    goal: None,
    plan: None,
    stall: None,
    done: false,
    at: (0, 0.0),
    stands: BTreeMap::new(),
    breathed: BTreeSet::new(),
    paths: BTreeMap::new(),
});

/// The step in hand and its planned path, for the walk to follow exactly.
static STEP_PATH: Mutex<Option<(usize, Vec<pbd_core::bot_plan::dry::Block>)>> = Mutex::new(None);

pub fn step_path() -> Option<(usize, Vec<pbd_core::bot_plan::dry::Block>)> {
    STEP_PATH.lock().ok().and_then(|p| p.clone())
}

fn set_step_path(run: &Run, n: Option<usize>) {
    if let Ok(mut p) = STEP_PATH.lock() {
        *p = n.and_then(|n| run.paths.get(&n).map(|path| (n, path.clone())));
    }
}

/// The planned breath in hand: up from this cell and layer, by step.
static SURFACE: Mutex<Option<(u32, u16, usize)>> = Mutex::new(None);

pub fn plan_surface() -> Option<(u32, u16, usize)> {
    SURFACE.lock().ok().and_then(|s| *s)
}

/// The act took the planned breath of step `n`.
pub fn surfaced(n: usize) {
    if let Ok(mut run) = RUN.lock() {
        run.breathed.insert(n);
    }
    if let Ok(mut s) = SURFACE.lock() {
        *s = None;
    }
}

/// A stall the act saw for itself (the reactive surfacing inside a planned
/// build, bot-pathfinding 9.7).
pub fn fail(detector: Detector, expected: String, observed: String, cause: String) {
    if let Ok(mut run) = RUN.lock()
        && run.goal.is_some()
        && run.stall.is_none()
    {
        let step = run.at.0;
        let act = run
            .plan
            .as_ref()
            .and_then(|p| p.steps.iter().find(|s| s.n == step))
            .map_or_else(|| "none".to_string(), |s| describe(&s.act));
        let d = Diagnosis {
            step,
            act,
            detector,
            expected,
            observed,
            cause,
        };
        stall(&mut run, d);
    }
}

/// The dry run's stand for the step in hand: where the act walks, by the
/// planned route, before it strikes.
static STAND_BLOCK: Mutex<Option<pbd_core::bot_plan::dry::Block>> = Mutex::new(None);

pub fn plan_stand_block() -> Option<pbd_core::bot_plan::dry::Block> {
    STAND_BLOCK.lock().ok().and_then(|n| *n)
}

/// The plan's next piece: where it stands and whether it is dug, for the
/// site's tick the bot's act walks to and strikes.
static NEXT: Mutex<Option<(Vec3, bool)>> = Mutex::new(None);

/// The piece a running `Build` plan works next, if one runs.
pub fn plan_next() -> Option<(Vec3, bool)> {
    NEXT.lock().ok().and_then(|n| *n)
}

/// Where the bot stands to strike the plan's next piece: an edge piece
/// (a gate) from its `across` cell at its layer, inside the dug basin, not
/// on the solid bank over it (run74, step 3).
static STAND: Mutex<Option<[(u32, u16, Vec3); 2]>> = Mutex::new(None);

/// When the act reached the stand point of the piece in hand (the reach
/// detector: F must offer the planned verb on it within `REACH_S`).
pub static AT_STAND: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Seconds at the stand point before F must offer the planned act.
const REACH_S: f32 = 5.0;

pub fn at_stand(there: bool) {
    if let Ok(mut a) = AT_STAND.lock() {
        match (there, a.is_some()) {
            (true, false) => *a = Some(std::time::Instant::now()),
            (false, true) => *a = None,
            _ => {}
        }
    }
}

/// The two cells an edge piece can be struck from, at its layer: the act
/// stands in the one that is open (run75: the gate's `across` was the
/// solid bank, its own cell the dug basin).
pub fn plan_stand() -> Option<[(u32, u16, Vec3); 2]> {
    STAND.lock().ok().and_then(|n| *n)
}

/// The built pieces as the route model meets them, with how many pieces
/// they were made from (bot-pathfinding 9).
static ROUTE_PIECES: Mutex<Option<(usize, std::sync::Arc<pbd_core::bot_plan::dry::PieceBlocks>)>> =
    Mutex::new(None);

fn route_pieces_for(
    built: &BTreeMap<u64, pbd_core::building::Piece>,
) -> std::sync::Arc<pbd_core::bot_plan::dry::PieceBlocks> {
    let mut cached = ROUTE_PIECES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((n, b)) = cached.as_ref()
        && *n == built.len()
    {
        return b.clone();
    }
    let b = std::sync::Arc::new(pbd_core::bot_plan::dry::PieceBlocks::of(built.values()));
    *cached = Some((built.len(), b.clone()));
    b
}

/// The built pieces for the walk's route, as the plan last saw them.
/// What the bot may dig on the sites near (bot-pathfinding 9.4), made from
/// every site's pieces each frame the sites are read.
static DIG_GUARD: Mutex<Option<std::sync::Arc<pbd_core::bot_plan::dry::DigGuard>>> =
    Mutex::new(None);

/// Whether the bot may dig `block`: no site's ground but its dig pieces.
pub fn may_dig(block: pbd_core::bot_plan::dry::Block) -> bool {
    DIG_GUARD
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|g| g.may_dig(block)))
        .unwrap_or(true)
}

/// Publish the dig guard for every site's pieces.
pub fn guard_digs(sites: Option<Res<pbd_app::construction::Sites>>, mut seen: Local<usize>) {
    let Some(sites) = sites else {
        return;
    };
    let n: usize = sites.by_id.values().map(|s| s.charted.len()).sum();
    if n == *seen {
        return;
    }
    *seen = n;
    let guard = pbd_core::bot_plan::dry::DigGuard::of(
        sites
            .by_id
            .values()
            .flat_map(|s| s.charted.iter().map(|(_, p)| p)),
    );
    if let Ok(mut g) = DIG_GUARD.lock() {
        *g = Some(std::sync::Arc::new(guard));
    }
}

pub fn route_pieces() -> std::sync::Arc<pbd_core::bot_plan::dry::PieceBlocks> {
    ROUTE_PIECES
        .lock()
        .ok()
        .and_then(|c| c.as_ref().map(|(_, b)| b.clone()))
        .unwrap_or_default()
}

fn stand_of(piece: &pbd_core::building::Piece) -> Option<[(u32, u16, Vec3); 2]> {
    let pbd_core::building::Shape::Yard {
        cell,
        across,
        layer,
        ..
    } = piece.shape
    else {
        return None;
    };
    if across == cell {
        return None;
    }
    let at = |k: u32| {
        pbd_core::cell_key::key_direction(k).map(|d| {
            d * (pbd_app::planet::planet_radius()
                + pbd_core::column::layer_altitude(usize::from(layer))
                + 0.5)
        })
    };
    Some([(cell, layer, at(cell)?), (across, layer, at(across)?)])
}

/// The planned scaffold step in hand: cell, base layer, blocks, step.
static SCAFFOLD: Mutex<Option<(u32, u16, u32, usize)>> = Mutex::new(None);

pub fn plan_scaffold() -> Option<(u32, u16, u32, usize)> {
    SCAFFOLD.lock().ok().and_then(|n| *n)
}

fn set_scaffold(next: Option<(u32, u16, u32, usize)>) {
    if let Ok(mut n) = SCAFFOLD.lock() {
        *n = next;
    }
}

fn set_next(next: Option<(Vec3, bool)>) {
    if next.is_none()
        && let Ok(mut st) = STAND.lock()
    {
        *st = None;
    }
    if let Ok(mut n) = NEXT.lock() {
        *n = next;
    }
}

/// The aimed site piece now, F's verb on it and its refusal
/// (`construction`).
type Aimed = (u64, &'static str, Option<&'static str>);
static AIMED: Mutex<Option<Aimed>> = Mutex::new(None);

/// The bot's feet block, as the act last saw it, and since when it has
/// been that block: where the plan starts, once settled.
static FEET: Mutex<Option<(pbd_core::bot_plan::dry::Block, std::time::Instant)>> = Mutex::new(None);

pub fn set_feet(b: Option<pbd_core::bot_plan::dry::Block>) {
    if let Ok(mut f) = FEET.lock() {
        *f = match (b, *f) {
            (Some(b), Some((had, t))) if had == b => Some((had, t)),
            (Some(b), _) => Some((b, std::time::Instant::now())),
            (None, _) => None,
        };
    }
}

/// The feet's block once it has held a second: a load's rescue lift or a
/// fall settles first, so the plan starts where the bot really stands.
fn bot_feet() -> Option<pbd_core::bot_plan::dry::Block> {
    FEET.lock()
        .ok()
        .and_then(|f| *f)
        .filter(|(_, t)| t.elapsed().as_secs_f32() >= 1.0)
        .map(|(b, _)| b)
}

/// The plan's piece in hand, by id (bot-pathfinding 9.6).
static NEXT_PIECE: Mutex<Option<u64>> = Mutex::new(None);

/// Whether F aims the plan's piece in hand, with no refusal.
pub fn aimed_is_planned() -> bool {
    let want = NEXT_PIECE.lock().ok().and_then(|n| *n);
    let seen = AIMED.lock().ok().and_then(|a| *a);
    matches!((want, seen), (Some(w), Some((p, _, None))) if w == p)
}

pub fn saw_target(t: Option<Aimed>) {
    if let Ok(mut x) = AIMED.lock() {
        *x = t;
    }
}

/// Seconds on one planned piece before the act's change is overdue.
const PIECE_S: f32 = 180.0;

fn out_dir() -> std::path::PathBuf {
    let dir = std::path::PathBuf::from("target/bot");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The test allowance (design 4.0a): `PBD_BOT_ALLOWANCE=yard` is the
/// shipyard test's, the basic goods with iron and cement smelted ahead,
/// and the site's tools. Unset is a gameplay demo: nothing requested.
fn allowance(bill: &BTreeSet<String>) -> Option<Allowance> {
    let kind = std::env::var("PBD_BOT_ALLOWANCE").ok()?;
    if kind != "yard" {
        warn!("BOT_PLAN unknown allowance {kind}; none used");
        return None;
    }
    let mut goods: Vec<&str> = vec![
        "stone", "planks", "gravel", "logs", "rope", "iron", "cement",
    ];
    // The yard test's bill is basic goods throughout.
    goods.extend(bill.iter().map(String::as_str));
    Some(Allowance::new(
        &goods,
        &["pickaxe", "axe", "shovel", "hammer", "mallet"],
    ))
}

/// A tool id as the plan names it, for an item held.
fn tool_id(item: Item) -> Option<&'static str> {
    match item {
        Item::Tool(t) => Some(t.code()),
        Item::Good(g) if g == Good::MALLET => Some("mallet"),
        Item::Good(g) if g.code().ends_with("hammer") => Some("hammer"),
        _ => None,
    }
}

/// The item a requested tool id is.
fn tool_item(id: &str) -> Option<Item> {
    Some(match id {
        "pickaxe" => Item::Tool(Tool::Pickaxe),
        "axe" => Item::Tool(Tool::Axe),
        "shovel" => Item::Tool(Tool::Shovel),
        "mallet" => Item::Good(Good::MALLET),
        "hammer" => Item::Good(Good::STONE_HAMMER),
        _ => return None,
    })
}

fn stall(run: &mut Run, d: Diagnosis) {
    let goal = run.goal.clone().unwrap_or_default();
    warn!("{}", d.line());
    super::showcase::think::note(format!(
        "STUCK at step {}: {} ({})",
        d.step,
        d.cause,
        d.detector.id()
    ));
    let _ = std::fs::write(out_dir().join(format!("stuck-{goal}.txt")), d.line() + "\n");
    run.stall = Some(d);
    set_next(None);
}

/// Plan the job once the Build act asks, supply the test's requests, and
/// watch the plan's steps against the world every frame.
#[allow(clippy::too_many_arguments)]
pub fn plan_and_watch(
    hotbar: Option<ResMut<Hotbar>>,
    save: Option<ResMut<pbd_app::saves::WorldSave>>,
    time: Res<Time>,
    sites: Option<Res<pbd_app::construction::Sites>>,
    builds: Option<Res<pbd_app::builds::Builds>>,
    data: Option<Res<pbd_app::construction::PlannerData>>,
    fine: Option<Res<pbd_app::planet::PlanetFine>>,
    walk: pbd_app::walking::WalkWorld,
) {
    let walk = walk.query();
    let Ok(mut run) = RUN.lock() else {
        return;
    };
    let Some(goal) = run.goal.clone() else {
        set_next(None);
        return;
    };
    if run.stall.is_some() || run.done {
        set_next(None);
        return;
    }
    let (Some(mut hotbar), Some(mut save), Some(sites), Some(builds), Some(data)) =
        (hotbar, save, sites, builds, data)
    else {
        return;
    };
    let now = time.elapsed_secs();
    // The built pieces as the route model meets them, for the dry run here
    // and the walk's route (bot-pathfinding 9); remade when a piece lands.
    let blocks = route_pieces_for(&builds.pieces);
    // The site with a supply crate whose job this is (a yard for "shipyard").
    let Some((id, shown, supply)) = sites.by_id.iter().find_map(|(id, shown)| {
        let fits = goal != "shipyard" || shown.body.shipyard.is_some();
        let supply = pbd_app::construction::supply_of(&save, *id)?;
        fits.then_some((*id, shown, supply))
    }) else {
        return;
    };
    let pieces: Vec<_> = shown.charted.iter().map(|(_, p)| p.clone()).collect();
    if run.plan.is_none() {
        // The plan starts from the bot's feet: wait the frame for the act
        // to say where they are.
        if bot_feet().is_none() {
            return;
        }
        let costs = data.costs_for(shown.body.bill);
        let hold = pbd_app::chests::read(&save, supply.cell, supply.layer);
        let mut crate_goods = BTreeMap::new();
        let mut pack_goods = BTreeMap::new();
        let mut tools = BTreeSet::new();
        for st in hold.slots.iter().flatten() {
            *crate_goods.entry(code_of(st.item)).or_insert(0) += u32::from(st.count);
        }
        for st in hotbar.0.iter().flatten() {
            *pack_goods.entry(code_of(st.item)).or_insert(0) += u32::from(st.count);
            if let Some(t) = tool_id(st.item) {
                tools.insert(t.to_string());
            }
        }
        let bill: BTreeSet<String> = costs
            .bill(pieces.iter(), 1.0)
            .map(|b| b.into_keys().collect())
            .unwrap_or_default();
        let allow = allowance(&bill);
        let job = SiteJob {
            goal: &format!("Build({goal})"),
            pieces: &pieces,
            built: &builds.pieces,
            costs,
            scale: 1.0,
            crate_goods: &crate_goods,
            pack_goods: &pack_goods,
            tools_held: &tools,
            allowance: allow.as_ref(),
        };
        let plan = match plan_site(&job) {
            Ok(p) => p,
            Err(e) => {
                let d = Diagnosis {
                    step: 0,
                    act: format!("plan site {id}"),
                    detector: Detector::OffPlan,
                    expected: "a plan".into(),
                    observed: format!("{e:?}"),
                    cause: "the game's rules allow no order for the pieces left".into(),
                };
                stall(&mut run, d);
                return;
            }
        };
        // The dry run: every step against the loaded world before the first
        // input; the bot moves only on none failing.
        let mut plan = plan;
        let failures = match fine.as_deref() {
            Some(fine) => {
                // The walker's own world (bot-pathfinding 9.8): the terrain
                // and every piece it collides with, by the walker's sweep.
                // The block's material as the walker's contact column has it,
                // the save's where the column is not loaded (9.9).
                let material = |c: u32, l: u16| {
                    walk.as_ref()
                        .and_then(|w| w.block_material(c, l))
                        .or_else(|| super::digging::material_of(fine, &save, (c, usize::from(l))))
                };
                let solid = |(c, l): pbd_core::bot_plan::dry::Block| {
                    material(c, l).map(|m| {
                        walk.as_ref()
                            .and_then(|w| w.block_solid(c, l))
                            .unwrap_or(m != Material::Air && !m.is_water())
                            || walk.as_ref().is_some_and(|w| w.piece_solid(c, l))
                    })
                };
                // Every refused edge with the walker's reason, by kind (a
                // measurement for bot-pathfinding 9.9).
                let refused: std::cell::RefCell<BTreeMap<&'static str, (usize, String)>> =
                    Default::default();
                type Edge = (
                    pbd_core::bot_plan::dry::Block,
                    pbd_core::bot_plan::dry::Block,
                );
                let edges: std::cell::RefCell<BTreeMap<Edge, String>> = Default::default();
                let passes = |a: pbd_core::bot_plan::dry::Block,
                              b: pbd_core::bot_plan::dry::Block| {
                    match walk.as_ref().map(|w| w.passes(a, b)) {
                        Some(Err(why)) => {
                            let kind = if why.contains("inside a piece true") {
                                "inside a piece"
                            } else if why.contains("ceiling Some") {
                                "under a ceiling"
                            } else {
                                "a rise or edge"
                            };
                            edges.borrow_mut().insert((a, b), why.clone());
                            let mut r = refused.borrow_mut();
                            let e = r.entry(kind).or_insert((
                                0,
                                format!("{}/{} -> {}/{}: {why}", a.0, a.1, b.0, b.1),
                            ));
                            e.0 += 1;
                            false
                        }
                        _ => true,
                    }
                };
                let water = |(c, l): pbd_core::bot_plan::dry::Block| {
                    material(c, l).is_some_and(|m| m.is_water())
                };
                let across =
                    |a: u32, b: u32| match (pbd_core::roads::centre(a), pbd_core::roads::centre(b))
                    {
                        (Some(a), Some(b)) => a.angle_between(b) * pbd_app::planet::planet_radius(),
                        _ => f32::MAX,
                    };
                // A piece's strike: its strokes on the beat, with the slowest
                // striker the job may hold (the breath's sums err long).
                let strike_s = |p: &pbd_core::building::Piece| {
                    use pbd_core::building::hammer::Striker;
                    let strokes = [
                        Striker::Mallet,
                        Striker::Stone,
                        Striker::Bronze,
                        Striker::Iron,
                    ]
                    .into_iter()
                    .map(|st| data.tun.strokes_for(p, st))
                    .max()
                    .unwrap_or(1);
                    data.tun.first_stroke_s + strokes as f32 * data.tun.stroke_s
                };
                let world = pbd_core::bot_plan::dry::World {
                    solid: &solid,
                    water: &water,
                    neighbours: &pbd_core::roads::neighbours,
                    across_m: &across,
                    reach_m: data.tun.reach_m,
                    pieces: &blocks,
                    breath_s: pbd_app::survival::rules().breath.under_s,
                    strike_s: &strike_s,
                    passes: &passes,
                };
                // From where the bot stands now: the first walk is planned
                // and checked too (bot-pathfinding 9.9).
                let start = bot_feet();
                info!("BOT_PLAN from the bot's feet at {start:?}");
                // The climbs out of the basin, planned as steps, then the
                // whole plan checked.
                let stairs = pbd_core::bot_plan::dry::plan_climbs(
                    &mut plan,
                    &pieces,
                    &builds.pieces,
                    start,
                    &world,
                );
                info!("BOT_PLAN {stairs} scaffold stairs planned");
                // The breaths, after the climbs: they read the stands.
                let breaths = pbd_core::bot_plan::dry::plan_breaths(
                    &mut plan,
                    &pieces,
                    &builds.pieces,
                    start,
                    &world,
                );
                info!("BOT_PLAN {breaths} breaths planned");
                run.stands =
                    pbd_core::bot_plan::dry::stands(&plan, &pieces, &builds.pieces, start, &world);
                run.paths =
                    pbd_core::bot_plan::dry::paths(&plan, &pieces, &builds.pieces, start, &world);
                let out =
                    pbd_core::bot_plan::dry::dry_run(&plan, &pieces, &builds.pieces, start, &world);
                for (kind, (n, eg)) in refused.borrow().iter() {
                    info!("BOT_PLAN refused edges: {n} {kind}, e.g. {eg}");
                }
                // Each failing step's refused edges out of its "from" block.
                for f in &out {
                    let Some(from) = f.why.split("from ").nth(1).and_then(|r| {
                        let t = r.split_whitespace().next()?;
                        let (c, l) = t.split_once('/')?;
                        Some((c.parse::<u32>().ok()?, l.parse::<u16>().ok()?))
                    }) else {
                        continue;
                    };
                    for ((a, b), why) in edges
                        .borrow()
                        .iter()
                        .filter(|((a, _), _)| *a == from)
                        .take(6)
                    {
                        info!(
                            "BOT_PLAN   step {} edge {}/{} -> {}/{}: {why}",
                            f.step, a.0, a.1, b.0, b.1
                        );
                    }
                }
                out
            }
            None => vec![pbd_core::bot_plan::dry::Failure {
                step: 0,
                why: "no world loaded to check against".into(),
            }],
        };
        let mut lines = plan.lines();
        lines.push(format!("DRY RUN: {} failing steps", failures.len()));
        for f in &failures {
            lines.push(format!("  FAIL step {}: {}", f.step, f.why));
        }
        for l in &lines {
            info!("BOT_PLAN {l}");
        }
        let _ = std::fs::write(
            out_dir().join(format!("plan-{goal}.txt")),
            lines.join("\n") + "\n",
        );
        if let Some(first) = failures.first() {
            let d = Diagnosis {
                step: first.step,
                act: format!("dry run of the plan for {goal}"),
                detector: Detector::OffPlan,
                expected: "every step checks out against the world".into(),
                observed: format!("{} failing steps, first: {}", failures.len(), first.why),
                cause: "the plan has steps the world does not allow; see the plan file".into(),
            };
            stall(&mut run, d);
            return;
        }
        super::showcase::think::note(format!("planned {} steps for {goal}", plan.steps.len()));
        // The test's requests, once, before the first input: goods into the
        // crate, tools into the pack while it has room.
        let mut hold = hold;
        let mut slots = hotbar.0.clone();
        for s in &plan.steps {
            let Act::Request { good, count, into } = &s.act else {
                continue;
            };
            info!("{}", describe(&s.act));
            super::showcase::think::note(describe(&s.act));
            let item = tool_item(good).or_else(|| pbd_core::station::item_named(good));
            let Some(item) = item else {
                warn!("BOT_PLAN no item {good} to request");
                continue;
            };
            match into {
                Store::Pack => {
                    // Never into a full pack: given on a copy first.
                    let n = u16::try_from(*count).unwrap_or(u16::MAX);
                    let mut trial = slots.clone();
                    if trial.give(item, n) > 0 {
                        warn!("BOT_PLAN pack full; {good} not requested");
                        continue;
                    }
                    slots = trial;
                }
                Store::Crate => {
                    let limit = u32::from(item.stack_limit().max(1));
                    let mut left = *count;
                    while left > 0 {
                        let take = left.min(limit);
                        let Some(slot) = hold.slots.iter_mut().find(|s| s.is_none()) else {
                            warn!("BOT_PLAN crate full; {left} {good} not requested");
                            break;
                        };
                        *slot = Some(Stack::new(item, take as u16));
                        left -= take;
                    }
                }
            }
        }
        pbd_app::chests::store(&mut save, supply.cell, supply.layer, &hold, &slots);
        if slots != hotbar.0 {
            hotbar.0 = slots;
        }
        run.at = (0, now);
        run.plan = Some(plan);
        return;
    }
    // Watch: the first planned piece not standing is the step in hand.
    let Some(plan) = run.plan.clone() else {
        return;
    };
    let standing = |piece: u64| builds.pieces.contains_key(&piece);
    // A planned scaffold step before the next piece, not yet standing in
    // the world, is the step in hand.
    let solid = |c: u32, l: u16| {
        fine.as_deref().is_some_and(|f| {
            super::digging::material_of(f, &save, (c, usize::from(l)))
                .is_some_and(|m| m != Material::Air && !m.is_water())
        })
    };
    let first_piece = plan.steps.iter().position(|s| match s.act {
        Act::Dig { piece, .. } | Act::Build { piece, .. } => !standing(piece),
        _ => false,
    });
    let scaffold = plan.steps[..first_piece.unwrap_or(plan.steps.len())]
        .iter()
        .find(|s| match s.act {
            Act::Scaffold { cell, from, blocks } => {
                !(from..from + u16::try_from(blocks).unwrap_or(0)).all(|l| solid(cell, l))
            }
            _ => false,
        });
    if let Some(step) = scaffold
        && let Act::Scaffold { cell, from, blocks } = step.act
    {
        set_scaffold(Some((cell, from, blocks, step.n)));
        set_step_path(&run, Some(step.n));
        set_next(None);
        if run.at.0 != step.n {
            run.at = (step.n, now);
        }
        if now - run.at.1 > PIECE_S {
            let d = Diagnosis {
                step: step.n,
                act: describe(&step.act),
                detector: Detector::NoChange,
                expected: format!("{blocks} scaffold blocks at {cell}/{from}"),
                observed: format!("not all placed after {PIECE_S:.0} s"),
                cause: "the walk to the scaffold base or the pillar did not complete".into(),
            };
            stall(&mut run, d);
        }
        return;
    }
    set_scaffold(None);
    // A planned breath before the next piece, not yet taken.
    let before = &plan.steps[..first_piece.unwrap_or(plan.steps.len())];
    let breath = before
        .iter()
        .rev()
        .take_while(|s| !matches!(s.act, Act::Dig { .. } | Act::Build { .. }))
        .find(|s| matches!(s.act, Act::Surface { .. }) && !run.breathed.contains(&s.n));
    if let Some(step) = breath
        && let Act::Surface { cell, layer } = step.act
    {
        if let Ok(mut sf) = SURFACE.lock() {
            *sf = Some((cell, layer, step.n));
        }
        set_next(None);
        if run.at.0 != step.n {
            run.at = (step.n, now);
        }
        return;
    }
    if let Ok(mut sf) = SURFACE.lock() {
        *sf = None;
    }
    let piece_steps: Vec<_> = plan
        .steps
        .iter()
        .filter_map(|s| match s.act {
            Act::Dig { piece, .. } | Act::Build { piece, .. } => Some((s, piece)),
            _ => None,
        })
        .collect();
    let Some(next) = piece_steps.iter().position(|(_, p)| !standing(*p)) else {
        info!("BOT_PLAN {goal}: every planned piece stands");
        super::showcase::think::note(format!("{goal}: plan done"));
        run.done = true;
        set_next(None);
        return;
    };
    let (step, next_piece) = piece_steps[next];
    if let Ok(mut n) = NEXT_PIECE.lock() {
        *n = Some(next_piece);
    }
    // The tick the act walks to and strikes: this piece, by its own place.
    let dug = matches!(step.act, Act::Dig { .. });
    let piece = pieces.iter().find(|p| p.id() == next_piece);
    let at = piece.and_then(super::build_mode::reference);
    set_next(at.map(|a| (a, dug)));
    if let Ok(mut st) = STAND.lock() {
        *st = piece.and_then(stand_of);
    }
    if let Ok(mut st) = STAND_BLOCK.lock() {
        *st = run.stands.get(&step.n).copied();
    }
    set_step_path(&run, Some(step.n));
    if run.at.0 != step.n {
        at_stand(false);
        run.at = (step.n, now);
    }
    // A piece ahead of the step in hand already standing: the world went
    // another way than the plan.
    if let Some((ahead, p)) = piece_steps[next + 1..].iter().find(|(_, p)| standing(*p)) {
        let d = Diagnosis {
            step: step.n,
            act: describe(&step.act),
            detector: Detector::OffPlan,
            expected: format!("step {} before step {}", step.n, ahead.n),
            observed: format!("piece {p:x} of step {} standing first", ahead.n),
            cause: "a piece was built that the plan had later: by another hand, or the aim struck a neighbour".into(),
        };
        stall(&mut run, d);
        return;
    }
    // A refusal the plan did not predict, on the planned piece itself.
    let aimed = AIMED
        .lock()
        .ok()
        .and_then(|r| *r)
        .filter(|a| a.0 == next_piece);
    if let Some((_, _, Some(key))) = aimed {
        let d = Diagnosis {
            step: step.n,
            act: describe(&step.act),
            detector: Detector::UnpredictedRefusal,
            expected: "no refusal".into(),
            observed: key.into(),
            cause: format!(
                "refusal {key}: the plan ordered step {} before a prerequisite; prerequisite missing from the plan's rules",
                step.n
            ),
        };
        stall(&mut run, d);
        return;
    }
    // The reach detector: at the stand point REACH_S, F must aim the
    // planned piece with the planned verb.
    let stood = AT_STAND
        .lock()
        .ok()
        .and_then(|a| *a)
        .map_or(0.0, |t| t.elapsed().as_secs_f32());
    if stood > REACH_S && !matches!(step.act, Act::Dig { .. }) {
        let seen = AIMED.lock().ok().and_then(|r| *r);
        let fine = seen.is_some_and(|(p, verb, refused)| {
            p == next_piece
                && refused.is_none()
                && step
                    .expect
                    .prompt
                    .as_ref()
                    .is_none_or(|w| *w == format!("interact.act.{verb}"))
        });
        if !fine {
            let observed = match seen {
                None => "F offers nothing".to_string(),
                Some((p, verb, refused)) if p != next_piece => {
                    format!("F aims piece {p:x} ({verb}, refused {refused:?})")
                }
                Some((_, verb, refused)) => format!("F offers {verb}, refused {refused:?}"),
            };
            let stand = plan_stand().map_or("its own place".to_string(), |v| {
                format!("{}/{} or {}/{}", v[0].0, v[0].1, v[1].0, v[1].1)
            });
            let d = Diagnosis {
                step: step.n,
                act: describe(&step.act),
                detector: Detector::PromptMismatch,
                expected: format!(
                    "F on piece {next_piece:x} within {REACH_S:.0} s at the stand point {stand}"
                ),
                observed,
                cause: "the stand point does not reach the piece, or another piece is in the aim"
                    .into(),
            };
            stall(&mut run, d);
            return;
        }
    }
    // F offers another act on the planned piece than the plan predicts.
    if let (Some(want), Some((_, verb, None))) = (&step.expect.prompt, aimed) {
        let seen = format!("interact.act.{verb}");
        if &seen != want {
            let d = Diagnosis {
                step: step.n,
                act: describe(&step.act),
                detector: Detector::PromptMismatch,
                expected: format!("prompt {want}"),
                observed: format!("prompt {seen}"),
                cause: "the target is not in the state the plan predicted".into(),
            };
            stall(&mut run, d);
            return;
        }
    }
    if now - run.at.1 > PIECE_S {
        let d = Diagnosis {
            step: step.n,
            act: describe(&step.act),
            detector: Detector::NoChange,
            expected: format!("piece of step {} standing", step.n),
            observed: format!("not standing after {PIECE_S:.0} s"),
            cause: "the act did not change what the plan expected".into(),
        };
        stall(&mut run, d);
    }
}

fn code_of(item: Item) -> String {
    match item {
        Item::Good(g) => g.code().to_string(),
        Item::Tool(t) => t.code().to_string(),
        other => format!("{other:?}"),
    }
}
