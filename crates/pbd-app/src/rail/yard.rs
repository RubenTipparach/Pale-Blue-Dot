//! Rail yards in the game (`land-transport` design 38): where each
//! rail-yard site's door is, whether it is finished, the spur it lays out
//! of its door once it is, and Build, which pays a car's goods from the
//! pack and sets the car on that spur in one stored line.
//!
//! The rules are the core's (`pbd_core::rail::yard`); the host lays and
//! builds, a joined game is told "Only the host can do that".

use super::{Laid, Rails, cell_top, host_only, plant_on, say, settings, track_at};
use crate::builds::Builds;
use crate::construction::Sites;
use crate::hotbar::Hotbar;
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::locale::{Localized, tr_with};
use pbd_core::rail::track::{self, TRACK_KIND, TRACK_SCHEMA};
use pbd_core::rail::yard;
use pbd_core::records::Author;

/// One rail yard as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RailYard {
    pub site: u64,
    /// The cell inside its door, and the one across the door's wall.
    pub inside: u32,
    pub outside: u32,
    /// Its ground storey's layer.
    pub floor: u16,
    /// Every piece of it is built.
    pub working: bool,
}

impl RailYard {
    /// Its panel's station place (`station::RAIL_YARD_LAYER`).
    pub fn station(&self) -> (u32, u16) {
        (self.inside, pbd_core::station::RAIL_YARD_LAYER)
    }

    /// The cells its spur takes, out from the door.
    pub fn spur(&self) -> Vec<u32> {
        yard::spur_cells(self.inside, self.outside, settings().spur_cells)
    }
}

/// A car to build, asked for by the yard's panel: the yard's site and the
/// recipe's code. Taken by [`build_ordered`].
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct YardOrder(pub Option<(u64, String)>);

/// Every rail yard of the world's sites, by site id.
pub fn rail_yards(sites: &Sites, builds: &Builds) -> Vec<RailYard> {
    sites
        .by_id
        .iter()
        .filter(|(_, s)| !s.body.cleared && yard::is_rail_yard(&s.body))
        .filter_map(|(&site, s)| {
            let (inside, outside) = yard::door(&s.charted)?;
            Some(RailYard {
                site,
                inside,
                outside,
                floor: s.body.chart.base,
                working: yard::finished(&s.charted, s.body.marked.len(), &builds.pieces),
            })
        })
        .collect()
}

fn yards_of(world: &World) -> Vec<RailYard> {
    match (
        world.get_resource::<Sites>(),
        world.get_resource::<Builds>(),
    ) {
        (Some(sites), Some(builds)) => rail_yards(sites, builds),
        _ => Vec::new(),
    }
}

/// The cells of every finished yard's spur: never taken up.
pub fn spur_cells_of(world: &World) -> Vec<u32> {
    yards_of(world)
        .iter()
        .filter(|y| y.working)
        .flat_map(RailYard::spur)
        .collect()
}

/// The radius a yard's ground is looked for near, m.
fn near_m(floor: u16) -> f64 {
    f64::from(crate::planet::planet_radius())
        + f64::from(pbd_core::column::layer_altitude(usize::from(floor)))
}

/// Lay the spur of yard `y` if it is finished and no track holds its door
/// cell: each cell by the track's own rules, stopping at the first refused,
/// a wet one, a plant or a cell with track. The record is the player's, on
/// the durable path; no good is taken. The track's id, if one was laid.
pub fn lay_spur(world: &mut World, y: &RailYard) -> Option<u64> {
    if !y.working || host_only(world).is_err() {
        return None;
    }
    if track_at(world.resource::<Rails>(), y.outside).is_some() {
        return None;
    }
    let s = settings();
    let near = near_m(y.floor);
    let cells = y.spur();
    let tops: Vec<Option<f32>> = cells.iter().map(|&c| cell_top(world, c, near)).collect();
    let free: Vec<bool> = cells
        .iter()
        .zip(&tops)
        .map(|(&c, top)| {
            top.is_some_and(|t| t > 0.05)
                && !plant_on(world, c)
                && track_at(world.resource::<Rails>(), c).is_none()
        })
        .collect();
    let id = world
        .get_resource::<WorldSave>()
        .map_or(1, |save| track::next_track_id(&save.records))
        .max(
            world
                .resource::<Rails>()
                .tracks
                .keys()
                .next_back()
                .map_or(1, |k| k + 1),
        );
    let at = |c: u32| cells.iter().position(|&x| x == c);
    let spur = yard::lay_spur(s, id, &cells, &|c| at(c).and_then(|k| tops[k]), &|c| {
        at(c).is_some_and(|k| free[k])
    })?;
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| {
            save.note_record_kinds(&[(TRACK_KIND, TRACK_SCHEMA)]);
            save.store(&Author::Player(0), vec![spur.record()])
                .is_some()
        });
    if !stored {
        return None;
    }
    info!(
        "rail: yard {} laid its track {id} of {} cells",
        y.site,
        spur.len()
    );
    let sea = super::sea_m(world);
    world
        .resource_mut::<Rails>()
        .tracks
        .insert(id, Laid::new(spur, sea));
    Some(id)
}

