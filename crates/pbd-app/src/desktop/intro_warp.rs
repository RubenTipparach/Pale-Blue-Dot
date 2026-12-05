//! The warp between the worlds (`intro-cutscene` design 60): the streaks
//! that stream past the saucer in its destination's colours, a faint tunnel
//! of nebula round it, a glow ahead where the streaks come from, a colour
//! bloom on the way in, and the warp's light on the far saucer's hull.
//!
//! - **One strength from the route** ([`WarpTable`]), built once per voyage
//!   from `Voyage::ship_at`: the *jump* tier (the speed's log from
//!   [`JUMP_LOG`]) rises only on the jumps between systems, a faint
//!   *cruise* tier ([`CRUISE_LOG`], at most [`CRUISE_STRENGTH`]) in the
//!   cruises inside a system, only well off the nearest body. Both are
//!   blurred in time, so the warp fades in and out and never steps.
//! - **The field** is laid in the travel direction's frame and flows along
//!   it at a shown speed whose time integral is in the table, so each streak
//!   streams past rather than the field being thrown anew each frame.
//! - Everything is an effect, additive and unlit (the stars' halo and the
//!   vortex's streaks are too); what it lights is the far saucer, through
//!   Bevy's own picture of it (design 53), by one point light.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::{Affine2, DQuat, DVec3};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use pbd_core::intro::Voyage;

use super::intro_worlds::{WorldsUi, dust_clear_of_eye};

/// How many streaks.
pub const STREAKS: usize = 240;
/// The field's box round the camera, m (M41's 600).
const FIELD_M: f64 = 600.0;
/// The table's step, s.
const STEP_S: f64 = 1.0 / 30.0;
/// The jump tier: the speed's log10 (m/s) from and to.
const JUMP_LOG: (f64, f64) = (4.6, 7.0);
/// The cruise tier: the speed's log10 from and to, and its most.
const CRUISE_LOG: (f64, f64) = (3.3, 4.0);
pub const CRUISE_STRENGTH: f32 = 0.35;
/// The cruise tier only shows this far off the nearest body, in its radii
/// over its ground: none under the first, all past the second.
const CRUISE_CLEAR_RADII: (f64, f64) = (1.0, 2.5);
/// The blur: each of its two box passes this wide, s.
const BLUR_S: f64 = 0.8;
/// The shown speed of the field, m/s: in a full cruise and at full jump.
const FLOW_CRUISE: f64 = 40.0;
const FLOW_JUMP: f64 = 1400.0;
/// A streak's length, m: least, the cruise's share, the jump's share.
const LEN_M: (f32, f32, f32) = (4.0, 10.0, 136.0);
/// A streak's width, m (its glow; the core is a fifth of it).
const WIDTH_M: f32 = 1.3;
/// The palette's eased change after a world's run ends, s.
const PALETTE_EASE_S: f64 = 2.0;
/// The wash's shells: radius, m, and how bright at full jump and in a cruise.
const SHELLS_M: [f32; 2] = [300.0, 450.0];
const WASH: (f32, f32) = (0.07, 0.025);
/// The glow ahead: how far down the travel direction, m, and its size.
const AHEAD_M: f32 = 500.0;
const AHEAD_SIZE_M: f32 = 55.0;
/// The warp's light on the hull at full strength (a `PointLight`'s
/// intensity, the hull lamp's scale).
pub const HULL_LIGHT: f32 = 450_000.0;

/// A warp palette: deep, middle and pale, sRGB.
pub type Palette = [[f32; 3]; 3];

/// Each world's warp colours (design 60), by its landing's id; home's after
/// the last world.
pub fn palette_of(id: &str) -> Palette {
    match id {
        // rust, teal and pale gold
        "sequoia" => [[0.18, 0.72, 0.70], [0.92, 0.42, 0.18], [1.0, 0.85, 0.55]],
        // crimson, violet and ember
        "necromoria" => [[0.82, 0.14, 0.30], [0.56, 0.26, 0.96], [1.0, 0.55, 0.30]],
        // amber, electric blue and warm white
        "metropoline" => [[1.0, 0.66, 0.18], [0.28, 0.55, 1.0], [1.0, 0.92, 0.76]],
        // green, mint and gold
        "solaria" => [[0.32, 0.92, 0.42], [0.40, 0.95, 0.84], [1.0, 0.90, 0.45]],
        // home: blue, cyan and white
        _ => [[0.30, 0.52, 1.0], [0.36, 0.86, 1.0], [0.92, 0.96, 1.0]],
    }
}

