//! Working the gantry crane from its own view (`vehicle-yards` design 21;
//! the owner: "when using the crane, camera should be hovering over the
//! shipyard so I can use wasd/shift ctrl", "F builds with the crane", "TAB
//! leaves crane mode").
//!
//! "Work the crane" on the gantry's panel turns the crane view on: the
//! architecture camera ([`BuildView`]) held over the hook, behind it along
//! the rails, its mouse turn (a right drag) kept within limits. The walker
//! reads nothing under it and keeps its pose, as under build mode's view.
//! The move keys run the gantry along its rails and the trolley across,
//! Shift raises the hook and Ctrl lowers it (`gantry::drive`), F strikes the
//! ship site's lowest unbuilt layer within the site's reach of the hook
//! (`ship_site::strike`), and Tab puts the player back where they stood.
//! The keys are read as their defaults after the remap
//! (`controls::remap_keys`), so a player's rebinds hold; the crane then
//! takes the keyboard for the frame so nothing else (the pack on Tab, build
//! mode on B, a click) reads it.

use super::menu::Screen;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::DVec3;
use bevy::prelude::*;
use pbd_app::build_view::BuildView;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::controls::{KeyBinds, key_label, slots};
use pbd_app::dock::{Yard, dock_of, store_dock};
use pbd_app::planet::{PlanetRenderFrame, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitText, Localized, UiKit, tr};
use pbd_core::building::gantry::{self, Lever, Place, Travel};

/// The crane camera over the hook (design 21): this far up and back.
pub const CAMERA_UP_M: f32 = 14.0;
pub const CAMERA_BACK_M: f32 = 12.0;
/// How far the mouse turns it either side of down the dock, radians.
pub const YAW_LIMIT: f32 = std::f32::consts::FRAC_PI_3;
/// How steeply it looks down, radians: 25 to 75 degrees.
pub const TILT_MIN: f32 = 0.436;
pub const TILT_MAX: f32 = 1.309;
/// A right drag's turn, radians a pixel.
const TURN_PER_PX: f32 = 0.004;

/// The crane's keys, by their default (the remap sets each from the key a
/// player bound in its place): move, raise, lower, build, leave.
pub const ALONG: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::KeyS];
pub const ACROSS: [KeyCode; 2] = [KeyCode::KeyA, KeyCode::KeyD];
pub const RAISE: KeyCode = KeyCode::ShiftLeft;
pub const LOWER: KeyCode = KeyCode::ControlLeft;
pub const BUILD: KeyCode = KeyCode::KeyF;
pub const LEAVE: KeyCode = KeyCode::Tab;

/// Crane mode's state.
#[derive(Resource, Default, Debug)]
pub struct Crane {
    /// The shipyard whose crane is worked; none is off.
    pub site: Option<u64>,
    /// Asked for from the gantry's panel, turned on next frame.
    pub asked: Option<(u64, Place)>,
    pub place: Place,
    pub moved: bool,
    /// This frame's keys, read before the crane takes the keyboard.
    pub lever: Lever,
    pub build_held: bool,
    pub build_tapped: bool,
    pub leave: bool,
    /// The mouse's turn from down the dock, radians.
    pub yaw: f32,
    pub tilt: f32,
    /// The hook's platform, planet-centred, for F's reach.
    pub hook: Option<Vec3>,
}

impl Crane {
    pub fn on(&self) -> bool {
        self.site.is_some()
    }
}

/// The lever the crane's keys hold, by their default keys.
pub fn lever_of(pressed: impl Fn(KeyCode) -> bool) -> Lever {
    let way = |plus: bool, minus: bool| i8::from(plus) - i8::from(minus);
    Lever {
        along: way(pressed(ALONG[0]), pressed(ALONG[1])),
        across: way(pressed(ACROSS[1]), pressed(ACROSS[0])),
        lift: way(pressed(RAISE), pressed(LOWER)),
    }
}

/// The key that stands for `default` on foot: a player's rebind of the
/// slot it is the default of, or itself.
pub fn bound(binds: &KeyBinds, default: KeyCode) -> KeyCode {
    slots()
        .filter(|s| s.group.when.live(pbd_app::controls::Live::OnFoot))
        .find(|s| s.default == default)
        .map_or(default, |s| binds.key(&s))
}

/// The hook's platform, planet-centred: under the trolley, `hook_m` over
/// the basin's floor.
pub fn hook_point(yard: &Yard, place: Place) -> Option<Vec3> {
    let (mid, rotation, across) = super::dock::gantry_pose(yard, place)?;
    let rail_over_floor = f32::from(yard.preset.basin_layers + yard.preset.coping_layers);
    Some(mid + rotation * Vec3::new(across, place.hook_m - rail_over_floor, 0.0))
}

