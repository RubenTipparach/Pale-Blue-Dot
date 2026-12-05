//! `--lay-rail <cells> [metres]` (`land-transport` design 35, a capture
//! instrument): a straight track laid ahead of the camera and a tank
//! engine, a freight car and a passenger car set on it coupled, so a still
//! shows the railway. It gives the pack the goods and then calls the
//! player's own `lay` and `set_down`, so what stands in the frame is what
//! laying it by hand leaves. It runs only where the launch asks for it.

use super::{Rails, ground_at, lay, set_down, settings};
use crate::hotbar::Hotbar;
use crate::planet::{PlanetContact, PlanetRenderFrame};
use bevy::prelude::*;
use pbd_core::DVec3;
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::rail::train::CarKind;
use pbd_core::roads;

/// The row a capture launch asks for; `done` once it is laid.
#[derive(Resource, Clone, Copy, Debug)]
pub struct CaptureRow {
    pub cells: usize,
    pub metres: f64,
    pub done: bool,
}

/// The cells of a straight row: from the cell under `from`, each next the
/// neighbour that best carries on the way `along` points.
fn straight(from: DVec3, along: DVec3, cells: usize) -> Vec<u32> {
    let Some(first) = roads::nearest_key(from.normalize_or(DVec3::Y).as_vec3()) else {
        return Vec::new();
    };
    let mut row = vec![first];
    let mut way = along;
    while row.len() < cells {
        let here = row[row.len() - 1];
        let Some(centre) = roads::centre(here) else {
            break;
        };
        let centre = centre.as_dvec3();
        let next = roads::neighbours(here)
            .into_iter()
            .filter(|n| !row.contains(n))
            .filter_map(|n| {
                let step = (roads::centre(n)?.as_dvec3() - centre).normalize_or_zero();
                Some((n, step, step.dot(way)))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let Some((n, step, _)) = next else {
            break;
        };
        row.push(n);
        way = step;
    }
    row
}

/// Lay the row once the ground is under the camera.
pub fn lay_row(world: &mut World) {
    let Some(ask) = world.get_resource::<CaptureRow>().copied() else {
        return;
    };
    if ask.done || world.resource::<Rails>().loaded.is_none() {
        return;
    }
    let Some(centre) = world.get_resource::<PlanetRenderFrame>().map(|f| f.center) else {
        return;
    };
    let Some((eye, look)) = world
        .query::<(&GlobalTransform, &Camera)>()
        .iter(world)
        .find(|(_, camera)| camera.is_active)
        .map(|(t, _)| {
            (
                t.translation().as_dvec3() - centre,
                t.forward().as_vec3().as_dvec3(),
            )
        })
    else {
        return;
    };
    let up = eye.normalize_or(DVec3::Y);
    let flat = (look - up * look.dot(up)).normalize_or_zero();
    if flat == DVec3::ZERO {
        return;
    }
    let start = eye + flat * ask.metres;
    // Before the fine set is under the camera, the next frame tries again.
    let ready = world.get_resource::<PlanetContact>().is_none_or(|c| {
        c.finest_cell(start.normalize_or(DVec3::Y).as_vec3())
            .is_some()
    });
    if !ready {
        return;
    }
    world.resource_mut::<CaptureRow>().done = true;
    place(world, eye, flat, ask.cells, ask.metres);
}

/// The row itself: `cells` of track from `metres` ahead of `eye` the way
/// `flat` points, and the three cars on it. The track's id, where one was
/// laid.
pub(super) fn place(
    world: &mut World,
    eye: DVec3,
    flat: DVec3,
    cells: usize,
    metres: f64,
) -> Option<u64> {
    let start = eye + flat * metres;
    let near = eye.length();
    let mut track = None;
    let mut laid = 0;
    for cell in straight(start, flat, cells) {
        let Some(dir) = roads::centre(cell) else {
            continue;
        };
        let dir = dir.as_dvec3();
        let on = dir * ground_at(world, dir * near);
        world
            .resource_mut::<Hotbar>()
            .0
            .give(Item::Good(Good::RAIL_TRACK), 1);
        match lay(world, on) {
            Ok((id, _)) => {
                track = Some(id);
                laid += 1;
            }
            Err(why) => {
                info!("scripted rail: cell {cell} not laid: {why}");
                break;
            }
        }
    }
    let Some(track) = track else {
        info!("scripted rail: no track laid");
        return None;
    };
    info!("scripted rail: track {track} laid, {laid} cells");
    let s = settings();
    let line = world.resource::<Rails>().tracks[&track].line.clone();
    let gap = f64::from(s.coupling_m);
    let mut at = line.length() - f64::from(s.buffer_m) - 1.0;
    for kind in [CarKind::TankEngine, CarKind::Wagon, CarKind::Coach] {
        let half = f64::from(kind.spec(s).length_m) * 0.5;
        at -= half;
        let (on, tangent) = line.at(at.max(0.0));
        if let Some(good) = Good::by_code(kind.code()) {
            world.resource_mut::<Hotbar>().0.give(Item::Good(good), 1);
        }
        match set_down(world, kind, on, tangent) {
            Ok(car) => info!("scripted rail: {} set down, car {car}", kind.code()),
            Err(why) => info!("scripted rail: {} not set down: {why}", kind.code()),
        }
        at -= half + gap;
    }
    let rails = world.resource::<Rails>();
    for r in rails.trains.values().filter(|r| r.train.track == track) {
        let cars: Vec<&str> = r.train.cars.iter().map(|c| c.kind.code()).collect();
        info!("scripted rail: train {} of {}", r.train.id, cars.join(", "));
    }
    Some(track)
}
