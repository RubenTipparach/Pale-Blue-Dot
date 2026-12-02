//! The world map (`world-map` task groups 3 to 5): M opens it, M or Escape
//! closes it, and the world keeps running behind it.
//!
//! It is a menu screen of its own, as the pack is, so it holds the pointer
//! through `MenuOpen` and closes on Escape with no code of its own for
//! either. What it draws is `pbd_app::world_map`'s (decision 10):
//! - the BASE, the whole planet at 11.3 m a pixel, as image nodes placed by
//!   the view, three of them so the antimeridian never shows an edge;
//! - the finer levels' TILES over it, where the view is close enough to need
//!   them, built on the pool and kept in an LRU;
//! - a grey veil and a raster layer (the biomes), when one is chosen;
//! - one UI material for the live layers, which turns every pixel back into
//!   a direction and looks up the weather overlay, the clouds and rain and
//!   the night there (`map_live.wgsl`);
//! - the herds and the tamed animals (`map_herds`, task group 7);
//! - the markers: the player and heading, the ship and every craft.
//!
//! A capture (the clock pinned) builds what it shows in place, so its
//! picture is a function of its flags.

use super::menu::{self, Panel, Screen};
use avian3d::prelude::Position;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, TextureViewDescriptor,
    TextureViewDimension,
};
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use bevy::ui::FocusPolicy;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};
use bevy::window::PrimaryWindow;
use pbd_app::atmosphere::{Air, MAP_SIZE, WeatherMaps};
use pbd_app::flight_view::PilotShip;
use pbd_app::overlay::{OverlayMode, RAMPS, overlay_rgba, overlay_texels};
use pbd_app::planet::{planet_radius, terrain_config};
use pbd_app::saves::WorldSave;
use pbd_app::sky::Sun;
use pbd_app::ui_kit::Localized;
use pbd_app::ui_kit::{self, KitPiece, KitText, Plaque, Set, UiKit, plaque, plaque_label};
use pbd_app::vehicles::Vehicle;
use pbd_app::walking::{Walker, WalkingReadout};
use pbd_app::world_map::{
    self as raster, BASE, LEVELS, MapLayers, Palette, RasterLayer, TILE, TileKey, TileLru,
};
use pbd_core::geo::{self, LatLon};
use pbd_core::locale::{tr, tr_with};
use pbd_core::map::Texel;
use pbd_core::overlay::Overlay;
use std::collections::HashMap;
use std::sync::Arc;

/// How the map opens, from the launch flags (`--map-*`), for its captures.
#[derive(Resource, Clone, Debug, Default)]
pub struct MapLaunch {
    pub metres_per_pixel: Option<f32>,
    pub overlay: Option<Overlay>,
    pub layer: Option<String>,
    pub night: bool,
    pub clouds: bool,
    pub at: Option<(f32, f32)>,
    /// A capture instrument (`--map-mark-east M`, repeatable): a waypoint
    /// this many metres from the player for each, once the map is up,
    /// through the save's own path, so a still shows the pins.
    pub mark_east_m: Vec<f32>,
}

/// Where the map is looking: the map position at the centre of the screen
/// (`geo::project`'s u and v), and how many screen pixels one turn of
/// longitude takes, which is the zoom.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub centre: Vec2,
    pub px_per_turn: f32,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            centre: Vec2::splat(0.5),
            // About a quarter of the planet across a 1440-pixel window.
            px_per_turn: 6000.0,
        }
    }
}

/// The equator's length, metres.
fn equator_m() -> f32 {
    std::f32::consts::TAU * planet_radius()
}

/// Screen pixels per turn at the closest zoom: a finest-level pixel four
/// screen pixels wide, a cell about four pixels across.
fn closest() -> f32 {
    LEVELS[LEVELS.len() - 1] as f32 * 4.0
}

impl MapView {
    /// The zoom that shows `metres` a screen pixel at the equator.
    pub fn at_metres_per_pixel(centre: Vec2, metres: f32) -> Self {
        Self {
            centre,
            px_per_turn: equator_m() / metres.max(1e-3),
        }
    }

    /// Metres a screen pixel at the equator.
    pub fn metres_per_pixel(self) -> f32 {
        equator_m() / self.px_per_turn
    }

    /// The view kept on the map: no wider than the whole planet on screen,
    /// no closer than [`closest`], the poles no further in than the window's
    /// edge, and the longitude wrapped.
    pub fn clamped(self, size: Vec2) -> Self {
        let widest = size.x.min(2.0 * size.y).max(1.0);
        let px_per_turn = self.px_per_turn.clamp(widest, closest());
        let tall = px_per_turn / 2.0;
        let half = size.y / 2.0 / tall;
        let v = if half >= 0.5 {
            0.5
        } else {
            self.centre.y.clamp(half, 1.0 - half)
        };
        Self {
            centre: Vec2::new(self.centre.x.rem_euclid(1.0), v),
            px_per_turn,
        }
    }

    /// Where a map position lands on a screen of `size`, pixels from its top
    /// left, taking the copy of it nearest the centre in longitude.
    ///
    /// The map is drawn COMPASS-north up (`compass-bar` decision 7): `v` runs
    /// from the frame's +Y pole at 0, which a compass calls south, so it runs
    /// up the screen. East, `u`, runs to the right. Drawn the other way up,
    /// the map was the mirror of the planet seen from orbit.
    pub fn to_screen(self, uv: Vec2, size: Vec2) -> Vec2 {
        let du = (uv.x - self.centre.x + 0.5).rem_euclid(1.0) - 0.5;
        let dv = self.centre.y - uv.y;
        size / 2.0 + Vec2::new(du * self.px_per_turn, dv * self.px_per_turn / 2.0)
    }

    /// The map position under a screen pixel.
    pub fn to_map(self, at: Vec2, size: Vec2) -> Vec2 {
        let d = at - size / 2.0;
        self.centre + Vec2::new(d.x / self.px_per_turn, -d.y / (self.px_per_turn / 2.0))
    }

    /// Where a row of the map at `v` lands on a screen of `size`, pixels down.
    pub fn row_on_screen(self, v: f32, size: Vec2) -> f32 {
        size.y / 2.0 + (self.centre.y - v) * self.px_per_turn / 2.0
    }

    /// Zoom by `factor` about a screen pixel, which keeps the place under it.
    pub fn zoom_about(self, at: Vec2, size: Vec2, factor: f32) -> Self {
        let under = self.to_map(at, size);
        let zoomed = Self {
            px_per_turn: self.px_per_turn * factor,
            ..self
        }
        .clamped(size);
        let moved = zoomed.to_map(at, size);
        Self {
            centre: zoomed.centre + (under - moved),
            ..zoomed
        }
        .clamped(size)
    }

    /// How much of the map a screen of `size` spans, in u across and v down.
    pub fn span(self, size: Vec2) -> Vec2 {
        Vec2::new(size.x / self.px_per_turn, size.y / (self.px_per_turn / 2.0))
    }

    /// The level the view needs: the coarsest whose pixel is no bigger than a
    /// screen pixel, else the finest.
    pub fn level(self) -> usize {
        LEVELS
            .iter()
            .position(|&width| width as f32 >= self.px_per_turn)
            .unwrap_or(LEVELS.len() - 1)
    }
}

/// What the legend has chosen.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct MapChoice {
    /// The overlay on the base, at most one: a raster layer by its index in
    /// `MapLayers`, or a weather overlay.
    pub overlay: MapOverlay,
    /// The chosen weather overlay painted on the 3D globe too.
    pub on_globe: bool,
    pub night: bool,
    pub clouds: bool,
    /// The herds and the tamed animals drawn (task 7.2): on until the
    /// legend's toggle hides them.
    pub herds: bool,
}

impl Default for MapChoice {
    fn default() -> Self {
        Self {
            overlay: MapOverlay::None,
            on_globe: false,
            night: false,
            clouds: false,
            herds: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MapOverlay {
    #[default]
    None,
    Layer(usize),
    Weather(Overlay),
    /// Where a species can spawn now, by its roster index: put up from the
    /// field guide's "Show on map", and cleared when another overlay is
    /// chosen or the map is left (`climate-and-fish-maps` design F4).
    Fish(u16),
    /// Where a crop can grow, by its row in `farming::CROPS`: put up from
    /// the guide's Plants tab and cleared as the fish overlay is
    /// (`plant-guide` design P4).
    Plant(u8),
}

impl MapOverlay {
    fn weather(self) -> Option<Overlay> {
        match self {
            MapOverlay::Weather(overlay) => Some(overlay),
            _ => None,
        }
    }
}

/// The map's live layers as `map_live.wgsl` reads them.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct MapLiveParams {
    pub view: Vec4,
    pub sun: Vec4,
    pub layers: Vec4,
}

/// The one material the live layers are drawn with.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct MapLiveMaterial {
    #[uniform(0)]
    pub params: MapLiveParams,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    pub cloud: Handle<Image>,
    #[texture(3, dimension = "cube")]
    #[sampler(4)]
    pub overlay: Handle<Image>,
}

impl UiMaterial for MapLiveMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/map_live.wgsl".into()
    }
}

/// The base and a finer tile, drawn as built or greyed out beneath an
/// overlay as the mockup greys the planet (`world-map` decision 11).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct MapImageMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub image: Handle<Image>,
    /// x 1 to grey the image out.
    #[uniform(2)]
    pub grey: Vec4,
}

impl UiMaterial for MapImageMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/map_image.wgsl".into()
    }
}

/// How opaque a weather overlay is drawn over the grayed base: the mockup's
/// 0.9 (decision 11). The globe keeps its own `overlay_opacity`.
pub const MAP_OVERLAY_OPACITY: f32 = 0.9;
/// How strongly the night side is drawn over an overlay, as a share of its
/// full strength: the mockup's 0.3.
pub const NIGHT_UNDER_OVERLAY: f32 = 0.3;

/// The greying switch as the material's uniform reads it.
fn grey_of(on: bool) -> Vec4 {
    Vec4::new(if on { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0)
}

/// The base, the tiles and the layers as they are built.
#[derive(Resource)]
pub struct MapRaster {
    palette: Option<Arc<Palette>>,
    pub base: Option<Handle<Image>>,
    base_texels: Option<Arc<Vec<Texel>>>,
    building: Option<Task<(Vec<Texel>, Vec<u8>)>>,
    tiles: TileLru<Handle<Image>>,
    pending: HashMap<TileKey, Task<(TileKey, Vec<u8>)>>,
    layers: HashMap<usize, Handle<Image>>,
    /// Whether a new base was built this run, rather than read from the
    /// cache: the cache test's witness.
    pub built_fresh: bool,
}

impl Default for MapRaster {
    fn default() -> Self {
        Self {
            palette: None,
            base: None,
            base_texels: None,
            building: None,
            tiles: TileLru::new(TILES_KEPT),
            pending: HashMap::new(),
            layers: HashMap::new(),
            built_fresh: false,
        }
    }
}

impl MapRaster {
    /// The base level's texels once built or read from the cache: what the
    /// map has drawn, which the showcase bot reads a layer's classes from
    /// (`mission-playthrough` 5.8).
    pub fn base_texels(&self) -> Option<Arc<Vec<Texel>>> {
        self.base_texels.clone()
    }
}

/// How many finer tiles are kept, about 18 MB of pixels at 333 x 333.
const TILES_KEPT: usize = 120;
/// How many tiles are built at once.
const TILES_BUILDING: usize = 8;

/// The live layers' cubes and the builds that fill them.
#[derive(Resource)]
pub struct MapLive {
    pub material: Handle<MapLiveMaterial>,
    /// The base's material, shared by its three copies.
    pub base: Handle<MapImageMaterial>,
    cloud: Handle<Image>,
    overlay: Handle<Image>,
    cloud_generation: u64,
    overlay_built: Option<(u64, Overlay)>,
    task: Option<Task<(u64, Overlay, Vec<u8>)>>,
}

#[derive(Component)]
pub struct MapRoot;
#[derive(Component)]
pub struct MapCanvas;
/// One of the base's three copies, by which turn of longitude it is.
#[derive(Component)]
pub struct BaseCopy(i32);
/// One of the raster layer's three copies.
#[derive(Component)]
pub struct LayerCopy(i32);
#[derive(Component)]
pub struct TileLayer;
/// A tile on screen, by its unwrapped column and its row.
#[derive(Component)]
pub struct TileNode {
    key: TileKey,
    column: i32,
}
#[derive(Component)]
pub struct LiveNode;
#[derive(Component)]
pub struct MarkerLayer;
/// A marker: the player's, the ship's, a craft's, or the player's mark.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapMarker {
    Player,
    Ship,
    Craft(Entity),
    /// A waypoint the player set with a right click, by its place in the
    /// list, oldest first (`starter-missions` G3).
    Mark(usize),
    /// A taken job's lost villager, by its place in the taken jobs
    /// (`town-missions-tree` design 10).
    Lost(usize),
    /// A picked-up parcel's town, by its place among the carried parcels
    /// (`townsfolk` design 47).
    Parcel(usize),
    /// A taken escort job's trader, by its place in the taken jobs
    /// (`townsfolk` design 42o).
    Trader(usize),
    /// A taken repair job's broken wall, and a taken rockfall job's road
    /// (`job-waypoints`).
    Repair(usize),
    Rockfall(usize),
    /// The near town's job giver (`job-waypoints` design 7).
    Giver,
    /// A dropped pack lying in the world, newest first (`survival-mode`
    /// design 8).
    Bag(usize),
}

/// How many lost villagers the map marks at once.
pub const LOST_MARKERS: usize = 2;
/// How many parcels' towns the map marks at once.
pub const PARCEL_MARKERS: usize = 2;
/// How many dropped packs the map marks at once (`survival-mode` design 8).
pub const BAG_MARKERS: usize = 2;
/// How many escort jobs' traders the map marks at once.
pub const TRADER_MARKERS: usize = 2;
/// How many repairs' walls and rockfalls the map marks at once.
pub const REPAIR_MARKERS: usize = 2;
pub const ROCKFALL_MARKERS: usize = 2;
/// The label beside a waypoint's pin, "W1" ..., by the pin's place in the
/// list (`waypoints` decision 5).
#[derive(Component)]
pub struct MapPinLabel(usize);
/// The legend's buttons.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapButton {
    Overlay(MapOverlay),
    Night,
    Clouds,
    OnGlobe,
    /// The herds and the tamed animals (task 7.2).
    Herds,
    /// The plan of the town nearest the map's middle (`town-growth` 4.1):
    /// `town_plan::open_from_map` opens it.
    TownPlan,
}
#[derive(Component)]
pub struct MapReadout;
#[derive(Component)]
pub struct MapNote;
/// The legend's colour key: the chosen layer's swatches, or the chosen
/// weather's ramp (`world-map` decision 11).
#[derive(Component)]
pub struct MapKey;