/// The crane camera's heading along the ground at the hook: down the dock
/// (landward to seaward), turned by `yaw`.
fn heading(yard: &Yard, place: Place, up: DVec3, yaw: f32) -> Option<DVec3> {
    let ahead = |p: Place| hook_point(yard, p);
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    let a = ahead(Place {
        along_m: 0.0,
        ..place
    })?;
    let b = ahead(Place {
        along_m: travel.along_m.max(1.0),
        ..place
    })?;
    let d = (b - a).as_dvec3();
    let flat = (d - up * d.dot(up)).try_normalize()?;
    Some(bevy::math::DQuat::from_axis_angle(up, f64::from(-yaw)) * flat)
}

/// Read the crane's keys while it is on, then take the keyboard and the
/// clicks for the frame. `PreUpdate`, after the remap.
pub fn take_keys(
    mut crane: ResMut<Crane>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
) {
    if !crane.on() {
        return;
    }
    crane.lever = lever_of(|k| keys.pressed(k));
    crane.build_held = keys.pressed(BUILD);
    crane.build_tapped = keys.just_pressed(BUILD);
    crane.leave = keys.just_pressed(LEAVE);
    keys.reset_all();
    let right = buttons.pressed(MouseButton::Right);
    buttons.reset_all();
    if right {
        // Kept for the drag's turn.
        buttons.press(MouseButton::Right);
    }
}

/// Turn the crane view on from the panel, drive the crane, hold the camera
/// over the hook, and leave on Tab.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    mut crane: ResMut<Crane>,
    mut view: ResMut<BuildView>,
    mut screen: ResMut<Screen>,
    (sites, data): (Res<Sites>, Res<PlannerData>),
    save: Option<ResMut<WorldSave>>,
    mut places: ResMut<super::dock::GantryPlaces>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (buttons, motion): (
        Res<ButtonInput<MouseButton>>,
        Option<Res<AccumulatedMouseMotion>>,
    ),
    time: Res<Time>,
) {
    let Some(mut save) = save else {
        return;
    };
    if let Some((site, place)) = crane.asked.take() {
        let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
            return;
        };
        let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
        let look = camera.forward().as_vec3();
        *crane = Crane {
            site: Some(site),
            place,
            tilt: CAMERA_UP_M.atan2(CAMERA_BACK_M),
            ..Crane::default()
        };
        view.enter(
            eye.as_dvec3(),
            0,
            look.as_dvec3(),
            eye.as_dvec3(),
            (eye + look * 8.0).as_dvec3(),
        );
        view.crane = true;
        *screen = Screen::Playing;
        info!("CRANE on at site {site}");
    }
    let Some(site) = crane.site else {
        return;
    };
    let Some(yard) = Yard::of(&sites, &data.presets, site) else {
        leave(&mut crane, &mut view);
        return;
    };
    if crane.leave || !view.on {
        if crane.moved {
            let mut body = dock_of(&save, site);
            body.gantry_cm = Some(crane.place.to_cm());
            body.gantry_hook_cm = Some(crane.place.hook_cm());
            if store_dock(&mut save, site, &body) {
                info!(
                    "DOCK gantry of site {site} left at {:?}",
                    crane.place.to_cm()
                );
            }
        }
        leave(&mut crane, &mut view);
        info!("CRANE off");
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let travel = Travel::of(&yard.laid.layout, yard.preset);
    let now = gantry::drive(crane.place, crane.lever, dt, yard.preset, travel);
    if now != crane.place {
        crane.place = now;
        crane.moved = true;
    }
    places.0.insert(site, crane.place);
    if buttons.pressed(MouseButton::Right)
        && let Some(m) = motion.as_deref()
    {
        crane.yaw = (crane.yaw + m.delta.x * TURN_PER_PX).clamp(-YAW_LIMIT, YAW_LIMIT);
        crane.tilt = (crane.tilt + m.delta.y * TURN_PER_PX).clamp(TILT_MIN, TILT_MAX);
    }
    let Some(hook) = hook_point(&yard, crane.place) else {
        return;
    };
    crane.hook = Some(hook);
    let up = hook.as_dvec3().normalize_or(DVec3::Y);
    let altitude = hook.length() - planet_radius();
    view.focus = up;
    view.layer = pbd_core::column::layer_at(altitude.max(0.0) + 0.02).unwrap_or(0) as u16;
    if let Some(h) = heading(&yard, crane.place, up, crane.yaw) {
        view.heading = h;
    }
    view.tilt = crane.tilt;
    view.distance = CAMERA_UP_M.hypot(CAMERA_BACK_M);
    view.step(dt);
}

fn leave(crane: &mut Crane, view: &mut BuildView) {
    *crane = Crane::default();
    view.crane = false;
    view.leave();
}

/// The prompts' row.
#[derive(Component)]
pub struct CranePrompts;
/// A prompt's key name, by its default key.
#[derive(Component)]
pub struct PromptKey(pub KeyCode);

