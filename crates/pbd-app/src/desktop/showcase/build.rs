//! locale: dev
//! The `Build(goal)` act (`bot-pathfinding` design 4.0): asks
//! `bot_build` for the whole plan, waits until it is made and written, then
//! strikes the site's pieces by the player's inputs (walk, look, the pick,
//! F) until every planned piece stands. A stall the plan did not predict
//! ends the act as a failure carrying its diagnosis: never a silent retry.

use super::{Bot, Intent, Sight, Status, site};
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
    match site(bot, f32::MAX, s, out) {
        // The site act stops when the game ticks no piece near; the plan
        // decides when the job is done.
        Status::Done => Status::Running,
        other => other,
    }
}