/// The marker pictures: an arrow for the player, pointing north until turned,
/// and a diamond for a craft.
#[derive(Resource)]
pub struct MarkerIcons {
    arrow: Handle<Image>,
    craft: Handle<Image>,
    pin: Handle<Image>,
}

fn icon(size: u32, inside: impl Fn(f32, f32) -> Option<[u8; 4]>) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (
                (x as f32 + 0.5) / size as f32 * 2.0 - 1.0,
                (y as f32 + 0.5) / size as f32 * 2.0 - 1.0,
            );
            data.extend(inside(fx, fy).unwrap_or([0; 4]));
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// The player's arrow: a white arrowhead with a dark rim, its tip up, drawn
/// at twice the size it is shown so its edges stay clean when it turns.
fn arrow_icon() -> Image {
    icon(64, |x, y| {
        // Inside the arrowhead: below the two edges from the tip, above the
        // notch in its base.
        let edge = |x: f32, y: f32| y > -0.92 + 2.0 * x.abs() && y < 0.85 - 0.9 * x.abs();
        if edge(x, y) {
            let inner = edge(x * 1.3, (y + 0.05) * 1.22);
            Some(if inner {
                [255, 250, 235, 255]
            } else {
                [20, 24, 30, 255]
            })
        } else {
            None
        }
    })
}

/// A craft: an amber diamond with a dark rim.
fn craft_icon() -> Image {
    icon(24, |x, y| {
        let r = x.abs() + y.abs();
        if r < 0.9 {
            Some(if r < 0.62 {
                [240, 170, 60, 255]
            } else {
                [20, 24, 30, 255]
            })
        } else {
            None
        }
    })
}

/// The player's mark: a red pin with a dark rim and a pale dot, its point
/// at the bottom, on the place.
fn pin_icon() -> Image {
    icon(32, |x, y| {
        // A round head over a point that narrows to the place.
        let head = x * x + (y + 0.3) * (y + 0.3);
        let half = |y: f32| 0.62 * (0.95 - y) / 1.25;
        let rim = head < 0.62 * 0.62 || (-0.3..0.95).contains(&y) && x.abs() < half(y);
        if !rim {
            return None;
        }
        let fill = head < 0.46 * 0.46 || (-0.3..0.72).contains(&y) && x.abs() < half(y) - 0.16;
        Some(if head < 0.05 {
            [255, 244, 228, 255]
        } else if fill {
            [214, 58, 46, 255]
        } else {
            [20, 24, 30, 255]
        })
    })
}

/// The player's waypoints, oldest first, as the save holds them
/// (`starter-missions` G3).
pub fn marks_of(save: &WorldSave) -> Vec<pbd_core::map::Mark> {
    use pbd_core::map::{MARK_ID, MARK_KIND, read_marks};
    save.records
        .get(MARK_KIND, MARK_ID)
        .and_then(|r| read_marks(&r.body))
        .unwrap_or_default()
}

/// Store the player's waypoints through the save's durable path. `false`
/// once the writer has failed.
pub fn store_marks(save: &mut WorldSave, marks: &[pbd_core::map::Mark]) -> bool {
    use pbd_core::map::{MARK_ID, MARK_KIND, MARK_SCHEMA};
    use pbd_core::records::{Author, Record as StoredRecord};
    let record = StoredRecord::of(MARK_KIND, MARK_ID, MARK_SCHEMA, &marks.to_vec());
    if save.store(&Author::Player(0), vec![record]).is_none() {
        return false;
    }
    save.note_record_kinds(&[(MARK_KIND, MARK_SCHEMA)]);
    true
}

/// The `--map-mark-east` capture instrument: once, with the map up, or in
/// play once the walker is out (`waypoints` decision 8), add a waypoint at
/// each distance given, the first due east of the player and each next one
/// turned 72 degrees toward the north.
pub fn launch_mark(
    launch: Res<MapLaunch>,
    screen: Res<Screen>,
    player: PlayerPlace,
    save: Option<ResMut<WorldSave>>,
    mut done: Local<bool>,
) {
    let Some(mut save) = save else {
        return;
    };
    let placed = match *screen {
        Screen::Map => true,
        Screen::Playing => player.walking(),
        _ => false,
    };
    if launch.mark_east_m.is_empty() || *done || !placed {
        return;
    }
    let Some(at) = player.get() else {
        return;
    };
    let up = at.normalize();
    // East and north as the compass reads them (`compass-bar`).
    let (north, east) = geo::compass_north_east(up);
    let mut marks = marks_of(&save);
    for (k, metres) in launch.mark_east_m.iter().enumerate() {
        let a = (k as f32 * 72.0).to_radians();
        let along = east * a.cos() + north * a.sin();
        let t = metres / planet_radius();
        if let Some(mark) =
            pbd_core::map::Mark::set(up * t.cos() + along * t.sin(), at, planet_radius())
        {
            pbd_core::map::add_mark(&mut marks, mark);
        }
    }
    *done = true;
    if !store_marks(&mut save, &marks) {
        warn!("map waypoints not saved: the save writer has failed");
    }
}

/// A click this near a waypoint's head on screen removes it, px.
pub const MARK_CLEAR_PX: f32 = 12.0;
/// How far above its place a pin's head is drawn, px.
pub const PIN_HEAD_PX: f32 = 8.0;
/// A left click that moves the pointer further than this is a pan, not a
/// click on a waypoint, px.
pub const CLICK_SLOP_PX: f32 = 4.0;

/// The player's waypoints on the map (`starter-missions` G3, owner
/// 2026-11-16): a right click adds one, the oldest going past four; a click
/// on one, either button, removes it. A left click that dragged was a pan.
#[allow(clippy::too_many_arguments)]
pub fn mark(
    screen: Res<Screen>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    canvas: Query<&Interaction, With<MapCanvas>>,
    view: Res<MapView>,
    player: PlayerPlace,
    save: Option<ResMut<WorldSave>>,
    mut pressed_at: Local<Option<Vec2>>,
) {
    if *screen != Screen::Map {
        *pressed_at = None;
        return;
    }
    let (Ok(window), Some(mut save)) = (windows.single(), save) else {
        return;
    };
    let Some(pointer) = window.cursor_position() else {
        return;
    };
    let over_map = canvas.iter().any(|i| *i != Interaction::None);
    if mouse.just_pressed(MouseButton::Left) {
        *pressed_at = over_map.then_some(pointer);
    }
    let left_click = mouse.just_released(MouseButton::Left)
        && pressed_at
            .take()
            .is_some_and(|from| from.distance(pointer) <= CLICK_SLOP_PX);
    let right_click = mouse.just_pressed(MouseButton::Right) && over_map;
    if !left_click && !right_click {
        return;
    }
    let size = Vec2::new(window.width(), window.height());
    let view = view.clamped(size);
    let was = marks_of(&save);
    let next = if left_click {
        // A left click only ever removes: off a waypoint it does nothing.
        mark_removed(&view, size, pointer, &was).unwrap_or_else(|| was.clone())
    } else {
        mark_click(&view, size, pointer, &was, player.get())
    };
    if next != was && !store_marks(&mut save, &next) {
        warn!("map waypoints not saved: the save writer has failed");
    }
}

/// The waypoints without the one under `pointer`, the newest first when two
/// overlap; `None` when no waypoint is under it.
pub fn mark_removed(
    view: &MapView,
    size: Vec2,
    pointer: Vec2,
    marks: &[pbd_core::map::Mark],
) -> Option<Vec<pbd_core::map::Mark>> {
    // The pin stands on its point: its head, where a click lands, is half
    // its height above the place.
    let head = Vec2::new(0.0, -PIN_HEAD_PX);
    let hit = marks.iter().rposition(|m| {
        (view.to_screen(geo::project(m.direction()), size) + head).distance(pointer)
            <= MARK_CLEAR_PX
    })?;
    let mut left = marks.to_vec();
    left.remove(hit);
    Some(left)
}

/// What a right click at `pointer` makes of the waypoints: the one under it
/// removed, or a new one under it added, the oldest dropped past four.
pub fn mark_click(
    view: &MapView,
    size: Vec2,
    pointer: Vec2,
    marks: &[pbd_core::map::Mark],
    player: Option<Vec3>,
) -> Vec<pbd_core::map::Mark> {
    if let Some(left) = mark_removed(view, size, pointer, marks) {
        return left;
    }
    let mut next = marks.to_vec();
    let at = geo::unproject(view.to_map(pointer, size));
    if let Some(mark) =
        pbd_core::map::Mark::set(at, player.unwrap_or(at), pbd_app::planet::planet_radius())
    {
        pbd_core::map::add_mark(&mut next, mark);
    }
    next
}

/// A picture of `width x height` RGBA8 sRGB pixels, drawn filtered
/// (decision 9) whatever the app's pixel-art default.
fn map_image(width: usize, height: usize, rgba: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// A cube of the weather maps' size, filtered.
fn cube_image(format: TextureFormat) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: MAP_SIZE as u32,
            height: MAP_SIZE as u32,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        vec![0; 6 * MAP_SIZE * MAP_SIZE * 4],
        format,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}

/// The clouds as the map draws them, one texel per weather map texel: the
/// cover, and the rain and the snow a person there sees
/// (`WeatherMaps::rain_seen`, `weather::shown_precipitation`), the same
/// number the player's own rain is, so the map shows rain exactly where a
/// player stands in it (`rain-matches-map`). Not the simulation's rain rate,
/// which comes in bursts the rain seen bridges.
pub fn cloud_bytes(maps: &WeatherMaps) -> Vec<u8> {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    maps.cloud
        .iter()
        .zip(&maps.rain_seen)
        .flat_map(|(t, &seen)| [byte(t[0]), byte(seen), byte(-seen), 255])
        .collect()
}

/// The map's layers: the biomes, as the mockup had them. Added through the
/// registry like any other layer.
pub fn biomes_layer() -> RasterLayer {
    RasterLayer {
        name: "map.layer.biomes",
        note: "map.layer.biomes_note",
        paint: raster::biome_colour,
        key: raster::BIOME_KEY,
        class: raster::biome_class,
    }
}

/// The sea's places (`ocean-environments` 6.1): reef, kelp, polar sea,
/// vents and trenches, from the one function the generator and the spawner
/// read.
pub fn places_layer() -> RasterLayer {
    RasterLayer {
        name: "map.layer.places",
        note: "map.layer.places_note",
        paint: raster::place_colour,
        key: raster::PLACE_KEY,
        class: raster::place_class,
    }
}

/// Where the player is: the walker when on foot, else the ship they fly,
/// body-local and planet-centred, as the readouts read them.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PlayerPlace<'w, 's> {
    walking: Option<Res<'w, WalkingReadout>>,
    walker: Query<'w, 's, &'static Position, With<Walker>>,
    ship: Query<'w, 's, &'static Position, (With<PilotShip>, Without<Walker>)>,
    space: pbd_app::SimSpace<'w>,
}

impl PlayerPlace<'_, '_> {
    pub fn get(&self) -> Option<Vec3> {
        let on_foot = self.walking.as_ref().is_some_and(|w| w.active);
        let at = if on_foot {
            self.walker.iter().next()
        } else {
            self.ship.iter().next()
        };
        // A planet point (`world-frames`): the map places by direction.
        let o = self.space.origin();
        at.map(|p| o.query_point(p.0))
            .filter(|p| p.length_squared() > 1.0)
    }

    /// The local origin, for a planet point of another body.
    pub fn origin(&self) -> pbd_core::world_frame::SimOrigin {
        self.space.origin()
    }

    /// Whether the walker is out: the place is then the walker's, which a
    /// launch's first frames do not yet have.
    pub fn walking(&self) -> bool {
        self.walking.as_ref().is_some_and(|w| w.active)
    }
}

/// M opens the map from the world, on foot or at the controls, centred on the
/// player, and closes it again. Escape closes it through the menu's own step.
pub fn open(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut view: ResMut<MapView>,
    player: PlayerPlace,
) {
    if !keys.just_pressed(KeyCode::KeyM) {
        return;
    }
    match *screen {
        Screen::Playing => show(&mut screen, &mut view, &player),
        Screen::Map => *screen = Screen::Playing,
        _ => {}
    }
}

/// Put the map up centred on the player: M from the world, and the pack's
/// MAP link (`inventory-grid` decision 9).
pub fn show(screen: &mut Screen, view: &mut MapView, player: &PlayerPlace) {
    if let Some(at) = player.get() {
        view.centre = geo::project(at);
    }
    *screen = Screen::Map;
}