/// The crane's prompts, hidden: key caps in the HUD's lower left.
/// `PostStartup`.
pub fn spawn_prompts(mut commands: Commands, kit: Res<UiKit>) {
    let kit = &*kit;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(12),
                bottom: px(96),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                display: Display::None,
                ..default()
            },
            GlobalZIndex(5),
            CranePrompts,
        ))
        .with_children(|col| {
            let rows: [(&[KeyCode], Localized); 5] = [
                (
                    &[ALONG[0], ACROSS[0], ALONG[1], ACROSS[1]],
                    tr("crane.move"),
                ),
                (&[RAISE], tr("crane.raise")),
                (&[LOWER], tr("crane.lower")),
                (&[BUILD], tr("crane.build")),
                (&[LEAVE], tr("crane.leave")),
            ];
            for (keys, act) in rows {
                col.spawn(Node {
                    column_gap: px(2),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    for &k in keys {
                        ui_kit::key_cap(row, kit, key_label(k), PromptKey(k));
                    }
                    row.spawn(KitText::new(act, ui_kit::TEXT).shadow(ui_kit::INK));
                });
            }
        });
}

/// Show the prompts while the crane is on, each cap the key bound in its
/// default's place.
pub fn paint_prompts(
    crane: Res<Crane>,
    binds: Option<Res<KeyBinds>>,
    mut rows: Query<&mut Node, With<CranePrompts>>,
    mut caps: Query<(&PromptKey, &mut KitText)>,
) {
    let display = if crane.on() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut rows {
        if node.display != display {
            node.display = display;
        }
    }
    if !crane.on() {
        return;
    }
    let none = KeyBinds::default();
    let binds = binds.as_deref().unwrap_or(&none);
    for (key, mut text) in &mut caps {
        let label: Localized = key_label(bound(binds, key.0));
        if text.text != label {
            text.text = label;
        }
    }
}

/// The crane's systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<Crane>()
        .add_systems(PostStartup, spawn_prompts.after(super::slots::load_icons))
        .add_systems(
            PreUpdate,
            take_keys
                .after(bevy::input::InputSystems)
                .after(pbd_app::controls::remap_keys)
                .before(super::build_mode::take_input),
        )
        .add_systems(
            Update,
            (drive, paint_prompts)
                .chain()
                .after(super::dock::drive_gantry)
                .before(super::dock::show)
                .run_if(resource_exists::<PlannerData>)
                .run_if(resource_exists::<Sites>),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crane's keys make its lever: W/S along, A/D across, Shift up
    /// and Ctrl down, opposite keys cancelling.
    #[test]
    fn the_crane_keys_make_its_lever() {
        let held = |ks: &'static [KeyCode]| lever_of(move |k| ks.contains(&k));
        assert_eq!(held(&[]), Lever::default());
        assert_eq!(held(&[KeyCode::KeyW]).along, 1);
        assert_eq!(held(&[KeyCode::KeyS]).along, -1);
        assert_eq!(held(&[KeyCode::KeyD]).across, 1);
        assert_eq!(held(&[KeyCode::KeyA]).across, -1);
        assert_eq!(held(&[KeyCode::ShiftLeft]).lift, 1);
        assert_eq!(held(&[KeyCode::ControlLeft]).lift, -1);
        assert_eq!(held(&[KeyCode::KeyW, KeyCode::KeyS]).along, 0);
    }

    /// A prompt names the key a player bound in its default's place.
    #[test]
    fn the_prompts_name_the_bound_key() {
        let mut binds = KeyBinds::default();
        assert_eq!(bound(&binds, KeyCode::KeyW), KeyCode::KeyW);
        let slot = slots()
            .find(|s| s.name() == "on_foot:KeyW")
            .expect("the on-foot forward slot");
        binds.set(&slot, KeyCode::ArrowUp);
        assert_eq!(bound(&binds, KeyCode::KeyW), KeyCode::ArrowUp);
        // Ctrl is not an on-foot slot: it stays itself.
        assert_eq!(bound(&binds, KeyCode::ControlLeft), KeyCode::ControlLeft);
    }

    /// Under the crane the keyboard is the crane's: its keys are read and
    /// nothing else sees them (the pack's Tab, a click); off, it touches
    /// nothing.
    #[test]
    fn the_crane_takes_the_keyboard_only_while_on() {
        let mut app = App::new();
        app.init_resource::<Crane>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, take_keys);
        let press = |app: &mut App, k: KeyCode| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(k);
        };
        press(&mut app, KeyCode::Tab);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .pressed(KeyCode::Tab)
        );
        assert!(!app.world().resource::<Crane>().leave);
        app.world_mut().resource_mut::<Crane>().site = Some(7);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        press(&mut app, KeyCode::ShiftLeft);
        press(&mut app, KeyCode::KeyF);
        press(&mut app, KeyCode::Tab);
        app.update();
        let crane = app.world().resource::<Crane>();
        assert_eq!(crane.lever.lift, 1);
        assert!(crane.build_held && crane.build_tapped && crane.leave);
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        assert!(!keys.pressed(KeyCode::Tab) && !keys.just_pressed(KeyCode::KeyF));
    }
}
