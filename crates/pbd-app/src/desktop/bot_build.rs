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
}

pub static RUN: Mutex<Run> = Mutex::new(Run {
    goal: None,
    plan: None,
    stall: None,
    done: false,
    at: (0, 0.0),
});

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

fn stand_of(piece: &pbd_core::building::Piece) -> Option<[(u32, u16, Vec3); 2]> {
    let pbd_core::building::Shape::Yard {
        cell, across, layer, ..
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
) {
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
        let lines = plan.lines();
        for l in &lines {
            info!("BOT_PLAN {l}");
        }
        let _ = std::fs::write(
            out_dir().join(format!("plan-{goal}.txt")),
            lines.join("\n") + "\n",
        );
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
    // The tick the act walks to and strikes: this piece, by its own place.
    let dug = matches!(step.act, Act::Dig { .. });
    let piece = pieces.iter().find(|p| p.id() == next_piece);
    let at = piece.and_then(super::build_mode::reference);
    set_next(at.map(|a| (a, dug)));
    if let Ok(mut st) = STAND.lock() {
        *st = piece.and_then(stand_of);
    }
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
            let stand = plan_stand()
                .map_or("its own place".to_string(), |v| format!("{}/{} or {}/{}", v[0].0, v[0].1, v[1].0, v[1].1));
            let d = Diagnosis {
                step: step.n,
                act: describe(&step.act),
                detector: Detector::PromptMismatch,
                expected: format!("F on piece {next_piece:x} within {REACH_S:.0} s at the stand point {stand}"),
                observed,
                cause: "the stand point does not reach the piece, or another piece is in the aim".into(),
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
