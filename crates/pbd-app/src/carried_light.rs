//! The light a player carries (`glowing-mushrooms` part B): a torch, a
//! lantern or a glowing mushroom in the selected hotbar slot, and the body
//! glow a glowing mushroom gives when eaten, as one light per player at the
//! chest or the hand.
//!
//! What gives light is `pbd_core::light::carried_light`, one table derived
//! from the placed things' own levels. Each frame the player's sources are
//! merged (`pbd_core::light::merge`) and handed to the terrain, the water and
//! the field-lit shaders as a short uniform list, which they evaluate per
//! pixel with the falloff every baked lamp uses and no shadow (design 7, 8).
//! Nothing is baked, walked or read back for it, and nothing is saved: it is
//! worked out from the slot and the `meal` record every frame.
//!
//! `PBD_CARRIED=0` turns it off, for the owner's A/B (design 13).

use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use pbd_core::cooking::Effect;
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::lamp_bake::REACH_M;
use pbd_core::light::{Carried, carried_light, merge};

/// The most carried lights drawn (`carried_max_lights`): the player's own,
/// then the nearest others. The shaders' arrays hold two vec4s a light, and
/// a test holds the three shaders' `CARRIED_LIGHTS` to this.
pub const MAX_CARRIED_LIGHTS: usize = 4;

/// The chest, under the eye, where the body glow is when nothing is held,
/// m (design 11).
pub const CHEST_BELOW_EYE_M: f32 = 0.55;

/// Where a held light burns in eye space when the held view has not said
/// (no hand drawn: a brazier, a candle): ahead and to the right, chest-high.
pub const HELD_LIGHT_EYE: Vec3 = Vec3::new(0.28, -0.05, -0.62);

/// The lights carried this frame, in the planet's frame (body-local), the
/// player's own first when they carry one, each with its reach in metres
/// (the lamps' [`pbd_core::lamp_bake::REACH_M`] for every light but one
/// set nearer, such as a talk's: `townsfolk` design 37a).
#[derive(Resource, Clone, Default, Debug, PartialEq, ExtractResource)]
pub struct CarriedLights {
    pub lights: Vec<(Carried, f32)>,
    /// Whether the first light is the player's own.
    pub has_own: bool,
}

impl CarriedLights {
    /// As the shaders read them: two vec4s a light, where (w its reach, zero
    /// ending the list) and its colour times strength.
    pub fn packed(&self) -> [Vec4; 2 * MAX_CARRIED_LIGHTS] {
        let mut out = [Vec4::ZERO; 2 * MAX_CARRIED_LIGHTS];
        for (i, (light, reach)) in self.lights.iter().take(MAX_CARRIED_LIGHTS).enumerate() {
            out[2 * i] = light.at.extend(reach.max(1e-3));
            out[2 * i + 1] = Vec3::from(light.colour).extend(0.0);
        }
        out
    }

    /// The player's own light, if they carry one.
    pub fn own(&self) -> Option<&Carried> {
        self.has_own
            .then(|| self.lights.first().map(|(l, _)| l))
            .flatten()
    }
}

/// Lights other systems set for this frame, in the planet's frame
/// (body-local), each with its reach in metres: drawn after the player's
/// own and before the craft lanterns. A talk's light on the townsperson
/// (`townsfolk` design 37a) is one; whoever sets one clears it.
#[derive(Resource, Clone, Default, Debug, PartialEq)]
pub struct NearLights(pub Vec<(Carried, f32)>);

/// What the selected hotbar slot holds, written by the hotbar each frame.
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq)]
pub struct HeldItem(pub Option<Item>);

/// Where the held light burns, in the eye's frame, and its flicker now (1
/// steady): written by the held view each frame, so the light on the ground
/// moves and flickers with the flame drawn (design 14).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct HeldLightAt {
    pub eye: Vec3,
    pub flicker: f32,
}

