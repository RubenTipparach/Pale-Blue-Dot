//! What lights the things the terrain pass does not draw: the held tool and
//! hand, the ship, a fish, the float (`lamps-and-lanterns` decision 10).
//!
//! One field lights everything. The terrain pass reads the column tier's
//! light field directly; these read the same field through
//! `ColumnTier::sample` and turn it into light with the terrain's own terms
//! (`pbd_core::light::sky_fill`, `lamp_light`), so a tool in a cave is as
//! dark as the cave and a ship beside a lantern is lit on the lantern's side.

use crate::planet::{PlanetContact, PlanetFine, planet_radius};
use bevy::camera::primitives::Aabb;
use bevy::math::DVec3;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, BufferUsages};
use bevy::render::storage::{GpuShaderStorageBuffer, ShaderStorageBuffer};
use bevy::shader::ShaderRef;
use pbd_core::light;

/// Put on the root of anything lit PBR that should take the field: a craft,
/// a fish school, the float. Every mesh under it is given its own copy of its
/// material, extended with the field (`FieldLit`).
#[derive(Component, Default, Clone, Copy)]
pub struct LitByField;

/// Put beside [`LitByField`] on a root whose meshes are lit as the terrain
/// is, by the terrain's own fill and sun rather than Bevy's picture: a town's
/// pieces (`sun-shadows` decision 7), which are the ground's own kind of
/// thing and stand beside it.
#[derive(Component, Default, Clone, Copy)]
pub struct LitLikeTerrain;

/// Put beside [`LitLikeTerrain`] on a root whose faces are never taken for
/// sea by the water compose (`vehicle-yards` design 23): a player's building
/// stands in a dug, drained dock under the sea's level, where the compose,
/// which reads a whole alpha as "water may stand here", tinted its dry
/// floor and walls as deep sea. Its row's `high.w` is one, and its faces
/// write a nought alpha, as the terrain does over a dry column.
#[derive(Component, Default, Clone, Copy)]
pub struct DryUnderSea;

/// Put beside [`LitByField`] on a root whose meshes keep Bevy's own picture,
/// lit by the scene's lights alone (its key light, its point lights), as an
/// unextended material draws them: the field only fades them, its
/// [`Faded`] and [`CrossFaded`] (`intro-cutscene` design 53, the far saucer
/// cross-fading with the near one). Its row's `look.x` is -1.
#[derive(Component, Default, Clone, Copy)]
pub struct SceneLit;

/// Put beside [`LitLikeTerrain`] on a root whose meshes' emissive (their
/// `_glow` maps: lit windows) burns at night, by the night's share
/// (`intro-cutscene` design 23y, Metropoline the ecumenopolis). Without it
/// a terrain-lit mesh's emissive is dropped, as before.
#[derive(Component, Default, Clone, Copy)]
pub struct GlowsAtNight;

/// Put beside [`LitLikeTerrain`] on a root whose meshes' emissive is its
/// own lights and burns by day and by night (`intro-cutscene` design 34,
/// the owner: "The saucer is completely dark here. It should have lights"):
/// the saucer's rim lamps, ports and well. Its row's `lights.w` is 1.
#[derive(Component, Default, Clone, Copy)]
pub struct OwnLights;

/// Put on a mesh under an [`OwnLights`] root whose glow map is a ring of
/// lamps round its u (the saucer's rim): they run round it as a chase
/// (`field_lit.wgsl`'s `running`). Its row's `lights.w` is 2.
#[derive(Component, Default, Clone, Copy)]
pub struct RunningLights;

/// Put beside [`LitLikeTerrain`] on a root that stands in orbit, over a
/// world's air (`intro-cutscene` design 28: Solaria's garden rings). By day
/// its shade is lit by the sky's light as it is from all round, in the
/// star's colour, not as a ground under the sky takes it (the sky's blue
/// on what faces up, the ground's green on what faces down): a station on
/// edge has walls facing both. By night it is lit as before.
#[derive(Component, Default, Clone, Copy)]
pub struct InOrbit;

/// The camera is inside a sealed room no outside light reaches: the intro
/// cutscene's cabin (`intro-cutscene` design 30, "All lighting should be
/// for this scene only"). While it is set, every field-lit mesh reads no sky
/// and no lamp from the field, so the terrain's sun (which the field's sky
/// gates), the sky's fill and the field's lamps are gone and the day's
/// share is none: what is drawn is lit by the carried lights and its own
/// glow. Bevy's ambient is none with it.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SealedView(pub bool);

/// A field row's `look.z` while the view is sealed ([`SealedView`]): the
/// shader takes no daylight where it is under -0.5.
pub const SEALED_LOOK_Z: f32 = -1.0;

/// Put on the root of anything field-lit that stands over a world's ground
/// rather than on it: a craft out of the air, the intro's saucer, a rocket
/// (`intro-cutscene` design 31). Its sun is not cut at its own local horizon
/// as the ground's is, but is the share of the star's disc the world and its
/// air leave it, per channel (`pbd_core::eclipse`), and it takes the glow of
/// a lit city under it ([`CityGlow`]). [`InOrbit`] roots take it too.
#[derive(Component, Default, Clone, Copy)]
pub struct Aloft;

/// What an [`Aloft`] or [`InOrbit`] root sees, written each frame by
/// [`see_the_sun`]: the star's light past the world and its air, rgb (1 the
/// whole disc above the air), and the city's glow from below, rgb (the light
/// a face turned down takes, before its albedo).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct SunSeen {
    pub sun: Vec3,
    pub city: Vec3,
}

/// The star's angular radius, radians, as seen from the live world, where
/// the cutscene names one (a far system's star); `None` is Aubade's from
/// Tenebris (`system::STAR_RADIUS_M` at its distance).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct StarDisc(pub Option<f64>);

/// A lit city's walls at night, linear radiance (`intro-cutscene` design
/// 31, measured): the mean of Metropoline's `_glow` maps in linear light,
/// the towers' glass (0.41, 0.27, 0.12) and the habs' (0.090, 0.057,
/// 0.026), weighed by the walls each stands (a tower's some 130 m by 69 m
/// round on a third of the lots, a hab's 42 m by 60 m on the rest: 0.64 of
/// the walls are towers'), times the windows' gain (`ecumenopolis::GLOW`,
/// 0.7).
pub const CITY_WALL_GLOW: Vec3 = Vec3::new(0.21, 0.135, 0.06);
/// The city seen from over its roofs as a share of a wall's glow: its walls'
/// area over its ground's (some 10.5: the walls above on lots 22.7 m apart)
/// times the share of a wall's light that leaves a street 100 m deep and
/// 6 m wide for the sky (its view factor, about 0.03).
pub const CITY_ROOF_SHARE: f32 = 0.3;
/// The city's roofs, m over its ground, its walls' mean height: under them
/// a craft is among the walls and takes their glow; over twice this, the
/// roofs' share of it.
pub const CITY_ROOF_M: f32 = 100.0;

/// The most lights a building's rooms carry (`cities-in-the-world` decision
/// 7a): a hearth, a stair's sconces and its candles. `field_lit.wgsl`'s
/// arrays are the same length, and a test holds them together.
pub const MAX_ROOM_LIGHTS: usize = 24;

/// What burns in a building's rooms, on each of its room meshes: the lights
/// its faces take on top of the field's (`cities-in-the-world` decision 7a).
#[derive(Component, Clone, Debug, Default)]
pub struct RoomLights(pub Vec<pbd_core::settlement::pieces::RoomLight>);

impl RoomLights {
    /// As `field_lit.wgsl` reads them, in the planet's frame: where and how
    /// far, colour times power and whether only by night, and the band of
    /// height each lights. The fires first, so a building with more candles
    /// than room keeps its hearth and sconces. At most [`MAX_ROOM_LIGHTS`].
    pub fn pack(&self) -> Vec<LightRow> {
        let mut lights: Vec<_> = self.0.iter().collect();
        lights.sort_by_key(|l| !l.kind.all_day());
        lights
            .into_iter()
            .take(MAX_ROOM_LIGHTS)
            .map(|l| {
                let [r, g, b] = l.kind.colour();
                LightRow {
                    at: l.at.extend(l.kind.reach_m()),
                    colour: Vec4::new(
                        r * l.power,
                        g * l.power,
                        b * l.power,
                        if l.kind.all_day() { 0.0 } else { 1.0 },
                    ),
                    span: Vec4::new(-l.below_m, l.above_m, 0.0, 0.0),
                }
            })
            .collect()
    }
}

/// Room lights given straight as rows, on a mesh beside or instead of a
/// building's [`RoomLights`] (whose colours are its fires' and candles'):
/// the intro's vortex lights its flyers with the core and the streaks this
/// way (`intro-cutscene` design 55). Read as [`RoomLights`] are, at most
/// [`MAX_ROOM_LIGHTS`] after them.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct LightRows(pub Vec<LightRow>);

/// A mesh's room lights as the shader reads them: its building's, then the
/// rows it is given, at most [`MAX_ROOM_LIGHTS`].
fn room_rows(room: Option<&RoomLights>, rows: Option<&LightRows>) -> Vec<LightRow> {
    let mut out = room.map(RoomLights::pack).unwrap_or_default();
    if let Some(rows) = rows {
        out.extend(rows.0.iter().copied());
    }
    out.truncate(MAX_ROOM_LIGHTS);
    out
}

/// How far a field-lit thing has faded out, 0 drawn whole to 1 gone, on it
/// or on its parent: a town standing up or dropped at the edge of its range
/// (`cities-in-the-world` slice 4a). It is drawn through the terrain's own
/// screen-door mask, so it never appears or vanishes in one frame.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Faded(pub f32);

/// A construction site's piece being struck (`hammers` design 0): drawn as
/// itself through a fixed noise cutaway, `shown` of it (0..1, the strokes
/// landed over the strokes it needs, eased), its noise seeded by `seed`. On
/// the root of the piece's meshes, as [`Faded`] is. Drawn only.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Assembling {
    pub shown: f32,
    pub seed: f32,
}

impl Assembling {
    /// As the row's `build` carries it.
    pub fn packed(self) -> Vec4 {
        Vec4::new(self.shown.clamp(0.0, 1.0), self.seed, 1.0, 0.0)
    }
}

/// One of two meshes drawn in one place in turn, cross-fading through the
/// same screen-door mask (`townsfolk` 15.3: a face's pieces and its far
/// card). Each carries the fade's share, 0 to 1 from the leaving mesh to
/// the coming one: the leaving mesh keeps the pixels whose threshold is at
/// least the share, the coming one the rest, so together they draw every
/// pixel once and never fight. On the mesh itself, beside any [`Faded`] on
/// its parent.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum CrossFaded {
    Leaving(f32),
    Coming(f32),
}

impl CrossFaded {
    /// As the row's `fade.w` carries it: a leaving share as itself (zero
    /// draws whole, as a mesh without one), a coming share less two.
    pub fn packed(self) -> f32 {
        match self {
            CrossFaded::Leaving(s) => s.clamp(0.0, 1.0),
            CrossFaded::Coming(s) => s.clamp(0.0, 1.0) - 2.0,
        }
    }
}

/// How a room's faces are lit where the field cannot say (`sun-shadows`
/// decision 7): the voxel field has never heard of a house's walls.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SkyShare {
    /// The share of the sky that reaches it, 0..1.
    pub sky: f32,
    /// How much of the sun that came in by its door and windows bounces
    /// round it, warm, times the shader's `ROOM_BOUNCE`: zero outdoors.
    pub bounce: f32,
}

/// One field-lit mesh's own row of `field_lit.wgsl`'s `rows`, found by its
/// [`MeshTag`] (`crab-breeze-lessons` rank 2): what differs from one mesh to
/// the next. What is the same for every mesh is in [`FieldView`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FieldRow {
    /// The mesh's bounds in the render frame; `high.w` one under a
    /// [`DryUnderSea`] root.
    pub low: Vec4,
    pub high: Vec4,
    /// x how far it has faded out ([`Faded`]); on a town's outside, y how
    /// far it has blended from the bake before to the one it carries and z
    /// one (`baked-light-ease` 7.4); w its cross-fade ([`CrossFaded`]).
    pub fade: Vec4,
    /// The field at the bounds' eight corners, corner `x + 2y + 4z`.
    pub sky: [Vec4; 2],
    pub block: [Vec4; 2],
    /// x one where it is lit as the terrain is ([`LitLikeTerrain`]), -1 where
    /// it keeps Bevy's own picture ([`SceneLit`]); y the
    /// share of the sky that reaches it and z the sun bounced round a room
    /// ([`SkyShare`]; one and zero outdoors); w one where its emissive
    /// burns at night ([`GlowsAtNight`]).
    pub look: Vec4,
    /// x the first of its room lights in `room_lights`, y how many; z one
    /// where it stands in orbit ([`InOrbit`]); w its own lights, 1 steady
    /// ([`OwnLights`]) and 2 running ([`RunningLights`]).
    pub lights: Vec4,
    /// A swimmer's body wave (`baked-models` design 7, [`Swimmer`]): x its
    /// phase, y its amplitude, z its bend, w one where the row carries it.
    pub swim: Vec4,
    /// A swimmer's tint, rgb, w one where the row carries it.
    pub tint: Vec4,
    /// A site's piece being struck ([`Assembling`]): x the share shown, y
    /// its noise's seed, z one where the row carries it.
    pub build: Vec4,
    /// Over a world ([`Aloft`], [`InOrbit`]; [`SunSeen`]): the star's light
    /// past the world and its air, rgb, w one where the row carries it; the
    /// city's glow from below, rgb. Zeros on every other row.
    pub aloft: [Vec4; 2],
}

/// A creature drawn from a baked body (`baked-models` design 7): what its
/// field row carries for `swim_vertex.wgsl`, set each frame by its school.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Swimmer {
    /// x phase, y amplitude, z bend; w one where it carries a wave.
    pub wave: Vec4,
    /// rgb multiplying its colours, w one.
    pub tint: Vec4,
}

/// A mesh lit by another's field row (`baked-models` design 7): a moving
/// part of a creature takes its body's light, fade and all, and reads no
/// field of its own.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct FieldFrom(pub Entity);

/// One room light as `field_lit.wgsl` reads it ([`RoomLights::pack`]): where
/// (planet frame) and how far; colour times power, w one for a candle; the
/// band of height round it that it lights.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightRow {
    pub at: Vec4,
    pub colour: Vec4,
    pub span: Vec4,
}

