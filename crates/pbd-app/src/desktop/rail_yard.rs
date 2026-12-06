//! A rail yard's panel (`land-transport` design 38): F at a finished rail
//! yard's door opens the bench panel of the `rail-yard` station, the three
//! cars' recipes under its lintel; its BUILD asks `rail::yard` to set the
//! car on the yard's own track. An unfinished yard says so.

use super::farm::{FarmNote, StationAt};
use super::menu::Screen;
use bevy::prelude::*;
use pbd_app::builds::Builds;
use pbd_app::construction::Sites;
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::PlanetRenderFrame;
use pbd_app::rail::yard::{RailYard, rail_yards};
use pbd_app::ui_kit::tr;

/// How near the eye the door is worked from, metres.
const REACH_M: f32 = 5.0;

/// The yard whose panel is opening this frame.
#[derive(Resource, Default)]
pub struct YardPanel {
    pub opening: Option<RailYard>,
}

/// The middle of a yard's doorway, body-local, at the floor.
fn doorway(y: &RailYard) -> Option<Vec3> {
    let (up, a) = pbd_app::dock::cell_foot(y.inside, y.floor)?;
    let (_, b) = pbd_app::dock::cell_foot(y.outside, y.floor)?;
    Some((a + b) * 0.5 + up * 1.0)
}

/// The yard whose door the eye is on, within reach.
pub fn aimed(yards: &[RailYard], eye: Vec3, look: Vec3) -> Option<RailYard> {
    let mut best: Option<(f32, &RailYard)> = None;
    for y in yards {
        let Some(door) = doorway(y) else {
            continue;
        };
        let to = door - eye;
        if to.length() > REACH_M || to.normalize_or_zero().dot(look) < 0.7 {
            continue;
        }
        if best.is_none_or(|(d, _)| to.length() < d) {
            best = Some((to.length(), y));
        }
    }
    best.map(|(_, y)| y.clone())
}

/// F at a rail yard's door: its panel when it is finished, else why not.
#[allow(clippy::too_many_arguments)]
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (sites, builds): (Res<Sites>, Res<Builds>),
    (mut interact, mut panel, mut note): (ResMut<Interact>, ResMut<YardPanel>, ResMut<FarmNote>),
) {
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    if !on_foot {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let Some(y) = aimed(&rail_yards(&sites, &builds), eye, look) else {
        return;
    };
    interact.offer(Offer::new(Act::Work, tr("rail.yard.name")));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Yard) {
        return;
    }
    if !y.working {
        note.say(time.elapsed_secs(), tr("rail.yard.unfinished"));
        return;
    }
    info!("RAIL_YARD panel open at site {}", y.site);
    panel.opening = Some(y);
}

/// The panel opened, after the station panels' own F has read the frame.
pub fn finish_open(
    mut screen: ResMut<Screen>,
    mut panel: ResMut<YardPanel>,
    mut station_at: ResMut<StationAt>,
) {
    let Some(y) = panel.opening.take() else {
        return;
    };
    station_at.0 = Some(y.station());
    *screen = Screen::Forge;
}

/// The yard whose panel is at `at`, a station place.
pub fn yard_at(sites: &Sites, builds: &Builds, at: (u32, u16)) -> Option<RailYard> {
    rail_yards(sites, builds)
        .into_iter()
        .find(|y| y.station() == at)
}

/// MEASUREMENT (`land-transport` 38, stills): `PBD_YARD_SHOT=panel:<frame>`
/// opens the first finished rail yard's panel on that capture frame, as F
/// at its door does; `car:<code>:<frame>` puts the car's goods and one of
/// its good in the pack on that frame (a carried output keeps its recipe
/// open, the lock rule's own exception) and twenty frames later asks the
/// panel's Build for it. With `PBD_PLAN_SHOT`'s `site:rail-yard` and
/// `build:`, it frames a finished yard. Nothing reads it in the game.
fn shot(world: &mut World, mut done: Local<u8>) {
    let Ok(spec) = std::env::var("PBD_YARD_SHOT") else {
        return;
    };
    let parts: Vec<&str> = spec.split(':').collect();
    let Some(frame) = world.get_resource::<super::CaptureState>().map(|s| s.frame) else {
        return;
    };
    let at: u32 = parts.last().and_then(|f| f.parse().ok()).unwrap_or(200);
    let found = match (
        world.get_resource::<Sites>(),
        world.get_resource::<Builds>(),
    ) {
        (Some(sites), Some(builds)) => rail_yards(sites, builds).into_iter().find(|y| y.working),
        _ => None,
    };
    let Some(y) = found else {
        return;
    };
    match parts.as_slice() {
        ["panel", ..] if *done == 0 && frame >= at => {
            *done = 1;
            info!("PBD_YARD_SHOT: the panel of yard {} opened", y.site);
            world.resource_mut::<YardPanel>().opening = Some(y);
        }
        ["car", code, ..] if *done == 0 && frame >= at => {
            *done = 1;
            let recipe = world
                .get_resource::<pbd_app::config::Recipes>()
                .and_then(|r| r.0.get(code).cloned());
            if let Some(recipe) = recipe {
                let mut hotbar = world.resource_mut::<pbd_app::hotbar::Hotbar>();
                for &(item, n) in recipe.inputs.iter().chain(recipe.outputs.iter().take(1)) {
                    hotbar.0.give(item, n);
                }
                info!("PBD_YARD_SHOT: the goods for {code} put in the pack");
            }
        }
        ["car", code, ..] if *done == 1 && frame >= at + 20 => {
            *done = 2;
            info!("PBD_YARD_SHOT: Build {code} at yard {}", y.site);
            world.resource_mut::<pbd_app::rail::yard::YardOrder>().0 =
                Some((y.site, (*code).to_string()));
        }
        _ => {}
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<YardPanel>()
        .add_systems(
            Update,
            (
                open.in_set(pbd_app::interact::InteractSet::Offer),
                finish_open.after(super::farm::use_key),
            )
                .chain()
                .run_if(resource_exists::<Sites>)
                .run_if(resource_exists::<Builds>),
        )
        // `PBD_YARD_SHOT`, a capture instrument.
        .add_systems(
            Update,
            shot.run_if(
                resource_exists::<super::CaptureState>
                    .and(resource_exists::<Sites>)
                    .and(resource_exists::<Builds>),
            ),
        );
}
