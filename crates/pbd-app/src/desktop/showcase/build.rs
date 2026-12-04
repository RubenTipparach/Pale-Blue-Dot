//! locale: dev
//! The `Build(goal)` act (`bot-pathfinding` design 4.0): asks
//! `bot_build` for the whole plan, waits until it is made and written, then
//! strikes the site's pieces by the player's inputs (walk, look, the pick,
//! F) until every planned piece stands. A stall the plan did not predict
//! ends the act as a failure carrying its diagnosis: never a silent retry.

use super::{Bot, Intent, Sight, Status, planet_radius, tangent, think};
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
            // Where the plan starts: the bot's feet (bot-pathfinding 9.9).
            crate::desktop::bot_build::set_feet(feet_block(s));
            return Status::Running;
        }
    }
    // A planned scaffold step: walk onto its base, then the Pillar act
    // builds it, block by block under the feet (the plan's climb).
    if let Some((cell, from, blocks, step)) = crate::desktop::bot_build::plan_scaffold() {
        let Some(dir) = pbd_core::cell_key::key_direction(cell) else {
            return Status::Fail(format!("scaffold step {step}: no cell {cell}"));
        };
        let base =
            dir * (planet_radius() + pbd_core::column::layer_altitude(usize::from(from)) + 0.5);
        let off = tangent(base - s.feet, s.up).length();
        let up = (base - s.feet).dot(s.up);
        static STARTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if off < 0.7 && up.abs() < 0.8 {
            if STARTED.swap(step, std::sync::atomic::Ordering::Relaxed) != step {
                think::note(format!(
                    "step {step}: scaffold {blocks} blocks at {cell}/{from}"
                ));
                bot.injected.push_front(super::file::Act::Pillar(blocks));
                bot.injected_started = false;
            }
        } else if let Some(st) = follow(bot, s, out, (cell, from)) {
            return st;
        }
        return Status::Running;
    }
    // A planned breath (bot-pathfinding 9.7): straight up to the air,
    // breathe until the breath is full, then on to the next stand.
    if let Some((cell, layer, step)) = crate::desktop::bot_build::plan_surface() {
        static OUT_SINCE: std::sync::Mutex<Option<(usize, f32)>> = std::sync::Mutex::new(None);
        let mut since = OUT_SINCE.lock().unwrap_or_else(|e| e.into_inner());
        static BREATHED: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);
        let mut breathed = BREATHED.lock().unwrap_or_else(|e| e.into_inner());
        if *breathed == Some(step) {
            // Sinking back to the stand: no keys, to the cell's middle.
            if feet_block(s).is_some_and(|b| b.0 == cell && b.1 <= layer) {
                *breathed = None;
                crate::desktop::bot_build::surfaced(step);
            } else if let Some(dir) = pbd_core::cell_key::key_direction(cell) {
                let off = tangent(
                    dir * planet_radius() - s.feet.normalize() * planet_radius(),
                    s.up,
                );
                if off.length() > 0.4 {
                    bot.steer(s, out, off, 0.0);
                    out.held.insert(bevy::prelude::KeyCode::KeyW);
                }
            }
            return Status::Running;
        }
        if super::eye_wet(s) && since.is_none() {
            out.held.insert(bevy::prelude::KeyCode::Space);
            return Status::Running;
        }
        let t0 = match *since {
            Some((n, t)) if n == step => t,
            _ => {
                think::note(format!("step {step}: breathing"));
                *since = Some((step, s.now));
                s.now
            }
        };
        // Held at the top so the body stays out while the breath refills.
        out.held.insert(bevy::prelude::KeyCode::Space);
        if s.now - t0 > pbd_app::survival::rules().breath.refill_s + 1.0 {
            // Breathed: back down to the stand it came up from, its own
            // waypoint, before the step is done: the next step's path
            // starts there (bot-pathfinding 9.10).
            *since = None;
            *breathed = Some(step);
            out.held.remove(&bevy::prelude::KeyCode::Space);
        }
        return Status::Running;
    }
    // The dry run's stand for the step: walked to by the planned route,
    // block by block, before the strike.
    let stand = crate::desktop::bot_build::plan_stand_block();
    if let Some(stand) = stand
        && let Some(st) = follow(bot, s, out, stand)
    {
        return st;
    }
    // At the stand, the plan's own strike (bot-pathfinding 9.6): look at
    // the planned piece's reference point, check that F names that piece,
    // and strike it. The older site act is not used in a planned build.
    let Some(stand) = stand else {
        return Status::Running;
    };
    let Some((at, dug)) = crate::desktop::bot_build::plan_next() else {
        return Status::Running;
    };
    // Held at the stand while striking (bot-pathfinding 9.10): a stand in
    // water is kept by Space only while the feet are under its line; the
    // walker has no buoyancy and sank away from a stand at the surface.
    let feet_alt = s.feet.length() - planet_radius() - pbd_app::walking::HALF_HEIGHT;
    if super::feet_wet(s) && feet_alt < pbd_core::column::layer_altitude(usize::from(stand.1)) + 0.1
    {
        out.held.insert(bevy::prelude::KeyCode::Space);
    }
    let lined_up = bot.aim_at(s, out, at);
    // The reach detector's clock starts once the aim is on the planned
    // piece's point: F read while the look is still turning names whatever
    // it passes over (bot-pathfinding 9.9).
    crate::desktop::bot_build::at_stand(lined_up);
    if dug {
        // A dig piece is dug by holding F with the tool its block takes,
        // as a player does: the shovel for earth, the pickaxe for stone,
        // rock and ore (owner, 2026-12-04: "rock = pickaxe, sand/soil =
        // shovel", "F should just use those tools if equipped").
        let want = s
            .aim
            .and_then(|t| {
                crate::desktop::digging::material_of(s.fine, s.save, (t.dig.cell, t.dig.layer))
            })
            .map_or(
                pbd_core::inventory::Tool::Shovel,
                pbd_core::inventory::Tool::for_material,
            );
        if s.tools.held() != Some(want) {
            if !bot
                .injected
                .iter()
                .any(|a| matches!(a, super::file::Act::Hand(_)))
            {
                let name = match want {
                    pbd_core::inventory::Tool::Pickaxe => "pickaxe",
                    _ => "shovel",
                };
                bot.injected.push_front(super::file::Act::Hand(name.into()));
                bot.injected_started = false;
            }
            return Status::Running;
        }
        if lined_up {
            out.held.insert(bevy::prelude::KeyCode::KeyF);
        }
        return Status::Running;
    }
    // F must name the planned piece; the watch's reach detector stalls with
    // both pieces when it names another (`bot_build`, design 4.0b).
    if lined_up && crate::desktop::bot_build::aimed_is_planned() {
        out.held.insert(bevy::prelude::KeyCode::KeyF);
    }
    Status::Running
}