/// What every field-lit mesh reads alike, written once a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FieldView {
    /// The planet's centre in the render frame.
    pub centre: Vec4,
    /// The way to the sun.
    pub sun: Vec4,
    /// `lighting-model`: x one for the new model, y the cover over the
    /// camera, z a lamp's glow, w the sun's apparent radius (L3).
    pub model: Vec4,
    /// The sky's light (L2), clear then under a full deck
    /// ([`crate::tone::SkyLight`]).
    pub sky_sh: [Vec4; 18],
    /// The lights players carry, two vec4s a light (`glowing-mushrooms`
    /// design 9, [`crate::carried_light::CarriedLights::packed`]).
    pub carried: [Vec4; 2 * crate::carried_light::MAX_CARRIED_LIGHTS],
    /// Architecture mode's cutaway (`player-building` design B11,
    /// [`crate::build_view::Cutaway::packed`]): the site's up and the cut's
    /// radius, then the way beyond the site and the storey's ceiling; zeros
    /// when off.
    pub cut: [Vec4; 2],
    /// The reef's surge (`memory-leak` design, "The reef sways on the
    /// GPU"): x the sun clock's seconds, wrapped at an hour, read by
    /// `sway_vertex.wgsl`.
    pub sway: Vec4,
    /// `moonlight`: the moons' light ([`crate::moonlight::Moonlight::packed`]).
    pub moons: [Vec4; 4],
}

/// Bytes of a run of vec4s as WGSL lays them out in storage: packed, 16 a
/// vec4, little-endian.
fn vec4_bytes<'a>(vec4s: impl IntoIterator<Item = &'a Vec4>) -> Vec<u8> {
    vec4s
        .into_iter()
        .flat_map(|v| v.to_array())
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// How many vec4s a [`FieldRow`] packs: `field_lit.wgsl`'s `Field` and
/// `swim_vertex.wgsl`'s raw row read the same.
pub const FIELD_ROW_VEC4S: usize = 14;

impl FieldRow {
    const BYTES: u64 = FIELD_ROW_VEC4S as u64 * 16;
    fn vec4s(&self) -> [Vec4; FIELD_ROW_VEC4S] {
        [
            self.low,
            self.high,
            self.fade,
            self.sky[0],
            self.sky[1],
            self.block[0],
            self.block[1],
            self.look,
            self.lights,
            self.swim,
            self.tint,
            self.build,
            self.aloft[0],
            self.aloft[1],
        ]
    }
}

impl LightRow {
    const BYTES: u64 = 3 * 16;
    fn vec4s(&self) -> [Vec4; 3] {
        [self.at, self.colour, self.span]
    }
}

impl FieldView {
    const BYTES: u64 = (28 + 2 * crate::carried_light::MAX_CARRIED_LIGHTS as u64) * 16;
    fn bytes(&self) -> Vec<u8> {
        vec4_bytes(
            [&self.centre, &self.sun, &self.model]
                .into_iter()
                .chain(self.sky_sh.iter())
                .chain(self.carried.iter())
                .chain(self.cut.iter())
                .chain(std::iter::once(&self.sway))
                .chain(self.moons.iter()),
        )
    }
}

/// The extension that lights a PBR material from the field, and shades it
/// with the sun's cascades (`sun-shadows` decision 4). One is shared by every
/// field-lit mesh of a base material (`crab-breeze-lessons` rank 2): its
/// buffers are written in place each frame, so the material itself never
/// changes and the meshes under it batch.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct FieldLit {
    #[storage(100, read_only)]
    pub view: Handle<ShaderStorageBuffer>,
    #[texture(101, sample_type = "depth", dimension = "2d_array")]
    #[sampler(102, sampler_type = "comparison")]
    pub sun_map: Handle<Image>,
    #[storage(103, read_only)]
    pub sun_cascades: Handle<ShaderStorageBuffer>,
    #[storage(104, read_only)]
    pub rows: Handle<ShaderStorageBuffer>,
    #[storage(105, read_only)]
    pub room_lights: Handle<ShaderStorageBuffer>,
    /// The body-wave table a swimmer's vertex stage reads (`swim.wgsl`,
    /// `fish-behaviour` design 8.4): one row per body, written once.
    #[storage(106, read_only)]
    pub swim: Handle<ShaderStorageBuffer>,
}

/// The vertex stage of a mesh carrying the body-wave attributes, loaded at
/// startup (`swim_vertex.wgsl`, and the `pbd::swim` module it imports).
static SWIM_VERTEX: std::sync::OnceLock<Handle<Shader>> = std::sync::OnceLock::new();
/// The vertex stage of a mesh carrying the reef's sway attribute
/// (`sway_vertex.wgsl`).
static SWAY_VERTEX: std::sync::OnceLock<Handle<Shader>> = std::sync::OnceLock::new();
/// The vertex stage of a reef's fish cloud (`fish_vertex.wgsl`).
static FISH_VERTEX: std::sync::OnceLock<Handle<Shader>> = std::sync::OnceLock::new();

/// Keeps the `pbd::swim` module loaded for the composer.
#[derive(Resource)]
struct SwimModule(#[allow(dead_code)] Handle<Shader>);

impl MaterialExtension for FieldLit {
    fn fragment_shader() -> ShaderRef {
        "shaders/field_lit.wgsl".into()
    }

    /// A mesh with the body-wave attributes (a school's) is drawn through
    /// `swim_vertex.wgsl`, with its layout widened to them; every other
    /// mesh keeps Bevy's vertex stage, untouched. The game has no depth or
    /// normal prepass and fish are not casters of the sun's cascades, so
    /// only the main pass bends.
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        use crate::fish::bodies::{ATTRIBUTE_SWIM_AXES, ATTRIBUTE_SWIM_UP, ATTRIBUTE_SWIM_WAVE};
        use crate::fish::places::{ATTRIBUTE_FISH, ATTRIBUTE_SWAY};
        // A reef's fish cloud: every fish moved and animated in the vertex
        // stage, laid once.
        if layout.0.contains(ATTRIBUTE_FISH[0]) {
            if descriptor
                .vertex
                .shader_defs
                .contains(&"PREPASS_PIPELINE".into())
            {
                return Ok(());
            }
            let Some(shader) = FISH_VERTEX.get() else {
                return Ok(());
            };
            descriptor.vertex.buffers = vec![layout.0.get_layout(&[
                Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
                Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
                Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
                Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
                ATTRIBUTE_FISH[0].at_shader_location(14),
                ATTRIBUTE_FISH[1].at_shader_location(15),
                ATTRIBUTE_FISH[2].at_shader_location(16),
                ATTRIBUTE_FISH[3].at_shader_location(17),
            ])?];
            descriptor.vertex.shader = shader.clone();
            descriptor.vertex.entry_point = None;
            return Ok(());
        }
        // A reef tile's swaying pieces or kelp: the surge in the vertex stage.
        if layout.0.contains(ATTRIBUTE_SWAY) {
            if descriptor
                .vertex
                .shader_defs
                .contains(&"PREPASS_PIPELINE".into())
            {
                return Ok(());
            }
            let Some(shader) = SWAY_VERTEX.get() else {
                return Ok(());
            };
            descriptor.vertex.buffers = vec![layout.0.get_layout(&[
                Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
                Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
                Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
                Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
                ATTRIBUTE_SWAY.at_shader_location(13),
            ])?];
            descriptor.vertex.shader = shader.clone();
            descriptor.vertex.entry_point = None;
            return Ok(());
        }
        if !layout.0.contains(ATTRIBUTE_SWIM_AXES) {
            return Ok(());
        }
        let prepass = descriptor
            .vertex
            .shader_defs
            .contains(&"PREPASS_PIPELINE".into());
        let Some(shader) = SWIM_VERTEX.get() else {
            return Ok(());
        };
        if prepass {
            return Ok(());
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
            ATTRIBUTE_SWIM_AXES.at_shader_location(10),
            ATTRIBUTE_SWIM_WAVE.at_shader_location(11),
            ATTRIBUTE_SWIM_UP.at_shader_location(12),
        ])?];
        descriptor.vertex.shader = shader.clone();
        descriptor.vertex.entry_point = None;
        Ok(())
    }
}

/// How many bodies the body-wave table has room for.
const SWIM_ROWS: usize = 128;
/// One row of it, bytes: three vec4s.
const SWIM_ROW_BYTES: u64 = 48;

/// A PBR material lit by the field.
pub type FieldLitMaterial = ExtendedMaterial<StandardMaterial, FieldLit>;

/// Rows the buffers are made with; they double when outgrown, and every
/// shared material is then given the new buffer.
const ROWS_START: usize = 4096;
const LIGHTS_START: usize = 8192;

/// Where one field-lit mesh's data lives: its row, and the run of room
/// lights it may fill.
#[derive(Clone, Copy, Debug)]
struct Slot {
    row: u32,
    first: u32,
    cap: u32,
    /// The root over a world it takes its sun from ([`Aloft`], [`InOrbit`]).
    aloft: Option<Entity>,
    /// Under a [`DryUnderSea`] root.
    dry: bool,
}

/// What changed this frame, for the render world to write
/// (`crab-breeze-lessons` rank 2). Emptied as the next frame's field systems
/// start.
#[derive(Resource, Clone, Default)]
pub struct FieldUploads {
    view: FieldView,
    rows: Vec<(u32, FieldRow)>,
    lights: Vec<(u32, LightRow)>,
    view_buffer: Handle<ShaderStorageBuffer>,
    rows_buffer: Handle<ShaderStorageBuffer>,
    lights_buffer: Handle<ShaderStorageBuffer>,
    swim_buffer: Handle<ShaderStorageBuffer>,
    /// The body-wave table, kept: written whole to each new GPU buffer.
    swim: std::sync::Arc<Vec<Vec4>>,
}

/// Every field-lit mesh's row and room lights, as the CPU holds them, and the
/// one material each base material is drawn with (`crab-breeze-lessons`
/// rank 2).
#[derive(Resource, Default)]
pub struct FieldRows {
    rows: Vec<FieldRow>,
    free: Vec<u32>,
    lights: Vec<LightRow>,
    slots: std::collections::HashMap<Entity, Slot>,
    shared: std::collections::HashMap<AssetId<StandardMaterial>, Handle<FieldLitMaterial>>,
    row_capacity: usize,
    light_capacity: usize,
    uploads: FieldUploads,
}