fn mix3(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The warp at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpAt {
    /// 0 none to 1 a full jump.
    pub strength: f32,
    /// The jump tier alone.
    pub jump: f32,
    /// The colour bloom on the way in (0 outside a jump's rise).
    pub bloom: f32,
    /// How far the field has flowed, m.
    pub phase: f64,
    /// A streak's length, m.
    pub len: f32,
    pub palette: Palette,
}

/// The warp along a voyage, built once (design 60).
#[derive(Clone, Debug)]
pub struct WarpTable {
    strength: Vec<f32>,
    jump: Vec<f32>,
    cruise: Vec<f32>,
    bloom: Vec<f32>,
    phase: Vec<f64>,
    /// Each landing's palette and when its run ends, voyage time.
    legs: Vec<(Palette, f64)>,
}

fn blur(x: &[f32]) -> Vec<f32> {
    let half = ((BLUR_S / STEP_S) / 2.0).round() as isize;
    let n = x.len() as isize;
    let pass = |x: &[f32]| -> Vec<f32> {
        (0..n)
            .map(|i| {
                let (mut s, mut c) = (0.0, 0.0);
                for j in (i - half)..=(i + half) {
                    s += x[j.clamp(0, n - 1) as usize];
                    c += 1.0;
                }
                s / c
            })
            .collect()
    };
    pass(&pass(x))
}

impl WarpTable {
    pub fn new(voyage: &Voyage) -> Self {
        let n = (voyage.duration / STEP_S).ceil() as usize + 2;
        let mut jump = Vec::with_capacity(n);
        let mut cruise = Vec::with_capacity(n);
        for i in 0..n {
            let v = i as f64 * STEP_S;
            let at = voyage.ship_at(v);
            let vel = voyage.to_sys(voyage.ship_at(v + 0.05), at.sys)
                - voyage.to_sys(voyage.ship_at(v - 0.05), at.sys);
            let log = (vel.length() / 0.1).max(1.0).log10();
            jump.push(smooth((log - JUMP_LOG.0) / (JUMP_LOG.1 - JUMP_LOG.0)) as f32);
            let clear = voyage
                .bodies
                .iter()
                .filter(|b| b.sys == at.sys)
                .map(|b| (at.p.distance(b.center) - b.radius) / b.radius)
                .fold(f64::INFINITY, f64::min);
            let gate = smooth(
                (clear - CRUISE_CLEAR_RADII.0) / (CRUISE_CLEAR_RADII.1 - CRUISE_CLEAR_RADII.0),
            );
            let c = smooth((log - CRUISE_LOG.0) / (CRUISE_LOG.1 - CRUISE_LOG.0)) * gate;
            cruise.push(c as f32);
        }
        let jump = blur(&jump);
        let cruise = blur(&cruise);
        let strength: Vec<f32> = jump
            .iter()
            .zip(&cruise)
            .map(|(j, c)| j.max(c * CRUISE_STRENGTH))
            .collect();
        // the bloom while the jump tier rises: 4 f (1 - f), nothing at 0 or 1
        let bloom = (0..n)
            .map(|i| {
                let f = jump[i];
                let rising = jump[(i + 1).min(n - 1)] > jump[i.saturating_sub(1)];
                if rising { 4.0 * f * (1.0 - f) } else { 0.0 }
            })
            .collect();
        let mut phase = Vec::with_capacity(n);
        let mut p = 0.0;
        for i in 0..n {
            let flow =
                |k: usize| (FLOW_CRUISE * f64::from(cruise[k])).max(FLOW_JUMP * f64::from(jump[k]));
            if i > 0 {
                p += (flow(i - 1) + flow(i)) * 0.5 * STEP_S;
            }
            phase.push(p);
        }
        let legs = voyage
            .landings
            .iter()
            .map(|l| (palette_of(&l.id), l.t_end))
            .collect();
        Self {
            strength,
            jump,
            cruise,
            bloom,
            phase,
            legs,
        }
    }

    /// The palette at voyage time `v`: the next world's, eased in over
    /// [`PALETTE_EASE_S`] after the last world's run ends.
    pub fn palette(&self, v: f64) -> Palette {
        let mut from = None::<Palette>;
        for (pal, end) in &self.legs {
            if v < *end {
                return match from {
                    Some(prev) => blend(prev, *pal, self.ease_after_prev(v)),
                    None => *pal,
                };
            }
            from = Some(*pal);
        }
        let last = self.legs.last().map_or(palette_of("home"), |l| l.0);
        blend(last, palette_of("home"), self.ease_after_prev(v))
    }

    /// How far into the ease after the last run that ended before `v`.
    fn ease_after_prev(&self, v: f64) -> f32 {
        let ended = self
            .legs
            .iter()
            .map(|l| l.1)
            .filter(|e| *e <= v)
            .fold(f64::NEG_INFINITY, f64::max);
        if ended.is_finite() {
            smooth((v - ended) / PALETTE_EASE_S) as f32
        } else {
            1.0
        }
    }

    pub fn at(&self, v: f64) -> WarpAt {
        let x = (v / STEP_S).max(0.0);
        let i = (x.floor() as usize).min(self.strength.len() - 1);
        let j = (i + 1).min(self.strength.len() - 1);
        let k = (x - i as f64).clamp(0.0, 1.0);
        let lerp = |a: &[f32]| a[i] + (a[j] - a[i]) * k as f32;
        let jump = lerp(&self.jump);
        let cruise = lerp(&self.cruise);
        WarpAt {
            strength: lerp(&self.strength),
            jump,
            bloom: lerp(&self.bloom),
            phase: self.phase[i] + (self.phase[j] - self.phase[i]) * k,
            len: LEN_M.0 + (LEN_M.1 * cruise).max(LEN_M.2 * jump),
            palette: self.palette(v),
        }
    }
}

fn blend(a: Palette, b: Palette, k: f32) -> Palette {
    if k >= 1.0 {
        return b;
    }
    [
        mix3(a[0], b[0], k),
        mix3(a[1], b[1], k),
        mix3(a[2], b[2], k),
    ]
}

/// One streak of the warp.
#[derive(Component)]
pub struct Streak(pub usize);

/// A shell of the tunnel's wash (0 the near one).
#[derive(Component)]
pub struct Wash(pub usize);

/// The glow ahead, where the streaks come from.
#[derive(Component)]
pub struct Ahead;

/// The warp's light on the far saucer's hull (spawned with the saucer,
/// `intro_models`).
#[derive(Component)]
pub struct HullWarpLight;

/// The materials and table, made with the cutscene's worlds.
#[derive(Resource)]
pub struct Warp {
    pub table: WarpTable,
    /// Three colours by two brightnesses: colour `c`, brightness `b` at
    /// `c * 2 + b`.
    streaks: [Handle<StandardMaterial>; 6],
    wash: [Handle<StandardMaterial>; 2],
    ahead: Handle<StandardMaterial>,
}

/// A hash in 0..1 for the field.
pub fn h(i: u32, k: u32) -> f64 {
    let mut x = i
        .wrapping_mul(747_796_405)
        .wrapping_add(k.wrapping_mul(2_891_336_453));
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    f64::from((x >> 22) ^ x) / f64::from(u32::MAX)
}

/// A streak's colour (0 deep, 1 middle, 2 pale) and brightness (0 dim, 1
/// bright), by its number: its material's index.
pub fn streak_slot(i: usize) -> usize {
    let c = ((h(i as u32, 7) * 3.0) as usize).min(2);
    let b = usize::from(h(i as u32, 8) > 0.45);
    c * 2 + b
}

fn image(n: (u32, u32), data: Vec<u8>, repeat: bool) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: n.0,
            height: n.1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// A streak's painted falloff: white, its alpha a bright core a fifth of
/// the width and a soft glow to the edges; brightest at the head (v 0) and
/// fading along the tail (v 1).
pub fn streak_alpha(u: f32, v: f32) -> f32 {
    let x = u - 0.5;
    let across = (-(x / 0.1).powi(2)).exp() + 0.35 * (-(x / 0.28).powi(2)).exp();
    let head = (v / 0.06).clamp(0.0, 1.0);
    let tail = (1.0 - v).clamp(0.0, 1.0).powf(1.6);
    (across * head * tail).min(1.0)
}

fn streak_image() -> Image {
    let (w, l) = (16_u32, 64_u32);
    let mut data = Vec::with_capacity((w * l * 4) as usize);
    for y in 0..l {
        for x in 0..w {
            let a = streak_alpha((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / l as f32);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    image((w, l), data, false)
}

/// Tileable value noise, a few octaves, 0..1.
fn nebula_image() -> Image {
    let n = 128_u32;
    let lattice = |x: i32, y: i32, p: i32, o: u32| -> f32 {
        h(
            x.rem_euclid(p) as u32 + 1000 * o,
            y.rem_euclid(p) as u32 + 7,
        ) as f32
    };
    let noise = |x: f32, y: f32, p: i32, o: u32| -> f32 {
        let (xi, yi) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - xi as f32, y - yi as f32);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let (sx, sy) = (s(fx), s(fy));
        let a = lattice(xi, yi, p, o);
        let b = lattice(xi + 1, yi, p, o);
        let c = lattice(xi, yi + 1, p, o);
        let d = lattice(xi + 1, yi + 1, p, o);
        (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
    };
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let mut sum = 0.0;
            let mut amp = 0.5;
            let mut total = 0.0;
            for o in 0..4_u32 {
                let p = 4 << o;
                sum += amp * noise(u * p as f32, v * p as f32, p, o);
                total += amp;
                amp *= 0.5;
            }
            // contrast: the clouds' bright parts, wisps between
            let a = ((sum / total - 0.48) / 0.35).clamp(0.0, 1.0).powf(1.8);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    image((n, n), data, true)
}

/// A soft round glow for the light ahead.
fn halo_image() -> Image {
    let n = 64_u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let dx = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let a = (1.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0).powf(2.4);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    image((n, n), data, false)
}

/// Two quads crossed along +Z, -0.5 to 0.5 each way; u across, v from the
/// head (-Z) to the tail (+Z).
fn streak_mesh() -> Mesh {
    let mut p = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for across in [Vec3::X, Vec3::Y] {
        let b = p.len() as u32;
        for (s, t) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            p.push(across * s + Vec3::Z * t);
            uv.push([s + 0.5, t + 0.5]);
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; p.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

/// How much of the wash a shell's wall shows `theta` off the travel
/// direction: nothing straight ahead and behind, most on the walls round
/// the way ahead.
pub fn wash_envelope(theta: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let s = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    s(0.06 * pi, 0.32 * pi, theta) * (1.0 - s(0.55 * pi, 0.85 * pi, theta))
}

/// A unit tube round +Z (a sphere in lat-long), u five times round, v one
/// and a half times from front to back (wisps drawn out along the way), its vertex alpha [`wash_envelope`].
fn shell_mesh() -> Mesh {
    let (rings, segs) = (32_u32, 48_u32);
    let mut p = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut nor = Vec::new();
    for r in 0..=rings {
        let theta = std::f32::consts::PI * r as f32 / rings as f32;
        for s in 0..=segs {
            let phi = std::f32::consts::TAU * s as f32 / segs as f32;
            let d = Vec3::new(
                theta.sin() * phi.cos(),
                theta.sin() * phi.sin(),
                theta.cos(),
            );
            p.push(d);
            nor.push((-d).to_array());
            uv.push([5.0 * s as f32 / segs as f32, 1.5 * r as f32 / rings as f32]);
            col.push([1.0, 1.0, 1.0, wash_envelope(theta)]);
        }
    }
    let mut idx = Vec::new();
    for r in 0..rings {
        for s in 0..segs {
            let a = r * (segs + 1) + s;
            let b = a + segs + 1;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

fn glow(texture: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::NONE,
        base_color_texture: Some(texture),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Spawn the warp's things, hidden until placed, and its table.
pub fn spawn(
    commands: &mut Commands,
    voyage: &Voyage,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let hidden = (Transform::from_xyz(0.0, -1.0e6, 0.0), Visibility::Hidden);
    let far = || bevy::camera::visibility::NoFrustumCulling;
    let streak_tex = images.add(streak_image());
    let streak = meshes.add(streak_mesh());
    let streaks: [Handle<StandardMaterial>; 6] =
        std::array::from_fn(|_| materials.add(glow(streak_tex.clone())));
    for k in 0..STREAKS {
        commands.spawn((
            Streak(k),
            WorldsUi,
            Mesh3d(streak.clone()),
            MeshMaterial3d(streaks[streak_slot(k)].clone()),
            bevy::light::NotShadowCaster,
            hidden,
            far(),
        ));
    }
    let nebula = images.add(nebula_image());
    let shell = meshes.add(shell_mesh());
    let wash: [Handle<StandardMaterial>; 2] =
        std::array::from_fn(|_| materials.add(glow(nebula.clone())));
    for (k, m) in wash.iter().enumerate() {
        commands.spawn((
            Wash(k),
            WorldsUi,
            Mesh3d(shell.clone()),
            MeshMaterial3d(m.clone()),
            bevy::light::NotShadowCaster,
            hidden,
            far(),
        ));
    }
    let ahead = materials.add(glow(images.add(halo_image())));
    commands.spawn((
        Ahead,
        WorldsUi,
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        MeshMaterial3d(ahead.clone()),
        bevy::light::NotShadowCaster,
        hidden,
        far(),
    ));
    commands.insert_resource(Warp {
        table: WarpTable::new(voyage),
        streaks,
        wash,
        ahead,
    });
}

fn linear(c: [f32; 3], k: f32, alpha: f32) -> Color {
    let l = LinearRgba::from(Color::srgb(c[0], c[1], c[2]));
    Color::LinearRgba(LinearRgba::new(
        l.red * k,
        l.green * k,
        l.blue * k,
        alpha.clamp(0.0, 1.0),
    ))
}

/// The pale colour mixed toward white by the bloom.
fn whiter(c: [f32; 3], bloom: f32) -> [f32; 3] {
    mix3(c, [1.0, 1.0, 1.0], 0.6 * bloom)
}

type Q<'w, 's, C, F = ()> = Query<'w, 's, C, F>;

/// Place the warp for this frame (after the cutscene places the camera).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn place(
    intro: Res<super::intro::IntroCutscene>,
    now: Res<super::intro::IntroNow>,
    warp: Option<Res<Warp>>,
    mut streaks: Q<(&Streak, &mut Transform, &mut Visibility)>,
    mut shells: Q<(&Wash, &mut Transform, &mut Visibility), Without<Streak>>,
    mut ahead: Q<(&mut Transform, &mut Visibility), (With<Ahead>, Without<Streak>, Without<Wash>)>,
    mut light: Q<&mut PointLight, With<HullWarpLight>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(warp), Some(voyage)) = (warp, intro.voyage()) else {
        return;
    };
    let w = now
        .0
        .filter(|_| intro.driving())
        .map(|n| (n, warp.table.at(n.v)));
    let on = w.is_some_and(|(_, w)| w.strength > 0.002);
    let set = |v: &mut Visibility, on: bool| {
        let want = if on {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    };
    for mut l in &mut light {
        let want = w.map_or(0.0, |(_, w)| w.strength * (1.0 + 0.8 * w.bloom)) * HULL_LIGHT;
        if l.intensity != want {
            l.intensity = want;
        }
        if let Some((_, w)) = w {
            l.color = Color::srgb(w.palette[1][0], w.palette[1][1], w.palette[1][2]);
        }
    }
    let Some((now, w)) = w.filter(|_| on) else {
        for (_, _, mut v) in &mut streaks {
            set(&mut v, false);
        }
        for (_, _, mut v) in &mut shells {
            set(&mut v, false);
        }
        for (_, mut v) in &mut ahead {
            set(&mut v, false);
        }
        return;
    };
    // the travel direction, system frame
    let v = now.v;
    let ship = voyage.ship_at(v);
    let vel = voyage.to_sys(voyage.ship_at(v + 0.05), ship.sys)
        - voyage.to_sys(voyage.ship_at(v - 0.05), ship.sys);
    let dir = vel.normalize_or(DVec3::Z);
    let frame = DQuat::from_rotation_arc(DVec3::Z, dir);
    let world_dir = (now.turn * dir).as_vec3();
    let turn = (now.turn * frame).as_quat();
    let len = f64::from(w.len);
    let wrap = |x: f64| x.rem_euclid(FIELD_M) - FIELD_M / 2.0;
    for (s, mut t, mut vis) in &mut streaks {
        let i = s.0 as u32;
        let local = DVec3::new(
            wrap(h(i, 1) * FIELD_M),
            wrap(h(i, 2) * FIELD_M),
            wrap(h(i, 3) * FIELD_M - w.phase),
        );
        let rel = frame * local;
        let clear = dust_clear_of_eye(rel, dir, len);
        set(&mut vis, clear);
        if !clear {
            continue;
        }
        t.translation = now.cam_render + (now.turn * rel).as_vec3();
        t.rotation = turn;
        t.scale = Vec3::new(WIDTH_M, WIDTH_M, w.len);
    }
    // the streaks' colours: the palette, in HDR so the core reads near white
    for (k, handle) in warp.streaks.iter().enumerate() {
        let (c, b) = (k / 2, k % 2);
        let bright = if b == 1 { 1.0 } else { 0.5 };
        if let Some(m) = materials.get_mut(handle) {
            m.base_color = linear(
                w.palette[c],
                5.0 * bright * (1.0 + 0.5 * w.bloom),
                w.strength,
            );
        }
    }
    // the wash: two shells round the camera, scrolling with the field
    // the cruise's share of the strength at its faint wash, the jump's at its own
    let wash_alpha = WASH.0 * w.jump + WASH.1 * (w.strength - w.jump).max(0.0) / CRUISE_STRENGTH;
    for (shell, mut t, mut vis) in &mut shells {
        set(&mut vis, true);
        t.translation = now.cam_render;
        t.rotation = turn;
        t.scale = Vec3::splat(SHELLS_M[shell.0]);
    }
    for (k, handle) in warp.wash.iter().enumerate() {
        if let Some(m) = materials.get_mut(handle) {
            let c = whiter(w.palette[k], w.bloom);
            m.base_color = linear(c, 1.0 + 1.5 * w.bloom, wash_alpha * (1.0 + w.bloom));
            let rate = [0.35, 0.22][k];
            let scroll = (w.phase * rate / (f64::from(SHELLS_M[k]) * std::f64::consts::PI / 1.5))
                .rem_euclid(1.0);
            m.uv_transform = Affine2::from_translation(Vec2::new(0.37 * k as f32, -scroll as f32));
        }
    }
    // the glow ahead
    for (mut t, mut vis) in &mut ahead {
        set(&mut vis, true);
        t.translation = now.cam_render + world_dir * AHEAD_M;
        t.rotation = now.cam_rot;
        t.scale = Vec3::splat(AHEAD_SIZE_M * (1.0 + 0.6 * w.bloom));
    }
    if let Some(m) = materials.get_mut(&warp.ahead) {
        let c = whiter(w.palette[2], w.bloom);
        // a jump's: in a cruise the world ahead is often where it would sit
        let share = w.jump + 0.25 * (w.strength - w.jump).max(0.0);
        m.base_color = linear(c, 1.2, 0.22 * share * (1.0 + w.bloom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::daylight::Clock;
    use pbd_core::intro::{Start, Voyage};
    use pbd_core::system::System;

    fn voyage() -> Voyage {
        let clock = Clock::at(0, 22.0);
        let up = DVec3::new(0.3, 0.8, -0.2).normalize();
        Voyage::new(
            &System::shipped(),
            Start {
                clock,
                camp_up: clock.sky_from_system().as_dquat().inverse() * up,
                ground_m: pbd_core::intro::HOME_RADIUS_M + 12.0,
                home_generator: None,
            },
        )
    }

    /// Design 60: nothing of the warp steps between two frames at 60 fps,
    /// anywhere on the voyage; entry and exit are fades.
    #[test]
    fn the_warp_never_steps_between_frames() {
        let voyage = voyage();
        let table = WarpTable::new(&voyage);
        let dt = 1.0 / 60.0;
        let mut prev = table.at(0.0);
        let mut v = dt;
        let (mut most_s, mut most_b, mut most_flow, mut most_pal) =
            (0.0_f32, 0.0_f32, 0.0, 0.0_f32);
        while v < voyage.duration {
            let w = table.at(v);
            most_s = most_s.max((w.strength - prev.strength).abs());
            most_b = most_b.max((w.bloom - prev.bloom).abs());
            most_flow = f64::max(most_flow, w.phase - prev.phase);
            assert!(w.phase >= prev.phase, "the field never flows backward");
            for c in 0..3 {
                for ch in 0..3 {
                    most_pal = most_pal.max((w.palette[c][ch] - prev.palette[c][ch]).abs());
                }
            }
            prev = w;
            v += dt;
        }
        // a fade of at least about a second: under 2% a frame
        assert!(most_s < 0.02, "strength steps {most_s}");
        assert!(most_b < 0.04, "bloom steps {most_b}");
        // the field moves at most its full shown speed
        assert!(most_flow <= FLOW_JUMP * dt * 1.01, "flow {most_flow}");
        assert!(most_pal < 0.03, "palette steps {most_pal}");
    }

    /// The warp is a full jump between systems, nothing in a world's low
    /// run, and its palette on a leg is the destination's.
    #[test]
    fn the_jumps_are_full_and_the_worlds_quiet() {
        let voyage = voyage();
        let table = WarpTable::new(&voyage);
        for (k, t) in voyage.jumps().iter().enumerate() {
            // a few seconds into each jump it is at full, toward the next world
            let w = table.at(t + 4.0);
            assert!(w.strength > 0.99, "jump {k}: {}", w.strength);
            let dest = &voyage.landings[k + 1];
            assert_eq!(w.palette, palette_of(&dest.id), "jump {k} to {}", dest.id);
            // its rise blooms, its plateau does not
            let rise = (0..120)
                .map(|i| table.at(t + f64::from(i) * 0.025).bloom)
                .fold(0.0, f32::max);
            assert!(rise > 0.5, "jump {k} blooms {rise}");
            assert!(w.bloom < 0.01);
        }
        for l in &voyage.landings {
            let w = table.at(l.t_low + 1.0);
            assert_eq!(w.strength, 0.0, "{} low run", l.id);
        }
        // the camp's climb: nothing at the start
        assert_eq!(table.at(0.0).strength, 0.0);
    }

    /// Every streak's colour is one of its leg's palette's three, and the
    /// field uses all three and both brightnesses.
    #[test]
    fn streaks_take_their_colours_from_the_palette() {
        let mut seen = [0; 6];
        for i in 0..STREAKS {
            let s = streak_slot(i);
            assert!(s < 6);
            seen[s] += 1;
        }
        assert!(seen.iter().all(|n| *n > STREAKS / 20), "{seen:?}");
        for id in ["sequoia", "necromoria", "metropoline", "solaria", "home"] {
            let p = palette_of(id);
            // three distinct colours, none black
            assert!(p.iter().all(|c| c.iter().any(|x| *x > 0.5)));
            assert!(p[0] != p[1] && p[1] != p[2]);
        }
    }

    /// Design 43, kept: a streak never passes through the eye. Walked
    /// through a jump's field the way `place` lays it (the box in the
    /// travel frame flowing along it, the longest streaks), every streak
    /// drawn stays clear, and most are drawn.
    #[test]
    fn no_streak_passes_through_the_eye() {
        let dir = DVec3::new(0.3, -0.2, 0.93).normalize();
        let frame = DQuat::from_rotation_arc(DVec3::Z, dir);
        let len = f64::from(LEN_M.0 + LEN_M.2);
        let wrap = |x: f64| x.rem_euclid(FIELD_M) - FIELD_M / 2.0;
        let (mut drawn, mut hidden) = (0, 0);
        for step in 0..600 {
            let phase = f64::from(step) * 23.3;
            for i in 0..STREAKS as u32 {
                let rel = frame
                    * DVec3::new(
                        wrap(h(i, 1) * FIELD_M),
                        wrap(h(i, 2) * FIELD_M),
                        wrap(h(i, 3) * FIELD_M - phase),
                    );
                if dust_clear_of_eye(rel, dir, len) {
                    drawn += 1;
                    let along = (-rel.dot(dir)).clamp(-len / 2.0, len / 2.0);
                    assert!((rel + dir * along).length() >= 30.0);
                } else {
                    hidden += 1;
                }
            }
        }
        assert!(hidden > 0, "the field does pass through the eye");
        assert!(drawn > 20 * hidden, "drawn {drawn}, hidden {hidden}");
        assert!(!dust_clear_of_eye(DVec3::ZERO, dir, len));
    }

    /// The painted streak: its core brighter than its glow, the head
    /// brighter than the tail, nothing at the edges' far ends.
    #[test]
    fn a_streak_glows_from_its_core_and_fades_along_its_tail() {
        assert!(streak_alpha(0.5, 0.1) > 0.9);
        assert!(streak_alpha(0.5, 0.1) > 2.0 * streak_alpha(0.75, 0.1));
        assert!(streak_alpha(0.5, 0.1) > streak_alpha(0.5, 0.7));
        assert!(streak_alpha(0.5, 1.0) < 0.01);
        assert!(wash_envelope(0.0) == 0.0 && wash_envelope(std::f32::consts::PI) == 0.0);
        assert!(wash_envelope(0.4 * std::f32::consts::PI) > 0.99);
    }
}
