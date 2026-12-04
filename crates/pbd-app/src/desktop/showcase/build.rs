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
    if let Some((_, _, step)) = crate::desktop::bot_build::plan_surface() {
        static OUT_SINCE: std::sync::Mutex<Option<(usize, f32)>> = std::sync::Mutex::new(None);
        let mut since = OUT_SINCE.lock().unwrap_or_else(|e| e.into_inner());
        if super::eye_wet(s) {
            *since = None;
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
            *since = None;
            crate::desktop::bot_build::surfaced(step);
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
    let _ = stand;
    let Some((at, dug)) = crate::desktop::bot_build::plan_next() else {
        return Status::Running;
    };
    let lined_up = bot.aim_at(s, out, at);
    // The reach detector's clock starts once the aim is on the planned
    // piece's point: F read while the look is still turning names whatever
    // it passes over (bot-pathfinding 9.9).
    crate::desktop::bot_build::at_stand(lined_up);
    if dug {
        // A dig piece is struck out with the pick, at its own block.
        let want = super::tool_named("pickaxe").flatten();
        if s.tools.held() != want {
            if !bot
                .injected
                .iter()
                .any(|a| matches!(a, super::file::Act::Hand(_)))
            {
                bot.injected
                    .push_front(super::file::Act::Hand("pickaxe".into()));
                bot.injected_started = false;
            }
            return Status::Running;
        }
        if lined_up {
            out.lmb = true;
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
fn follow(
    bot: &mut Bot,
    s: &Sight,
    out: &mut Intent,
    stand: pbd_core::bot_plan::dry::Block,
) -> Option<Status> {
    use std::sync::Mutex;
    type Route = (
        pbd_core::bot_plan::dry::Block,
        Vec<pbd_core::bot_plan::dry::Block>,
    );
    static ROUTE: Mutex<Option<Route>> = Mutex::new(None);
    let Some(here) = feet_block(s) else {
        bevy::log::warn!("BOT_ROUTE no feet block (cell or layer unknown)");
        return Some(Status::Running);
    };
    if here == stand {
        return None;
    }
    let mut route = ROUTE.lock().ok()?;
    // Off the route, or a new stand: plan the walk again on the world now.
    let on = route
        .as_ref()
        .is_some_and(|(to, path)| *to == stand && path.contains(&here));
    if !on {
        // The walker's contact column first, the save where it is not loaded.
        let material = |c: u32, l: u16| {
            s.walk
                .as_ref()
                .and_then(|w| w.block_material(c, l))
                .or_else(|| {
                    crate::desktop::digging::material_of(s.fine, s.save, (c, usize::from(l)))
                })
        };
        let solid = |(c, l): pbd_core::bot_plan::dry::Block| {
            material(c, l).map(|m| {
                s.walk
                    .as_ref()
                    .and_then(|w| w.block_solid(c, l))
                    .unwrap_or(m != pbd_core::terrain::Material::Air && !m.is_water())
                    || s.walk.as_ref().is_some_and(|w| w.piece_solid(c, l))
            })
        };
        let passes = |a: pbd_core::bot_plan::dry::Block, b: pbd_core::bot_plan::dry::Block| {
            s.walk.as_ref().is_none_or(|w| w.passes(a, b).is_ok())
        };
        let water =
            |(c, l): pbd_core::bot_plan::dry::Block| material(c, l).is_some_and(|m| m.is_water());
        let across = |a: u32, b: u32| match (pbd_core::roads::centre(a), pbd_core::roads::centre(b))
        {
            (Some(a), Some(b)) => a.angle_between(b) * planet_radius(),
            _ => f32::MAX,
        };
        let pieces = super::super::bot_build::route_pieces();
        let world = pbd_core::bot_plan::dry::World {
            solid: &solid,
            water: &water,
            neighbours: &pbd_core::roads::neighbours,
            across_m: &across,
            reach_m: 4.0,
            pieces: &pieces,
            breath_s: 0.0,
            strike_s: &|_| 0.0,
            passes: &passes,
        };
        // From the feet's block, or the one over or under it: on a ramp
        // between layers the feet read a layer off the block the route
        // model stands them in.
        let found = [here.1, here.1 + 1, here.1.saturating_sub(1)]
            .into_iter()
            .find_map(|l| pbd_core::bot_plan::dry::walk_path(&world, (here.0, l), stand, &[], 12));
        match found {
            Some(path) => {
                bevy::log::info!(
                    "BOT_ROUTE {}/{} -> {}/{}: {:?}",
                    here.0,
                    here.1,
                    stand.0,
                    stand.1,
                    path
                );
                super::think::note(format!(
                    "route to {}/{}: {} blocks",
                    stand.0,
                    stand.1,
                    path.len()
                ));
                *route = Some((stand, path));
            }
            None => {
                *route = None;
                return Some(Status::Fail(format!(
                    "BOT_STUCK step=route detector=no-route expected=\"a walk from {}/{} to the stand {}/{}\" observed=\"none on the world as it is\" cause=\"the ground changed since the dry run, or the stand is cut off\"",
                    here.0, here.1, stand.0, stand.1
                )));
            }
        }
    }
    let (_, path) = route.as_ref()?;
    let i = path.iter().position(|b| *b == here).unwrap_or(0);
    let next = *path.get(i + 1).unwrap_or(&stand);
    if (bot.act_s % 2.0) < s.dt * 1.5 {
        bevy::log::info!(
            "BOT_ROUTE at {}/{} next {}/{} stand {}/{} centre-alt {:.2}",
            here.0,
            here.1,
            next.0,
            next.1,
            stand.0,
            stand.1,
            s.feet.length() - planet_radius()
        );
    }
    let dir = pbd_core::cell_key::key_direction(next.0)?;
    let at = dir * (planet_radius() + pbd_core::column::layer_altitude(usize::from(next.1)));
    // The route's progress detector (CLAUDE.md, "A bot is never stuck":
    // progress is distance closed): toward the next block, at least 0.3 m
    // closed every 4 s, or the walk the dry run predicted is not what the
    // world does. A block's change alone was too strict for a swim, a fifth
    // of the walk's speed (bot-pathfinding 9.9).
    static SINCE: Mutex<Option<(pbd_core::bot_plan::dry::Block, f32, f32)>> = Mutex::new(None);
    let gap = (at - s.feet).length();
    if let Ok(mut since) = SINCE.lock() {
        match *since {
            Some((b, t, best)) if b == here => {
                if gap < best - 0.3 {
                    *since = Some((here, s.now, gap));
                } else if s.now - t > 4.0 {
                    *since = None;
                    let what = |b: pbd_core::bot_plan::dry::Block| {
                        crate::desktop::digging::material_of(
                            s.fine,
                            s.save,
                            (b.0, usize::from(b.1)),
                        )
                        .map_or("unloaded".to_string(), |m| format!("{m:?}"))
                    };
                    return Some(Status::Fail(format!(
                        "BOT_STUCK step=route detector=no-progress expected=\"from {}/{} into {}/{}\" observed=\"no block changed in 4 s; here {} over {}, next {} over {}\" cause=\"the walk's collision differs from the route model at this edge\" walker=\"{}\"",
                        here.0,
                        here.1,
                        next_of(path, here, stand).0,
                        next_of(path, here, stand).1,
                        what(here),
                        what((here.0, here.1.saturating_sub(1))),
                        what(next_of(path, here, stand)),
                        what((
                            next_of(path, here, stand).0,
                            next_of(path, here, stand).1.saturating_sub(1)
                        )),
                        s.walk.as_ref().map_or_else(
                            || "no walker query".to_string(),
                            |w| match w.passes(here, next_of(path, here, stand)) {
                                Ok(()) => "passes".to_string(),
                                Err(e) => e,
                            }
                        ),
                    )));
                }
            }
            _ => *since = Some((here, s.now, gap)),
        }
    }
    // Down through water is a dive: look down along the way and swim.
    let pitch = if next.1 < here.1 && super::feet_wet(s) {
        -1.0
    } else {
        0.0
    };
    // A swim down or up in one cell (bot-pathfinding 9): no way along the
    // ground, so no W. The walker has no buoyancy, so a swimmer sinks a layer
    // with Space let go, and rises one with it held.
    // To the cell's middle first: the body's footprint rests on the higher
    // step at a cell's edge, and from there it never sinks the last layer
    // (`yard-cp`, at rest a layer over the basin floor).
    if next.0 == here.0 {
        let off = tangent(at - s.feet, s.up);
        if off.length() > 0.4 {
            bot.steer(s, out, off, 0.0);
            out.held.insert(bevy::prelude::KeyCode::KeyW);
        }
        if next.1 > here.1 {
            out.held.insert(bevy::prelude::KeyCode::Space);
        }
        return Some(Status::Running);
    }
    bot.steer(s, out, tangent(at - s.feet, s.up), pitch);
    out.held.insert(bevy::prelude::KeyCode::KeyW);
    if next.1 > here.1 && (bot.act_s % 0.5) < s.dt * 1.5 {
        out.taps.push(bevy::prelude::KeyCode::Space);
    }
    Some(Status::Running)
}

fn next_of(
    path: &[pbd_core::bot_plan::dry::Block],
    here: pbd_core::bot_plan::dry::Block,
    stand: pbd_core::bot_plan::dry::Block,
) -> pbd_core::bot_plan::dry::Block {
    let i = path.iter().position(|b| *b == here).unwrap_or(0);
    *path.get(i + 1).unwrap_or(&stand)
}