/// A zeroed storage buffer the render world writes into.
fn storage_buffer(bytes: u64) -> ShaderStorageBuffer {
    let mut buffer = ShaderStorageBuffer::new(
        &vec![0u8; bytes as usize],
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    buffer.buffer_description.usage |= BufferUsages::COPY_DST;
    buffer
}

impl FieldRows {
    fn new(buffers: &mut Assets<ShaderStorageBuffer>) -> Self {
        Self {
            row_capacity: ROWS_START,
            light_capacity: LIGHTS_START,
            uploads: FieldUploads {
                view_buffer: buffers.add(storage_buffer(FieldView::BYTES)),
                rows_buffer: buffers.add(storage_buffer(FieldRow::BYTES * ROWS_START as u64)),
                lights_buffer: buffers.add(storage_buffer(LightRow::BYTES * LIGHTS_START as u64)),
                swim_buffer: buffers.add(storage_buffer(SWIM_ROW_BYTES * SWIM_ROWS as u64)),
                ..default()
            },
            ..default()
        }
    }

    /// Set the body-wave table (`fish-behaviour` design 8.4): a row of three
    /// vec4s per body, written to the GPU once, and again into a new buffer.
    pub fn set_swim_rows(&mut self, rows: &[[[f32; 4]; 3]]) {
        let rows = &rows[..rows.len().min(SWIM_ROWS)];
        self.uploads.swim = std::sync::Arc::new(
            rows.iter()
                .flat_map(|r| r.iter().map(|v| Vec4::from_array(*v)))
                .collect(),
        );
    }

    /// How many meshes hold a row now.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether no mesh holds a row.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// How many materials the field-lit meshes are drawn with.
    pub fn materials(&self) -> usize {
        self.shared.len()
    }

    /// The row a mesh reads, if it has one.
    pub fn row(&self, entity: Entity) -> Option<FieldRow> {
        self.slots.get(&entity).map(|s| self.rows[s.row as usize])
    }

    /// The room lights a mesh reads.
    pub fn room_lights(&self, entity: Entity) -> &[LightRow] {
        self.slots.get(&entity).map_or(&[], |s| {
            let first = s.first as usize;
            let count = self.rows[s.row as usize].lights.y as usize;
            &self.lights[first..first + count]
        })
    }

    fn set_row(&mut self, row: u32, value: FieldRow) {
        self.rows[row as usize] = value;
        self.uploads.rows.push((row, value));
    }

    /// A row for a new mesh, the buffer doubled if it is full.
    fn take_row(&mut self, buffers: &mut Assets<ShaderStorageBuffer>) -> (u32, bool) {
        if let Some(row) = self.free.pop() {
            return (row, false);
        }
        let row = self.rows.len() as u32;
        self.rows.push(FieldRow::default());
        let grown = self.rows.len() > self.row_capacity;
        if grown {
            self.row_capacity = (self.row_capacity * 2).max(ROWS_START);
            self.uploads.rows_buffer =
                buffers.add(storage_buffer(FieldRow::BYTES * self.row_capacity as u64));
            // The new buffer starts empty: every row goes again.
            self.uploads.rows = (0..self.rows.len() as u32)
                .zip(self.rows.iter().copied())
                .collect();
        }
        (row, grown)
    }

    /// Room for `count` lights at the end of the lights, the buffer doubled
    /// (and the lights packed again) if they do not fit.
    fn take_lights(
        &mut self,
        count: u32,
        buffers: &mut Assets<ShaderStorageBuffer>,
    ) -> (u32, bool) {
        if self.lights.len() + count as usize > self.light_capacity {
            // Pack the live meshes' lights together, dropping what the gone
            // ones left, and double the room if that is not enough.
            let mut packed = Vec::with_capacity(self.lights.len());
            let mut slots: Vec<_> = self.slots.iter_mut().collect();
            slots.sort_by_key(|(_, s)| s.first);
            for (_, slot) in slots {
                let first = slot.first as usize;
                let first_new = packed.len() as u32;
                packed.extend_from_slice(&self.lights[first..first + slot.cap as usize]);
                slot.first = first_new;
                let mut row = self.rows[slot.row as usize];
                row.lights.x = first_new as f32;
                self.rows[slot.row as usize] = row;
                self.uploads.rows.push((slot.row, row));
            }
            self.lights = packed;
            while self.lights.len() + count as usize > self.light_capacity {
                self.light_capacity = (self.light_capacity * 2).max(LIGHTS_START);
            }
            self.uploads.lights_buffer =
                buffers.add(storage_buffer(LightRow::BYTES * self.light_capacity as u64));
            let first = self.lights.len() as u32;
            self.lights
                .resize(self.lights.len() + count as usize, LightRow::default());
            self.uploads.lights = (0..self.lights.len() as u32)
                .zip(self.lights.iter().copied())
                .collect();
            return (first, true);
        }
        let first = self.lights.len() as u32;
        self.lights
            .resize(self.lights.len() + count as usize, LightRow::default());
        (first, false)
    }

    fn set_lights(&mut self, first: u32, lights: &[LightRow]) {
        for (i, l) in lights.iter().enumerate() {
            let at = first + i as u32;
            self.lights[at as usize] = *l;
            self.uploads.lights.push((at, *l));
        }
    }

    /// The material a base material's meshes share, made the first time.
    fn shared(
        &mut self,
        base: &Handle<StandardMaterial>,
        standard: &StandardMaterial,
        shadows: &crate::planet::shadow::SunShadowMaps,
        lit: &mut Assets<FieldLitMaterial>,
    ) -> Handle<FieldLitMaterial> {
        let uploads = &self.uploads;
        self.shared
            .entry(base.id())
            .or_insert_with(|| {
                lit.add(ExtendedMaterial {
                    base: standard.clone(),
                    extension: FieldLit {
                        view: uploads.view_buffer.clone(),
                        sun_map: shadows.map.clone(),
                        sun_cascades: shadows.cascades.clone(),
                        rows: uploads.rows_buffer.clone(),
                        room_lights: uploads.lights_buffer.clone(),
                        swim: uploads.swim_buffer.clone(),
                    },
                })
            })
            .clone()
    }

    /// Every field-lit material given the buffers again, after one has
    /// grown: every one alive, not only those still in `shared`, which
    /// forgets a material once its base is gone while its meshes still draw
    /// with it (`intro-cutscene` design 53: the saucer's parts kept reading
    /// the old, no longer written buffer and drew another mesh's fades).
    fn rebind(&self, lit: &mut Assets<FieldLitMaterial>) {
        for (_, material) in lit.iter_mut() {
            if material.extension.rows != self.uploads.rows_buffer
                || material.extension.room_lights != self.uploads.lights_buffer
            {
                material.extension.rows = self.uploads.rows_buffer.clone();
                material.extension.room_lights = self.uploads.lights_buffer.clone();
            }
        }
    }
}

/// Lights the ship, the fish and the float from the field.
pub struct FieldLightPlugin;

impl Plugin for FieldLightPlugin {
    fn build(&self, app: &mut App) {
        let rows = app
            .world_mut()
            .get_resource_mut::<Assets<ShaderStorageBuffer>>()
            .map(|mut buffers| FieldRows::new(&mut buffers))
            .unwrap_or_default();
        if let Some(assets) = app.world().get_resource::<AssetServer>() {
            let vertex = assets.load("shaders/swim_vertex.wgsl");
            let module = assets.load("shaders/swim.wgsl");
            let _ = SWIM_VERTEX.set(vertex);
            let _ = SWAY_VERTEX.set(assets.load("shaders/sway_vertex.wgsl"));
            let _ = FISH_VERTEX.set(assets.load("shaders/fish_vertex.wgsl"));
            app.insert_resource(SwimModule(module));
        }
        app.add_plugins(MaterialPlugin::<FieldLitMaterial>::default())
            .insert_resource(rows)
            .init_resource::<SealedView>()
            .init_resource::<StarDisc>()
            .add_systems(
                PostUpdate,
                (
                    see_the_sun,
                    take_the_field,
                    drop_the_field,
                    light_from_the_field,
                    repack_room_lights,
                )
                    .chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    // This frame's carried lights (`glowing-mushrooms`).
                    .after(crate::carried_light::gather)
                    // The swap from the standard material to the field-lit one
                    // must land before Bevy lists the meshes to specialise this
                    // frame. Otherwise the render world gets the new material
                    // with no specialisation tick and panics
                    // (bevy_pbr material.rs, `specialize_material_meshes`).
                    .before(bevy::pbr::check_entities_needing_specialization::<FieldLitMaterial>)
                    .before(bevy::pbr::check_entities_needing_specialization::<StandardMaterial>)
                    .run_if(crate::world_open),
            )
            .add_systems(Update, bake_town_outsides)
            .add_systems(Update, fill_follows_the_day);
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render
                .init_resource::<FieldMirror>()
                .add_systems(bevy::render::ExtractSchedule, extract_the_field)
                .add_systems(
                    bevy::render::Render,
                    write_the_field.in_set(bevy::render::RenderSystems::PrepareResources),
                );
        }
    }
}

/// Give each new mesh under a `LitByField` root the field-lit material its
/// base material's meshes share, and a row of its own, found by its
/// [`MeshTag`] (`crab-breeze-lessons` rank 2): each is lit at its own
/// bounds, and the builders never need to know.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take_the_field(
    mut commands: Commands,
    added: Query<
        (
            Entity,
            &MeshMaterial3d<StandardMaterial>,
            Option<&RoomLights>,
            Option<&LightRows>,
        ),
        Added<MeshMaterial3d<StandardMaterial>>,
    >,
    roots: Query<(), With<LitByField>>,
    (terrain_like, dry_roots): (
        Query<(), With<LitLikeTerrain>>,
        Query<(), With<DryUnderSea>>,
    ),
    (glows, scene_lit): (Query<(), With<GlowsAtNight>>, Query<(), With<SceneLit>>),
    in_orbit: Query<(), With<InOrbit>>,
    aloft: Query<(), With<Aloft>>,
    own: Query<(), With<OwnLights>>,
    running: Query<(), With<RunningLights>>,
    parents: Query<&ChildOf>,
    standard: Res<Assets<StandardMaterial>>,
    shadows: Option<Res<crate::planet::shadow::SunShadowMaps>>,
    mut lit: ResMut<Assets<FieldLitMaterial>>,
    mut buffers: ResMut<Assets<ShaderStorageBuffer>>,
    mut rows: ResMut<FieldRows>,
) {
    let rows = &mut *rows;
    rows.uploads.rows.clear();
    rows.uploads.lights.clear();
    let Some(shadows) = shadows else {
        return;
    };
    let mut grown = false;
    for (entity, material, room_lights, light_rows) in &added {
        let marked = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| roots.contains(at));
        if !marked {
            continue;
        }
        let Some(base) = standard.get(&material.0) else {
            continue;
        };
        // A flame draws its own light, unlit.
        if base.unlit {
            continue;
        }
        let like_terrain = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| terrain_like.contains(at));
        let plain = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| scene_lit.contains(at));
        let glows_at_night = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| glows.contains(at));
        let orbit = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| in_orbit.contains(at));
        let over = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|at| in_orbit.contains(*at) || aloft.contains(*at));
        // its own lights (design 34): steady, or running round its ring
        let own_lights = if running.contains(entity) {
            2.0
        } else if std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|at| own.contains(at))
        {
            1.0
        } else {
            0.0
        };
        let handle = rows.shared(&material.0, base, &shadows, &mut lit);
        let lights = room_rows(room_lights, light_rows);
        // A mesh that carries room lights may gain some (a craft's lantern),
        // so it keeps room for all of them.
        let cap = if room_lights.is_some() || light_rows.is_some() {
            MAX_ROOM_LIGHTS as u32
        } else {
            0
        };
        let (row, row_grown) = rows.take_row(&mut buffers);
        let (first, lights_grown) = rows.take_lights(cap, &mut buffers);
        grown |= row_grown || lights_grown;
        rows.set_lights(first, &lights);
        rows.set_row(
            row,
            FieldRow {
                look: Vec4::new(
                    if plain {
                        -1.0
                    } else if like_terrain {
                        1.0
                    } else {
                        0.0
                    },
                    1.0,
                    0.0,
                    if glows_at_night { 1.0 } else { 0.0 },
                ),
                lights: Vec4::new(
                    first as f32,
                    lights.len() as f32,
                    if orbit { 1.0 } else { 0.0 },
                    own_lights,
                ),
                ..default()
            },
        );
        rows.slots.insert(
            entity,
            Slot {
                row,
                first,
                cap,
                aloft: over,
                dry: std::iter::once(entity)
                    .chain(parents.iter_ancestors(entity))
                    .any(|at| dry_roots.contains(at)),
            },
        );
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((MeshMaterial3d(handle), bevy::mesh::MeshTag(row)));
    }
    if grown {
        rows.rebind(&mut lit);
    }
}

/// What every root over a world sees this frame ([`SunSeen`]): the star's
/// light past the live world and its air (`pbd_core::eclipse`), from where
/// the root stands, in the planet frame in f64; and the glow of the city
/// under it.
#[allow(clippy::type_complexity)]
pub fn see_the_sun(
    mut commands: Commands,
    roots: Query<(Entity, &GlobalTransform, Option<&SunSeen>), Or<(With<Aloft>, With<InOrbit>)>>,
    sun: Option<Res<crate::sky::Sun>>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    disc: Option<Res<StarDisc>>,
) {
    let (Some(sun), Some(frame)) = (sun, frame) else {
        return;
    };
    if roots.is_empty() {
        return;
    }
    let to_sun = sun.direction().as_dvec3().normalize_or(DVec3::Y);
    let radius = f64::from(planet_radius());
    let air = (!crate::sky::airless())
        .then(|| pbd_core::eclipse::Air::of_shell(radius, f64::from(crate::sky::shell_share())));
    let star = disc.and_then(|d| d.0).unwrap_or_else(|| {
        let d = pbd_core::system::System::star_from_home(sun.clock).length();
        (pbd_core::system::STAR_RADIUS_M / d.max(pbd_core::system::STAR_RADIUS_M)).asin()
    });
    let cfg = crate::planet::terrain_config();
    for (entity, at, had) in &roots {
        let p = at.translation().as_dvec3() - frame.center;
        let s = pbd_core::eclipse::sun_seen(p, radius, air.as_ref(), to_sun, star);
        let now = SunSeen {
            sun: Vec3::new(s[0] as f32, s[1] as f32, s[2] as f32),
            city: if cfg.ecumenopolis.is_some() {
                city_glow(p, radius, to_sun, cfg)
            } else {
                Vec3::ZERO
            },
        };
        if had != Some(&now) {
            // MEASUREMENT (`intro-cutscene` design 31): what it sees, each
            // time it moves by a twentieth.
            let step = |v: Vec3| (v * 20.0).round();
            if had.is_none_or(|h| step(h.sun) != step(now.sun) || step(h.city) != step(now.city)) {
                info!(
                    "SUN_SEEN {entity}: sun ({:.2}, {:.2}, {:.2}) city ({:.3}, {:.3}, {:.3}) at {:.0} m",
                    now.sun.x,
                    now.sun.y,
                    now.sun.z,
                    now.city.x,
                    now.city.y,
                    now.city.z,
                    p.length() - radius
                );
            }
            commands.entity(entity).insert(now);
        }
    }
}