/// Build the map's screen, hidden, and its live material. `Startup`.
#[allow(clippy::too_many_arguments)] // A Bevy system.
pub fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<MapLiveMaterial>>,
    mut bases: ResMut<Assets<MapImageMaterial>>,
    layers: Res<MapLayers>,
    launch: Option<Res<MapLaunch>>,
    kit: Res<UiKit>,
    husbandry: Option<Res<pbd_app::config::HusbandryConfig>>,
    assets: Option<Res<AssetServer>>,
) {
    let kit = &*kit;
    // A dropped pack's marker: the pack's own icon (`survival-mode` design 8).
    let bag_icon: Handle<Image> = assets
        .map(|a| a.load("items/ui/pack-bag.png"))
        .unwrap_or_default();
    // The legend's Herds row: each tameable species' name and colour.
    let herd_key: Vec<(Localized, Color)> = husbandry
        .as_deref()
        .map(|c| {
            super::map_herds::tameable(c.0.roster(pbd_core::fauna::HOME_BODY))
                .map(|sp| (sp.name(), super::map_herds::species_colour(sp)))
                .collect()
        })
        .unwrap_or_default();
    let base = bases.add(MapImageMaterial {
        image: Handle::default(),
        grey: grey_of(false),
    });
    let cloud = images.add(cube_image(TextureFormat::Rgba8Unorm));
    let overlay = images.add(cube_image(TextureFormat::Rgba8UnormSrgb));
    let material = materials.add(MapLiveMaterial {
        params: MapLiveParams::default(),
        cloud: cloud.clone(),
        overlay: overlay.clone(),
    });
    commands.insert_resource(MapLive {
        material: material.clone(),
        base: base.clone(),
        cloud,
        overlay,
        cloud_generation: 0,
        overlay_built: None,
        task: None,
    });
    let icons = MarkerIcons {
        arrow: images.add(arrow_icon()),
        craft: images.add(craft_icon()),
        pin: images.add(pin_icon()),
    };
    // The launch's choices, for a capture of a layer.
    let launch = launch.map(|l| l.clone()).unwrap_or_default();
    let mut choice = MapChoice {
        night: launch.night,
        clouds: launch.clouds,
        ..default()
    };
    if let Some(overlay) = launch.overlay {
        choice.overlay = MapOverlay::Weather(overlay);
    } else if let Some(name) = &launch.layer
        && let Some(index) = layers
            .rasters
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(name))
    {
        choice.overlay = MapOverlay::Layer(index);
    }
    commands.insert_resource(choice);
    let full = || Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: percent(100.0),
        height: percent(100.0),
        ..default()
    };
    let hidden = |node: Node| Node {
        display: Display::None,
        ..node
    };
    commands
        .spawn((
            MapRoot,
            Node {
                display: Display::None,
                ..full()
            },
            GlobalZIndex(9),
            Panel(Screen::Map),
            BackgroundColor(Color::srgb(0.03, 0.07, 0.13)),
        ))
        .with_children(|root| {
            root.spawn((
                MapCanvas,
                Node {
                    overflow: Overflow::clip(),
                    ..full()
                },
                Interaction::default(),
                FocusPolicy::Block,
            ))
            .with_children(|canvas| {
                for copy in -1..=1 {
                    canvas.spawn((BaseCopy(copy), MaterialNode(base.clone()), hidden(full())));
                }
                canvas.spawn((TileLayer, full(), FocusPolicy::Pass));
                for copy in -1..=1 {
                    canvas.spawn((LayerCopy(copy), ImageNode::default(), hidden(full())));
                }
                canvas.spawn((LiveNode, MaterialNode(material), full(), FocusPolicy::Pass));
                canvas.spawn((super::map_sites::SiteLayer, full(), FocusPolicy::Pass));
                canvas.spawn((super::map_herds::HerdLayer, full(), FocusPolicy::Pass));
                canvas
                    .spawn((MarkerLayer, full(), FocusPolicy::Pass))
                    .with_children(|markers| {
                        for k in 0..pbd_core::map::MARKS_MAX {
                            markers
                                .spawn((
                                    MapMarker::Mark(k),
                                    ImageNode::new(icons.pin.clone()),
                                    hidden(Node {
                                        position_type: PositionType::Absolute,
                                        width: px(16),
                                        height: px(16),
                                        ..default()
                                    }),
                                ))
                                .with_children(|pin| {
                                    // "W1" beside the pin's head (`waypoints`
                                    // decision 5).
                                    pin.spawn((
                                        MapPinLabel(k),
                                        KitText::new(Localized::empty(), ui_kit::LABEL)
                                            .outline(ui_kit::INK),
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: px(15),
                                            top: px(2),
                                            ..default()
                                        },
                                    ));
                                });
                        }
                        let lost =
                            (0..LOST_MARKERS).map(|k| (MapMarker::Lost(k), "jobs.lost_marker"));
                        let traders = (0..TRADER_MARKERS)
                            .map(|k| (MapMarker::Trader(k), "jobs.escort_marker"));
                        let parcels = (0..PARCEL_MARKERS)
                            .map(|k| (MapMarker::Parcel(k), "jobs.parcel_marker"));
                        let repairs = (0..REPAIR_MARKERS)
                            .map(|k| (MapMarker::Repair(k), "jobs.repair_marker"));
                        let rockfalls = (0..ROCKFALL_MARKERS)
                            .map(|k| (MapMarker::Rockfall(k), "jobs.rockfall_marker"));
                        for (marker, label) in lost
                            .chain(traders)
                            .chain(parcels)
                            .chain(repairs)
                            .chain(rockfalls)
                            .chain(std::iter::once((MapMarker::Giver, "jobs.giver_marker")))
                        {
                            markers
                                .spawn((
                                    marker,
                                    ImageNode::new(icons.pin.clone()),
                                    hidden(Node {
                                        position_type: PositionType::Absolute,
                                        width: px(16),
                                        height: px(16),
                                        ..default()
                                    }),
                                ))
                                .with_children(|pin| {
                                    pin.spawn((
                                        KitText::new(tr(label), ui_kit::LABEL).outline(ui_kit::INK),
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: px(15),
                                            top: px(2),
                                            ..default()
                                        },
                                    ));
                                });
                        }
                        markers.spawn((
                            MapMarker::Ship,
                            ImageNode::new(icons.craft.clone()),
                            hidden(Node {
                                position_type: PositionType::Absolute,
                                width: px(10),
                                height: px(10),
                                ..default()
                            }),
                        ));
                        markers.spawn((
                            MapMarker::Player,
                            ImageNode::new(icons.arrow.clone()),
                            hidden(Node {
                                position_type: PositionType::Absolute,
                                width: px(17),
                                height: px(17),
                                ..default()
                            }),
                        ));
                        // A dropped pack's marker over the player's arrow, so
                        // a bag at the feet is not hidden under it.
                        for k in 0..BAG_MARKERS {
                            markers.spawn((
                                MapMarker::Bag(k),
                                ImageNode::new(bag_icon.clone()),
                                hidden(Node {
                                    position_type: PositionType::Absolute,
                                    width: px(16),
                                    height: px(16),
                                    ..default()
                                }),
                            ));
                        }
                    });
            });
            // The map's frame at the window's edge: the stone moulding with
            // the rough-rock corner blocks, no face over the map
            // (`stone-and-wood-ui`, the Map tab).
            root.spawn((
                kit.nine(Set::Stone, "map-frame"),
                KitPiece("map-frame".into()),
                full(),
                FocusPolicy::Pass,
            ));
            legend(root, kit, &layers, &herd_key);
            root.spawn((
                kit.nine(Set::Stone, "tooltip"),
                KitPiece("tooltip".into()),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(24),
                    bottom: px(24),
                    padding: UiRect::new(px(6), px(6), px(4), px(4)),
                    ..default()
                },
            ))
            .with_children(|corner| {
                corner.spawn((
                    MapReadout,
                    Text::new(""),
                    TextFont {
                        font_size: 10.0,
                        ..default()
                    },
                    TextColor(ui_kit::TEXT),
                ));
            });
        });
    commands.insert_resource(icons);
}

fn legend(
    root: &mut ChildSpawnerCommands,
    kit: &UiKit,
    layers: &MapLayers,
    herd_key: &[(Localized, Color)],
) {
    let heading = |panel: &mut ChildSpawnerCommands, text: Localized| {
        panel.spawn((
            KitText::new(text, ui_kit::TITLE).shadow(ui_kit::INK),
            Node {
                margin: UiRect::top(px(3)),
                ..default()
            },
        ));
    };
    // Stone plaques; a chosen one stays pressed (`paint_legend`).
    let button = |row: &mut ChildSpawnerCommands, label: Localized, what: MapButton| {
        row.spawn((plaque(kit, Set::Stone, 30.0), what))
            .with_children(|b| {
                b.spawn(plaque_label(Set::Stone, label));
            });
    };
    let wrap = Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(2),
        row_gap: px(2),
        ..default()
    };
    // The drawer: an in-play sub-panel in the dressed-stone moulding, inside
    // the map frame's corner.
    root.spawn((
        kit.nine(Set::Stone, "frame"),
        KitPiece("frame".into()),
        Node {
            position_type: PositionType::Absolute,
            left: px(22),
            top: px(22),
            width: px(196),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            padding: UiRect::all(px(14)),
            ..default()
        },
        FocusPolicy::Block,
        Interaction::default(),
    ))
    .with_children(|panel| {
        menu::lintel(panel, kit, tr("map.title"));
        panel.spawn((
            Text::new(tr("map.help")),
            TextFont {
                font_size: 9.0,
                ..default()
            },
            TextColor(ui_kit::TEXT_DIM),
        ));
        heading(panel, tr("map.overlay"));
        panel.spawn(wrap.clone()).with_children(|row| {
            button(
                row,
                tr("map.the_planet"),
                MapButton::Overlay(MapOverlay::None),
            );
            for (index, layer) in layers.rasters.iter().enumerate() {
                button(
                    row,
                    tr(layer.name),
                    MapButton::Overlay(MapOverlay::Layer(index)),
                );
            }
        });
        heading(panel, tr("map.weather_at_hour"));
        panel.spawn(wrap.clone()).with_children(|row| {
            for overlay in Overlay::ALL {
                button(
                    row,
                    overlay.name(),
                    MapButton::Overlay(MapOverlay::Weather(overlay)),
                );
            }
            button(row, tr("map.show_on_globe"), MapButton::OnGlobe);
        });
        heading(panel, tr("map.on_the_map"));
        panel.spawn(wrap).with_children(|row| {
            button(row, tr("map.night_side"), MapButton::Night);
            button(row, tr("map.clouds_and_rain"), MapButton::Clouds);
            button(row, tr("map.herds"), MapButton::Herds);
            button(row, tr("town_plan.open"), MapButton::TownPlan);
        });
        // The Herds row: a swatch and a name for each tameable species, the
        // markers' own round dot with its rim.
        panel
            .spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(1),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                for (name, colour) in herd_key {
                    row.spawn(Node {
                        column_gap: px(3),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn((
                            Node {
                                width: px(super::map_herds::DOT_PX),
                                height: px(super::map_herds::DOT_PX),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BorderColor::all(super::map_herds::RIM),
                            BackgroundColor(*colour),
                        ));
                        line.spawn(key_text(name.clone()));
                    });
                }
            });
        panel.spawn((
            MapNote,
            Text::new(""),
            TextFont {
                font_size: 9.0,
                ..default()
            },
            TextColor(ui_kit::TEXT),
        ));
        panel.spawn((
            super::map_sites::SitesNote,
            Text::new(""),
            TextFont {
                font_size: 9.0,
                ..default()
            },
            TextColor(ui_kit::TEXT),
        ));
        panel.spawn((
            MapKey,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(1),
                ..default()
            },
        ));
    });
}

/// A line of the key's small text.
fn key_text(text: impl Into<String>) -> impl Bundle {
    (
        Text::new(text.into()),
        TextFont {
            font_size: 9.0,
            ..default()
        },
        TextColor(ui_kit::TEXT),
    )
}

/// The key's labels for a weather overlay's two ends and middle: the rain's
/// negative end is snow, as the mockup labels it.
fn ramp_labels(overlay: Overlay) -> [String; 3] {
    let (low, high) = overlay.range();
    let label = |v: f32| {
        let text = if v.abs() < 1.0 && v != 0.0 {
            format!("{v:.2}")
        } else {
            format!("{}", v.round())
        };
        if overlay == Overlay::Rain && v < 0.0 {
            tr_with("map.snow", &[("value", &text.trim_start_matches('-'))]).into()
        } else {
            text
        }
    };
    [label(low), label((low + high) / 2.0), label(high)]
}

/// Fill the colour key for the chosen overlay: a swatch and a share of the
/// land for each row of a layer's key, counted off the base once it is
/// built; a weather overlay's ramp as a bar with its range under it; nothing
/// for the planet.
pub fn paint_key(
    mut commands: Commands,
    choice: Res<MapChoice>,
    layers: Res<MapLayers>,
    raster: Res<MapRaster>,
    keys: Query<Entity, With<MapKey>>,
    // With the generator it was counted on: a load that switches the planet
    // replaces the base, and a base rebuilt within the frame never shows
    // this system an uncounted one (`bigger-biomes` decision 8).
    mut painted: Local<Option<(MapOverlay, bool, u32)>>,
    // By generator and layer: a world of another generator has other shares.
    mut shares: Local<HashMap<(u32, usize), Vec<f32>>>,
) {
    let generator = pbd_app::planet::generator_version();
    let counted = raster.base_texels.is_some();
    let now = (choice.overlay, counted, generator);
    if *painted == Some(now) {
        return;
    }
    let Ok(key) = keys.single() else {
        return;
    };
    *painted = Some(now);
    commands.entity(key).despawn_related::<Children>();
    match choice.overlay {
        MapOverlay::None => {}
        MapOverlay::Fish(_) | MapOverlay::Plant(_) => {
            let ([r, g, b, _], words) = if matches!(choice.overlay, MapOverlay::Plant(_)) {
                (super::plant_map::PLANT_MARK, tr("map.plant_key"))
            } else {
                (super::fish_map::MARK, tr("map.fish_key"))
            };
            commands.entity(key).with_children(|rows| {
                rows.spawn(Node {
                    column_gap: px(3),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|line| {
                    line.spawn((
                        Node {
                            width: px(7),
                            height: px(5),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.4)),
                        BackgroundColor(Color::srgb_u8(r, g, b)),
                    ));
                    line.spawn(key_text(words));
                });
            });
        }
        MapOverlay::Layer(index) => {
            let Some(layer) = layers.rasters.get(index) else {
                return;
            };
            let share = match (&raster.base_texels, shares.get(&(generator, index))) {
                (_, Some(done)) => Some(done.clone()),
                (Some(texels), None) => {
                    let (width, _) = raster::level_size(BASE);
                    let done = raster::layer_shares(layer, texels, width);
                    shares.insert((generator, index), done.clone());
                    Some(done)
                }
                (None, None) => None,
            };
            commands.entity(key).with_children(|rows| {
                for (row, (name, [r, g, b])) in layer.key.iter().enumerate() {
                    rows.spawn(Node {
                        column_gap: px(3),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn((
                            Node {
                                width: px(7),
                                height: px(5),
                                border: UiRect::all(px(1)),
                                ..default()
                            },
                            BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.4)),
                            BackgroundColor(Color::srgb_u8(*r, *g, *b)),
                        ));
                        line.spawn((
                            key_text(tr(name)),
                            Node {
                                width: px(90),
                                ..default()
                            },
                        ));
                        if let Some(share) = share.as_ref().and_then(|s| s.get(row)) {
                            line.spawn(key_text(format!("{:.0}%", share * 100.0)));
                        }
                    });
                }
            });
        }
        MapOverlay::Weather(overlay) => {
            let stops = RAMPS[overlay.ramp().index()]
                .iter()
                .map(|&[r, g, b]| ColorStop::auto(Color::srgb(r, g, b)))
                .collect();
            let [low, middle, high] = ramp_labels(overlay);
            commands.entity(key).with_children(|rows| {
                rows.spawn((
                    Node {
                        height: px(5),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BorderColor::all(ui_kit::WELL),
                    BackgroundGradient::from(LinearGradient::to_right(stops)),
                ));
                rows.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|line| {
                    line.spawn(key_text(low));
                    line.spawn(key_text(middle));
                    line.spawn(key_text(high));
                });
            });
        }
    }
}

