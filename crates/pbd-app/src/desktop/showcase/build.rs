//! locale: dev
//! The `Build(goal)` act (`bot-pathfinding` design 4.0): asks
//! `bot_build` for the whole plan, waits until it is made and written, then
//! strikes the site's pieces by the player's inputs (walk, look, the pick,
//! F) until every planned piece stands. A stall the plan did not predict
//! ends the act as a failure carrying its diagnosis: never a silent retry.

use super::{Bot, Intent, Sight, Status, planet_radius, site, tangent, think};
use crate::desktop::bot_build::RUN;

pub(super) fn act(bot: &mut Bot, goal: &str, s: &Sight, out: &mut Intent) -> Status {
    {
        let Ok(mut run) = RUN.lock() else {
            return Status::Fail("bot plan lock".into());
        };
        if run.goal.as_deref() != Some(goal) {
            *run = Default::default();
            run.goal = Some(goal.to_string());
        }
        if let Some(d) = &run.stall {
            let line = d.line();
            run.goal = None;
            return Status::Fail(line);
        }
        if run.done {
            run.goal = None;
            return Status::Done;
        }
        if run.plan.is_none() {
            return Status::Running;
        }
    }
    // A planned scaffold step: walk onto its base, then the Pillar act
    // builds it, block by block under the feet (the plan's climb).
    if let Some((cell, from, blocks, step)) = crate::desktop::bot_build::plan_scaffold() {
        let Some(dir) = pbd_core::cell_key::key_direction(cell) else {
            return Status::Fail(format!("scaffold step {step}: no cell {cell}"));
        };
        let base = dir
            * (planet_radius() + pbd_core::column::layer_altitude(usize::from(from)) + 0.5);
        let off = tangent(base - s.feet, s.up).length();
        let up = (base - s.feet).dot(s.up);
        static STARTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if off < 0.7 && up.abs() < 0.8 {
            if STARTED.swap(step, std::sync::atomic::Ordering::Relaxed) != step {
                think::note(format!("step {step}: scaffold {blocks} blocks at {cell}/{from}"));
                bot.injected.push_front(super::file::Act::Pillar(blocks));
                bot.injected_started = false;
            }
        } else {
            let _ = bot.walk_to(s, out, base, 0.4);
        }
        return Status::Running;
    }
    match site(bot, f32::MAX, s, out) {
        // The site act stops when the game ticks no piece near; the plan
        // decides when the job is done.
        Status::Done => Status::Running,
        other => other,
    }
}