/// The glow a face turned down takes from a lit city under a point `p`
/// (planet frame, m) over a world of radius `radius` covered by it, before
/// its albedo (`intro-cutscene` design 31): among the walls their glow,
/// over the roofs the city's as a glowing surface, and away from the world
/// a glowing sphere's, `(R / d)^2` of it. By the night's share where it
/// stands (the windows burn by it) and the share of city round the point
/// under it (none over the sea).
pub fn city_glow(
    p: DVec3,
    radius: f64,
    to_sun: DVec3,
    cfg: &pbd_core::planet_gen::TerrainConfig,
) -> Vec3 {
    let d = p.length();
    if d <= 1.0 {
        return Vec3::ZERO;
    }
    let up = p / d;
    let e = up.dot(to_sun) as f32;
    let t = ((e + 0.13) / 0.33).clamp(0.0, 1.0);
    let night = 1.0 - t * t * (3.0 - 2.0 * t);
    if night <= 0.0 {
        return Vec3::ZERO;
    }
    let nadir = up.as_vec3();
    let over = (d - radius) as f32 - pbd_core::ecumenopolis::ground_m(cfg, nadir);
    // The city round the point under it, out as far as the craft is high
    // (at least a lot or two): the share of 19 points (the one under it and
    // two rings) over the sea, each eased over a metre either side of the
    // shore so a coast passing under it moves the share without a step.
    let reach = (over.max(40.0) / radius as f32).min(0.5);
    let side = nadir.any_orthonormal_vector();
    let other = nadir.cross(side);
    let ring = |n: usize, r: f32| {
        (0..n).map(move |k| {
            let a = (k as f32 + 0.5 * (n % 12) as f32) * std::f32::consts::TAU / n as f32;
            (nadir + (side * a.cos() + other * a.sin()) * r).normalize()
        })
    };
    let dry = std::iter::once(nadir)
        .chain(ring(6, 0.5 * reach))
        .chain(ring(12, reach))
        .map(|dir| {
            let h = pbd_core::planet_gen::surface_altitude(cfg, dir) - cfg.sea_level_m;
            let t = ((h + 1.0) / 2.0).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .sum::<f32>()
        / 19.0;
    let k = (over / (2.0 * CITY_ROOF_M)).clamp(0.0, 1.0);
    let roofs = 1.0 + (CITY_ROOF_SHARE - 1.0) * k * k * (3.0 - 2.0 * k);
    let sphere = (radius / d).powi(2).min(1.0) as f32;
    CITY_WALL_GLOW * (roofs * sphere * night * dry)
}

/// Give back the rows of the meshes that are gone, and every so often the
/// shared materials whose base material is gone with them.
fn drop_the_field(
    mut gone: RemovedComponents<MeshMaterial3d<FieldLitMaterial>>,
    standard: Res<Assets<StandardMaterial>>,
    mut rows: ResMut<FieldRows>,
    mut frames: Local<u32>,
) {
    let rows = &mut *rows;
    for entity in gone.read() {
        if let Some(slot) = rows.slots.remove(&entity) {
            rows.free.push(slot.row);
        }
    }
    *frames = frames.wrapping_add(1);
    if (*frames).is_multiple_of(600) {
        rows.shared.retain(|base, _| standard.get(*base).is_some());
    }
}

/// The bounds of a mesh in the render frame, from its local box and where it
/// is; half a metre round its origin where it has no box yet.
fn world_bounds(transform: &GlobalTransform, aabb: Option<&Aabb>) -> (Vec3, Vec3) {
    let Some(aabb) = aabb else {
        let at = transform.translation();
        return (at - Vec3::splat(0.5), at + Vec3::splat(0.5));
    };
    let (centre, half) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    for i in 0..8 {
        let sign = Vec3::new(
            if i & 1 == 0 { -1.0 } else { 1.0 },
            if i & 2 == 0 { -1.0 } else { 1.0 },
            if i & 4 == 0 { -1.0 } else { 1.0 },
        );
        let corner = transform.transform_point(centre + half * sign);
        low = low.min(corner);
        high = high.max(corner);
    }
    (low, high)
}

/// What a field-lit mesh's corners last read (`town-frame-time` decision 1):
/// the corners where it stood, the points they read (ground-clamped), the
/// field they were read from and what it said. The generator's ground is
/// asked again only when the mesh moves, the field only when it changes.
struct Corners {
    raw: [Vec3; 8],
    /// Each corner's ground (its radius) and where it was asked: the
    /// generator is asked again only once the corner has gone `GROUND_REASK_M`
    /// from there (`memory-leak`, towns at 60 fps: asked every frame for every
    /// moving townsperson's corners it was most of a town's frame).
    ground: [(Vec3, f32); 8],
    points: [Vec3; 8],
    key: (usize, u64, bool),
    sky: [Vec4; 2],
    block: [Vec4; 2],
    /// The frame it was last used in, so a despawned mesh's entry goes.
    seen: u32,
    /// What the corners showed when a new field moved them under a still
    /// mesh, and when: they blend from it to `sky` and `block`
    /// (`baked-light-ease` 7.6).
    from: Option<(f32, [Vec4; 2], [Vec4; 2])>,
}

impl Corners {
    /// What the corners show `now_s` seconds into the app: the field they
    /// read, blended in from what they showed before it if a new field came
    /// in under a still mesh.
    fn shown(&self, now_s: f32) -> ([Vec4; 2], [Vec4; 2]) {
        let Some((since, sky, block)) = self.from else {
            return (self.sky, self.block);
        };
        let t = light::bake_blend(now_s - since);
        (
            [sky[0].lerp(self.sky[0], t), sky[1].lerp(self.sky[1], t)],
            [
                block[0].lerp(self.block[0], t),
                block[1].lerp(self.block[1], t),
            ],
        )
    }
}

/// How far a mesh's corner goes before its ground is asked again, m. The
/// ground stands in whole metres on cells 2.8 m across.
const GROUND_REASK_M: f32 = 0.25;

/// Sample the field at every field-lit mesh's eight corners, each frame
/// (`lamps-and-lanterns` decision 2), and write its row. A mesh that has not
/// moved, under a field that has not changed, keeps what its corners read
/// last (`town-frame-time` decision 1), and its row is written only when it
/// changes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn light_from_the_field(
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    sun: Option<Res<crate::sky::Sun>>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    meshes: Query<
        (
            Entity,
            &GlobalTransform,
            Option<&Aabb>,
            Option<&SkyShare>,
            Option<&ChildOf>,
            Option<&BakedField>,
            Option<&Swimmer>,
            Option<&FieldFrom>,
        ),
        With<MeshMaterial3d<FieldLitMaterial>>,
    >,
    faded: Query<&Faded>,
    sun_seen: Query<&SunSeen>,
    sky_light: Option<Res<crate::tone::SkyLight>>,
    carried: Option<Res<crate::carried_light::CarriedLights>>,
    mut rows: ResMut<FieldRows>,
    mut read: Local<(u32, std::collections::HashMap<Entity, Corners>)>,
    frame_count: Option<Res<crate::loading::FrameCount>>,
    (time, build_view, crossed, assembling, sealed, up_from): (
        Option<Res<Time>>,
        Option<Res<crate::build_view::BuildView>>,
        Query<&CrossFaded>,
        Query<&Assembling>,
        Option<Res<SealedView>>,
        Query<&ChildOf>,
    ),
    moonlight: Option<Res<crate::moonlight::Moonlight>>,
) {
    let sealed = sealed.is_some_and(|s| s.0);
    let now_s = time.map_or(0.0, |t| t.elapsed_secs());
    let sky_light = sky_light.map(|s| *s).unwrap_or_default();
    let centre = frame
        .map(|frame| frame.center.as_vec3())
        .unwrap_or(Vec3::ZERO);
    // The reef's surge clock, as the CPU sway read it.
    let sway_clock = sun
        .as_deref()
        .map_or(now_s as f64, |s| s.clock.seconds)
        .rem_euclid(3600.0) as f32;
    let toward_sun = sun.map(|sun| sun.direction()).unwrap_or(Vec3::Y);
    let rows = &mut *rows;
    rows.uploads.view = FieldView {
        centre: centre.extend(0.0),
        sun: toward_sun.extend(0.0),
        model: Vec4::new(
            if sky_light.new_model { 1.0 } else { 0.0 },
            sky_light.cover,
            sky_light.lamp_glow,
            sky_light.shadow_spread,
        ),
        sky_sh: sky_light.sh,
        carried: carried.as_deref().map_or(
            [Vec4::ZERO; 2 * crate::carried_light::MAX_CARRIED_LIGHTS],
            crate::carried_light::CarriedLights::packed,
        ),
        cut: crate::build_view::Cutaway::packed(build_view.as_deref().and_then(|v| v.cutaway())),
        // yzw: the world's star's tint on its light (`intro-cutscene` 23y).
        sway: {
            let tint = crate::sky::air_now().sun;
            Vec4::new(sway_clock, tint.x, tint.y, tint.z)
        },
        moons: moonlight
            .as_deref()
            .map_or([Vec4::ZERO; 4], crate::moonlight::Moonlight::packed),
    };
    let key = match (&fine, &contact) {
        (Some(fine), Some(contact)) => (
            std::sync::Arc::as_ptr(&fine.set) as usize,
            fine.set.columns.light_version(),
            contact.serves(&fine.set),
        ),
        _ => (0, 0, false),
    };
    let (count, cache) = &mut *read;
    *count = count.wrapping_add(1);
    let now = *count;
    // MEASUREMENT (`town-frame-time`): this system's time and how many rows
    // it rewrote, each frame it passes 2 ms.
    let started = std::time::Instant::now();
    let (mut seen, mut rewritten) = (0usize, 0usize);
    // MEASUREMENT (`memory-leak`, towns at 60 fps): corners re-read because
    // the mesh moved, and because the field changed under a still one.
    let (mut read_moved, mut read_relit) = (0usize, 0usize);
    // MEASUREMENT (`baked-light-ease`): still meshes whose corners a new
    // field moved this frame, and the most any corner moved.
    let mut corners_moved = (0usize, 0.0f32);
    let mut borrowed = Vec::new();
    for (entity, transform, aabb, share, parent, baked, swimmer, from) in &meshes {
        let Some(slot) = rows.slots.get(&entity).copied() else {
            continue;
        };
        seen += 1;
        if let Some(from) = from {
            borrowed.push((slot.row, from.0, swimmer.copied()));
            continue;
        }
        let current = rows.rows[slot.row as usize];
        let (low, high) = world_bounds(transform, aabb);
        // on its parent, or its parent's parent (a piece in a holder under a
        // faded root: `intro-cutscene` design 29, a ruin's props)
        let gone = parent
            .and_then(|p| {
                faded.get(p.parent()).ok().or_else(|| {
                    up_from
                        .get(p.parent())
                        .ok()
                        .and_then(|g| faded.get(g.parent()).ok())
                })
            })
            .map_or(0.0, |f| f.0.clamp(0.0, 1.0));
        let like_terrain = current.look.x > 0.5;
        let raw: [Vec3; 8] = std::array::from_fn(|i| {
            Vec3::new(
                if i & 1 == 0 { low.x } else { high.x },
                if i & 2 == 0 { low.y } else { high.y },
                if i & 4 == 0 { low.z } else { high.z },
            ) - centre
        });
        let entry = cache.entry(entity).or_insert_with(|| Corners {
            // NaN is never near, so the first frame reads everything.
            raw: [Vec3::NAN; 8],
            ground: [(Vec3::NAN, 0.0); 8],
            points: raw,
            key,
            sky: [Vec4::ONE; 2],
            block: [Vec4::ZERO; 2],
            seen: now,
            from: None,
        });
        entry.seen = now;
        let still = entry
            .raw
            .iter()
            .zip(&raw)
            .all(|(a, b)| (*a - *b).abs().max_element() <= 1e-3);
        if !still {
            entry.raw = raw;
            let mut k = 0;
            let ground = &mut entry.ground;
            entry.points = raw.map(|mut at| {
                let corner = k;
                k += 1;
                // A town's mesh spans the town, and its box, square to the
                // render frame's axes, reaches into the ground wherever the
                // town's up is tilted from them: at Theringford two corners
                // of every piece's box read the rock's dark
                // (`cities-in-the-world` slice 4a). A corner under the ground
                // reads the field just over it instead: the town stands on
                // the ground, never in it.
                if like_terrain && let Some(up) = at.try_normalize() {
                    let (asked_at, radius) = &mut ground[corner];
                    let off = asked_at.distance(at);
                    if off.is_nan() || off > GROUND_REASK_M {
                        *asked_at = at;
                        *radius = planet_radius()
                            + pbd_core::column::surface_m(crate::planet::terrain_config(), up)
                            + GROUND_CLEAR_M;
                    }
                    if at.length() < *radius {
                        at = up * *radius;
                    }
                }
                at
            });
        }
        if !still || entry.key != key {
            let relit = still && entry.key != key;
            if relit {
                read_relit += 1;
            } else {
                read_moved += 1;
            }
            // What is on screen now, which a new field under a still mesh
            // blends from (`baked-light-ease` 7.6).
            let was = entry.shown(now_s);
            entry.key = key;
            for (i, at) in entry.points.iter().enumerate() {
                let (sky, block) = match (&fine, &contact) {
                    (Some(fine), Some(contact)) => field_at(fine, contact, *at),
                    _ => (1.0, 0.0),
                };
                entry.sky[i / 4][i % 4] = sky;
                entry.block[i / 4][i % 4] = block;
            }
            if relit {
                let moved = (0..2)
                    .map(|k| {
                        (entry.sky[k] - was.0[k])
                            .abs()
                            .max_element()
                            .max((entry.block[k] - was.1[k]).abs().max_element())
                    })
                    .fold(0.0f32, f32::max);
                if moved > 1e-3 {
                    corners_moved.0 += 1;
                    corners_moved.1 = corners_moved.1.max(moved);
                    entry.from = Some((now_s, was.0, was.1));
                }
            } else {
                // A mesh that moves takes its corners at once: its light
                // follows it, continuously.
                entry.from = None;
            }
        }
        let (sky, block) = if sealed {
            ([Vec4::ZERO; 2], [Vec4::ZERO; 2])
        } else {
            entry.shown(now_s)
        };
        if entry
            .from
            .is_some_and(|(since, ..)| light::bake_blend(now_s - since) >= 1.0)
        {
            entry.from = None;
        }
        // A town's outside: how far it has blended from the bake before the
        // one it carries, and that it carries one (`baked-light-ease` 7.4).
        let (blend, carries) = baked.map_or((0.0, 0.0), |b| (b.blend(now_s), 1.0));
        let mut row = FieldRow {
            low: low.extend(0.0),
            high: high.extend(if slot.dry { 1.0 } else { 0.0 }),
            fade: Vec4::new(
                gone,
                blend,
                carries,
                crossed.get(entity).map_or(0.0, |c| c.packed()),
            ),
            sky,
            block,
            look: current.look,
            lights: current.lights,
            swim: swimmer.map_or(Vec4::ZERO, |s| s.wave),
            tint: swimmer.map_or(Vec4::ZERO, |s| s.tint),
            build: parent
                .and_then(|p| assembling.get(p.parent()).ok())
                .map_or(Vec4::ZERO, |a| a.packed()),
            // sealed (`SealedView`): no star and no city reach it either
            aloft: slot
                .aloft
                .filter(|_| !sealed)
                .and_then(|root| sun_seen.get(root).ok())
                .map_or([Vec4::ZERO; 2], |s| [s.sun.extend(1.0), s.city.extend(0.0)]),
        };
        row.look.y = share.map_or(1.0, |s| s.sky);
        row.look.z = if sealed {
            SEALED_LOOK_Z
        } else {
            share.map_or(0.0, |s| s.bounce)
        };
        let moved = (current.low - row.low).abs().max_element() > 1e-3
            || current.look != row.look
            || current.fade != row.fade
            || current.swim != row.swim
            || current.tint != row.tint
            || current.build != row.build
            || current.aloft != row.aloft
            || (current.high - row.high).abs().max_element() > 1e-3
            || (0..2).any(|k| {
                (current.sky[k] - row.sky[k]).abs().max_element() > 1e-3
                    || (current.block[k] - row.block[k]).abs().max_element() > 1e-3
            });
        if moved {
            rows.set_row(slot.row, row);
            rewritten += 1;
        }
    }
    // A creature's parts: its body's light, their own wave and tint.
    for (row, from, swimmer) in borrowed {
        let Some(source) = rows.slots.get(&from).map(|s| rows.rows[s.row as usize]) else {
            continue;
        };
        let current = rows.rows[row as usize];
        let mut look = current.look;
        // a part's own look carries no room's bounce (as `take_the_field`
        // set it); sealed, no daylight
        look.z = if sealed { SEALED_LOOK_Z } else { 0.0 };
        let next = FieldRow {
            look,
            lights: current.lights,
            swim: swimmer.map_or(Vec4::ZERO, |s| s.wave),
            tint: swimmer.map_or(Vec4::ZERO, |s| s.tint),
            ..source
        };
        if next != current {
            rows.set_row(row, next);
            rewritten += 1;
        }
    }
    // Every so often, forget the meshes that are gone.
    if now % 600 == 0 {
        cache.retain(|_, c| c.seen == now);
    }
    if corners_moved.0 > 0 {
        info!(
            "BAKED_LIGHT frame={} corners re-read under a new field: {} meshes moved, the most {:.3}",
            frame_count.map_or(0, |c| c.0),
            corners_moved.0,
            corners_moved.1
        );
    }
    crate::planet::lod::spent(
        &format!(
            "field corners: {seen} meshes, {rewritten} rows rewritten, read {read_moved} moved {read_relit} relit"
        ),
        started,
    );
}

/// Pack a mesh's room lights again when they change: a light a craft carries
/// moves with it.
/// The field-lit meshes whose room lights changed this frame.
type ChangedRoomLights<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static RoomLights>,
        Option<&'static LightRows>,
    ),
    (
        Or<(Changed<RoomLights>, Changed<LightRows>)>,
        With<MeshMaterial3d<FieldLitMaterial>>,
    ),
