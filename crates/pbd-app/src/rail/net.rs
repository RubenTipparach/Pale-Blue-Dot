//! The railway between a host and the players joined to it
//! (`land-transport` design 32 to 34).
//!
//! The host is the authority: it steps every train and writes every
//! record. A few times a second it has the server publish the track and
//! train records that changed, and while a train moves it sends where it
//! is. A joined game writes nothing: it reads the records it was sent,
//! and between the host's lines it carries each train on along its rail
//! at the speed it was told.

use super::{Laid, Rails, Running, joined_game, sea_m};
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::rail::track;
use pbd_core::rail::train;
use std::collections::BTreeMap;

/// Seconds between the host's looks for changed rail records.
const RECORDS_S: f32 = 0.25;
/// Seconds between a moving train's lines.
const TRAIN_S: f32 = 0.1;

/// The host's clocks, and which trains were moving at the last line.
#[derive(Resource, Default)]
pub struct RailNet {
    records_in_s: f32,
    trains_in_s: f32,
    moving: BTreeMap<u64, bool>,
}

/// On the host: publish the changed records, and each moving train's
/// place, with one more line as it stops.
pub fn publish(world: &mut World) {
    if joined_game(world) || world.resource::<Rails>().loaded.is_none() {
        return;
    }
    let dt = world.get_resource::<Time>().map_or(0.0, |t| t.delta_secs());
    let (records, trains) = {
        let mut net = world.resource_mut::<RailNet>();
        net.records_in_s -= dt;
        net.trains_in_s -= dt;
        let due = (net.records_in_s <= 0.0, net.trains_in_s <= 0.0);
        if due.0 {
            net.records_in_s = RECORDS_S;
        }
        if due.1 {
            net.trains_in_s = TRAIN_S;
        }
        due
    };
    if !records && !trains {
        return;
    }
    let lines: Vec<(u64, u64, f64, f32)> = if trains {
        let now: Vec<(u64, u64, f64, f64)> = world
            .resource::<Rails>()
            .trains
            .values()
            .map(|r| {
                (
                    r.train.id,
                    r.train.track,
                    r.train.u,
                    r.train.speed * r.train.facing,
                )
            })
            .collect();
        let mut net = world.resource_mut::<RailNet>();
        net.moving.retain(|id, _| now.iter().any(|t| t.0 == *id));
        now.into_iter()
            .filter_map(|(id, track, u, v)| {
                let moves = v.abs() > 1e-3;
                let moved = net.moving.insert(id, moves).unwrap_or(false);
                (moves || moved).then_some((id, track, u, v as f32))
            })
            .collect()
    } else {
        Vec::new()
    };
    let Some(mut save) = world.get_resource_mut::<WorldSave>() else {
        return;
    };
    if records {
        save.serve_rail();
    }
    for (id, track, u, v) in lines {
        save.serve_train(id, track, u, v);
    }
}

/// On a joined game: take the host's news, then carry each train on along
/// its rail at the speed it was last told.
pub fn follow(world: &mut World, dt: f64) {
    let Some((changed, lines)) = world
        .get_resource_mut::<WorldSave>()
        .map(|mut save| save.rail_news())
    else {
        return;
    };
    if changed {
        refresh(world);
    }
    let mut rails = world.resource_mut::<Rails>();
    let rails = &mut *rails;
    for (id, on, u, v) in lines {
        let Some(r) = rails.trains.get_mut(&id) else {
            continue;
        };
        // The line is of the track the host has it on; until this game
        // has that track's record the train stays where it was drawn.
        if r.train.track != on && !rails.tracks.contains_key(&on) {
            continue;
        }
        r.train.track = on;
        r.train.u = u;
        r.train.speed = f64::from(v) * r.train.facing;
    }
    for r in rails.trains.values_mut() {
        let Some(laid) = rails.tracks.get(&r.train.track) else {
            continue;
        };
        let ds = r.train.speed * dt * r.train.facing;
        if ds == 0.0 {
            continue;
        }
        // `on` keeps it on the rail: an open track's end holds it until
        // the host says more.
        let next = laid.line.on(laid.line.s_of(r.train.u) + ds);
        r.train.u = laid.line.u_of(next);
        r.train.run_m += ds * r.train.facing;
    }
}

/// The tracks and trains read again from the records, keeping what is
/// drawn and who is aboard.
fn refresh(world: &mut World) {
    let sea = sea_m(world);
    let Some((tracks, trains)) = world.get_resource::<WorldSave>().map(|save| {
        let records = &save.records;
        (track::tracks(records), train::trains(records))
    }) else {
        return;
    };
    let mut gone = Vec::new();
    {
        let mut rails = world.resource_mut::<Rails>();
        let rails = &mut *rails;
        let mut next = BTreeMap::new();
        for t in tracks {
            let laid = match rails.tracks.remove(&t.id) {
                Some(was) if was.track == t => was,
                was => {
                    let mut laid = Laid::new(t.clone(), sea);
                    laid.entity = was.and_then(|w| w.entity);
                    laid
                }
            };
            next.insert(t.id, laid);
        }
        gone.extend(rails.tracks.values().filter_map(|l| l.entity));
        rails.tracks = next;
        let mut running = BTreeMap::new();
        for t in trains {
            let r = match rails.trains.remove(&t.id) {
                // The cars and the fire are the record's; where it runs is
                // the host's last line.
                Some(mut was) if was.train.track == t.track => {
                    let (u, speed, run_m) = (was.train.u, was.train.speed, was.train.run_m);
                    was.train = t;
                    (was.train.u, was.train.speed, was.train.run_m) = (u, speed, run_m);
                    was
                }
                _ => Running::new(t),
            };
            running.insert(r.train.id, r);
        }
        rails.trains = running;
        // Who is aboard a car that is gone steps down where they stand.
        if let Some(riding) = rails.riding
            && !rails
                .trains
                .values()
                .any(|r| r.train.cars.iter().any(|c| c.id == riding.car))
        {
            rails.riding = None;
        }
    }
    for e in gone {
        if let Ok(e) = world.get_entity_mut(e) {
            e.despawn();
        }
    }
}