/// Whether the feet are within the walk's tolerance of the planned
/// segment from `a` to `b`: 2.5 m (a cell) off the line between their
/// middles (in water the current drifts a swimmer while it turns), and
/// within 2 layers of either (bot-pathfinding 9.10).
fn near_segment(
    s: &Sight,
    a: pbd_core::bot_plan::dry::Block,
    b: pbd_core::bot_plan::dry::Block,
) -> bool {
    let (Some(da), Some(db)) = (
        pbd_core::cell_key::key_direction(a.0),
        pbd_core::cell_key::key_direction(b.0),
    ) else {
        return false;
    };
    let r = planet_radius();
    let (pa, pb) = (da * r, db * r);
    let p = s.feet.normalize() * r;
    let ab = pb - pa;
    let t = ((p - pa).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    let off = (p - (pa + ab * t)).length();
    let layer = feet_layer(s.feet.length() - r).map_or(i32::MAX, i32::from);
    let within = |l: u16| (layer - i32::from(l)).abs() <= 2;
    off <= 2.5 && (within(a.1) || within(b.1))
}

/// The bot's feet as a block: its cell and layer.
fn feet_block(s: &Sight) -> Option<pbd_core::bot_plan::dry::Block> {
    let cell = s.contact.finest_key(s.up)?;
    let layer = feet_layer(s.feet.length() - planet_radius())?;
    Some((cell, layer))
}

/// The layer the feet are in, from the altitude of the body's CENTRE, which
/// is what `Sight::feet` holds (the walker's `Position` is the capsule's
/// middle): the feet are [`pbd_app::walking::HALF_HEIGHT`] under it. Read
/// from the centre, every block came out one layer high, and a swimmer on
/// the basin floor waited to sink into the layer it was already in
/// (bot-pathfinding 9.3). The 0.2 m takes a foot resting a skin over a
/// layer's line, or a step's rounding, into that layer.
fn feet_layer(centre_altitude: f32) -> Option<u16> {
    let feet = centre_altitude - pbd_app::walking::HALF_HEIGHT;
    u16::try_from(pbd_core::column::layer_at(feet + 0.2)?).ok()
}

#[cfg(test)]
mod tests {
    use super::feet_layer;
    use pbd_app::walking::HALF_HEIGHT;
    use pbd_core::column::layer_altitude;

    /// A body standing on the line under layer 138 (its centre a body's
    /// half and a skin over it) is in layer 138, not 139.
    #[test]
    fn the_feet_layer_is_read_at_the_feet_not_the_centre() {
        for layer in [10usize, 138, 145] {
            let centre = layer_altitude(layer) + HALF_HEIGHT + 0.015;
            assert_eq!(feet_layer(centre), Some(layer as u16));
        }
    }
}

/// Walk the planned route toward `stand`: `None` once there, else the act's
/// status this frame. No route on the world as it is ends the act with its
/// diagnosis.
/// Walk the plan's own path for the step in hand (bot-pathfinding 9.10):
/// the dry run routed it block by block, and the walk follows it exactly,
/// with no search of its own. `None` once at the stand. Off the path, or no
/// progress toward the next waypoint, is a stall naming the waypoint and the
/// walker's own reason: never a new route.
fn follow(
    bot: &mut Bot,
    s: &Sight,
    out: &mut Intent,
    stand: pbd_core::bot_plan::dry::Block,
) -> Option<Status> {
    use pbd_core::bot_plan::dry::{Along, along};
    use std::sync::Mutex;
    let Some(here) = feet_block(s) else {
        bevy::log::warn!("BOT_ROUTE no feet block (cell or layer unknown)");
        return Some(Status::Running);
    };
    let Some((step, path)) = crate::desktop::bot_build::step_path() else {
        if here == stand {
            return None;
        }
        return Some(Status::Fail(format!(
            "BOT_STUCK step=route detector=no-path expected=\"the plan's path to {}/{}\" observed=\"the dry run kept none for the step\" cause=\"the plan has no route for this step\"",
            stand.0, stand.1
        )));
    };
    // Where on the path the walk is, for this step.
    static AT: Mutex<Option<(usize, usize)>> = Mutex::new(None);
    let mut at_lock = AT.lock().ok()?;
    let idx = match *at_lock {
        Some((n, i)) if n == step => i,
        _ => 1.min(path.len().saturating_sub(1)),
    };
    let wet = super::feet_wet(s);
    let walker_why = |from: pbd_core::bot_plan::dry::Block, to: pbd_core::bot_plan::dry::Block| {
        s.walk.as_ref().map_or_else(
            || "no walker query".to_string(),
            |w| match w.passes(from, to) {
                Ok(()) => "passes".to_string(),
                Err(e) => e,
            },
        )
    };
    let (next, sinking) = match along(&path, idx, here, wet) {
        Along::There => {
            *at_lock = None;
            return None;
        }
        Along::Next(k) => {
            *at_lock = Some((step, k));
            (path[k], false)
        }
        Along::Sink(k) => {
            *at_lock = Some((step, k + 1));
            (path[k], true)
        }
        // In water under a waypoint in its own cell (a drop into the water
        // carries the body down past the surface): rise back to it, Space
        // held, as a planned breath's sink comes back down.
        Along::Off(k)
            if wet
                && (k.saturating_sub(1)..=k.min(path.len() - 1))
                    .any(|j| path[j].0 == here.0 && path[j].1 > here.1) =>
        {
            out.held.insert(bevy::prelude::KeyCode::Space);
            *at_lock = Some((step, k));
            return Some(Status::Running);
        }
        // Off by the cells, but within the tolerance of the planned segment
        // (2.5 m to either side, 2 layers): a drop off a ledge or a corner
        // crossed lands a body in the cell beside the line for a moment.
        Along::Off(k) if k > 0 && k < path.len() && near_segment(s, path[k - 1], path[k]) => {
            *at_lock = Some((step, k));
            (path[k], false)
        }
        Along::Off(k) => {
            let w = path[k.min(path.len() - 1)];
            *at_lock = None;
            return Some(Status::Fail(format!(
                "BOT_STUCK step=route detector=off-path expected=\"on the plan's path of step {step}, waypoint {k} at {}/{}\" observed=\"feet at {}/{}\" cause=\"the walk left the planned path\" walker=\"{}\"",
                w.0,
                w.1,
                here.0,
                here.1,
                walker_why(here, w)
            )));
        }
    };
    drop(at_lock);
    if (bot.act_s % 2.0) < s.dt * 1.5 {
        bevy::log::info!(
            "BOT_ROUTE step {step} at {}/{} next {}/{} of {} waypoints",
            here.0,
            here.1,
            next.0,
            next.1,
            path.len()
        );
    }
    let dir = pbd_core::cell_key::key_direction(next.0)?;
    let at = dir * (planet_radius() + pbd_core::column::layer_altitude(usize::from(next.1)));
    // Progress is distance closed (CLAUDE.md, "A bot is never stuck"): at
    // least 0.3 m toward the waypoint every 4 s.
    static SINCE: Mutex<Option<(pbd_core::bot_plan::dry::Block, f32, f32)>> = Mutex::new(None);
    let gap = (at - s.feet).length();
    if let Ok(mut since) = SINCE.lock() {
        match *since {
            Some((b, t, best)) if b == next => {
                if gap < best - 0.3 {
                    *since = Some((next, s.now, gap));
                } else if s.now - t > 4.0 {
                    *since = None;
                    return Some(Status::Fail(format!(
                        "BOT_STUCK step=route detector=no-progress expected=\"from {}/{} into waypoint {}/{} of step {step}\" observed=\"under 0.3 m closed in 4 s, {gap:.1} m off\" cause=\"the walk does not make the planned move\" walker=\"{}\"",
                        here.0,
                        here.1,
                        next.0,
                        next.1,
                        walker_why(here, next)
                    )));
                }
            }
            _ => *since = Some((next, s.now, gap)),
        }
    }
    // Back down to the path after a planned breath: sink, no keys.
    if sinking {
        return Some(Status::Running);
    }
    // The walker has no buoyancy: in water, Space held keeps the body at
    // the planned level (the route model's swimmer floats at the top);
    // only a planned descent lets it go (bot-pathfinding 9.10).
    // Only while the feet are under the waypoint's line: held on, the swim
    // thrust lifted the body past it to the surface (step 4 at `yard-cp`).
    let feet_alt = s.feet.length() - planet_radius() - pbd_app::walking::HALF_HEIGHT;
    let line = pbd_core::column::layer_altitude(usize::from(next.1));
    if wet && next.1 >= here.1 && feet_alt < line + 0.1 {
        out.held.insert(bevy::prelude::KeyCode::Space);
    }
    // Down through water is a dive: look down along the way and swim.
    let pitch = if next.1 < here.1 && wet { -1.0 } else { 0.0 };
    // A swim down or up in one cell: to the cell's middle first, then sink
    // (Space let go) or rise (Space held).
    if next.0 == here.0 {
        let off = tangent(at - s.feet, s.up);
        if off.length() > 0.4 {
            bot.steer(s, out, off, 0.0);
            out.held.insert(bevy::prelude::KeyCode::KeyW);
        }
        if next.1 > here.1 && feet_alt < line + 0.1 {
            out.held.insert(bevy::prelude::KeyCode::Space);
        }
        return Some(Status::Running);
    }
    let toward = tangent(at - s.feet, s.up);
    bot.steer(s, out, toward, pitch);
    // Forward only once facing the waypoint (within 20 degrees): walking on
    // while still turning carried the body out of the planned corridor.
    let facing = toward.normalize_or_zero().dot(s.heading) > 20f32.to_radians().cos();
    if !facing {
        return Some(Status::Running);
    }
    out.held.insert(bevy::prelude::KeyCode::KeyW);
    if next.1 > here.1 && (bot.act_s % 0.5) < s.dt * 1.5 {
        out.taps.push(bevy::prelude::KeyCode::Space);
    }
    Some(Status::Running)
}