>;

fn repack_room_lights(meshes: ChangedRoomLights, mut rows: ResMut<FieldRows>) {
    for (entity, room, given) in &meshes {
        let Some(slot) = rows.slots.get(&entity).copied() else {
            continue;
        };
        let mut packed = room_rows(room, given);
        packed.truncate(slot.cap as usize);
        rows.set_lights(slot.first, &packed);
        let mut row = rows.rows[slot.row as usize];
        if row.lights.y != packed.len() as f32 {
            row.lights.y = packed.len() as f32;
            rows.set_row(slot.row, row);
        }
    }
}

/// The render world's copy of every row, light and the view, and how much of
/// each the GPU has not been given yet.
#[derive(Resource, Default)]
struct FieldMirror {
    view: FieldView,
    rows: Vec<FieldRow>,
    lights: Vec<LightRow>,
    dirty_rows: Option<(u32, u32)>,
    dirty_lights: Option<(u32, u32)>,
    buffers: FieldUploads,
    /// The GPU buffers last written, so a new one is written whole.
    written: [Option<bevy::render::render_resource::BufferId>; 4],
}

fn widen(range: &mut Option<(u32, u32)>, at: u32) {
    *range = Some(range.map_or((at, at + 1), |(a, b)| (a.min(at), b.max(at + 1))));
}

/// Copy this frame's changes into the render world's mirror. The uploads
/// are emptied as the next frame's field systems start; while the world is
/// loading they are not, and the same rows are copied again, harmlessly.
fn extract_the_field(
    rows: bevy::render::Extract<Option<Res<FieldRows>>>,
    mut mirror: ResMut<FieldMirror>,
) {
    let Some(rows) = rows.as_ref() else {
        return;
    };
    let up = &rows.uploads;
    let mirror = &mut *mirror;
    mirror.view = up.view;
    mirror.buffers.view_buffer = up.view_buffer.clone();
    mirror.buffers.rows_buffer = up.rows_buffer.clone();
    mirror.buffers.lights_buffer = up.lights_buffer.clone();
    mirror.buffers.swim_buffer = up.swim_buffer.clone();
    if !std::sync::Arc::ptr_eq(&mirror.buffers.swim, &up.swim) {
        mirror.buffers.swim = up.swim.clone();
        mirror.written[3] = None;
    }
    for (at, row) in &up.rows {
        let i = *at as usize;
        if mirror.rows.len() <= i {
            mirror.rows.resize(i + 1, FieldRow::default());
        }
        mirror.rows[i] = *row;
        widen(&mut mirror.dirty_rows, *at);
    }
    for (at, light) in &up.lights {
        let i = *at as usize;
        if mirror.lights.len() <= i {
            mirror.lights.resize(i + 1, LightRow::default());
        }
        mirror.lights[i] = *light;
        widen(&mut mirror.dirty_lights, *at);
    }
}

/// Write what changed into the GPU's buffers in place: the shared materials'
/// bind groups never change. A buffer the GPU has not seen before is
/// written whole.
fn write_the_field(
    mut mirror: ResMut<FieldMirror>,
    storage: Res<bevy::render::render_asset::RenderAssets<GpuShaderStorageBuffer>>,
    queue: Res<bevy::render::renderer::RenderQueue>,
) {
    let mirror = &mut *mirror;
    if let Some(gpu) = storage.get(&mirror.buffers.view_buffer) {
        queue.write_buffer(&gpu.buffer, 0, &mirror.view.bytes());
        mirror.written[0] = Some(gpu.buffer.id());
    }
    if let Some(gpu) = storage.get(&mirror.buffers.rows_buffer) {
        let whole = mirror.written[1] != Some(gpu.buffer.id());
        let range = if whole {
            Some((0, mirror.rows.len() as u32))
        } else {
            mirror.dirty_rows
        };
        if let Some((a, b)) = range {
            let b = b.min((gpu.buffer.size() / FieldRow::BYTES) as u32);
            if a < b {
                let vec4s: Vec<Vec4> = mirror.rows[a as usize..b as usize]
                    .iter()
                    .flat_map(FieldRow::vec4s)
                    .collect();
                let bytes = vec4_bytes(&vec4s);
                queue.write_buffer(&gpu.buffer, a as u64 * FieldRow::BYTES, &bytes);
            }
        }
        mirror.written[1] = Some(gpu.buffer.id());
        mirror.dirty_rows = None;
    }
    if let Some(gpu) = storage.get(&mirror.buffers.lights_buffer) {
        let whole = mirror.written[2] != Some(gpu.buffer.id());
        let range = if whole {
            Some((0, mirror.lights.len() as u32))
        } else {
            mirror.dirty_lights
        };
        if let Some((a, b)) = range {
            let b = b.min((gpu.buffer.size() / LightRow::BYTES) as u32);
            if a < b {
                let vec4s: Vec<Vec4> = mirror.lights[a as usize..b as usize]
                    .iter()
                    .flat_map(LightRow::vec4s)
                    .collect();
                let bytes = vec4_bytes(&vec4s);
                queue.write_buffer(&gpu.buffer, a as u64 * LightRow::BYTES, &bytes);
            }
        }
        mirror.written[2] = Some(gpu.buffer.id());
        mirror.dirty_lights = None;
    }
    // The body-wave table: whole, once to each buffer, once it is set.
    if let Some(gpu) = storage.get(&mirror.buffers.swim_buffer)
        && mirror.written[3] != Some(gpu.buffer.id())
        && !mirror.buffers.swim.is_empty()
    {
        let bytes = vec4_bytes(mirror.buffers.swim.iter());
        let bytes = &bytes[..bytes.len().min(gpu.buffer.size() as usize)];
        queue.write_buffer(&gpu.buffer, 0, bytes);
        mirror.written[3] = Some(gpu.buffer.id());
    }
}

/// How far over the ground a town's buried bound reads the field, metres:
/// half a layer, in the air of the cell on top.
const GROUND_CLEAR_M: f32 = 0.5;

/// A town's outside mesh, lit from the field vertex by vertex
/// (`cities-in-the-world`, "Finding: the stair towers have no light"): the
/// fine set and the relight it was last baked from. Its mesh carries the
/// field's `(sky, block)` in its second UV channel, `-1` until baked.
/// What a town's outside was baked from, and the bake in progress
/// (`frame-budget` 4.3).
#[derive(Component, Default, Clone, Debug)]
pub struct BakedField {
    /// The field the vertices carry now.
    pub baked: Option<BakeSource>,
    /// The town's cap: its mean direction and angular radius, taken once.
    bounds: Option<(Vec3, f32)>,
    /// A bake being made a slice a frame, swapped in whole when done.
    pending: Option<PendingBake>,
    /// The ground under each vertex's bake point (its radius), asked of the
    /// generator once: a town's outside does not move, and it is baked again
    /// on every set that lands (`memory-leak`, towns at 60 fps).
    ground: Vec<f32>,
    /// When the bake it carries was swapped in, seconds of the app's clock:
    /// it blends from the one before it (its vertex colour) from then
    /// (`baked-light-ease` 7.4). None before its first.
    swapped_s: Option<f32>,
    /// Where its bake read the field, and a digest of what the field held
    /// there (`memory-leak` cut 9): a set that lands with the same digest
    /// leaves the bake as it is.
    probes: Vec<(Vec3, u16)>,
    digest: Option<u64>,
    /// The probes' finest cells under one set (its pointer): looked up once a
    /// set, not on every light change (the shipyard playtest: 130 ms a
    /// change for five towns' probes, a change a second while building).
    probe_cells: Option<(usize, Vec<(Option<usize>, u16)>)>,
}

impl BakedField {
    /// How far the mesh has blended from the bake before to the one it
    /// carries, `now_s` seconds into the app: one when there is nothing to
    /// blend from.
    pub fn blend(&self, now_s: f32) -> f32 {
        self.swapped_s.map_or(1.0, |s| light::bake_blend(now_s - s))
    }
}

/// Where a bake's light came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BakeSource {
    /// No column of the fine set reaches the town: every vertex reads open
    /// sky, whichever set it is.
    Open,
    /// The set (by pointer) and its light version.
    Field(usize, u64),
}

#[derive(Clone, Debug)]
struct PendingBake {
    source: BakeSource,
    done: Vec<[f32; 2]>,
    /// Each finest cell and lower layer the bake has read, by the cell's
    /// key: one direction into it.
    probes: std::collections::HashMap<(u32, u16), Vec3>,
}

/// The lower of the two layers `light::sample` reads between at `point`.
fn probe_layer(point: Vec3) -> u16 {
    let layer = point.length() - planet_radius() - pbd_core::column::BASE_M as f32;
    (layer - 0.5)
        .floor()
        .clamp(0.0, (pbd_core::column::LAYERS - 1) as f32) as u16
}

/// The digest of what the field holds at a town's probes under this set.
fn probes_digest(fine: &PlanetFine, contact: &PlanetContact, probes: &[(Vec3, u16)]) -> u64 {
    let at: Vec<(Option<usize>, u16)> = probes
        .iter()
        .map(|&(dir, lo)| (contact.finest_cell(dir), lo))
        .collect();
    fine.set.columns.light_digest(&at)
}

/// What a town's outside reads before it is baked: the shader takes the
/// corners where it finds this.
pub const UNBAKED: [f32; 2] = [-1.0, 0.0];

/// The bake before, in a town's vertex colour, where there was none: the
/// shader blends from the corners where it finds this (`baked-light-ease`
/// 7.4). Alpha one, so the colour never thins a cut-out leaf in the shadow
/// pass, which reads it as a tint.
pub const UNBAKED_BEFORE: [f32; 4] = [-1.0, 0.0, 0.0, 1.0];

/// The bake to keep in a town's vertex colour when a new one is swapped in
/// (`baked-light-ease` 7.4): what the mesh shows now, which is the bake it
/// carries (`shown`) blended from the one before it (`before`) by `blend`. A
/// vertex not yet baked keeps the marker, and blends from the corners.
pub fn bake_before(
    shown: &[[f32; 2]],
    before: &[[f32; 4]],
    blend: f32,
    count: usize,
) -> Vec<[f32; 4]> {
    (0..count)
        .map(|i| {
            let Some(&[sky, block]) = shown.get(i) else {
                return UNBAKED_BEFORE;
            };
            if sky < 0.0 {
                return UNBAKED_BEFORE;
            }
            match before.get(i) {
                Some(was) if was[0] >= 0.0 && blend < 1.0 => [
                    was[0] + (sky - was[0]) * blend,
                    was[1] + (block - was[1]) * blend,
                    0.0,
                    1.0,
                ],
                _ => [sky, block, 0.0, 1.0],
            }
        })
        .collect()
}

/// How far in front of its face a vertex reads the field, metres: in the
/// air the face looks into, not the wall it is on.
const BAKE_FRONT_M: f32 = 0.3;

/// The most main-thread time the bakes take in a frame. A vertex costs about
/// 0.45 µs (a height and a field sample), a walled town about 158,000 of them:
/// baked whole it was a 67-75 ms frame on every landing (measured 2026-10-28).
/// Sliced, a town is baked over about 35 frames and swapped in whole.
const BAKE_BUDGET: std::time::Duration = std::time::Duration::from_micros(2_000);

/// How many vertices a slice bakes between looks at the clock.
const BAKE_SLICE: usize = 512;

/// How far past a town's cap a column of the set can still light it: two
/// tile widths and the read in front of a face.
const BAKE_REACH_M: f32 = 6.0 + BAKE_FRONT_M;

/// Each vertex's `(sky, block)`: the field at the point `BAKE_FRONT_M` in
/// front of it along its normal, positions and normals in the planet's
/// frame. `field` answers a point.
pub fn bake_vertices(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    field: impl Fn(Vec3) -> (f32, f32),
) -> Vec<[f32; 2]> {
    positions
        .iter()
        .zip(normals)
        .map(|(p, n)| {
            let (sky, block) = field(Vec3::from(*p) + Vec3::from(*n) * BAKE_FRONT_M);
            [sky, block]
        })
        .collect()
}

/// A town's cap from its vertices: their mean direction and the widest angle
/// from it.
fn cap_of(positions: &[[f32; 3]]) -> Option<(Vec3, f32)> {
    let mean = positions
        .iter()
        .fold(Vec3::ZERO, |sum, p| {
            sum + Vec3::from(*p).normalize_or_zero()
        })
        .try_normalize()?;
    let widest = positions
        .iter()
        .map(|p| mean.dot(Vec3::from(*p).normalize_or(mean)).clamp(-1.0, 1.0))
        .fold(1.0f32, f32::min)
        .acos();
    Some((mean, widest))
}