impl Default for HeldLightAt {
    fn default() -> Self {
        Self {
            eye: HELD_LIGHT_EYE,
            flicker: 1.0,
        }
    }
}

/// The glow texture the held light's card draws (`held/light.rs`, `Fx::Glow`).
pub const GLOW_PNG: &[u8] = include_bytes!("../../../assets/textures/held_light/glow.png");

/// The glow texture's side, texels.
pub const GLOW_SIZE: usize = 16;

/// An sRGB-encoded channel in 0..1 as linear, the decode the GPU makes when
/// it samples an sRGB texture.
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The glow texture as the card samples it: rgb decoded from sRGB, alpha
/// linear, rows from the top.
pub fn glow_texels() -> &'static [[f32; 4]] {
    static TEXELS: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
    TEXELS.get_or_init(|| {
        let image = image::load_from_memory(GLOW_PNG)
            .expect("assets/textures/held_light/glow.png: tools/gen_held_lights.py writes it")
            .to_rgba8();
        assert_eq!(image.dimensions(), (GLOW_SIZE as u32, GLOW_SIZE as u32));
        image
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0;
                [
                    srgb_to_linear(f32::from(r) / 255.0),
                    srgb_to_linear(f32::from(g) / 255.0),
                    srgb_to_linear(f32::from(b) / 255.0),
                    f32::from(a) / 255.0,
                ]
            })
            .collect()
    })
}

/// The glow texture's alpha at `uv`, bilinear and clamped to the edge, as
/// the card's linear sampler reads it.
pub fn glow_alpha(uv: Vec2) -> f32 {
    let texels = glow_texels();
    let n = GLOW_SIZE as i32;
    let at = |x: i32, y: i32| texels[(y.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize][3];
    let xy = uv * GLOW_SIZE as f32 - 0.5;
    let i0 = xy.floor();
    let f = xy - i0;
    let (x, y) = (i0.x as i32, i0.y as i32);
    let top = at(x, y) + (at(x + 1, y) - at(x, y)) * f.x;
    let bottom = at(x, y + 1) + (at(x + 1, y + 1) - at(x, y + 1)) * f.x;
    top + (bottom - top) * f.y
}

/// The held light's glow as it is drawn this frame (`held/light.rs`,
/// `Fx::Glow`; "The held glow over water"): an additive card in eye space,
/// written by the held view, which the water adds back over itself where it
/// lies over the card's background (`water.wgsl`, `held_glow`).
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq, ExtractResource)]
pub struct HeldGlow {
    /// The card's centre and its right and up half edges, eye space, m.
    pub centre: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// What the unlit additive material draws per unit of the texture's
    /// alpha: its tint times the texture's colour, linear. Zero while no
    /// glow is drawn.
    pub colour: Vec3,
}

impl HeldGlow {
    /// The card drawn with the material's grey `tint` (`glow_k`).
    pub fn card(centre: Vec3, right: Vec3, up: Vec3, tint: f32) -> Self {
        // The texture is one colour (a test holds it), so its bilinear
        // colour is that colour wherever it is read.
        let [r, g, b, _] = glow_texels()[0];
        Self {
            centre,
            right,
            up,
            colour: Vec3::new(r, g, b) * tint,
        }
    }

    /// Whether a glow is drawn.
    pub fn drawn(&self) -> bool {
        self.colour.max_element() > 0.0
    }

    /// The glow added over a pixel whose view ray from the eye is `ray` (in
    /// the card's frame), where the card is met before `reach` ray lengths:
    /// `water.wgsl`'s `held_glow`, term for term.
    pub fn along(&self, ray: Vec3, reach: f32) -> Vec3 {
        if !self.drawn() {
            return Vec3::ZERO;
        }
        let n = self.right.cross(self.up);
        let dn = ray.dot(n);
        if dn.abs() < 1e-20 {
            return Vec3::ZERO;
        }
        let t = self.centre.dot(n) / dn;
        if t <= 0.0 || t >= reach {
            return Vec3::ZERO;
        }
        let p = ray * t - self.centre;
        let s = p.dot(self.right) / self.right.length_squared().max(1e-12);
        let w = p.dot(self.up) / self.up.length_squared().max(1e-12);
        if s.abs() > 1.0 || w.abs() > 1.0 {
            return Vec3::ZERO;
        }
        self.colour * glow_alpha(Vec2::new(0.5 + 0.5 * s, 0.5 - 0.5 * w))
    }