/// Every finished yard lays its spur once (design 38), when the sites or
/// the pieces change.
pub fn lay_spurs(world: &mut World, mut seen: Local<Option<(u64, u64, Option<u64>)>>) {
    let stamp = (
        world.get_resource::<Sites>().map_or(0, |s| s.revision),
        world.get_resource::<Builds>().map_or(0, |b| b.revision),
        world.resource::<Rails>().loaded,
    );
    if world.resource::<Rails>().loaded.is_none() || *seen == Some(stamp) {
        return;
    }
    *seen = Some(stamp);
    for y in yards_of(world) {
        lay_spur(world, &y);
    }
}

/// Build the car of recipe `code` at yard `site` (design 38): the core's
/// rule on the yard, the lock and the pack, then the car set on the track
/// that runs from the yard's door, at its door end and facing out, with
/// the pack paid, in one stored line. The car's id.
pub fn build_car(world: &mut World, site: u64, code: &str) -> Result<u64, Localized> {
    host_only(world)?;
    let Some(y) = yards_of(world).into_iter().find(|y| y.site == site) else {
        return Err(yard::Refused::Unfinished.text());
    };
    let Some(recipe) = world
        .get_resource::<crate::config::Recipes>()
        .and_then(|r| r.0.get(code).cloned())
    else {
        return Err(yard::Refused::NotACar.text());
    };
    let kind = yard::car_of(&recipe).ok_or_else(|| yard::Refused::NotACar.text())?;
    let locked = world
        .get_resource::<crate::missions::RecipeLocks>()
        .and_then(|l| l.locked(code).map(str::to_string));
    let track_id = track_at(world.resource::<Rails>(), y.outside);
    let carried = world.resource::<Hotbar>().0.clone();
    let after = yard::build(
        &recipe,
        y.working,
        track_id.is_some(),
        locked.as_deref(),
        &carried,
    )
    .map_err(|why| why.text())?;
    let track_id = track_id.expect("checked by the rule");
    let (at_s, facing) = {
        let laid = &world.resource::<Rails>().tracks[&track_id];
        let cells = &laid.track.cells;
        if cells.first() == Some(&y.outside) && !laid.track.closed {
            (0.0, 1.0)
        } else if cells.last() == Some(&y.outside) && !laid.track.closed {
            (laid.line.length(), -1.0)
        } else {
            let door = pbd_core::roads::centre(y.outside)
                .map(|c| c.as_dvec3() * near_m(y.floor))
                .unwrap_or_default();
            (laid.line.nearest(door).0, 1.0)
        }
    };
    let car = super::set_on_track(world, kind, track_id, at_s, facing, after)?;
    info!("rail: yard {site} built a {code} as car {car}");
    Ok(car)
}

/// The panel's Build, taken: built, or said why not.
pub fn build_ordered(world: &mut World) {
    let Some((site, code)) = world
        .get_resource_mut::<YardOrder>()
        .and_then(|mut o| o.0.take())
    else {
        return;
    };
    match build_car(world, site, &code) {
        Ok(_) => {
            let name = pbd_core::rail::train::CarKind::of_code(&code)
                .map(|k| k.name())
                .unwrap_or_default();
            say(world, &tr_with("rail.yard.built", &[("car", &name)]));
        }
        Err(why) => say(world, &why),
    }
}

#[cfg(test)]
mod tests;