/// Bake every town's outside from the field whenever the light it reads can
/// have changed: a fine set that reaches it landing, a dig, a lamp, dusk and
/// dawn. A town no column of the set reaches reads open sky from any set and
/// is baked open once, not again on every landing (`frame-budget` 4.3). A
/// bake that reads the field is made a slice a frame, under `BAKE_BUDGET`,
/// and swapped in whole, so the town never shows half of each. A point under
/// the ground reads the air just over it, as a corner does.
fn bake_town_outsides(
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut outsides: Query<(&Mesh3d, &mut BakedField)>,
    count: Option<Res<crate::loading::FrameCount>>,
    time: Option<Res<Time>>,
) {
    let frame = count.map_or(0, |c| c.0);
    let now_s = time.map_or(0.0, |t| t.elapsed_secs());
    let (Some(fine), Some(contact)) = (fine, contact) else {
        return;
    };
    if !contact.serves(&fine.set) {
        return;
    }
    let key = BakeSource::Field(
        std::sync::Arc::as_ptr(&fine.set) as usize,
        fine.set.columns.light_version(),
    );
    let config = crate::planet::terrain_config();
    let started = std::time::Instant::now();
    let mut baked_vertices = 0usize;
    let mut kept = 0usize;
    for (mesh, mut state) in &mut outsides {
        let state = &mut *state;
        let _town = SpentGuard(std::time::Instant::now(), state.probes.len(), "town");
        // What this town's light comes from under this set.
        if state.bounds.is_none() {
            let Some(m) = meshes.get(&mesh.0) else {
                continue;
            };
            let Some(positions) = m
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
            else {
                continue;
            };
            state.bounds = cap_of(positions);
        }
        let Some((centre, angle)) = state.bounds else {
            continue;
        };
        let want = if fine
            .set
            .columns
            .reaches(centre, angle + BAKE_REACH_M / planet_radius())
        {
            key
        } else {
            BakeSource::Open
        };
        if state.baked == Some(want) {
            state.pending = None;
            continue;
        }
        // The light where it reads unchanged under this set: the bake it
        // carries is what a new one would be.
        if let (BakeSource::Field(..), Some(digest)) = (want, state.digest)
            && matches!(state.baked, Some(BakeSource::Field(..)))
            && !state.probes.is_empty()
            && {
                let set = std::sync::Arc::as_ptr(&fine.set) as usize;
                if state.probe_cells.as_ref().is_none_or(|(s, _)| *s != set) {
                    // MEASUREMENT (vehicle-yards, frame spikes while building).
                    let looked = std::time::Instant::now();
                    let _probes = state.probes.len();
                    let _guard = scopeguard_spent(looked, _probes);
                    let at = state
                        .probes
                        .iter()
                        .map(|&(dir, lo)| (contact.finest_cell(dir), lo))
                        .collect();
                    state.probe_cells = Some((set, at));
                }
                let _digest = SpentGuard(std::time::Instant::now(), state.probes.len(), "digest");
                state
                    .probe_cells
                    .as_ref()
                    .is_some_and(|(_, at)| fine.set.columns.light_digest(at) == digest)
            }
        {
            state.baked = Some(want);
            state.pending = None;
            kept += 1;
            continue;
        }
        // Read, not written, until a bake is swapped in (`memory-leak` cut
        // 7): a mesh taken mutably is a changed mesh, and Bevy uploads the
        // whole town to the GPU again, every frame a bake was in progress.
        let Some(m) = meshes.get(&mesh.0) else {
            continue;
        };
        let Some(count) = m.attribute(Mesh::ATTRIBUTE_POSITION).map(|a| a.len()) else {
            continue;
        };
        if want == BakeSource::Open {
            // Open sky everywhere: no field to read, nothing to slice.
            let open = vec![[1.0f32, 0.0]; count];
            log_bake_change(frame, true, uv_1(m), &open);
            if let Some(m) = meshes.get_mut(&mesh.0) {
                swap_bake(m, state, open, now_s);
            }
            state.baked = Some(BakeSource::Open);
            state.pending = None;
            continue;
        }
        if started.elapsed() >= BAKE_BUDGET {
            continue;
        }
        let (Some(positions), Some(normals)) = (
            m.attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3()),
            m.attribute(Mesh::ATTRIBUTE_NORMAL)
                .and_then(|a| a.as_float3()),
        ) else {
            continue;
        };
        if state.pending.as_ref().is_none_or(|p| p.source != want) {
            state.pending = Some(PendingBake {
                source: want,
                done: Vec::with_capacity(count),
                probes: Default::default(),
            });
        }
        let Some(pending) = state.pending.as_mut() else {
            continue;
        };
        if state.ground.len() != count {
            state.ground = vec![f32::NAN; count];
        }
        let ground = &mut state.ground;
        while pending.done.len() < count && started.elapsed() < BAKE_BUDGET {
            let from = pending.done.len();
            let to = (from + BAKE_SLICE).min(count);
            for i in from..to {
                let at = Vec3::from(positions[i]) + Vec3::from(normals[i]) * BAKE_FRONT_M;
                let Some(up) = at.try_normalize() else {
                    pending.done.push([1.0, 0.0]);
                    continue;
                };
                if ground[i].is_nan() {
                    ground[i] =
                        planet_radius() + pbd_core::column::surface_m(config, up) + GROUND_CLEAR_M;
                }
                let at = if at.length() < ground[i] {
                    up * ground[i]
                } else {
                    at
                };
                let (sky, block) = field_at(&fine, &contact, at);
                pending.done.push([sky, block]);
                if let Some(dir) = at.try_normalize()
                    && let Some(record) = contact.finest_cell(dir)
                    && let Some(cell) = fine.set.finest_records().get(record)
                {
                    pending
                        .probes
                        .entry((cell.key(), probe_layer(at)))
                        .or_insert(dir);
                }
            }
            baked_vertices += to - from;
        }
        if pending.done.len() == count {
            let done = std::mem::take(&mut pending.done);
            let mut probes: Vec<(Vec3, u16)> = pending
                .probes
                .drain()
                .map(|((_, lo), dir)| (dir, lo))
                .collect();
            // In a fixed order, so the same probes give the same digest.
            probes.sort_by(|a, b| {
                (a.1, a.0.x, a.0.y, a.0.z)
                    .partial_cmp(&(b.1, b.0.x, b.0.y, b.0.z))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            state.digest = Some(probes_digest(&fine, &contact, &probes));
            state.probes = probes;
            state.probe_cells = None;
            state.pending = None;
            log_bake_change(frame, false, uv_1(m), &done);
            if let Some(m) = meshes.get_mut(&mesh.0) {
                swap_bake(m, state, done, now_s);
            }
            state.baked = Some(want);
        }
    }
    if baked_vertices > 0 {
        crate::planet::lod::spent(&format!("town bake: {baked_vertices} vertices"), started);
    }
    if kept > 0 {
        crate::planet::lod::spent(&format!("town bake kept: {kept} towns"), started);
    }
}

/// MEASUREMENT (vehicle-yards, frame spikes while building): logs how long
/// a town's probe cells took to look up, when it is dropped.
struct SpentGuard(std::time::Instant, usize, &'static str);
impl Drop for SpentGuard {
    fn drop(&mut self) {
        crate::planet::lod::spent(&format!("town {}: {} probes", self.2, self.1), self.0);
    }
}
fn scopeguard_spent(at: std::time::Instant, probes: usize) -> SpentGuard {
    SpentGuard(at, probes, "lookup")
}

/// A mesh's baked `(sky, block)` per vertex, if it carries them.
fn uv_1(mesh: &Mesh) -> Option<&[[f32; 2]]> {
    match mesh.attribute(Mesh::ATTRIBUTE_UV_1)? {
        bevy::mesh::VertexAttributeValues::Float32x2(values) => Some(values),
        _ => None,
    }
}

/// A town's bake before the one it carries, kept in its vertex colour.
fn colours(mesh: &Mesh) -> Option<&[[f32; 4]]> {
    match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
        bevy::mesh::VertexAttributeValues::Float32x4(values) => Some(values),
        _ => None,
    }
}

/// Swap a new bake into a town's outside without a step
/// (`baked-light-ease` 7.4): what it shows now goes into its vertex colour,
/// the new bake into `UV_1`, and it blends from the one to the other from
/// `now_s`. Both attributes were there from its spawn, so the mesh's layout
/// is the same before and after.
fn swap_bake(mesh: &mut Mesh, state: &mut BakedField, new: Vec<[f32; 2]>, now_s: f32) {
    let before = bake_before(
        uv_1(mesh).unwrap_or(&[]),
        colours(mesh).unwrap_or(&[]),
        state.blend(now_s),
        new.len(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, before);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, new);
    state.swapped_s = Some(now_s);
}

/// MEASUREMENT (`baked-light-ease`): how far a town's swap moves its
/// vertices' light, logged the frame it is swapped in. A vertex still
/// unbaked before (it read the corners) is counted apart.
fn log_bake_change(frame: u64, open: bool, old: Option<&[[f32; 2]]>, new: &[[f32; 2]]) {
    let (mut sky_sum, mut sky_max, mut block_sum, mut block_max) = (0.0f64, 0.0f32, 0.0f64, 0.0f32);
    let (mut compared, mut unbaked) = (0usize, 0usize);
    for (i, now) in new.iter().enumerate() {
        let Some(was) = old.and_then(|o| o.get(i)) else {
            unbaked += 1;
            continue;
        };
        if was[0] < 0.0 {
            unbaked += 1;
            continue;
        }
        let (ds, db) = ((now[0] - was[0]).abs(), (now[1] - was[1]).abs());
        sky_sum += f64::from(ds);
        block_sum += f64::from(db);
        sky_max = sky_max.max(ds);
        block_max = block_max.max(db);
        compared += 1;
    }
    let n = compared.max(1) as f64;
    info!(
        "BAKED_LIGHT frame={frame} town bake swapped: {} vertices, open={open}, unbaked before {unbaked}, sky change mean {:.4} max {:.3}, lamp change mean {:.4} max {:.3}",
        new.len(),
        sky_sum / n,
        sky_max,
        block_sum / n,
        block_max
    );
}

/// Bevy's own ambient, what lights a PBR face turned from the sun, is the
/// terrain's cap fill for the hour where the camera is (`sun-shadows`
/// decision 7): a shaded wall of a ship is lit as a shaded cliff is, not by
/// Bevy's default. Divided by the camera's exposure, which Bevy multiplies
/// every light by.
fn fill_follows_the_day(
    sun: Option<Res<crate::sky::Sun>>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    cameras: Query<(&Camera, &GlobalTransform, Option<&bevy::camera::Exposure>), With<Camera3d>>,
    ambient: Option<ResMut<GlobalAmbientLight>>,
    sealed: Option<Res<SealedView>>,
) {
    let (Some(sun), Some(frame), Some(mut ambient)) = (sun, frame, ambient) else {
        return;
    };
    let Some((_, at, exposure)) = cameras.iter().find(|(camera, ..)| camera.is_active) else {
        return;
    };
    let up = (at.translation().as_dvec3() - frame.center).as_vec3();
    // in a sealed room no sky reaches (`SealedView`)
    let fill = if sealed.is_some_and(|s| s.0) {
        0.0
    } else {
        light::sky_fill(1.0, sun.clock.daylight(up))
    };
    let [r, g, b] = light::SKY_FILL;
    let brightness = fill / exposure.copied().unwrap_or_default().exposure();
    if (ambient.brightness - brightness).abs() > 1e-3 * brightness.max(1.0) {
        ambient.color = Color::linear_rgb(r, g, b);
        ambient.brightness = brightness;
    }
}

/// Both channels of the field at a point in the planet's frame, 0..1
/// `(sky, block)`. Off the tier, or while the contact serves another set, it
/// answers the open sky and no lamp, which is what the far terrain is drawn
/// with.
pub fn field_at(fine: &PlanetFine, contact: &PlanetContact, point: Vec3) -> (f32, f32) {
    let Some(direction) = point.try_normalize() else {
        return (1.0, 0.0);
    };
    if !contact.serves(&fine.set) {
        return (1.0, 0.0);
    }
    let record = contact.finest_cell(direction);
    fine.set
        .columns
        .sample(record, direction, point.length() - planet_radius())
}

/// The light a sample lays over a white surface, linear RGB: the sky's fill
/// for how much of it is day where the point is, and the lamps' warm light
/// where the sun does not drown it (`lamps-and-lanterns` decision 15).
pub fn light_of((sky, block): (f32, f32), daylight: f32) -> Vec3 {
    let fill = light::sky_fill(sky, daylight);
    let lamp = light::lamp_light(block);
    Vec3::splat(fill) + Vec3::from_array(lamp) * light::lamp_share(sky, daylight)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cities-in-the-world`, "Finding: the stair towers have no light": a
    /// baked vertex reads the field in the air in front of its face, so a
    /// plank beside a lamp is lit and one 10 m off is not, and a face turned
    /// toward the lamp reads nearer it than one turned away.
    #[test]
    fn a_town_vertex_bakes_the_field_in_front_of_its_face() {
        let lamp = Vec3::new(0.0, 1.0, 0.0);
        // A made-up field: the lamp's light falls off over 6 m.
        let field = |p: Vec3| (1.0, (1.0 - p.distance(lamp) / 6.0).max(0.0));
        let positions = [
            [1.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let normals = [
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
        ];
        let baked = bake_vertices(&positions, &normals, field);
        assert_eq!(baked.len(), 4);
        assert!(baked[0][1] > 0.5, "beside the lamp: {:?}", baked[0]);
        assert_eq!(baked[1][1], 0.0, "10 m off");
        assert!(
            baked[2][1] > baked[3][1],
            "the face toward the lamp reads nearer it: {:?} {:?}",
            baked[2],
            baked[3]
        );
        assert!(
            baked.iter().all(|b| b[0] == 1.0),
            "the sky as the field gives it"
        );
        const { assert!(UNBAKED[0] < 0.0, "unbaked reads the corners") };
    }

    /// `baked-light-ease` 7.4: a town's new bake goes in without a step. The
    /// bake it carried goes into its vertex colour and it blends from there
    /// over `BAKE_EASE_S`; a bake finished mid-blend starts from what was on
    /// screen; a vertex never baked blends from the corners.
    #[test]
    fn a_towns_new_bake_keeps_the_one_before_and_blends_from_it() {
        let ease = light::BAKE_EASE_S;
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![UNBAKED; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![UNBAKED_BEFORE; 3]);
        let mut state = BakedField::default();
        assert_eq!(state.blend(0.0), 1.0, "nothing to blend from yet");

        // The first bake blends from the corners (the marker).
        swap_bake(&mut mesh, &mut state, vec![[1.0, 0.0]; 3], 10.0);
        assert_eq!(colours(&mesh).unwrap(), &[UNBAKED_BEFORE; 3]);
        assert_eq!(state.blend(10.0), 0.0, "the swap's frame shows the old");

        // Dusk: the lamps come on. The open-sky bake is kept, and blended
        // from, never swapped out in a frame.
        swap_bake(&mut mesh, &mut state, vec![[1.0, 0.8]; 3], 20.0);
        assert_eq!(colours(&mesh).unwrap(), &[[1.0, 0.0, 0.0, 1.0]; 3]);
        assert_eq!(uv_1(&mesh).unwrap(), &[[1.0, 0.8]; 3]);
        assert_eq!(state.blend(20.0), 0.0);
        assert!((state.blend(20.0 + ease * 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(state.blend(20.0 + ease), 1.0);

        // A bake finished half way through that blend starts from what was
        // on screen: half way from no lamp to 0.8.
        swap_bake(
            &mut mesh,
            &mut state,
            vec![[1.0, 0.2]; 3],
            20.0 + ease * 0.5,
        );
        let before = colours(&mesh).unwrap()[0];
        assert!((before[1] - 0.4).abs() < 1e-5, "{before:?}");
        assert_eq!(before[3], 1.0, "alpha one: never a tint in the shadow pass");

        // The pure rule, vertex by vertex.
        let kept = bake_before(
            &[[1.0, 0.5], UNBAKED, [0.5, 0.0]],
            &[[1.0, 0.0, 0.0, 1.0], UNBAKED_BEFORE, UNBAKED_BEFORE],
            0.5,
            4,
        );
        assert_eq!(kept[0], [1.0, 0.25, 0.0, 1.0], "mid-blend: what was shown");
        assert_eq!(kept[1], UNBAKED_BEFORE, "never baked: the corners");
        assert_eq!(kept[2], [0.5, 0.0, 0.0, 1.0], "from the corners: the bake");
        assert_eq!(kept[3], UNBAKED_BEFORE, "a vertex past the old bake");
        // And the shader blends it so, reading the colour as light.
        let shader = include_str!("../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        for line in [
            "if field.fade.z > 0.5 && field.fade.y < 1.0 {",
            "let was = select(vec2<f32>(sky, block), in.color.xy, in.color.x >= 0.0);",
            "baked = mix(was, baked, field.fade.y);",
            "tinted.color = vec4<f32>(1.0);",
            "var pbr_input = pbr_input_from_standard_material(tinted, is_front);",
        ] {
            assert!(
                shader.contains(line),
                "field_lit.wgsl should carry `{line}`"
            );
        }
    }

    /// `baked-light-ease` 7.6: corners a new field moved under a still mesh
    /// blend from what they showed; with nothing to blend from they show the
    /// field.
    #[test]
    fn corners_blend_from_what_they_showed() {
        let ease = light::BAKE_EASE_S;
        let mut corners = Corners {
            raw: [Vec3::ZERO; 8],
            ground: [(Vec3::NAN, 0.0); 8],
            points: [Vec3::ZERO; 8],
            key: (0, 0, false),
            sky: [Vec4::ONE; 2],
            block: [Vec4::splat(0.8); 2],
            seen: 0,
            from: None,
        };
        assert_eq!(corners.shown(3.0), ([Vec4::ONE; 2], [Vec4::splat(0.8); 2]));
        corners.from = Some((3.0, [Vec4::ONE; 2], [Vec4::ZERO; 2]));
        assert_eq!(corners.shown(3.0).1, [Vec4::ZERO; 2], "the swap's frame");
        let half = corners.shown(3.0 + ease * 0.5).1[0];
        assert!(
            (half - Vec4::splat(0.4)).abs().max_element() < 1e-5,
            "{half}"
        );
        assert_eq!(corners.shown(3.0 + ease).1, [Vec4::splat(0.8); 2]);
    }

    /// `baked-light-ease` 7.4: a town's row carries how far its outside has
    /// blended from the bake before, frame by frame, and says it carries one;
    /// a mesh that is not a town's outside carries neither.
    #[test]
    fn a_towns_row_carries_its_blend() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let stone = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs(10));
        world.insert_resource(time);
        let root = world
            .spawn((LitByField, LitLikeTerrain, Transform::default()))
            .id();
        let piece = |world: &mut World, baked: Option<BakedField>| {
            let mut e = world.spawn((
                MeshMaterial3d(stone.clone()),
                Transform::default(),
                GlobalTransform::default(),
            ));
            if let Some(baked) = baked {
                e.insert(baked);
            }
            let e = e.id();
            world.entity_mut(root).add_child(e);
            e
        };
        let wall = piece(
            &mut world,
            Some(BakedField {
                swapped_s: Some(10.0),
                ..default()
            }),
        );
        let ship = piece(&mut world, None);
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        let mut lit = IntoSystem::into_system(light_from_the_field);
        lit.initialize(&mut world);
        lit.run((), &mut world).unwrap();
        let fade = |world: &World, e| world.resource::<FieldRows>().row(e).unwrap().fade;
        assert_eq!(fade(&world, wall), Vec4::new(0.0, 0.0, 1.0, 0.0));
        assert_eq!(fade(&world, ship), Vec4::ZERO);
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(light::BAKE_EASE_S * 0.5));
        lit.run((), &mut world).unwrap();
        assert!((fade(&world, wall).y - 0.5).abs() < 1e-5);
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(5));
        lit.run((), &mut world).unwrap();
        assert_eq!(fade(&world, wall).y, 1.0);
    }

    /// Rows given straight (`LightRows`, `intro-cutscene` design 55): packed
    /// into the mesh's slot when it takes the field, rewritten when they
    /// change, never more than the shader reads.
    #[test]
    fn rows_given_straight_are_packed_and_follow_their_changes() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let look = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        let light = |x: f32| LightRow {
            at: Vec4::new(x, 0.0, 0.0, 12.0),
            colour: Vec4::new(0.2, 0.3, 1.0, 0.0),
            span: Vec4::new(-1.0e3, 1.0e3, 0.0, 0.0),
        };
        let root = world.spawn((LitByField, LitLikeTerrain)).id();
        let mesh = world
            .spawn((
                MeshMaterial3d(look.clone()),
                LightRows(vec![light(1.0), light(2.0)]),
                ChildOf(root),
            ))
            .id();
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        {
            let rows = world.resource::<FieldRows>();
            assert_eq!(rows.row(mesh).expect("a row").lights.y, 2.0);
            assert_eq!(rows.room_lights(mesh), &[light(1.0), light(2.0)][..]);
        }
        // moved and one fewer: the slot is rewritten and the count follows
        world.entity_mut(mesh).insert(LightRows(vec![light(5.0)]));
        let mut repack = IntoSystem::into_system(repack_room_lights);
        repack.initialize(&mut world);
        repack.run((), &mut world).unwrap();
        let rows = world.resource::<FieldRows>();
        assert_eq!(rows.row(mesh).expect("a row").lights.y, 1.0);
        assert_eq!(rows.room_lights(mesh)[0], light(5.0));
        // never more than the shader reads
        let many = room_rows(None, Some(&LightRows(vec![light(0.0); 40])));
        assert_eq!(many.len(), MAX_ROOM_LIGHTS);
    }

    /// Over a world (`intro-cutscene` design 31): an `Aloft` root's meshes
    /// carry what it sees of the sun, and a ground mesh's row is as it was,
    /// zeros, so the shader takes the ground's path for it.
    #[test]
    fn a_root_over_a_world_carries_its_sun_and_the_ground_does_not() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let hull = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        // The sun along +X; the planet at the origin of the render frame.
        let sun = crate::sky::Sun {
            running: false,
            ..default()
        };
        let toward = sun.direction();
        world.insert_resource(sun);
        world.insert_resource(crate::planet::PlanetRenderFrame::default());
        let r = planet_radius();
        let spawn_root = |world: &mut World, at: Vec3, over: bool| {
            let mut root = world.spawn((
                LitByField,
                LitLikeTerrain,
                Transform::from_translation(at),
                GlobalTransform::from_translation(at),
            ));
            if over {
                root.insert(Aloft);
            }
            let root = root.id();
            let e = world
                .spawn((
                    MeshMaterial3d(hull.clone()),
                    Transform::default(),
                    GlobalTransform::from_translation(at),
                ))
                .id();
            world.entity_mut(root).add_child(e);
            e
        };
        // over the day side: full sun; behind the planet: its umbra
        let day = spawn_root(&mut world, toward * (r * 1.5), true);
        let night = spawn_root(&mut world, -toward * (r * 2.0), true);
        let ground = spawn_root(&mut world, toward * (r + 2.0), false);
        let mut see = IntoSystem::into_system(see_the_sun);
        see.initialize(&mut world);
        see.run((), &mut world).unwrap();
        world.flush();
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        let mut lit = IntoSystem::into_system(light_from_the_field);
        lit.initialize(&mut world);
        lit.run((), &mut world).unwrap();
        let rows = world.resource::<FieldRows>();
        let aloft = |e| rows.row(e).expect("a row").aloft;
        assert_eq!(aloft(day)[0].w, 1.0);
        assert!(
            aloft(day)[0].truncate().min_element() > 0.99,
            "{:?}",
            aloft(day)
        );
        assert_eq!(aloft(night)[0].w, 1.0);
        assert!(
            aloft(night)[0].truncate().max_element() < 1e-3,
            "{:?}",
            aloft(night)
        );
        assert_eq!(
            aloft(ground),
            [Vec4::ZERO; 2],
            "the ground's row is as it was"
        );
    }

    /// A fading town is drawn through the terrain's own mask
    /// (`cities-in-the-world` slice 4a), so the two dissolve alike.
    #[test]
    fn a_fading_town_takes_the_terrains_mask() {
        // A checkout may carry either line ending (`core.autocrlf`).
        let town = include_str!("../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        let terrain =
            include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
        let body = |s: &str| {
            let i = s.find("fn bayer4").expect("a bayer4");
            let j = s[i..].find("\n}\n").expect("its end");
            s[i..i + j].to_string()
        };
        assert_eq!(body(&town), body(&terrain));
        assert!(town.contains("if bayer4(in.position.xy) < field.fade.x {"));
        // `hammers` design 0: a struck piece is cut by its noise against the
        // share shown, from the row's twelfth vec4.
        assert!(town.contains("if noise > field.build.x {"));
        assert!(town.contains("    build: vec4<f32>,\n"));
        // `intro-cutscene` design 31: over a world, the thirteenth and
        // fourteenth.
        assert!(town.contains("    aloft: array<vec4<f32>, 2>,\n}"));
        assert_eq!(
            Assembling {
                shown: 1.5,
                seed: 0.25
            }
            .packed(),
            Vec4::new(1.0, 0.25, 1.0, 0.0)
        );
    }

    /// `roof-speckle`: a room light's band is widened on both edges by the
    /// core's slack, so a face built on an edge is lit whole.
    #[test]
    fn the_band_slack_is_the_cores() {
        let town = include_str!("../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        let line = format!(
            "const BAND_SLACK: f32 = {:?};",
            pbd_core::settlement::pieces::BAND_SLACK_M
        );
        assert!(town.contains(&line), "field_lit.wgsl should carry `{line}`");
        assert!(town.contains("if rise < span.x - BAND_SLACK || rise > span.y + BAND_SLACK {"));
    }

    /// `field_lit.wgsl` carries the terrain's light constants, and they are
    /// the core's: a ship and the ground it stands on are lit by one set of
    /// numbers.
    #[test]
    fn the_field_lit_shader_carries_the_terrain_light_constants() {
        let shader = include_str!("../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        for line in [
            format!("const AMBIENT_FLOOR: f32 = {:.2};", light::AMBIENT_FLOOR),
            format!("const NIGHT_FILL: f32 = {:.2};", light::NIGHT_FILL),
            format!(
                "const TORCH_TINT: vec3<f32> = vec3<f32>({:.2}, {:.2}, {:.2});",
                light::TORCH_TINT[0],
                light::TORCH_TINT[1],
                light::TORCH_TINT[2]
            ),
            format!("const TORCH_GAIN: f32 = {:.2};", light::TORCH_GAIN),
            "    let g = f * (2.0 - f);\n    return g * g;".to_string(),
            // Decision 15 (survey L4): the lamp fades where the sun reaches,
            // the core's `light::lamp_share` written out.
            "    return 1.0 - clamp(daylight, 0.0, 1.0) * clamp(sky, 0.0, 1.0);".to_string(),
            // ... over a town's piece by its room's share of the sky too.
            "* lamp_share(sky * field.look.y, daylight);".to_string(),
            "let daylight = select(smoothstep(-0.13, 0.20, elevation), 0.0, field.look.z < -0.5);".to_string(),
            // `sun-shadows` decision 5: the sun ends at the horizon, the
            // terrain's own curve for its direct term.
            "let sunlight = smoothstep(-0.0145, 0.02, elevation);".to_string(),
            // Decision 14 and `sun-shadows` decision 4: the sun only where it
            // is up, the sky reaches and the cascades see it; per channel
            // since `intro-cutscene` design 31, the ground's `seen` the same
            // `sunlight` in each.
            "let sun_up = seen * sky * shadow;".to_string(),
            // `sun-shadows` decision 7: a town is lit as the terrain is, by
            // its numbers.
            "const SUN_TINT: vec3<f32> = vec3<f32>(1.12, 1.03, 0.87);".to_string(),
            "const WALL_FILL: vec3<f32> = vec3<f32>(0.30, 0.32, 0.34);".to_string(),
            "const WALL_NIGHT: f32 = 0.20;".to_string(),
            "const WALL_GAIN: f32 = 0.95;".to_string(),
            format!(
                "const SKY_FILL: vec3<f32> = vec3<f32>({:.2}, {:.2}, {:.2});",
                light::SKY_FILL[0],
                light::SKY_FILL[1],
                light::SKY_FILL[2]
            ),
            "var ambient = base * SKY_FILL * max(AMBIENT_FLOOR, mix(NIGHT_FILL, 1.0, daylight) * sky);"
                .to_string(),
            // per channel since `intro-cutscene` design 31: the ground's is
            // the same scalar in all three
            "out.color.rgb * sun_up + ambient * (vec3(1.0) - sun_up) + mirrored + lamp".to_string(),
            "let seen = select(vec3<f32>(sunlight), field.aloft[0].xyz, aloft);".to_string(),
            // `crab-breeze-lessons` rank 2: a mesh's own row, found by its
            // tag, and what every mesh reads alike.
            "@binding(104) var<storage, read> rows: array<Field>;".to_string(),
            "field = rows[mesh_functions::get_tag(in.instance_index)];".to_string(),
            "@binding(100) var<storage, read> scene: Scene;".to_string(),
            // `cities-in-the-world` decision 7a: a building's own lights, as
            // many as a row carries, lit the mockup's way.
            "@binding(105) var<storage, read> room: array<RoomLight>;".to_string(),
            format!("let count = min(u32(field.lights.y), {MAX_ROOM_LIGHTS}u);"),
            "q * q * (0.3 + 0.7 * max(facing, 0.0)) * d * d / (d * d + 0.36)".to_string(),
            "let fire = 0.9 + 0.3 * night;".to_string(),
            "let candle = 1.8 * clamp((night - 0.25) / 0.35, 0.0, 1.0);".to_string(),
        ] {
            assert!(
                shader.contains(&line),
                "field_lit.wgsl should carry `{line}`"
            );
        }
        // A town's outside reads the field baked into its vertices, where
        // it has been baked (`BakedField`), blended in from the bake before
        // it (`baked-light-ease` 7.4).
        assert!(
            shader.contains("if in.uv_b.x >= 0.0 {")
                && shader.contains("var baked = in.uv_b;")
                && shader.contains("sky = baked.x;")
                && shader.contains("block = baked.y;"),
            "field_lit.wgsl reads the baked field"
        );
        // A room face turned away from a building's light still takes its
        // 0.3 share (`cities-in-the-world`, "Finding: the stair towers have
        // no light").
        assert!(
            !shader.contains("if facing < -0.15"),
            "a room light's backside takes the 0.3 share"
        );
        // The fill's colour is the terrain's cap fill, which that shader
        // writes without spaces.
        let terrain = include_str!("../../../assets/shaders/planet_surface.wgsl");
        let fill = format!(
            "var fill = vec3({:.2},{:.2},{:.2});",
            light::SKY_FILL[0],
            light::SKY_FILL[1],
            light::SKY_FILL[2]
        );
        assert!(
            terrain.contains(&fill),
            "planet_surface.wgsl should carry `{fill}`"
        );
        // And its wall's fill, night and gain, and its sun's tint and curve,
        // which a town takes as its own.
        for line in [
            "fill = vec3(0.30,0.32,0.34);",
            "night = 0.20;",
            "gain = 0.95;",
            "vec3(1.12,1.03,0.87)*direct",
            "let sunlight = smoothstep(-0.0145,0.02,sun_elevation);",
        ] {
            assert!(
                terrain.contains(line),
                "planet_surface.wgsl should carry `{line}`"
            );
        }
    }

    /// `sun-shadows` decision 7: Bevy's ambient, what lights a PBR face
    /// turned from the sun, is the terrain's cap fill for the hour where the
    /// camera stands: the whole of it at noon, the night's share at midnight.
    #[test]
    fn a_face_turned_from_the_sun_takes_the_skys_fill() {
        let sun = crate::sky::Sun::default();
        let overhead = sun.direction();
        let mut world = World::new();
        world.insert_resource(sun);
        world.insert_resource(crate::planet::PlanetRenderFrame::default());
        world.insert_resource(GlobalAmbientLight::default());
        let camera = world
            .spawn((
                Camera3d::default(),
                GlobalTransform::from_translation(overhead * planet_radius()),
            ))
            .id();
        let mut follow = IntoSystem::into_system(fill_follows_the_day);
        follow.initialize(&mut world);
        follow.run((), &mut world).unwrap();
        let exposure = bevy::camera::Exposure::default().exposure();
        let at_noon = world.resource::<GlobalAmbientLight>().clone();
        assert!(
            (at_noon.brightness * exposure - 1.0).abs() < 1e-4,
            "{at_noon:?}"
        );
        assert_eq!(
            at_noon.color.to_linear().to_f32_array_no_alpha(),
            light::SKY_FILL
        );
        world
            .entity_mut(camera)
            .insert(GlobalTransform::from_translation(
                -overhead * planet_radius(),
            ));
        follow.run((), &mut world).unwrap();
        let at_midnight = world.resource::<GlobalAmbientLight>().brightness * exposure;
        assert!(
            (at_midnight - light::NIGHT_FILL).abs() < 1e-4,
            "{at_midnight}"
        );
    }

    /// The rows, lights and view the CPU writes are laid out as
    /// `field_lit.wgsl` reads them: the same number of vec4s, read off the
    /// shader's own structs (`crab-breeze-lessons` rank 2).
    #[test]
    fn the_rows_are_the_shaders_structs() {
        let shader = include_str!("../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        let vec4s = |name: &str| -> u64 {
            let start = shader
                .find(&format!("struct {name} {{"))
                .unwrap_or_else(|| panic!("struct {name}"));
            let body = &shader[start..start + shader[start..].find("\n}").expect("its end")];
            body.lines()
                .map(|l| l.split("//").next().unwrap_or("").trim())
                .filter(|l| l.contains("vec4<f32>"))
                .map(|l| match l.split("vec4<f32>, ").nth(1) {
                    Some(n) => n.trim_end_matches(">,").parse::<u64>().expect("a length"),
                    None => 1,
                })
                .sum()
        };
        assert_eq!(vec4s("Field") * 16, FieldRow::BYTES);
        assert_eq!(
            FieldRow::default().vec4s().len() as u64 * 16,
            FieldRow::BYTES
        );
        assert_eq!(vec4s("RoomLight") * 16, LightRow::BYTES);
        assert_eq!(vec4s("Scene") * 16, FieldView::BYTES);
        assert_eq!(FieldView::default().bytes().len() as u64, FieldView::BYTES);
    }

    /// A `SceneLit` root's meshes keep Bevy's own picture (`intro-cutscene`
    /// design 53, the far saucer): their rows say so with `look.x` -1, and
    /// `field_lit.wgsl` draws such a row as Bevy's lighting alone, after the
    /// fades and the cross-fade and before any of the field's light.
    #[test]
    fn a_scene_lit_mesh_keeps_bevys_picture() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let hull = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        let root = world
            .spawn((LitByField, SceneLit, Transform::default()))
            .id();
        let part = world
            .spawn((
                MeshMaterial3d(hull.clone()),
                Transform::default(),
                GlobalTransform::default(),
            ))
            .id();
        world.entity_mut(root).add_child(part);
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        assert!(
            world
                .get::<MeshMaterial3d<FieldLitMaterial>>(part)
                .is_some()
        );
        let look = world.resource::<FieldRows>().row(part).expect("a row").look;
        assert_eq!(look.x, -1.0, "Bevy's own picture");
        let shader = include_str!("../../../assets/shaders/field_lit.wgsl");
        let plain = shader
            .find("if field.look.x < -0.5 {")
            .expect("the plain path is gone");
        let crossing = shader
            .find("let crossing = field.fade.w;")
            .expect("the cross-fade");
        let field = shader
            .find("let span = max(field.high.xyz")
            .expect("the field's light");
        assert!(
            crossing < plain && plain < field,
            "faded first, lit by Bevy alone"
        );
        let body = &shader[plain..plain + shader[plain..].find("return out;").unwrap()];
        assert!(body.contains("out.color = apply_pbr_lighting(pbr_input);"));
    }

    /// When the rows outgrow their buffer, every field-lit material alive is
    /// given the new one, a material the shared map has forgotten (its base
    /// gone) too: else its meshes read a buffer no longer written
    /// (`intro-cutscene` design 53, the saucer's hull vanishing).
    #[test]
    fn a_grown_buffer_reaches_every_material() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let first = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        let root = world.spawn((LitByField, Transform::default())).id();
        let piece = |world: &mut World, material: Handle<StandardMaterial>| {
            let e = world
                .spawn((
                    MeshMaterial3d(material),
                    Transform::default(),
                    GlobalTransform::default(),
                ))
                .id();
            world.entity_mut(root).add_child(e);
            e
        };
        let a = piece(&mut world, first);
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        // its base gone, the shared map forgets it (as `drop_the_field` does)
        world.resource_mut::<FieldRows>().shared.clear();
        let other = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        for _ in 0..ROWS_START + 1 {
            piece(&mut world, other.clone());
        }
        take.run((), &mut world).unwrap();
        world.flush();
        let handle = world
            .get::<MeshMaterial3d<FieldLitMaterial>>(a)
            .expect("field-lit")
            .0
            .clone();
        let now = world.resource::<FieldRows>().uploads.rows_buffer.clone();
        let rows = world
            .resource::<Assets<FieldLitMaterial>>()
            .get(&handle)
            .expect("alive")
            .extension
            .rows
            .clone();
        assert_eq!(rows, now, "the forgotten material reads the old buffer");
    }

    /// Meshes of one base material share one field-lit material, each with
    /// its own row by its tag; a gone mesh's row is given to the next; and a
    /// mesh fading writes its row, never a material (`crab-breeze-lessons`
    /// rank 2).
    #[test]
    fn meshes_of_one_material_share_it_and_keep_their_own_rows() {
        let mut world = World::new();
        let mut standard = Assets::<StandardMaterial>::default();
        let stone = standard.add(StandardMaterial::default());
        let timber = standard.add(StandardMaterial::default());
        world.insert_resource(standard);
        world.insert_resource(Assets::<FieldLitMaterial>::default());
        let mut buffers = Assets::<ShaderStorageBuffer>::default();
        let rows = FieldRows::new(&mut buffers);
        world.insert_resource(buffers);
        world.insert_resource(rows);
        world.insert_resource(crate::planet::shadow::SunShadowMaps {
            map: Handle::default(),
            cascades: Handle::default(),
        });
        let root = world
            .spawn((LitByField, LitLikeTerrain, Transform::default()))
            .id();
        let piece = |world: &mut World, material: &Handle<StandardMaterial>| {
            let e = world
                .spawn((
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    GlobalTransform::default(),
                ))
                .id();
            world.entity_mut(root).add_child(e);
            e
        };
        let a = piece(&mut world, &stone);
        let b = piece(&mut world, &stone);
        let c = piece(&mut world, &timber);
        let mut take = IntoSystem::into_system(take_the_field);
        take.initialize(&mut world);
        take.run((), &mut world).unwrap();
        world.flush();
        let material = |world: &World, e: Entity| {
            world
                .get::<MeshMaterial3d<FieldLitMaterial>>(e)
                .expect("field-lit")
                .0
                .clone()
        };
        let tag = |world: &World, e: Entity| world.get::<bevy::mesh::MeshTag>(e).expect("a tag").0;
        assert_eq!(
            material(&world, a),
            material(&world, b),
            "one material for one base"
        );
        assert_ne!(
            material(&world, a),
            material(&world, c),
            "another for another"
        );
        assert_eq!(world.resource::<Assets<FieldLitMaterial>>().len(), 2);
        assert_ne!(tag(&world, a), tag(&world, b), "a row each");
        let rows = world.resource::<FieldRows>();
        assert_eq!((rows.len(), rows.materials()), (3, 2));
        assert_eq!(
            rows.row(a).expect("a's row").look.x,
            1.0,
            "lit as the terrain"
        );

        // A fade reaches the row, and no material is touched.
        world.entity_mut(root).insert(Faded(0.5));
        let before: Vec<_> = world
            .resource::<Assets<FieldLitMaterial>>()
            .iter()
            .map(|(id, m)| (id, m.extension.rows.id()))
            .collect();
        let mut light = IntoSystem::into_system(light_from_the_field);
        light.initialize(&mut world);
        light.run((), &mut world).unwrap();
        let rows = world.resource::<FieldRows>();
        assert_eq!(rows.row(a).expect("a's row").fade.x, 0.5);
        assert!(rows.uploads.rows.iter().any(|(r, _)| *r == tag(&world, a)));
        let after: Vec<_> = world
            .resource::<Assets<FieldLitMaterial>>()
            .iter()
            .map(|(id, m)| (id, m.extension.rows.id()))
            .collect();
        assert_eq!(before, after);

        // A gone mesh's row goes to the next.
        let freed = tag(&world, b);
        world.despawn(b);
        let mut drop = IntoSystem::into_system(drop_the_field);
        drop.initialize(&mut world);
        drop.run((), &mut world).unwrap();
        let d = piece(&mut world, &timber);
        take.run((), &mut world).unwrap();
        world.flush();
        assert_eq!(tag(&world, d), freed);
        assert_eq!(world.resource::<FieldRows>().len(), 3);
    }

    /// A building with more lights than the shader reads keeps its fires
    /// and drops candles (`cities-in-the-world` decision 7a).
    #[test]
    fn room_lights_pack_fires_first_and_no_more_than_the_shader_reads() {
        use pbd_core::settlement::pieces::{LightKind, RoomLight};
        let light = |kind, x: f32| RoomLight {
            kind,
            at: Vec3::new(x, 0.0, 0.0),
            power: 1.0,
            below_m: 1.0,
            above_m: 2.0,
        };
        // Twenty candles first, then ten fires: thirty, more than fit.
        let lights: Vec<RoomLight> = (0..20)
            .map(|i| light(LightKind::Candle, i as f32))
            .chain((0..10).map(|i| light(LightKind::Hearth, 100.0 + i as f32)))
            .collect();
        let packed = RoomLights(lights).pack();
        assert_eq!(packed.len(), MAX_ROOM_LIGHTS);
        assert!(
            packed[..10].iter().all(|l| l.colour.w == 0.0),
            "the fires first"
        );
        assert!(
            packed[10..].iter().all(|l| l.colour.w == 1.0),
            "then candles"
        );
    }

    /// A box's bounds in the render frame hold all eight of its corners,
    /// turned and moved.
    #[test]
    fn a_turned_box_is_bounded_by_its_corners() {
        let aabb = Aabb::from_min_max(Vec3::new(-1.0, -0.5, -2.0), Vec3::new(1.0, 0.5, 2.0));
        let transform = GlobalTransform::from(
            Transform::from_xyz(10.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.5)),
        );
        let (low, high) = world_bounds(&transform, Some(&aabb));
        for corner in [
            Vec3::new(-1.0, -0.5, -2.0),
            Vec3::new(1.0, 0.5, 2.0),
            Vec3::new(1.0, -0.5, -2.0),
        ] {
            let at = transform.transform_point(corner);
            assert!(
                at.cmpge(low - 1e-4).all() && at.cmple(high + 1e-4).all(),
                "{at}"
            );
        }
    }

    /// The open sky at noon is the full day, unchanged; a sealed cave is the
    /// floor whatever the hour; night in the open is the night's fill; and a
    /// torch beside it adds warm light, more red than blue.
    #[test]
    fn the_sky_the_cave_the_night_and_a_torch() {
        assert_eq!(light_of((1.0, 0.0), 1.0), Vec3::ONE, "noon in the open");
        let cave = light_of((0.0, 0.0), 1.0);
        assert_eq!(cave, Vec3::splat(light::AMBIENT_FLOOR), "a cave at noon");
        assert_eq!(light_of((0.0, 0.0), 0.0), cave, "and at midnight");
        let night = light_of((1.0, 0.0), 0.0);
        assert_eq!(
            night,
            Vec3::splat(light::NIGHT_FILL),
            "midnight in the open"
        );
        let torch = light_of((1.0, 14.0 / 15.0), 0.0);
        assert!(torch.x > night.x * 5.0, "a torch lights the night: {torch}");
        assert!(torch.x > torch.z, "warm: {torch}");
    }
}