    /// The water's four lanes: the card's centre from the camera (w one
    /// while drawn), its half edges, in the frame `world_from_view` turns
    /// the eye into (the body frame's axes), and its colour.
    pub fn lanes(&self, world_from_view: &GlobalTransform) -> [Vec4; 4] {
        if !self.drawn() {
            return [Vec4::ZERO; 4];
        }
        let m = world_from_view.affine();
        [
            m.transform_vector3(self.centre).extend(1.0),
            m.transform_vector3(self.right).extend(0.0),
            m.transform_vector3(self.up).extend(0.0),
            self.colour.extend(0.0),
        ]
    }
}

/// Whether `PBD_CARRIED=0` turned the carried light off.
fn switched_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var("PBD_CARRIED").is_ok_and(|v| v.trim() == "0"))
}

/// The body glow's colour times strength at `now_s`, from the `meal` record:
/// risen over `rise_s` after eating, faded over the last `fade_s`.
pub fn glow_colour(
    meals: &pbd_core::cooking::Meals,
    kitchen: &pbd_core::cooking::Kitchen,
    now_s: f64,
) -> Option<[f32; 3]> {
    let left = meals.left_s(Effect::Glow, now_s)?;
    let lasts = kitchen
        .dish(Good::GLOWING_MUSHROOM)
        .map_or(180.0, pbd_core::cooking::Dish::secs);
    let glow = &kitchen.glow;
    let k = glow.level_strength() * glow.strength((lasts - left).max(0.0), left);
    (k > 0.0).then(|| glow.tint.map(|c| c * k))
}

/// Gather this frame's carried light from the slot and the body glow.
#[allow(clippy::too_many_arguments)]
pub fn gather(
    held: Res<HeldItem>,
    at: Res<HeldLightAt>,
    save: Option<Res<crate::saves::WorldSave>>,
    kitchen: Option<Res<crate::config::KitchenConfig>>,
    sun: Option<Res<crate::sky::Sun>>,
    dusk: Option<Res<crate::planet::lod::DuskLamps>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    crafts: Option<Res<crate::vehicles::lamps::CraftLamps>>,
    engines: Option<Res<crate::rail::fx::RailLamps>>,
    near: Option<Res<NearLights>>,
    torch_out: Option<Res<crate::wildfire::TorchOut>>,
    mut lights: ResMut<CarriedLights>,
) {
    let mut next = Vec::new();
    let mut has_own = false;
    if !switched_off()
        && let Some((eye, _)) = cameras.iter().find(|(_, c)| c.is_active)
    {
        let rotation = eye.compute_transform().rotation;
        let centre = frame.as_deref().map(|f| f.center);
        // The eye in the planet's frame, subtracted in f64 before the cast.
        let eye_at = crate::render_origin::local_of(frame.as_deref(), eye.translation());
        let up = centre.map_or(Vec3::Y, |c| {
            (eye.translation().as_dvec3() - c)
                .try_normalize()
                .unwrap_or(bevy::math::DVec3::Y)
                .as_vec3()
        });
        let mut sources = Vec::new();
        let lit = dusk.is_some_and(|d| d.lit);
        // A torch the rain put out gives no light (`wildfire` design 9).
        let out = torch_out.is_some_and(|o| o.held)
            && held.0 == Some(Item::Block(pbd_core::terrain::Material::Torch));
        if let Some(light) = held
            .0
            .filter(|_| !out)
            .and_then(carried_light)
            .filter(|l| l.lit(lit))
        {
            let colour = light.colour().map(|c| c * at.flicker.max(0.0));
            sources.push((eye_at + rotation * at.eye, colour));
        }
        if let (Some(save), Some(kitchen), Some(sun)) = (&save, &kitchen, &sun)
            && let Some(colour) =
                glow_colour(&crate::kitchen::meals(save), &kitchen.0, sun.clock.seconds)
        {
            sources.push((eye_at - up * CHEST_BELOW_EYE_M, colour));
        }
        if let Some(own) = merge(&sources) {
            next.push((own, REACH_M));
            has_own = true;
        }
        if let Some(near) = near.as_deref() {
            next.extend(near.0.iter().copied());
        }
        // Then the craft lanterns burning, nearest the eye first
        // (`river-craft` design 9.8), as many as the list holds.
        // And the engines' lamps with them (`land-transport` design 30).
        if crafts.is_some() || engines.is_some() {
            let mut near: Vec<Carried> = crafts.as_deref().map(|c| c.0.clone()).unwrap_or_default();
            near.extend(
                engines
                    .as_deref()
                    .into_iter()
                    .flat_map(|e| e.0.iter().copied()),
            );
            near.sort_by(|a, b| {
                a.at.distance_squared(eye_at)
                    .total_cmp(&b.at.distance_squared(eye_at))
            });
            next.extend(near.into_iter().map(|l| (l, REACH_M)));
        }
        next.truncate(MAX_CARRIED_LIGHTS);
    }
    if lights.lights != next || lights.has_own != has_own {
        lights.lights = next;
        lights.has_own = has_own;
    }
}