/// The legend's clicks.
pub fn press(
    screen: Res<Screen>,
    buttons: Query<(&Interaction, &MapButton), Changed<Interaction>>,
    mut choice: ResMut<MapChoice>,
) {
    if *screen != Screen::Map {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *button {
            MapButton::Overlay(overlay) => {
                choice.overlay = if choice.overlay == overlay && overlay != MapOverlay::None {
                    MapOverlay::None
                } else {
                    overlay
                };
            }
            MapButton::Night => choice.night = !choice.night,
            MapButton::Clouds => choice.clouds = !choice.clouds,
            MapButton::OnGlobe => choice.on_globe = !choice.on_globe,
            MapButton::Herds => choice.herds = !choice.herds,
            MapButton::TownPlan => {}
        }
    }
}

/// Leaving the map clears a fish or plant overlay, so the map next opens
/// without it (`climate-and-fish-maps` design F4, `plant-guide` P4). Another overlay chosen replaces it
/// in `press`, as any overlay is replaced.
pub fn clear_fish(screen: Res<Screen>, mut choice: ResMut<MapChoice>) {
    if *screen != Screen::Map
        && matches!(choice.overlay, MapOverlay::Fish(_) | MapOverlay::Plant(_))
    {
        choice.overlay = MapOverlay::None;
    }
}

/// "Show on globe" sets the globe's overlay to the map's: one mode, set from
/// the legend (decision 6). Only a change to the switch or to the map's
/// weather overlay writes it, so the launch's `--overlay` and the pause
/// panel's row keep theirs until the map is asked.
pub fn to_globe(
    choice: Res<MapChoice>,
    mut mode: ResMut<OverlayMode>,
    mut last: Local<(bool, Option<Overlay>)>,
) {
    let now = (choice.on_globe, choice.overlay.weather());
    if now == *last {
        return;
    }
    let was_on = last.0;
    *last = now;
    if !now.0 && !was_on {
        return;
    }
    let want = if now.0 { now.1 } else { None };
    if mode.0 != want {
        mode.0 = want;
    }
}

/// The legend shows what is chosen.
pub fn paint_legend(
    choice: Res<MapChoice>,
    layers: Res<MapLayers>,
    mut buttons: Query<(&MapButton, &mut Plaque)>,
    mut notes: Query<&mut Text, With<MapNote>>,
    fauna: Option<Res<pbd_app::config::FaunaConfig>>,
    body: Option<Res<pbd_app::fish::Body>>,
) {
    if !choice.is_changed() {
        return;
    }
    for (button, mut plaque) in &mut buttons {
        let on = match *button {
            MapButton::Overlay(overlay) => choice.overlay == overlay,
            MapButton::Night => choice.night,
            MapButton::Clouds => choice.clouds,
            MapButton::OnGlobe => choice.on_globe,
            MapButton::Herds => choice.herds,
            MapButton::TownPlan => false,
        };
        if plaque.latched != on {
            plaque.latched = on;
        }
    }
    for mut text in &mut notes {
        text.0 = match choice.overlay {
            MapOverlay::None => tr("map.the_planet_note").into(),
            MapOverlay::Layer(index) => layers
                .rasters
                .get(index)
                .map_or(String::new(), |l| tr(l.note).into()),
            MapOverlay::Fish(species) => fauna
                .as_ref()
                .zip(body.as_ref())
                .and_then(|(f, b)| f.0.roster(&b.0).get(species as usize).map(|sp| sp.name()))
                .map_or(String::new(), |name| {
                    tr_with("map.fish_note", &[("species", &name)]).into()
                }),
            MapOverlay::Plant(crop) => pbd_core::farming::CROPS
                .get(crop as usize)
                .map(|row| row.name())
                .or_else(|| super::guide::wild_of(crop).map(|p| p.row().name()))
                .map_or(String::new(), |name| {
                    tr_with("map.plant_note", &[("crop", &name)]).into()
                }),
            MapOverlay::Weather(overlay) => {
                let (low, high) = overlay.range();
                tr_with(
                    "map.weather_note",
                    &[
                        ("overlay", &overlay.name()),
                        ("low", &low),
                        ("high", &high),
                        ("unit", &overlay.unit()),
                    ],
                )
                .into()
            }
        };
    }
}

/// Pan, zoom and find me, while the map is open.
#[allow(clippy::too_many_arguments)]
pub fn steer(
    screen: Res<Screen>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    canvas: Query<&Interaction, With<MapCanvas>>,
    mut view: ResMut<MapView>,
    mut dragging: Local<Option<Vec2>>,
    player: PlayerPlace,
) {
    if *screen != Screen::Map {
        wheel.clear();
        *dragging = None;
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let pointer = window.cursor_position();
    let over_map = canvas.iter().any(|i| *i != Interaction::None);
    let mut next = view.clamped(size);
    for event in wheel.read() {
        let steps = match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 40.0,
        };
        if over_map {
            let at = pointer.unwrap_or(size / 2.0);
            next = next.zoom_about(at, size, 1.25f32.powf(steps));
        }
    }
    if mouse.just_pressed(MouseButton::Left) && over_map {
        *dragging = pointer;
    }
    if !mouse.pressed(MouseButton::Left) {
        *dragging = None;
    }
    if let (Some(from), Some(to)) = (*dragging, pointer) {
        // The map follows the pointer: what was under it stays under it.
        let d = to - from;
        next.centre -= Vec2::new(d.x / next.px_per_turn, -d.y / (next.px_per_turn / 2.0));
        next = next.clamped(size);
        *dragging = Some(to);
    }
    if keys.just_pressed(KeyCode::Home)
        && let Some(at) = player.get()
    {
        next.centre = geo::project(at);
        next = next.clamped(size);
    }
    if next != *view {
        *view = next;
    }
}

/// Keep the base, the tiles and the chosen layer built for the view.
#[allow(clippy::too_many_arguments)]
pub fn keep_raster(
    screen: Res<Screen>,
    sun: Res<Sun>,
    view: Res<MapView>,
    choice: Res<MapChoice>,
    layers: Res<MapLayers>,
    windows: Query<&Window, With<PrimaryWindow>>,
    save: Option<Res<WorldSave>>,
    mut raster: ResMut<MapRaster>,
    mut images: ResMut<Assets<Image>>,
) {
    // The guide's range thumbnails are drawn over the base too
    // (`climate-and-fish-maps` design F3), so it is built for either.
    if !matches!(*screen, Screen::Map | Screen::Guide) {
        return;
    }
    let in_place = !sun.running;
    let palette = raster
        .palette
        .get_or_insert_with(|| {
            Arc::new(Palette::load(&raster::tileset_dir()).unwrap_or_else(|e| panic!("{e}")))
        })
        .clone();
    // The base: read from the world's cache, or built and cached.
    if raster.base.is_none() {
        if raster.building.is_none() {
            let dir = save
                .as_ref()
                .and_then(|s| s.slot().map(|slot| s.root().join(&slot.id)));
            let palette = palette.clone();
            // The generator as the job starts, config and version together:
            // a switch before it lands drops the raster and this job with it.
            let cfg = *terrain_config();
            let generator = pbd_app::planet::generator_version();
            let job = move || {
                let cached = dir
                    .as_ref()
                    .and_then(|d| raster::load_base(d, cfg.seed, generator, &cfg));
                let fresh = cached.is_none();
                let texels = cached.unwrap_or_else(|| raster::build_base(&cfg));
                if fresh
                    && let Some(d) = &dir
                    && let Err(error) = raster::save_base(d, cfg.seed, generator, &texels)
                {
                    warn!("the map's base could not be cached: {error}");
                }
                let (w, h) = raster::level_size(BASE);
                let rgba =
                    raster::colour_block(&raster::bordered(&texels, w, h), BASE, 0, w, h, &palette);
                (texels, rgba, fresh)
            };
            if in_place {
                let (texels, rgba, fresh) = job();
                raster.built_fresh = fresh;
                raster.base_texels = Some(Arc::new(texels));
                let (w, h) = raster::level_size(BASE);
                raster.base = Some(images.add(map_image(w, h, rgba)));
            } else {
                raster.building = Some(AsyncComputeTaskPool::get().spawn(async move {
                    let started = std::time::Instant::now();
                    let (texels, rgba, fresh) = job();
                    info!(
                        "the map's base: {} in {:.1} s",
                        if fresh {
                            "built"
                        } else {
                            "read from the cache"
                        },
                        started.elapsed().as_secs_f32()
                    );
                    (texels, rgba)
                }));
            }
        } else if let Some(task) = raster.building.as_mut()
            && let Some((texels, rgba)) = block_on(future::poll_once(task))
        {
            raster.building = None;
            raster.base_texels = Some(Arc::new(texels));
            let (w, h) = raster::level_size(BASE);
            raster.base = Some(images.add(map_image(w, h, rgba)));
        }
    }
    // The chosen raster layer, painted from the base's texels once.
    if let MapOverlay::Layer(index) = choice.overlay
        && !raster.layers.contains_key(&index)
        && let (Some(texels), Some(layer)) = (raster.base_texels.clone(), layers.rasters.get(index))
    {
        let (w, h) = raster::level_size(BASE);
        let image = images.add(map_image(w, h, raster::paint_layer(layer, &texels)));
        raster.layers.insert(index, image);
    }
    // The tiles the view needs, at the level it needs.
    let level = view.level();
    if level == BASE || *screen != Screen::Map {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    for key in wanted_tiles(*view, size, level)
        .into_iter()
        .map(|(key, _)| key)
    {
        if raster.tiles.contains(key) || raster.pending.contains_key(&key) {
            continue;
        }
        if in_place {
            let rgba = key.build(terrain_config(), &palette);
            let image = images.add(map_image(TILE, TILE, rgba));
            for (_, gone) in raster.tiles.insert(key, image) {
                images.remove(&gone);
            }
        } else if raster.pending.len() < TILES_BUILDING {
            let palette = palette.clone();
            raster.pending.insert(
                key,
                AsyncComputeTaskPool::get()
                    .spawn(async move { (key, key.build(terrain_config(), &palette)) }),
            );
        }
    }
    let mut done = Vec::new();
    for (key, task) in raster.pending.iter_mut() {
        if let Some(built) = block_on(future::poll_once(task)) {
            done.push((*key, built.1));
        }
    }
    for (key, rgba) in done {
        raster.pending.remove(&key);
        let image = images.add(map_image(TILE, TILE, rgba));
        for (_, gone) in raster.tiles.insert(key, image) {
            images.remove(&gone);
        }
    }
}

/// The tiles of `level` a view shows, each with the unwrapped column it is
/// drawn at, nearest the centre first.
pub fn wanted_tiles(view: MapView, size: Vec2, level: usize) -> Vec<(TileKey, i32)> {
    let (width, height) = raster::level_size(level);
    let across = (width / TILE) as i32;
    let down = (height / TILE) as i32;
    let span = view.span(size);
    let per_u = width as f32 / TILE as f32;
    let per_v = height as f32 / TILE as f32;
    let (u0, u1) = (view.centre.x - span.x / 2.0, view.centre.x + span.x / 2.0);
    let (v0, v1) = (view.centre.y - span.y / 2.0, view.centre.y + span.y / 2.0);
    let (c0, c1) = ((u0 * per_u).floor() as i32, (u1 * per_u).floor() as i32);
    let (r0, r1) = (
        ((v0 * per_v).floor() as i32).max(0),
        ((v1 * per_v).floor() as i32).min(down - 1),
    );
    let middle = Vec2::new(view.centre.x * per_u, view.centre.y * per_v);
    let mut tiles = Vec::new();
    for row in r0..=r1 {
        for column in c0..=c1 {
            tiles.push((
                TileKey {
                    level: level as u8,
                    x: column.rem_euclid(across) as u16,
                    y: row as u16,
                },
                column,
            ));
        }
    }
    tiles.sort_by(|a, b| {
        let d = |t: &(TileKey, i32)| {
            Vec2::new(t.1 as f32 + 0.5, f32::from(t.0.y) + 0.5).distance_squared(middle)
        };
        d(a).total_cmp(&d(b))
    });
    tiles
}

/// Put a node at a rectangle in window pixels. The map lays itself out in
/// the window's own pixels; a node is in native UI pixels, `s` of them to
/// one (`ui_kit`'s whole-number UI scale).
fn place(node: &mut Node, s: f32, left: f32, top: f32, width: f32, height: f32) {
    node.left = px(left / s);
    node.top = px(top / s);
    node.width = px(width / s);
    node.height = px(height / s);
    node.position_type = PositionType::Absolute;
}

/// The tiles on screen, apart from the base's and the layer's copies.
type TileQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static TileNode,
        &'static MaterialNode<MapImageMaterial>,
        &'static mut Node,
    ),
    (Without<BaseCopy>, Without<LayerCopy>),
>;

/// Set a map image's picture and greying, touching the asset only when one
/// of them changes, so an unchanged frame uploads nothing.
fn set_image(
    materials: &mut Assets<MapImageMaterial>,
    handle: &Handle<MapImageMaterial>,
    image: &Handle<Image>,
    grey: Vec4,
) {
    let stale = materials
        .get(handle)
        .is_some_and(|m| m.image != *image || m.grey != grey);
    if stale && let Some(material) = materials.get_mut(handle) {
        material.image = image.clone();
        material.grey = grey;
    }
}

