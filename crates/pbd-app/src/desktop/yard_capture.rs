//! Capture instruments for stills of a shipyard (`vehicle-yards` design
//! 17): `--menu pump` opens the pump house panel of the shipyard nearest
//! the eye, and `--menu crane` turns crane mode on there, once the world
//! has loaded. No rule reads them; a player never sees them.

use super::Launch;
use super::crane::Crane;
use super::dock::DockPanel;
use super::menu::Screen;
use bevy::prelude::*;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::dock::{Yard, dock_of};
use pbd_app::planet::PlanetRenderFrame;
use pbd_app::saves::WorldSave;
use pbd_core::building::gantry::{Place, Travel};
use pbd_core::building::shipyard::Part;

/// Frames the world is given to settle before the instrument acts.
const SETTLE_FRAMES: u32 = 90;

#[allow(clippy::too_many_arguments)]
pub fn open(
    launch: Option<Res<Launch>>,
    mut done: Local<bool>,
    mut frames: Local<u32>,
    mut screen: ResMut<Screen>,
    (sites, data, builds): (Res<Sites>, Res<PlannerData>, Res<pbd_app::builds::Builds>),
    save: Option<Res<WorldSave>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut panel: ResMut<DockPanel>,
    mut crane: ResMut<Crane>,
) {
    let Some(which) = launch.as_ref().and_then(|l| l.menu.clone()) else {
        return;
    };
    if *done || !matches!(which.as_str(), "pump" | "crane") {
        return;
    }
    let Some(save) = save else {
        return;
    };
    *frames += 1;
    if *frames < SETTLE_FRAMES {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let nearest = sites
        .by_id
        .keys()
        .filter_map(|&id| {
            let yard = Yard::of(&sites, &data.presets, id)?;
            let piece = yard.built(&builds.pieces, Part::PumpHouse)?;
            let at = super::build_mode::reference(&piece)?;
            Some((at.distance(eye), id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    // A launch's first world may be a placeholder before the named one
    // loads: wait for a yard, and settle once it is there.
    let Some((_, site)) = nearest else {
        *frames = 0;
        return;
    };
    if *frames < 2 * SETTLE_FRAMES {
        return;
    }
    *done = true;
    let Some(yard) = Yard::of(&sites, &data.presets, site) else {
        return;
    };
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    let body = dock_of(&save, site);
    let place = body.gantry_cm.map_or(Place::parked(travel), |cm| {
        Place::from_cm(cm, body.gantry_hook_cm, travel)
    });
    if which == "crane" {
        crane.asked = Some((site, place));
    } else {
        *panel = DockPanel {
            site: Some(site),
            place: Some(place),
            ..DockPanel::default()
        };
        *screen = Screen::Dock;
    }
    info!("CAPTURE --menu {which} on site {site}");
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        open.before(super::crane::drive)
            .run_if(resource_exists::<PlannerData>)
            .run_if(resource_exists::<Sites>)
            .run_if(resource_exists::<pbd_app::builds::Builds>),
    );
}