pub struct CarriedLightPlugin;

impl Plugin for CarriedLightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CarriedLights>()
            .init_resource::<NearLights>()
            .init_resource::<HeldItem>()
            .init_resource::<HeldLightAt>()
            .init_resource::<HeldGlow>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
                CarriedLights,
            >::default())
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
                HeldGlow,
            >::default())
            // From the eye where it is drawn this frame: after the
            // transforms are propagated, before the frame is extracted.
            .add_systems(
                PostUpdate,
                gather.after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list packs two vec4s a light, the reach in w, the rest zero; a
    /// list longer than the shaders hold is cut.
    #[test]
    fn the_list_packs_two_vec4s_a_light() {
        let one = Carried {
            at: Vec3::new(1.0, 2.0, 3.0),
            colour: [0.5, 0.25, 0.125],
        };
        let mut list = CarriedLights {
            lights: vec![(one, REACH_M); 6],
            has_own: true,
        };
        let packed = list.packed();
        assert_eq!(packed[0], Vec4::new(1.0, 2.0, 3.0, 16.0));
        assert_eq!(packed[1], Vec4::new(0.5, 0.25, 0.125, 0.0));
        assert_eq!(list.own(), Some(&one));
        // A nearer reach is its own; a list with no light of the player's
        // has no own light.
        list.lights[0].1 = 4.0;
        list.has_own = false;
        assert_eq!(list.packed()[0].w, 4.0);
        assert_eq!(list.own(), None);
        assert_eq!(packed.len(), 2 * MAX_CARRIED_LIGHTS);
        let none = CarriedLights::default().packed();
        assert!(none.iter().all(|v| *v == Vec4::ZERO));
    }

    /// `glowing-mushrooms` 1.2-1.4: one carried light, three shaders. The
    /// terrain, the field-lit things and the water carry the same
    /// `carried_light`, its list the length the Rust packs, its gain the
    /// bake's times a torch's and its falloff the bake's (`lamp_cell`'s
    /// line, which `lamp_bake::falloff` is held to), with no shadow walk;
    /// and each adds it where a lamp would show.
    #[test]
    fn three_shaders_take_one_carried_light() {
        let read = |name: &str| {
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/shaders")
                    .join(name),
            )
            .unwrap()
            .replace("\r\n", "\n")
        };
        let body = |s: &str| {
            let i = s
                .find("// `glowing-mushrooms` design 8: the lights players carry")
                .expect("the carried light's block");
            let j = s[i..].find("\n}\n").expect("its end");
            s[i..i + j].to_string()
        };
        let terrain = read("planet_surface.wgsl");
        let field = read("field_lit.wgsl");
        let water = read("water.wgsl");
        let one = body(&terrain);
        assert_eq!(one, body(&field), "field_lit.wgsl's carried light");
        assert_eq!(one, body(&water), "water.wgsl's carried light");
        for line in [
            format!("const CARRIED_LIGHTS: u32 = {MAX_CARRIED_LIGHTS}u;"),
            format!(
                "const CARRIED_GAIN: f32 = {:?};",
                pbd_core::lamp_bake::GAIN * pbd_core::light::TORCH_GAIN
            ),
            format!(
                "fn carried_light(lights: array<vec4<f32>, {}>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {{",
                2 * MAX_CARRIED_LIGHTS
            ),
            "nl*w*w/(1.0 + (d/2.2)*(d/2.2))".to_string(),
        ] {
            assert!(one.contains(&line), "the carried light should say `{line}`");
        }
        assert!(terrain.contains("direct += nl*w*w/(1.0 + (d/2.2)*(d/2.2))*LAMP_BAKE_GAIN"));
        assert!(
            !one.contains("solid_at") && !one.contains("columns["),
            "no shadow walk"
        );
        for (shader, line) in [
            (&terrain, "carried: array<vec4<f32>,8>,"),
            (
                &terrain,
                "color += albedo*carried_light(params.carried, input.position, n)*share;",
            ),
            (&field, "carried: array<vec4<f32>, 8>,"),
            (
                &field,
                "lamp += base * carried_light(scene.carried, body, n) * lamp_share(sky * field.look.y, daylight);",
            ),
            (&water, "carried: array<vec4<f32>, 8>,"),
            (
                &water,
                "*carried_light(view.carried, in.body_position, normal)*share;",
            ),
        ] {
            assert!(shader.contains(line), "a shader should say `{line}`");
        }
    }

    /// `player/glow`: a mushroom eaten at 0 s glows from nothing, is whole
    /// a minute in, at half with 10 s left, and out at the end, in the cap's
    /// colour at its level.
    #[test]
    fn the_body_glow_follows_the_meal() {
        let kitchen = pbd_core::cooking::Kitchen::default();
        let dish = *kitchen.dish(Good::GLOWING_MUSHROOM).unwrap();
        let mut meals = pbd_core::cooking::Meals::default();
        meals.eat(&dish, 0.0, 3);
        let at = |s| glow_colour(&meals, &kitchen, s);
        assert_eq!(at(0.0), None, "lit from nothing");
        let whole = at(60.0).unwrap();
        let k = kitchen.glow.level_strength();
        for (c, t) in whole.iter().zip(kitchen.glow.tint) {
            assert!((c - t * k).abs() < 1e-6);
        }
        let half = at(170.0).unwrap();
        assert!((half[1] / whole[1] - 0.5).abs() < 1e-4);
        assert_eq!(at(180.0), None, "out at the end");
    }

    /// The water's table of the glow's alpha is the PNG's, texel for texel
    /// ("The held glow over water").
    #[test]
    fn the_water_s_glow_table_is_the_png() {
        let shader = include_str!("../../../assets/shaders/water.wgsl");
        let head = "const HELD_GLOW_ALPHA: array<u32, 64> = array<u32, 64>(";
        let start = shader.find(head).expect("water.wgsl's glow table") + head.len();
        let body = &shader[start..start + shader[start..].find(");").unwrap()];
        let words: Vec<u32> = body
            .split(',')
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(|w| {
                u32::from_str_radix(w.trim_start_matches("0x").trim_end_matches('u'), 16).unwrap()
            })
            .collect();
        assert_eq!(words.len(), GLOW_SIZE * GLOW_SIZE / 4);
        assert!(shader.contains(&format!("const HELD_GLOW_SIZE: i32 = {GLOW_SIZE};")));
        let png = image::load_from_memory(GLOW_PNG).unwrap().to_rgba8();
        for (i, p) in png.pixels().enumerate() {
            let byte = (words[i / 4] >> ((i % 4) * 8)) & 255;
            assert_eq!(byte, u32::from(p.0[3]), "texel {i}");
        }
    }

    /// The texture is one colour, so the water carries it as one colour and
    /// a table of alpha; the colour is the material's grey tint times the
    /// texel decoded from sRGB.
    #[test]
    fn the_glow_is_one_colour_times_the_tint() {
        let png = image::load_from_memory(GLOW_PNG).unwrap().to_rgba8();
        let first = png.get_pixel(0, 0).0;
        assert!(png.pixels().all(|p| p.0[..3] == first[..3]));
        let card = HeldGlow::card(Vec3::NEG_Z, Vec3::X, Vec3::Y, 0.5);
        let want = Vec3::new(
            srgb_to_linear(f32::from(first[0]) / 255.0),
            srgb_to_linear(f32::from(first[1]) / 255.0),
            srgb_to_linear(f32::from(first[2]) / 255.0),
        ) * 0.5;
        assert!((card.colour - want).abs().max_element() < 1e-6);
        assert!(card.drawn());
        assert!(!HeldGlow::default().drawn());
        assert_eq!(HeldGlow::default().along(Vec3::NEG_Z, 1e9), Vec3::ZERO);
    }

    /// The water's glow at a point of the card is the card's texel there:
    /// at a texel's centre exactly its alpha, between texels the bilinear
    /// mix, and nothing off the card, behind the eye or past the water.
    #[test]
    fn the_water_s_glow_is_the_card_s_texel() {
        // A card as the held view builds one: off to the right and down,
        // tilted to the eye.
        let up_eye = Vec3::new(0.1, 1.0, 0.05).normalize();
        let base = Vec3::new(0.28, -0.12, -0.62);
        let (centre, right, up) = crate::held::light::glow_card(base, up_eye, 0.19);
        let card = HeldGlow::card(centre, right, up, 0.5);
        let png = image::load_from_memory(GLOW_PNG).unwrap().to_rgba8();
        // The card's point at UV (u, v), as the quad's corners lay them.
        let point = |u: f32, v: f32| centre + right * (2.0 * u - 1.0) + up * (1.0 - 2.0 * v);
        for (x, y) in [(7, 7), (8, 8), (3, 10), (12, 4), (0, 7), (15, 8)] {
            let uv = Vec2::new((x as f32 + 0.5) / 16.0, (y as f32 + 0.5) / 16.0);
            let a = f32::from(png.get_pixel(x, y).0[3]) / 255.0;
            let got = card.along(point(uv.x, uv.y) * 2.0, 1.0);
            assert!(
                (got - card.colour * a).abs().max_element() < 1e-5,
                "texel {x},{y}: {got} against {}",
                card.colour * a
            );
        }
        // Halfway between (7, 7) and (8, 7): the mean of the two.
        let a = |x, y| f32::from(png.get_pixel(x, y).0[3]) / 255.0;
        let got = card.along(point(8.0 / 16.0, 7.5 / 16.0), 2.0);
        assert!(
            (got - card.colour * 0.5 * (a(7, 7) + a(8, 7)))
                .abs()
                .max_element()
                < 1e-5
        );
        // Clamped to the edge, as the linear sampler is.
        let edge = card.along(point(0.01, 7.5 / 16.0), 2.0);
        assert!((edge - card.colour * a(0, 7)).abs().max_element() < 1e-5);
        // Off the card, behind the eye, and a water nearer than the card.
        assert_eq!(card.along(point(1.2, 0.5), 2.0), Vec3::ZERO);
        assert_eq!(card.along(-point(0.5, 0.5), 2.0), Vec3::ZERO);
        assert_eq!(card.along(point(0.5, 0.5) * 0.5, 1.0), Vec3::ZERO);
    }

    /// The lanes turn the eye-space card by the camera, keep its centre
    /// from the camera, and are zero while no glow is drawn.
    #[test]
    fn the_lanes_are_the_card_in_the_view_s_frame() {
        let card = HeldGlow::card(Vec3::new(0.2, 0.0, -0.6), Vec3::X * 0.3, Vec3::Y * 0.3, 0.5);
        let turn = Quat::from_rotation_y(0.7);
        let view = GlobalTransform::from(
            Transform::from_translation(Vec3::new(4000.0, 2000.0, -10.0)).with_rotation(turn),
        );
        let [at, right, up, colour] = card.lanes(&view);
        assert!((at.truncate() - turn * card.centre).length() < 1e-5);
        assert_eq!(at.w, 1.0);
        assert!((right.truncate() - turn * card.right).length() < 1e-5);
        assert!((up.truncate() - turn * card.up).length() < 1e-5);
        assert_eq!(colour.truncate(), card.colour);
        assert_eq!(HeldGlow::default().lanes(&view), [Vec4::ZERO; 4]);
    }

    /// The water's surface lays the glow back over what it draws, from above
    /// and below, and reads the scene behind itself without it.
    #[test]
    fn the_water_lays_the_glow_back_on_top() {
        let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
        let body = |name: &str| {
            let head = format!("fn {name}(");
            let start = src
                .find(&head)
                .unwrap_or_else(|| panic!("water.wgsl: {name}"));
            let end = start + src[start..].find("\n}\n").unwrap();
            src[start..end].to_string()
        };
        let surface = body("fragment");
        assert!(surface.contains("- held_glow_at_uv((vec2<f32>(rpx) + 0.5)/vec2<f32>(csize))"));
        assert!(
            surface.contains(
                "let glow_here = held_glow(in.local_position - view.camera_time.xyz, 1.0);"
            )
        );
        assert!(surface.contains("return vec4<f32>(seen + glow_here,water_cover(in));"));
        assert!(
            surface.contains("return vec4<f32>(fogged + glow_here + beam_here,water_cover(in));")
        );
    }

    /// The rain volume lays its haze over the scene without the glow and
    /// puts the glow back on top ("The held glow over the sky"), and takes
    /// the glow only where the card is nearer than the scene.
    #[test]
    fn the_rain_lays_its_haze_under_the_glow() {
        let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
        let body = |name: &str| {
            let head = format!("fn {name}(");
            let start = src
                .find(&head)
                .unwrap_or_else(|| panic!("water.wgsl: {name}"));
            let end = start + src[start..].find("\n}\n").unwrap();
            src[start..end].to_string()
        };
        let over = body("held_glow_over");
        assert!(over.contains("if (depth <= 1e-7) { return held_glow_at_uv(uv); }"));
        assert!(over.contains(
            "return held_glow(reconstruct_local(uv, depth) - view.camera_time.xyz, 1.0);"
        ));
        let less = "let scene = max(textureSampleLevel(scene_color,scene_sampler,uv,0.0).rgb - glow, vec3<f32>(0.0));";
        for name in ["rain", "rain_compose"] {
            let pass = body(name);
            assert!(pass.contains("let glow = held_glow_over(uv);"), "{name}");
            assert!(pass.contains(less), "{name}");
            assert!(
                pass.contains("scene*gathered.a + gathered.rgb + glow"),
                "{name}"
            );
            // Every way out puts the glow back.
            for line in pass.lines().filter(|l| l.contains("return ")) {
                assert!(line.contains("glow"), "{name}: {line}");
            }
        }
    }
}