/// Place the base, the tiles and the chosen layer for the view, and grey the
/// base and tiles out while an overlay shows (decision 11).
#[allow(clippy::too_many_arguments)]
pub fn lay_out(
    mut commands: Commands,
    screen: Res<Screen>,
    view: Res<MapView>,
    choice: Res<MapChoice>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut raster: ResMut<MapRaster>,
    live: Res<MapLive>,
    mut images: ResMut<Assets<MapImageMaterial>>,
    mut bases: Query<(&BaseCopy, &mut Node), Without<LayerCopy>>,
    mut copies: Query<(&LayerCopy, &mut ImageNode, &mut Node), Without<BaseCopy>>,
    tile_layer: Query<Entity, With<TileLayer>>,
    mut tiles: TileQuery,
    ui_scale: Option<Res<UiScale>>,
    fish: Option<Res<super::fish_map::FishMaps>>,
    plants: Option<Res<super::plant_map::PlantMaps>>,
) {
    if *screen != Screen::Map {
        return;
    }
    let s = ui_scale.map_or(1.0, |u| u.0.max(1e-3));
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let view = view.clamped(size);
    let (w, h) = (view.px_per_turn, view.px_per_turn / 2.0);
    // Where map position (u, 0) is on screen: the copy of the map a whole
    // turn either side of the one under the centre is `u` plus or minus 1.
    let x_of = |u: f32| size.x / 2.0 + (u - view.centre.x) * w;
    // Compass north up: the whole map's top is its last row, v = 1, and every
    // image is drawn turned top to bottom (`compass-bar` decision 7).
    let top = view.row_on_screen(1.0, size);
    let grey = grey_of(choice.overlay != MapOverlay::None);
    if let Some(base) = &raster.base {
        set_image(&mut images, &live.base, base, grey);
        for (copy, mut node) in &mut bases {
            node.display = Display::Flex;
            place(&mut node, s, x_of(copy.0 as f32), top, w, h);
        }
    }
    let layer = match choice.overlay {
        MapOverlay::Layer(index) => raster.layers.get(&index).cloned(),
        MapOverlay::Fish(species) => fish.as_ref().and_then(|f| f.mask(species)),
        MapOverlay::Plant(crop) => plants.as_ref().and_then(|p| p.mask(crop)),
        _ => None,
    };
    for (copy, mut image, mut node) in &mut copies {
        match &layer {
            Some(handle) => {
                image.image = handle.clone();
                // A raster's first row is the frame's +Y pole, the compass's
                // south: drawn turned, as the base is.
                image.flip_y = true;
                node.display = Display::Flex;
                place(&mut node, s, x_of(copy.0 as f32), top, w, h);
            }
            None => node.display = Display::None,
        }
    }
    // The finer tiles: one node for each wanted tile that is built.
    let level = view.level();
    let wanted = if level == BASE {
        Vec::new()
    } else {
        wanted_tiles(view, size, level)
    };
    let (lw, lh) = raster::level_size(level);
    let side_x = TILE as f32 / lw as f32 * view.px_per_turn;
    let side_y = TILE as f32 / lh as f32 * view.px_per_turn / 2.0;
    let mut shown: HashMap<(TileKey, i32), Entity> = HashMap::new();
    for (entity, tile, _, _) in &tiles {
        if wanted.contains(&(tile.key, tile.column))
            && !shown.contains_key(&(tile.key, tile.column))
        {
            shown.insert((tile.key, tile.column), entity);
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Ok(parent) = tile_layer.single() else {
        return;
    };
    for (key, column) in wanted {
        let Some(handle) = raster.tiles.get(key).cloned() else {
            continue;
        };
        // Half a pixel over each edge, so rounding never leaves a hairline
        // of the base between two tiles.
        let at_left = x_of(column as f32 * TILE as f32 / lw as f32);
        let at_top = view.row_on_screen((f32::from(key.y) + 1.0) * TILE as f32 / lh as f32, size);
        match shown.get(&(key, column)) {
            Some(&entity) => {
                if let Ok((_, _, material, mut node)) = tiles.get_mut(entity) {
                    set_image(&mut images, &material.0, &handle, grey);
                    place(
                        &mut node,
                        s,
                        at_left - 0.5,
                        at_top - 0.5,
                        side_x + 1.0,
                        side_y + 1.0,
                    );
                }
            }
            None => {
                let mut node = Node::default();
                place(
                    &mut node,
                    s,
                    at_left - 0.5,
                    at_top - 0.5,
                    side_x + 1.0,
                    side_y + 1.0,
                );
                let material = images.add(MapImageMaterial {
                    image: handle,
                    grey,
                });
                let child = commands
                    .spawn((
                        TileNode { key, column },
                        MaterialNode(material),
                        node,
                        FocusPolicy::Pass,
                    ))
                    .id();
                commands.entity(parent).add_child(child);
            }
        }
    }
}

/// Keep the live layers' cubes and uniform in step with the weather, the
/// clock and the view, only while the map is open.
#[allow(clippy::too_many_arguments)]
pub fn live(
    screen: Res<Screen>,
    view: Res<MapView>,
    choice: Res<MapChoice>,
    sun: Res<Sun>,
    air: Option<Res<Air>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut live: ResMut<MapLive>,
    mut materials: ResMut<Assets<MapLiveMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if *screen != Screen::Map {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let view = view.clamped(size);
    let span = view.span(size);
    let want = choice.overlay.weather();
    if let Some(air) = air.as_ref() {
        // The clouds, from the same maps the globe draws.
        if choice.clouds && live.cloud_generation != air.generation {
            live.cloud_generation = air.generation;
            if let Some(image) = images.get_mut(&live.cloud) {
                image.data = Some(cloud_bytes(&air.maps));
            }
        }
        // The overlay, coloured from the same texels the globe's overlay is.
        if let Some(task) = live.task.as_mut()
            && let Some((generation, overlay, bytes)) = block_on(future::poll_once(task))
        {
            live.task = None;
            live.overlay_built = Some((generation, overlay));
            if let Some(image) = images.get_mut(&live.overlay) {
                image.data = Some(bytes);
            }
        }
        if let Some(overlay) = want
            && live.overlay_built != Some((air.generation, overlay))
            && live.task.is_none()
        {
            let atmosphere = air.now.clone();
            let generation = air.generation;
            let opacity = MAP_OVERLAY_OPACITY;
            let job = move || {
                overlay_texels(&atmosphere, overlay)
                    .into_iter()
                    .flat_map(|t| overlay_rgba(overlay, t, opacity))
                    .collect::<Vec<u8>>()
            };
            if air.in_place {
                let bytes = job();
                live.overlay_built = Some((generation, overlay));
                if let Some(image) = images.get_mut(&live.overlay) {
                    image.data = Some(bytes);
                }
            } else {
                live.task = Some(
                    AsyncComputeTaskPool::get().spawn(async move { (generation, overlay, job()) }),
                );
            }
        }
    }
    let overlay_ready = want.is_some() && live.overlay_built.map(|(_, o)| o) == want;
    let sun_dir = sun.clock.sun();
    // Under an overlay the live clouds are not drawn and the night is only a
    // hint, as the mockup's `draw()` has it (decision 11): an overlay is data,
    // and cloud or night laid over it would hide what it says.
    let data = choice.overlay != MapOverlay::None;
    let night = match (choice.night, data) {
        (false, _) => 0.0,
        (true, false) => 1.0,
        (true, true) => NIGHT_UNDER_OVERLAY,
    };
    if let Some(material) = materials.get_mut(&live.material) {
        material.params = MapLiveParams {
            view: Vec4::new(view.centre.x, view.centre.y, span.x, span.y),
            sun: sun_dir.extend(night),
            layers: Vec4::new(
                if choice.clouds && !data { 1.0 } else { 0.0 },
                if overlay_ready { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ),
        };
    }
}

/// The markers and the readout.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn markers(
    mut commands: Commands,
    screen: Res<Screen>,
    view: Res<MapView>,
    icons: Res<MarkerIcons>,
    windows: Query<&Window, With<PrimaryWindow>>,
    player: PlayerPlace,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    ship: Query<&Position, With<PilotShip>>,
    crafts: Query<(Entity, &Vehicle)>,
    layer: Query<Entity, With<MarkerLayer>>,
    mut marks: Query<(Entity, &MapMarker, &mut Node, &mut UiTransform)>,
    mut readout: Query<&mut Text, With<MapReadout>>,
    mut labels: Query<(&MapPinLabel, &mut KitText)>,
    ui_scale: Option<Res<UiScale>>,
    (save, eco, towns, eco_cfg, folk): (
        Option<Res<WorldSave>>,
        Option<Res<pbd_app::economy::Economy>>,
        Option<Res<pbd_app::towns::Towns>>,
        Option<Res<pbd_app::economy::EconomyConfig>>,
        Option<Res<pbd_app::townsfolk::Townsfolk>>,
    ),
) {
    if *screen != Screen::Map {
        return;
    }
    let s = ui_scale.map_or(1.0, |u| u.0.max(1e-3));
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let view = view.clamped(size);
    let origin = player.origin();
    let player = player.get();
    let view_of = cameras
        .iter()
        .find(|(camera, _)| camera.is_active)
        .map(|(_, t)| (t.forward().as_vec3(), t.up().as_vec3()));
    let ship_at = ship.iter().next().map(|p| origin.query_point(p.0));
    let waypoints = save.as_deref().map(marks_of).unwrap_or_default();
    let (lost, traders) = match (eco.as_deref(), save.as_deref()) {
        (Some(eco), Some(save)) => (
            pbd_app::economy::special::lost_directions(eco, save),
            pbd_app::economy::road_jobs::escort_directions(eco, save),
        ),
        _ => (Vec::new(), Vec::new()),
    };
    let parcels = match (eco.as_deref(), towns.as_deref()) {
        (Some(eco), Some(towns)) => pbd_app::economy::parcel_directions(eco, towns),
        _ => Vec::new(),
    };
    let (repairs, rockfalls) = match (eco.as_deref(), save.as_deref()) {
        (Some(eco), Some(save)) => (
            towns
                .as_deref()
                .map(|t| pbd_app::economy::special::repair_directions(eco, save, t))
                .unwrap_or_default(),
            pbd_app::economy::road_jobs::rockfall_directions(eco, save),
        ),
        _ => (Vec::new(), Vec::new()),
    };
    let giver: Option<Vec3> = match (
        eco_cfg.as_deref(),
        folk.as_deref(),
        towns.as_deref(),
        player,
    ) {
        (Some(cfg), Some(folk), Some(towns), Some(at)) => pbd_app::economy::near_giver(
            cfg,
            folk,
            towns,
            at.normalize_or(Vec3::Y),
            super::compass_bar::GIVER_NEAR_M,
        ),
        _ => None,
    };
    // The dropped packs, newest first, as planet points.
    let bags: Vec<Vec3> = save
        .as_deref()
        .map(|save| {
            let mut all = pbd_app::survival::bags(save);
            all.sort_by_key(|b| std::cmp::Reverse(b.0));
            all.into_iter()
                .map(|(_, bag)| bag.at.pos.as_vec3())
                .collect()
        })
        .unwrap_or_default();
    for (label, mut text) in &mut labels {
        let want = waypoints
            .get(label.0)
            .map(|m| m.label())
            .unwrap_or_default();
        if text.text != want {
            text.text = want;
        }
    }
    let mut seen_crafts = Vec::new();
    for (entity, mark, mut node, mut turn) in &mut marks {
        let (at, heading) = match *mark {
            MapMarker::Player => match player {
                // The arrow points where a step forward goes ON THE MAP: the
                // compass heading, steady when looking down as the bar's is,
                // leaned by the map's east-west stretch (`compass-bar`
                // decision 7a, the eight-wind calibration).
                Some(up) => (
                    Some(up),
                    view_of
                        .and_then(|(f, u)| pbd_app::compass::view_heading(up, f, u))
                        .map(|h| geo::map_heading(up, h)),
                ),
                None => (None, None),
            },
            MapMarker::Ship => (ship_at, None),
            MapMarker::Mark(k) => (
                waypoints
                    .get(k)
                    .map(|m| m.direction() * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Lost(k) => (
                lost.get(k).map(|d| *d * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Trader(k) => (
                traders
                    .get(k)
                    .map(|d| *d * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Parcel(k) => (
                parcels
                    .get(k)
                    .map(|d| *d * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Repair(k) => (
                repairs
                    .get(k)
                    .map(|d| *d * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Rockfall(k) => (
                rockfalls
                    .get(k)
                    .map(|d| *d * pbd_app::planet::planet_radius()),
                None,
            ),
            MapMarker::Giver => (giver.map(|d| d * pbd_app::planet::planet_radius()), None),
            MapMarker::Bag(k) => (bags.get(k).copied(), None),
            MapMarker::Craft(craft) => {
                seen_crafts.push(craft);
                match crafts.get(craft) {
                    Ok((_, vehicle)) => (Some(vehicle.craft.body.position.as_vec3()), None),
                    Err(_) => {
                        commands.entity(entity).despawn();
                        continue;
                    }
                }
            }
        };
        let Some(at) = at else {
            node.display = Display::None;
            continue;
        };
        let pixel = view.to_screen(geo::project(at), size);
        let (w, h) = match (node.width, node.height) {
            (Val::Px(w), Val::Px(h)) => (w, h),
            _ => (20.0, 20.0),
        };
        node.left = px(pixel.x / s - w / 2.0);
        // A pin stands on its point; the rest are centred on their place.
        let rise = if matches!(
            *mark,
            MapMarker::Mark(_)
                | MapMarker::Lost(_)
                | MapMarker::Trader(_)
                | MapMarker::Parcel(_)
                | MapMarker::Repair(_)
                | MapMarker::Rockfall(_)
                | MapMarker::Giver
                | MapMarker::Bag(_)
        ) {
            h / 2.0
        } else {
            0.0
        };
        node.top = px(pixel.y / s - h / 2.0 - rise);
        node.display = Display::Flex;
        if let Some(heading) = heading {
            turn.rotation = Rot2::radians(heading);
        }
    }
    if let Ok(parent) = layer.single() {
        for (entity, _) in &crafts {
            if !seen_crafts.contains(&entity) {
                let child = commands
                    .spawn((
                        MapMarker::Craft(entity),
                        ImageNode::new(icons.craft.clone()),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(8),
                            height: px(8),
                            display: Display::None,
                            ..default()
                        },
                    ))
                    .id();
                commands.entity(parent).add_child(child);
            }
        }
    }
    if let Ok(mut text) = readout.single_mut() {
        let under = window
            .cursor_position()
            .map(|p| view.to_map(p, size))
            .filter(|uv| (0.0..=1.0).contains(&uv.y))
            .map(|uv| geo::compass_lat_lon(geo::unproject(uv)).degrees());
        let place = |(lat, lon): (f32, f32)| {
            tr_with(
                "map.lat_lon",
                &[
                    ("lat", &format!("{:.2}", lat.abs())),
                    (
                        "ns",
                        &if lat >= 0.0 {
                            tr("map.north")
                        } else {
                            tr("map.south")
                        },
                    ),
                    ("lon", &format!("{:.2}", lon.abs())),
                    (
                        "ew",
                        &if lon >= 0.0 {
                            tr("map.east")
                        } else {
                            tr("map.west")
                        },
                    ),
                ],
            )
        };
        let scale = tr_with(
            "map.scale",
            &[("metres", &format!("{:.1}", view.metres_per_pixel()))],
        );
        let mut line: String = scale.to_string();
        if let Some(at) = under {
            line = tr_with("map.under", &[("place", &place(at)), ("scale", &scale)]).into();
        } else if let Some(p) = player {
            let you = place(geo::compass_lat_lon(p).degrees());
            line = tr_with("map.you", &[("place", &you), ("scale", &scale)]).into();
        }
        text.0 = line;
    }
}

/// The launch's view: `--map-mpp`, and `--map-at` or the player. A launch's
/// first frames have the ship but not yet the walker, so the view follows the
/// player until the walker is out, or for half a second in a ship.
pub fn first_view(
    launch: Res<MapLaunch>,
    mut view: ResMut<MapView>,
    player: PlayerPlace,
    mut frames: Local<u32>,
    screen: Res<Screen>,
) {
    if *frames > 30 || *screen != Screen::Map {
        return;
    }
    *frames += 1;
    let centre = match launch.at {
        Some((lat, lon)) => Some(geo::direction(LatLon {
            lat: lat.to_radians(),
            lon: lon.to_radians(),
        })),
        None => player.get(),
    };
    let Some(centre) = centre else {
        return;
    };
    if player.walking() || launch.at.is_some() {
        *frames = u32::MAX;
    }
    view.centre = geo::project(centre);
    if let Some(metres) = launch.metres_per_pixel {
        *view = MapView::at_metres_per_pixel(view.centre, metres);
    }
}

/// `loading-screen` decision 7: the map is built hidden, so its two UI
/// materials and the overlay key's gradient bar were first drawn, and their
/// pipelines made, the first time the map opened in play (`LATE_PIPELINE
/// ui_material_pipeline` twice and `ui_gradient_pipeline`). While the world
/// warms, one pixel of each is shown under the loading screen, tagged as a
/// prewarm proxy so it goes at `READY`.
fn warm(mut commands: Commands, live: Option<Res<MapLive>>, mut done: Local<bool>) {
    let Some(live) = live else {
        return;
    };
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let pixel = || Node {
        position_type: PositionType::Absolute,
        width: px(1),
        height: px(1),
        ..default()
    };
    use pbd_app::loading::PrewarmProxy;
    commands.spawn((PrewarmProxy, pixel(), MaterialNode(live.material.clone())));
    commands.spawn((PrewarmProxy, pixel(), MaterialNode(live.base.clone())));
    let stops = RAMPS[0]
        .iter()
        .map(|&[r, g, b]| ColorStop::auto(Color::srgb(r, g, b)))
        .collect();
    commands.spawn((
        PrewarmProxy,
        pixel(),
        BackgroundGradient::from(LinearGradient::to_right(stops)),
    ));
}

/// The map's plugin: its material, its resources and its systems.
pub struct MapScreenPlugin;

impl Plugin for MapScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<MapLiveMaterial>::default())
            .add_plugins(UiMaterialPlugin::<MapImageMaterial>::default())
            .init_resource::<MapView>()
            .init_resource::<MapRaster>()
            .init_resource::<super::fish_map::FishMaps>()
            .init_resource::<super::plant_map::PlantMaps>()
            .init_resource::<MapLayers>()
            .init_resource::<MapLaunch>()
            .init_resource::<super::map_sites::DrawnSites>()
            .init_resource::<super::map_herds::MapHerds>()
            .add_systems(PreStartup, |mut layers: ResMut<MapLayers>| {
                layers.add(biomes_layer());
                layers.add(places_layer());
            })
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                warm.run_if(resource_exists::<pbd_app::loading::Warming>),
            )
            .add_systems(
                Update,
                (
                    clear_fish,
                    first_view,
                    steer,
                    mark,
                    launch_mark,
                    press,
                    to_globe,
                    paint_legend,
                    keep_raster,
                    super::fish_map::keep,
                    super::plant_map::keep,
                    paint_key,
                    lay_out,
                    live,
                    super::map_sites::draw_sites,
                    super::map_herds::find_herds,
                    super::map_herds::draw_herds,
                    markers,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1440.0, 900.0);

    /// A right click adds a waypoint under the pointer, with how far the
    /// player stood from it; a fifth drops the oldest; a click on a pin's
    /// head removes it (`starter-missions` G3, owner 2026-11-16).
    #[test]
    fn right_clicks_add_waypoints_and_a_click_removes_one() {
        let view = MapView::at_metres_per_pixel(Vec2::new(0.5, 0.5), 2.0).clamped(SCREEN);
        let player = geo::unproject(view.to_map(SCREEN / 2.0, SCREEN)) * planet_radius();
        let right = SCREEN / 2.0 + Vec2::new(120.0, 0.0);
        let one = mark_click(&view, SCREEN, right, &[], Some(player));
        assert_eq!(one.len(), 1);
        let under = geo::unproject(view.to_map(right, SCREEN));
        assert!(one[0].direction().distance(under) < 1e-5);
        // 120 px at 2 m a pixel, along the equator.
        assert!(
            (one[0].set_from_m - 240.0).abs() < 3.0,
            "{}",
            one[0].set_from_m
        );
        let mut marks = one.clone();
        for k in 1..5 {
            let at = SCREEN / 2.0 + Vec2::new(-200.0 + 60.0 * k as f32, -100.0);
            marks = mark_click(&view, SCREEN, at, &marks, Some(player));
        }
        assert_eq!(marks.len(), pbd_core::map::MARKS_MAX);
        assert!(!marks.contains(&one[0]), "the fifth dropped the first");
        // A click on the second pin's head removes it, and only it.
        let second = view.to_screen(geo::project(marks[1].direction()), SCREEN);
        let on_head = second - Vec2::new(0.0, PIN_HEAD_PX - 3.0);
        let left = mark_removed(&view, SCREEN, on_head, &marks).unwrap();
        assert_eq!(left.len(), 3);
        assert!(!left.contains(&marks[1]));
        assert_eq!(
            mark_click(&view, SCREEN, on_head, &marks, Some(player)),
            left
        );
        // Off every pin a left click removes nothing.
        assert_eq!(mark_removed(&view, SCREEN, SCREEN / 2.0, &marks), None);
    }

    /// The waypoints are a `map-mark` record: stored, read back, emptied.
    #[test]
    fn the_waypoints_are_a_saved_record() {
        let mut save = WorldSave::memory_only();
        assert!(marks_of(&save).is_empty());
        let mark = pbd_core::map::Mark::set(Vec3::X, Vec3::Y, planet_radius()).unwrap();
        assert!(store_marks(&mut save, &[mark, mark]));
        let read = marks_of(&save);
        assert_eq!(read.iter().map(|m| m.number).collect::<Vec<_>>(), [1, 2]);
        assert!(store_marks(&mut save, &[]));
        assert!(marks_of(&save).is_empty());
    }

    /// Place W1 and W2, remove W1, reopen the world: W2 is there, at the
    /// same place, still W2, and a new one is W1 (`waypoints`, "Survives a
    /// reload").
    #[test]
    fn a_waypoint_keeps_its_number_through_a_reload() {
        use pbd_app::saves::{create, list};
        let dir = std::env::temp_dir().join(format!(
            "pbd-waypoints-{}-{}",
            std::process::id(),
            pbd_app::saves::now_unix_s()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let slot = create(&dir, "Marks", 5).unwrap();
        let at =
            |x: f32| pbd_core::map::Mark::set(Vec3::new(x, 1.0, 0.0), Vec3::Y, planet_radius());
        {
            let mut save = WorldSave::open(dir.clone(), slot);
            let mut marks = Vec::new();
            pbd_core::map::add_mark(&mut marks, at(0.1).unwrap());
            pbd_core::map::add_mark(&mut marks, at(0.2).unwrap());
            assert!(store_marks(&mut save, &marks));
            marks.remove(0);
            assert!(store_marks(&mut save, &marks));
            save.drain();
        }
        let save = WorldSave::open(dir.clone(), list(&dir)[0].clone());
        let back = marks_of(&save);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].label(), "W2");
        assert_eq!(back[0].at, at(0.2).unwrap().at);
        let mut next = back.clone();
        pbd_core::map::add_mark(&mut next, at(0.3).unwrap());
        assert_eq!(next[1].label(), "W1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Zoomed all the way out the whole planet is on screen; zoomed all the
    /// way in a cell is more than a pixel (the spec's two scenarios).
    #[test]
    fn the_map_shows_the_planet_and_zooms_to_the_cell() {
        let out = MapView {
            centre: Vec2::new(0.3, 0.2),
            px_per_turn: 1.0,
        }
        .clamped(SCREEN);
        assert!(out.px_per_turn <= SCREEN.x && out.px_per_turn / 2.0 <= SCREEN.y);
        assert_eq!(out.centre.y, 0.5, "both poles on screen");
        let span = out.span(SCREEN);
        assert!(span.x >= 1.0 && span.y >= 1.0, "{span}");
        let near = MapView {
            centre: Vec2::splat(0.5),
            px_per_turn: 1e9,
        }
        .clamped(SCREEN);
        let cell_px = 2.833 / near.metres_per_pixel();
        assert!(cell_px >= 1.0, "a cell is {cell_px} pixels");
        assert_eq!(near.level(), LEVELS.len() - 1);
    }

    /// Zooming about a pixel keeps the place under it, and a screen pixel
    /// goes to the map and back.
    #[test]
    fn zooming_keeps_the_place_under_the_pointer() {
        let view = MapView {
            centre: Vec2::new(0.42, 0.37),
            px_per_turn: 20_000.0,
        };
        let at = Vec2::new(300.0, 700.0);
        let under = view.to_map(at, SCREEN);
        let zoomed = view.zoom_about(at, SCREEN, 1.7);
        assert!(zoomed.to_map(at, SCREEN).distance(under) < 1e-5);
        assert!(view.to_screen(under, SCREEN).distance(at) < 1e-2);
        // Across the antimeridian: a place just east of it, seen from just
        // west, lands to the right of the centre, not a whole turn away.
        let west = MapView {
            centre: Vec2::new(0.999, 0.5),
            px_per_turn: 20_000.0,
        };
        let east = west.to_screen(Vec2::new(0.001, 0.5), SCREEN);
        assert!(
            east.x > SCREEN.x / 2.0 && east.x < SCREEN.x / 2.0 + 60.0,
            "{east}"
        );
    }

    /// The map is the planet the right way round (`compass-bar`, the spec's
    /// "A place east of the player" and "north of the player"): a place a
    /// little compass-east of the centre is drawn to its right, and one a
    /// little compass-north above it, wherever the map is looking; and a
    /// screen row's place comes back from the map.
    #[test]
    fn north_is_up_and_east_is_right_on_the_map() {
        for (lat, lon) in [(0.0f32, 0.0f32), (35.0, -100.0), (-60.0, 150.0)] {
            let here = geo::direction(LatLon {
                lat: lat.to_radians(),
                lon: lon.to_radians(),
            });
            let view = MapView {
                centre: geo::project(here),
                px_per_turn: 20_000.0,
            };
            let (north, east) = geo::compass_north_east(here);
            let middle = view.to_screen(geo::project(here), SCREEN);
            let to_east = view.to_screen(geo::project(here + east * 1e-3), SCREEN);
            let to_north = view.to_screen(geo::project(here + north * 1e-3), SCREEN);
            assert!(
                to_east.x > middle.x + 1.0,
                "east is right at ({lat}, {lon})"
            );
            assert!((to_east.y - middle.y).abs() < 1.0);
            assert!(to_north.y < middle.y - 1.0, "north is up at ({lat}, {lon})");
            assert!((to_north.x - middle.x).abs() < 1.0);
            let row = view.row_on_screen(geo::project(here + north * 1e-3).y, SCREEN);
            assert!((row - to_north.y).abs() < 1e-2);
        }
    }

    /// The view asks for the tiles it shows, at the level it needs, the one
    /// under the centre first, across the antimeridian too.
    #[test]
    fn the_view_asks_for_the_tiles_it_shows() {
        let finest = LEVELS.len() - 1;
        let view = MapView {
            // Off the row boundary at the equator, so one tile is nearest.
            centre: Vec2::new(0.0005, 0.52),
            px_per_turn: LEVELS[finest] as f32,
        };
        assert_eq!(view.level(), finest);
        let tiles = wanted_tiles(view, SCREEN, finest);
        assert_eq!(tiles[0].0, TileKey::under(finest, view.centre));
        let across = (LEVELS[finest] / TILE) as u16;
        assert!(
            tiles.iter().any(|(k, c)| k.x == across - 1 && *c == -1),
            "the far side of the antimeridian"
        );
        assert!(tiles.len() <= 8 * 5, "{} tiles", tiles.len());
        // Zoomed out to the base there are none to ask for.
        let wide = MapView {
            centre: Vec2::splat(0.5),
            px_per_turn: 1500.0,
        };
        assert_eq!(wide.level(), BASE);
    }

    /// M opens the map from the world, centred on the player, and closes it;
    /// while it is open the menu holds the pointer, which is what the walker
    /// and the pilot read to take no input (`controls::MenuOpen`), and the
    /// clock keeps running (task 3.5).
    #[test]
    fn m_opens_and_closes_the_map_and_the_world_runs_behind_it() {
        use bevy::time::TimeUpdateStrategy;
        use pbd_app::controls::MenuOpen;
        use pbd_core::daylight::Clock;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(250),
            ))
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Screen::Playing)
            .init_resource::<MapView>()
            .init_resource::<MenuOpen>()
            .init_resource::<menu::SaveIndex>()
            .init_resource::<menu::NameField>()
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .insert_resource(Sun {
                clock: Clock::at_hour(9.0),
                running: true,
            })
            .add_systems(Update, (open, menu::paint, pbd_app::sky::run_clock).chain());
        let east = Vec3::new(0.0, 0.0, planet_radius());
        app.world_mut().spawn((Walker, Position(east)));
        let tap_m = |app: &mut App| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyM);
            keys.clear();
            keys.press(KeyCode::KeyM);
            app.update();
        };
        app.update();
        tap_m(&mut app);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Map);
        assert!(
            app.world().resource::<MenuOpen>().0,
            "the map holds the pointer"
        );
        let centre = app.world().resource::<MapView>().centre;
        assert!(
            centre.distance(geo::project(east)) < 1e-6,
            "centered on the player"
        );
        let before = app.world().resource::<Sun>().clock.seconds;
        for _ in 0..8 {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
            app.update();
        }
        let after = app.world().resource::<Sun>().clock.seconds;
        assert!(after > before + 1.0, "the clock ran: {before} to {after}");
        tap_m(&mut app);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
        assert!(!app.world().resource::<MenuOpen>().0, "and gives it back");
    }

    /// A parked ship's marker stays where it was parked while the player
    /// walks away, and the player's own marker follows them (task 4.1).
    #[test]
    fn a_parked_ships_marker_stays_put_while_the_player_walks_away() {
        let mut app = App::new();
        app.insert_resource(Screen::Map)
            .insert_resource(MapView {
                centre: Vec2::new(0.5, 0.5),
                px_per_turn: 60_000.0,
            })
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .insert_resource(MarkerIcons {
                arrow: Handle::default(),
                craft: Handle::default(),
                pin: Handle::default(),
            })
            .add_systems(Update, markers);
        app.world_mut().spawn((
            Window {
                resolution: (1440, 900).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        let parked = Vec3::new(planet_radius(), 0.0, 0.0);
        let walker = app
            .world_mut()
            .spawn((Walker, Position(parked + Vec3::new(0.0, 0.0, 3.0))))
            .id();
        app.world_mut().spawn((PilotShip, Position(parked)));
        let node = || Node {
            position_type: PositionType::Absolute,
            width: px(20),
            height: px(20),
            display: Display::None,
            ..default()
        };
        let player = app.world_mut().spawn((MapMarker::Player, node())).id();
        let ship = app.world_mut().spawn((MapMarker::Ship, node())).id();
        app.world_mut().spawn(MarkerLayer);
        let at = |app: &App, e: Entity| {
            let n = app.world().get::<Node>(e).expect("a marker");
            assert_eq!(n.display, Display::Flex, "shown");
            match (n.left, n.top) {
                (Val::Px(x), Val::Px(y)) => Vec2::new(x, y),
                other => panic!("placed in pixels: {other:?}"),
            }
        };
        app.update();
        let (ship0, player0) = (at(&app, ship), at(&app, player));
        // Walk 60 m east.
        app.world_mut().get_mut::<Position>(walker).unwrap().0 =
            (parked + Vec3::new(0.0, 0.0, 60.0)).normalize() * planet_radius();
        app.update();
        assert_eq!(at(&app, ship), ship0, "the ship stays where it was parked");
        let moved = at(&app, player) - player0;
        assert!(moved.x > 50.0, "the player moves east on the map: {moved}");
    }

    /// The eight winds, clockwise from north, each with the way it points on
    /// a screen whose y runs down.
    fn winds() -> [(&'static str, Vec2); 8] {
        let d = std::f32::consts::FRAC_1_SQRT_2;
        [
            ("n", Vec2::new(0.0, -1.0)),
            ("ne", Vec2::new(d, -d)),
            ("e", Vec2::new(1.0, 0.0)),
            ("se", Vec2::new(d, d)),
            ("s", Vec2::new(0.0, 1.0)),
            ("sw", Vec2::new(-d, d)),
            ("w", Vec2::new(-1.0, 0.0)),
            ("nw", Vec2::new(-d, -d)),
        ]
    }

    /// Facing each of the eight winds at a place, through the real systems:
    /// what the compass bar reads in its middle, which way the player's
    /// arrow points on the map's screen (turned clockwise by its UI rotation
    /// from its tip-up picture), and which way a step forward moves the
    /// player there. One row per wind: (name, bar letter, arrow, step).
    fn facing(lat: f32, lon: f32) -> Vec<(&'static str, &'static str, Vec2, Vec2)> {
        let mut app = App::new();
        let up = geo::direction(LatLon {
            lat: lat.to_radians(),
            lon: lon.to_radians(),
        });
        app.insert_resource(Screen::Map)
            .insert_resource(MapView {
                centre: geo::project(up),
                px_per_turn: 60_000.0,
            })
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .insert_resource(MarkerIcons {
                arrow: Handle::default(),
                craft: Handle::default(),
                pin: Handle::default(),
            })
            .add_systems(Update, markers);
        app.world_mut().spawn((
            Window {
                resolution: (1440, 900).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut()
            .spawn((Walker, Position(up * planet_radius())));
        let player = app
            .world_mut()
            .spawn((
                MapMarker::Player,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(34),
                    height: px(34),
                    ..default()
                },
                UiTransform::default(),
            ))
            .id();
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera::default(),
                GlobalTransform::default(),
            ))
            .id();
        let (north, _) = geo::compass_north_east(up);
        winds()
            .into_iter()
            .enumerate()
            .map(|(k, (name, _))| {
                // Turning right is clockwise seen from above: about -up.
                let heading = k as f32 * std::f32::consts::FRAC_PI_4;
                let forward = Quat::from_axis_angle(up, -heading) * north;
                let eye = Transform::from_translation(up * (planet_radius() + 1.7))
                    .looking_to(forward, up);
                *app.world_mut().get_mut::<GlobalTransform>(camera).unwrap() = eye.into();
                app.update();
                let turn = app.world().get::<UiTransform>(player).unwrap().rotation;
                let arrow = (Mat2::from(turn) * Vec2::new(0.0, -1.0)).normalize();
                let view = app.world().resource::<MapView>().clamped(SCREEN);
                let here = view.to_screen(geo::project(up), SCREEN);
                let ahead = (up + forward * 2e-4).normalize();
                let step = (view.to_screen(geo::project(ahead), SCREEN) - here).normalize();
                let bar =
                    pbd_app::compass::view_heading(up, eye.forward().as_vec3(), eye.up().as_vec3())
                        .expect("a view");
                let letter = pbd_app::compass::marks(bar, &[])
                    .into_iter()
                    .filter(|m| !m.label.is_empty())
                    .min_by(|a, b| a.offset.abs().total_cmp(&b.offset.abs()))
                    .map_or("", |m| m.label);
                (name, letter, arrow, step)
            })
            .collect()
    }

    /// The owner, 2026-10-08: "When I'm facing East in the world, am I facing
    /// East on the map? Calibrate for all other directions too." At places
    /// from the equator to 75 degrees either side and over the antimeridian,
    /// facing each of the eight winds: the compass bar reads that wind in
    /// its middle; a step forward moves the player that way on the map for N,
    /// E, S and W, and between the neighbouring cardinals for the diagonals;
    /// and the player's arrow points along that step, within a degree, so
    /// walking the way the arrow points is walking the way you face.
    #[test]
    fn facing_each_wind_the_bar_the_map_arrow_and_a_step_agree() {
        let mut worst: f32 = 0.0;
        for (lat, lon) in [
            (0.0f32, 0.0f32),
            (28.64, 0.0),
            (-28.64, 0.0),
            (45.0, 179.95),
            (-60.0, -120.0),
            (75.0, 30.0),
        ] {
            for ((name, letter, arrow, step), (_, screen)) in
                facing(lat, lon).into_iter().zip(winds())
            {
                assert_eq!(letter, name, "the bar at ({lat}, {lon})");
                if name.len() == 1 {
                    assert!(
                        step.dot(screen) > 0.9999,
                        "facing {name} at ({lat}, {lon}) a step goes {step} on the map"
                    );
                } else {
                    // A diagonal on an equirectangular map leans toward east
                    // or west by 1 / cos(latitude), but stays in its quarter.
                    assert!(
                        step.x.signum() == screen.x.signum()
                            && step.y.signum() == screen.y.signum(),
                        "facing {name} at ({lat}, {lon}) a step goes {step} on the map"
                    );
                }
                let off = arrow.angle_to(step).to_degrees().abs();
                worst = worst.max(off);
                eprintln!(
                    "({lat:7.2}, {lon:7.2}) facing {name:>2}: bar {letter:>2}, arrow {:6.1} deg, step {:6.1} deg on the map, {off:5.2} apart",
                    arrow.x.atan2(-arrow.y).to_degrees(),
                    step.x.atan2(-step.y).to_degrees()
                );
            }
        }
        assert!(
            worst < 1.0,
            "the arrow is up to {worst:.1} degrees off the way a step goes"
        );
    }

    /// A layer added through the registry from outside the map's code gets
    /// its button in the legend (task 5.1, decision 7).
    #[test]
    fn a_registered_layer_appears_in_the_legend() {
        let mut app = App::new();
        pbd_app::ui_kit::install_bare(&mut app);
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<MapLiveMaterial>>()
            .init_resource::<Assets<MapImageMaterial>>()
            .init_resource::<MapLayers>()
            .add_systems(Startup, spawn);
        app.world_mut()
            .resource_mut::<MapLayers>()
            .add(RasterLayer {
                // Its name and note are locale keys, as every layer's are.
                name: "map.layer.places",
                note: "map.layer.places_note",
                paint: |_| [0; 4],
                key: &[],
                class: |_| None,
            });
        app.update();
        let mut buttons = app.world_mut().query::<(&MapButton, &Children)>();
        let mut texts = Vec::new();
        for (button, children) in buttons.iter(app.world()) {
            if *button == MapButton::Overlay(MapOverlay::Layer(0)) {
                for child in children.iter() {
                    if let Some(text) = app.world().get::<KitText>(child) {
                        texts.push(text.text.clone());
                    }
                }
            }
        }
        assert_eq!(
            texts,
            vec![tr("map.layer.places")],
            "its plaque, in the kit's font"
        );
    }

    /// The fish overlay is cleared by another layer chosen, and by leaving
    /// the map (`climate-and-fish-maps` 0.5).
    #[test]
    fn the_fish_overlay_clears_on_another_layer_or_leaving_the_map() {
        let mut app = App::new();
        app.insert_resource(Screen::Map)
            .insert_resource(MapChoice {
                overlay: MapOverlay::Fish(2),
                ..default()
            })
            .add_systems(Update, (clear_fish, press).chain());
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Fish(2),
            "kept while the map is open"
        );
        let biomes = app
            .world_mut()
            .spawn((
                MapButton::Overlay(MapOverlay::Layer(0)),
                Interaction::Pressed,
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Layer(0),
            "another layer replaces it"
        );
        app.world_mut().despawn(biomes);
        app.world_mut().resource_mut::<MapChoice>().overlay = MapOverlay::Fish(2);
        *app.world_mut().resource_mut::<Screen>() = Screen::Playing;
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::None,
            "leaving the map clears it"
        );
        // Leaving keeps any other layer.
        app.world_mut().resource_mut::<MapChoice>().overlay = MapOverlay::Layer(0);
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Layer(0)
        );
    }

    /// The legend's weather buttons are one group, and "Show on globe" puts
    /// the chosen one on the 3D globe through `OverlayMode`, as M's cycling
    /// used to (task 5.2).
    #[test]
    fn the_legend_sets_the_globes_overlay() {
        let mut app = App::new();
        app.insert_resource(Screen::Map)
            .init_resource::<MapChoice>()
            .init_resource::<OverlayMode>()
            .add_systems(Update, (press, to_globe).chain());
        let wind = app
            .world_mut()
            .spawn((
                MapButton::Overlay(MapOverlay::Weather(Overlay::Wind)),
                Interaction::Pressed,
            ))
            .id();
        let globe = app
            .world_mut()
            .spawn((MapButton::OnGlobe, Interaction::None))
            .id();
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::Weather(Overlay::Wind)
        );
        assert_eq!(
            app.world().resource::<OverlayMode>().0,
            None,
            "not on the globe yet"
        );
        *app.world_mut().get_mut::<Interaction>(globe).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(app.world().resource::<OverlayMode>().0, Some(Overlay::Wind));
        // Choosing it again turns it off, on the map and the globe alike.
        *app.world_mut().get_mut::<Interaction>(wind).unwrap() = Interaction::None;
        app.update();
        *app.world_mut().get_mut::<Interaction>(wind).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(
            app.world().resource::<MapChoice>().overlay,
            MapOverlay::None
        );
        assert_eq!(app.world().resource::<OverlayMode>().0, None);
    }

    /// The map leaves a globe overlay set elsewhere (the launch's
    /// `--overlay`, the pause panel's row) alone until its own switch is used.
    #[test]
    fn the_map_leaves_the_globes_overlay_alone_until_asked() {
        let mut app = App::new();
        app.insert_resource(Screen::Map)
            .init_resource::<MapChoice>()
            .insert_resource(OverlayMode(Some(Overlay::Cloud)))
            .add_systems(Update, (press, to_globe).chain());
        app.update();
        app.world_mut().resource_mut::<MapChoice>().overlay = MapOverlay::Weather(Overlay::Wind);
        app.update();
        assert_eq!(
            app.world().resource::<OverlayMode>().0,
            Some(Overlay::Cloud)
        );
    }

    /// A map app with the screen built and open: the systems that draw the
    /// layers and the key, a window to measure, and no GPU.
    fn drawn_map() -> App {
        use pbd_core::daylight::Clock;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        pbd_app::ui_kit::install_bare(&mut app);
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<MapLiveMaterial>>()
            .init_resource::<Assets<MapImageMaterial>>()
            .insert_resource(Screen::Map)
            .init_resource::<MapView>()
            .init_resource::<MapChoice>()
            .init_resource::<MapRaster>()
            .init_resource::<MapLayers>()
            .insert_resource(Sun {
                clock: Clock::at_hour(12.0),
                running: false,
            })
            .add_systems(PreStartup, |mut layers: ResMut<MapLayers>| {
                layers.add(biomes_layer());
            })
            .add_systems(Startup, spawn)
            .add_systems(Update, (paint_key, live).chain());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    fn live_params(app: &App) -> MapLiveParams {
        let handle = app.world().resource::<MapLive>().material.clone();
        app.world()
            .resource::<Assets<MapLiveMaterial>>()
            .get(&handle)
            .expect("the live material")
            .params
    }

    /// Every text under an entity, depth first.
    fn texts_under(app: &App, root: Entity) -> Vec<String> {
        let world = app.world();
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Some(text) = world.get::<Text>(entity) {
                out.push(text.0.clone());
            }
            if let Some(children) = world.get::<Children>(entity) {
                stack.extend(children.iter().rev());
            }
        }
        out
    }

    /// Under an overlay the live clouds are not drawn and the night side is
    /// drawn at 0.3 of itself, as the mockup draws them (decision 11); over
    /// the planet they are drawn in full.
    #[test]
    fn under_an_overlay_the_clouds_hide_and_the_night_dims() {
        let mut app = drawn_map();
        {
            let mut choice = app.world_mut().resource_mut::<MapChoice>();
            choice.night = true;
            choice.clouds = true;
        }
        app.update();
        let planet = live_params(&app);
        assert_eq!(planet.layers.x, 1.0, "clouds over the planet");
        assert_eq!(planet.sun.w, 1.0, "and the night in full");
        for overlay in [MapOverlay::Weather(Overlay::Rain), MapOverlay::Layer(0)] {
            app.world_mut().resource_mut::<MapChoice>().overlay = overlay;
            app.update();
            let data = live_params(&app);
            assert_eq!(data.layers.x, 0.0, "no clouds over {overlay:?}");
            assert_eq!(
                data.sun.w, NIGHT_UNDER_OVERLAY,
                "a dim night over {overlay:?}"
            );
        }
    }

    /// The key shows a swatch per biome for the biome layer, and the rain's
    /// ramp with its range, snow at the negative end, as the mockup's legend
    /// does (decision 11); nothing over the planet.
    #[test]
    fn the_key_shows_the_biomes_and_the_rains_range() {
        let mut app = drawn_map();
        let key = app
            .world_mut()
            .query_filtered::<Entity, With<MapKey>>()
            .single(app.world())
            .expect("the key");
        assert!(texts_under(&app, key).is_empty(), "nothing over the planet");
        app.world_mut().resource_mut::<MapChoice>().overlay = MapOverlay::Layer(0);
        app.update();
        let names: Vec<String> = raster::BIOME_KEY
            .iter()
            .map(|(n, _)| tr(n).into_string())
            .collect();
        assert_eq!(texts_under(&app, key), names, "a row per biome, in order");
        app.world_mut().resource_mut::<MapChoice>().overlay = MapOverlay::Weather(Overlay::Rain);
        app.update();
        assert_eq!(texts_under(&app, key), ["100 snow", "0", "100"]);
        let bar = app
            .world()
            .get::<Children>(key)
            .and_then(|c| c.first().copied())
            .expect("the ramp bar");
        assert!(app.world().get::<BackgroundGradient>(bar).is_some());
    }

    /// The clouds' bytes carry the cover and split the precipitation into
    /// rain and snow.
    #[test]
    fn the_clouds_split_rain_from_snow() {
        // The rain RATE in the cloud map's third channel is not what is drawn.
        let maps = WeatherMaps {
            cloud: vec![[1.0, 0.0, 0.0, 0.0], [0.5, 0.0, 8.0, 0.0]],
            wind: vec![[0.0; 4]; 2],
            rain_seen: vec![1.0, -0.5],
        };
        let bytes = cloud_bytes(&maps);
        assert_eq!(&bytes[..4], &[255, 255, 0, 255]);
        assert_eq!(&bytes[4..], &[128, 0, 128, 255]);
    }

    /// `rain-matches-map`: the map's rain and the rain the player stands in
    /// are one field. On the shipped settled climate, at every weather map
    /// texel and at several moments as it steps, the clouds layer's rain and
    /// snow bytes, the RAIN overlay's value and the player's rain
    /// (`weather::cloud_cell`, which `sample_field` makes `Weather.rain`)
    /// agree within a byte, and nowhere does the player stand in rain the
    /// map leaves dry. The moments include places between two bursts, where
    /// the rain rate is under the raining threshold while the rain seen is
    /// still letting go: the owner's report of 2026-11-16, which the map
    /// drew as dry when it read the rate.
    #[test]
    fn the_map_rains_where_the_player_stands_in_rain() {
        use pbd_core::weather::{Precip, cloud_cell};
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let mut air = Air::open(
            settings,
            terrain_config().seed,
            None,
            pbd_app::atmosphere::settled_at_s(),
        );
        let byte = 1.0 / 255.0;
        let (mut raining, mut between_bursts) = (0, 0);
        for steps in [0u32, 20, 40, 60] {
            if steps > 0 {
                air.run(steps, &[]);
            }
            let maps = pbd_app::atmosphere::weather_maps(&air.now);
            let bytes = cloud_bytes(&maps);
            let mut i = 0;
            for face in 0..6 {
                for row in 0..MAP_SIZE {
                    for column in 0..MAP_SIZE {
                        let up = pbd_app::atmosphere::cube_direction(face, row, column, MAP_SIZE);
                        let cell = cloud_cell(&air.now, up);
                        let (rain, snow) = match cell.precip {
                            Precip::Rain => (cell.rain, 0.0),
                            Precip::Snow => (0.0, cell.rain),
                            Precip::None => (0.0, 0.0),
                        };
                        let map_rain = f32::from(bytes[i * 4 + 1]) / 255.0;
                        let map_snow = f32::from(bytes[i * 4 + 2]) / 255.0;
                        assert!(
                            (map_rain - rain).abs() <= byte && (map_snow - snow).abs() <= byte,
                            "texel {face}/{row}/{column} at +{steps} s: the player stands in \
                             rain {rain} snow {snow}, the map draws {map_rain} and {map_snow}"
                        );
                        let sample = air.now.sample(up);
                        let overlay = Overlay::Rain.texel(&sample)[0] / 100.0;
                        assert!(
                            (overlay - (rain - snow)).abs() <= byte,
                            "texel {face}/{row}/{column}: the overlay reads {overlay}, the \
                             player stands in {}",
                            rain - snow
                        );
                        if rain > 0.3 {
                            raining += 1;
                            assert!(map_rain > 0.29, "rain the map leaves dry");
                            if sample.rain_rate < settings.raining_rate {
                                between_bursts += 1;
                            }
                        }
                        i += 1;
                    }
                }
            }
        }
        assert!(
            raining > 100,
            "only {raining} raining texels: no rain to compare"
        );
        assert!(
            between_bursts > 0,
            "no texel between two bursts: the case the owner saw is not covered"
        );
    }

    /// `loading-screen` decision 7: what the map draws only once opened, its
    /// two UI materials and the key's gradient, each has a stand-in shown
    /// behind the loading screen, tagged to go at `READY`, and only once.
    #[test]
    fn the_map_shows_its_ui_pipelines_to_the_warm_up_once() {
        use pbd_app::loading::PrewarmProxy;
        let mut world = World::new();
        world.insert_resource(MapLive {
            material: Handle::default(),
            base: Handle::default(),
            cloud: Handle::default(),
            overlay: Handle::default(),
            cloud_generation: 0,
            overlay_built: None,
            task: None,
        });
        let mut schedule = Schedule::default();
        schedule.add_systems(warm);
        for _ in 0..3 {
            schedule.run(&mut world);
        }
        let count = |world: &mut World, f: fn(EntityRef) -> bool| {
            let mut q = world.query_filtered::<EntityRef, With<PrewarmProxy>>();
            q.iter(world).filter(|e| f(*e)).count()
        };
        assert_eq!(count(&mut world, |_| true), 3);
        assert_eq!(
            count(&mut world, |e| e
                .contains::<MaterialNode<MapLiveMaterial>>()),
            1
        );
        assert_eq!(
            count(&mut world, |e| e
                .contains::<MaterialNode<MapImageMaterial>>()),
            1
        );
        assert_eq!(count(&mut world, |e| e.contains::<BackgroundGradient>()), 1);
    }

    /// A map open on a herd the game would spawn (`world-map` group 7): the
    /// herd systems and the legend's clicks, a window, the walker at the
    /// herd's centre and the shipped husbandry settings. The herd is the
    /// first the yard's own rule (`wild_herds_near` at its `near_m`) gives
    /// round a spiral of directions.
    fn herd_map() -> (App, pbd_core::husbandry::herds::Herd) {
        use super::super::map_herds::{HerdLayer, MapHerds, draw_herds, find_herds};
        use pbd_app::config::HusbandryConfig;
        let config = HusbandryConfig(Default::default());
        let roster = config.0.roster(pbd_core::fauna::HOME_BODY).to_vec();
        let n = 4000;
        let herd = (0..n)
            .find_map(|i| {
                let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                let a = i as f32 * 2.399_963;
                let r = (1.0 - z * z).sqrt();
                let d = Vec3::new(r * a.cos(), z, r * a.sin());
                pbd_app::husbandry::wild_herds_near(
                    d,
                    config.0.herds.near_m,
                    &config.0.herds,
                    &roster,
                    None,
                )
                .into_iter()
                .find(|h| roster[h.species as usize].keep.is_some())
            })
            .expect("a herd somewhere on the planet");
        assert!(pbd_app::husbandry::grassy_land(None, herd.centre));
        let mut app = App::new();
        app.insert_resource(Screen::Map)
            .insert_resource(MapView::at_metres_per_pixel(geo::project(herd.centre), 4.0))
            .init_resource::<MapChoice>()
            .init_resource::<MapHerds>()
            .insert_resource(config)
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .add_systems(Update, (press, find_herds, draw_herds).chain());
        app.world_mut().spawn((
            Window {
                resolution: (1440, 900).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn((HerdLayer, Node::default()));
        let feet = planet_radius() + pbd_app::planet::surface_height(herd.centre) + 1.0;
        app.world_mut()
            .spawn((Walker, Position(herd.centre * feet)));
        app.update();
        app.update();
        (app, herd)
    }

    /// The herd markers' nodes, with where each is and whether it shows.
    fn herd_nodes(app: &mut App) -> Vec<(super::super::map_herds::HerdMarker, Node)> {
        let mut q = app
            .world_mut()
            .query::<(&super::super::map_herds::HerdMarker, &Node)>();
        q.iter(app.world()).map(|(m, n)| (*m, n.clone())).collect()
    }

    /// A herd the game would spawn has one marker, at its centre, and a
    /// square where the game spawns none has no marker (task 7.1).
    #[test]
    fn a_herd_the_game_spawns_has_a_marker_at_its_centre() {
        use super::super::map_herds::{DOT_PX, MapHerds, REACH_M};
        use pbd_core::husbandry::herds;
        let (mut app, herd) = herd_map();
        let marks = app.world().resource::<MapHerds>().marks.clone();
        let index = marks
            .iter()
            .position(|m| !m.tamed && m.at.distance(herd.centre) < 1e-6)
            .expect("the herd has a marker");
        assert_eq!(marks[index].species, herd.species, "in its species");
        assert_eq!(
            marks
                .iter()
                .filter(|m| m.at.distance(herd.centre) < 1e-6)
                .count(),
            1,
            "one marker a herd"
        );
        // On the screen at the herd's centre.
        let view = app.world().resource::<MapView>().clamped(SCREEN);
        let want = view.to_screen(geo::project(herd.centre), SCREEN) - Vec2::splat(DOT_PX / 2.0);
        let (_, node) = herd_nodes(&mut app)
            .into_iter()
            .find(|(m, _)| m.0 == index)
            .expect("its node");
        assert_eq!(node.display, Display::Flex, "shown");
        match (node.left, node.top) {
            (Val::Px(x), Val::Px(y)) => assert!(
                Vec2::new(x, y).distance(want) < 0.01,
                "at {x}, {y}, the centre at {want}"
            ),
            other => panic!("placed in pixels: {other:?}"),
        }
        // Every square near where the game spawns no herd has no marker.
        let config = pbd_app::config::HusbandryConfig(Default::default());
        let s = &config.0.herds;
        let roster = config.0.roster(pbd_core::fauna::HOME_BODY);
        let seed = pbd_app::planet::terrain_config().seed;
        let spawns = |square: herds::Square| {
            herds::herds_in(seed, square, planet_radius(), s, roster).any(|h| {
                let ground = roster[h.species as usize].ground;
                pbd_app::husbandry::herd_ground(None, h.centre, ground)
            })
        };
        let empty: Vec<herds::Square> =
            herds::squares_near(herd.centre, REACH_M * 0.8, planet_radius(), s)
                .into_iter()
                .filter(|sq| !spawns(*sq))
                .collect();
        assert!(!empty.is_empty(), "some square near holds no herd");
        for mark in &marks {
            let square = herds::square_of(mark.at, planet_radius(), s);
            assert!(
                !empty.contains(&square),
                "a marker in {square:?}, where the game spawns no herd"
            );
        }
    }

    /// The legend's Herds toggle hides every herd marker and shows them
    /// again (task 7.2).
    #[test]
    fn the_herds_toggle_hides_the_markers() {
        let (mut app, _) = herd_map();
        let shown = |app: &mut App| {
            herd_nodes(app)
                .iter()
                .filter(|(_, n)| n.display == Display::Flex)
                .count()
        };
        let all = herd_nodes(&mut app).len();
        assert!(all > 0, "markers to hide");
        assert_eq!(shown(&mut app), all, "on when the map opens");
        let toggle = app
            .world_mut()
            .spawn((MapButton::Herds, Interaction::Pressed))
            .id();
        app.update();
        assert!(!app.world().resource::<MapChoice>().herds);
        assert_eq!(shown(&mut app), 0, "the toggle hides them");
        *app.world_mut().get_mut::<Interaction>(toggle).unwrap() = Interaction::None;
        app.update();
        *app.world_mut().get_mut::<Interaction>(toggle).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(shown(&mut app), all, "and shows them again");
    }
}
