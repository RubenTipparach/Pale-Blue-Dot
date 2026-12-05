//! The ship builder's preview (`debug-mode`, "A 3D preview of the design"):
//! the design in hand drawn from the same meshes a ship afloat is drawn
//! with (`pbd_app::ships::design_meshes`), into a small image beside the
//! grid. Drawn on the CPU, not by a second `Camera3d`: some seventy systems
//! read every `Camera3d` (the render scale retargets them, the sky, water
//! and cloud passes attach to them), and a builder preview must take none
//! of that. Drawn again only when the design or the turn changes, and only
//! while the builder is open.
//!
//! Lit by a fixed studio light, not the field: the preview is UI, not a
//! place in the world, and has no ground or cell light to take; it shows
//! the build as it is, as an inventory icon keeps its own look.
//!
//! The viewer turns it by dragging. Nothing turns it on its own.

use super::menu::Screen;
use super::ship_builder::BuilderPanel;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use pbd_app::ships::Ships;
use pbd_core::settlement::pieces::MeshBuf;
use std::hash::{Hash, Hasher};

/// The preview's size, native pixels (whole UI scale, nearest sampled).
pub const PREVIEW_PX: u32 = 112;
/// How far the view looks down on the ship, radians.
const PITCH: f32 = 0.55;
/// Turn per native pixel dragged, radians.
const TURN_PER_PX: f32 = 0.03;
/// The studio light: a key from the upper left, and the shade's floor.
const KEY: Vec3 = Vec3::new(-0.5, 0.8, 0.35);
const AMBIENT: f32 = 0.45;
/// A texel's colour where its texture has not loaded yet.
const UNLOADED: [f32; 3] = [0.55, 0.45, 0.35];

/// The preview's image and what it was last drawn from.
#[derive(Resource)]
pub struct ShipPreview {
    pub image: Handle<Image>,
    pub yaw: f32,
    drawn: Option<u64>,
    /// Textures the last drawing lacked; it is drawn again when they load.
    waiting: Vec<Handle<Image>>,
    drag_from: Option<f32>,
}

/// The node the preview is shown in.
#[derive(Component)]
pub struct PreviewView;

/// A blank image of the preview's size.
fn blank() -> Image {
    let mut image = Image::new_fill(
        Extent3d {
            width: PREVIEW_PX,
            height: PREVIEW_PX,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

impl FromWorld for ShipPreview {
    fn from_world(world: &mut World) -> Self {
        ShipPreview {
            image: world.resource_mut::<Assets<Image>>().add(blank()),
            yaw: 0.6,
            drawn: None,
            waiting: Vec::new(),
            drag_from: None,
        }
    }
}

/// One mesh to draw and its texture's texels (`None` until loaded).
pub struct Part<'a> {
    pub mesh: &'a MeshBuf,
    pub texture: Option<&'a Image>,
}

fn texel(image: Option<&Image>, uv: [f32; 2]) -> [f32; 3] {
    let Some(image) = image else {
        return UNLOADED;
    };
    let size = image.size();
    let x = ((uv[0].rem_euclid(1.0)) * size.x as f32) as u32;
    let y = ((uv[1].rem_euclid(1.0)) * size.y as f32) as u32;
    match image.get_color_at(x.min(size.x - 1), y.min(size.y - 1)) {
        Ok(c) => {
            let c = c.to_linear();
            [c.red, c.green, c.blue]
        }
        Err(_) => UNLOADED,
    }
}

/// Draw `parts` turned by `yaw` into an RGBA8 sRGB square `size` wide:
/// orthographic, fitted to the meshes' bounds, a depth buffer, nearest
/// texels, the studio light on the meshes' own normals.
pub fn raster(parts: &[Part], yaw: f32, size: u32) -> Vec<u8> {
    let n = size as usize;
    let mut rgba = vec![0u8; n * n * 4];
    let mut depth = vec![f32::INFINITY; n * n];
    let turn = Quat::from_rotation_x(PITCH) * Quat::from_rotation_y(yaw);
    let all = parts.iter().flat_map(|p| p.mesh.positions.iter());
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in all {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    if lo.x > hi.x {
        return rgba;
    }
    let mid = (lo + hi) * 0.5;
    let radius = ((hi - lo).length() * 0.5).max(0.5);
    let scale = size as f32 * 0.5 / (radius * 1.05);
    let key = KEY.normalize();
    let to_screen = |p: [f32; 3]| {
        let v = turn * (Vec3::from(p) - mid);
        Vec3::new(
            size as f32 * 0.5 + v.x * scale,
            size as f32 * 0.5 - v.y * scale,
            v.z,
        )
    };
    for part in parts {
        let m = part.mesh;
        for t in (0..m.positions.len() / 3).map(|t| t * 3) {
            let s = [t, t + 1, t + 2].map(|i| to_screen(m.positions[i]));
            let area =
                (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
            if area.abs() < 1e-6 {
                continue;
            }
            let x0 = s
                .iter()
                .map(|v| v.x)
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as usize;
            let x1 = (s.iter().map(|v| v.x).fold(f32::MIN, f32::max).ceil() as usize).min(n);
            let y0 = s
                .iter()
                .map(|v| v.y)
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as usize;
            let y1 = (s.iter().map(|v| v.y).fold(f32::MIN, f32::max).ceil() as usize).min(n);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((s[1].x - px) * (s[2].y - py) - (s[2].x - px) * (s[1].y - py)) / area;
                    let w1 = ((s[2].x - px) * (s[0].y - py) - (s[0].x - px) * (s[2].y - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * s[0].z + w1 * s[1].z + w2 * s[2].z;
                    let at = y * n + x;
                    if z >= depth[at] {
                        continue;
                    }
                    let w = [w0, w1, w2];
                    let lerp3 = |a: &[[f32; 3]]| {
                        (0..3).fold(Vec3::ZERO, |acc, k| acc + Vec3::from(a[t + k]) * w[k])
                    };
                    let normal = if m.normals.len() == m.positions.len() {
                        turn * lerp3(&m.normals).normalize_or(Vec3::Y)
                    } else {
                        Vec3::Z
                    };
                    let uv = if m.uvs.len() == m.positions.len() {
                        (0..3).fold([0.0, 0.0], |acc, k| {
                            [
                                acc[0] + m.uvs[t + k][0] * w[k],
                                acc[1] + m.uvs[t + k][1] * w[k],
                            ]
                        })
                    } else {
                        [0.0, 0.0]
                    };
                    // The light is fixed to the view, so a turned ship is lit
                    // from the same side.
                    let light = AMBIENT + (1.0 - AMBIENT) * normal.dot(key).max(0.0);
                    let c = texel(part.texture, uv);
                    depth[at] = z;
                    let out = Color::linear_rgb(c[0] * light, c[1] * light, c[2] * light)
                        .to_srgba()
                        .to_u8_array();
                    rgba[at * 4..at * 4 + 4].copy_from_slice(&[out[0], out[1], out[2], 255]);
                }
            }
        }
    }
    rgba
}

/// Turn the preview while it is dragged.
fn drag(
    screen: Res<Screen>,
    mut preview: ResMut<ShipPreview>,
    views: Query<(&Interaction, &RelativeCursorPosition), With<PreviewView>>,
) {
    if *screen != Screen::ShipBuilder {
        preview.drag_from = None;
        return;
    }
    for (interaction, cursor) in &views {
        let x = cursor.normalized.map(|n| n.x * PREVIEW_PX as f32);
        match (*interaction, x, preview.drag_from) {
            (Interaction::Pressed, Some(x), Some(from)) => {
                preview.yaw += (x - from) * TURN_PER_PX;
                preview.drag_from = Some(x);
            }
            (Interaction::Pressed, Some(x), None) => preview.drag_from = Some(x),
            _ => preview.drag_from = None,
        }
    }
}

/// Draw the preview again when the design or the turn has changed, or a
/// texture it waited on has loaded.
fn draw(
    screen: Res<Screen>,
    panel: Res<BuilderPanel>,
    ships: Res<Ships>,
    assets: Res<AssetServer>,
    mut preview: ResMut<ShipPreview>,
    mut images: ResMut<Assets<Image>>,
) {
    if *screen != Screen::ShipBuilder {
        return;
    }
    let design = panel
        .site
        .and_then(|s| panel.drafts.get(&s))
        .map(|d| d.design.clone())
        .unwrap_or_default();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", design.cells).hash(&mut hash);
    preview.yaw.to_bits().hash(&mut hash);
    let key = hash.finish();
    let waited =
        !preview.waiting.is_empty() && preview.waiting.iter().all(|h| images.get(h).is_some());
    if preview.drawn == Some(key) && !waited {
        return;
    }
    let meshes = pbd_app::ships::design_meshes(&ships.config, &design);
    let handles: Vec<Handle<Image>> = meshes
        .keys()
        .map(|name| pbd_app::towns::texture(&assets, name))
        .collect();
    preview.waiting = handles
        .iter()
        .filter(|h| images.get(*h).is_none())
        .cloned()
        .collect();
    let rgba = {
        let parts: Vec<Part> = meshes
            .values()
            .zip(&handles)
            .map(|(mesh, h)| Part {
                mesh,
                texture: images.get(h),
            })
            .collect();
        raster(&parts, preview.yaw, PREVIEW_PX)
    };
    if let Some(image) = images.get_mut(&preview.image) {
        image.data = Some(rgba);
        preview.drawn = Some(key);
    }
}
pub fn plugin(app: &mut App) {
    app.init_resource::<ShipPreview>().add_systems(
        Update,
        (drag, draw)
            .chain()
            .run_if(resource_exists::<Ships>)
            .run_if(resource_exists::<Screen>)
            .run_if(resource_exists::<BuilderPanel>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A single upright quad: drawn opaque in the middle, clear at the
    /// corners, and an empty design draws nothing.
    #[test]
    fn a_mesh_draws_and_nothing_draws_nothing() {
        assert!(raster(&[], 0.0, 16).iter().all(|&b| b == 0));
        let quad = MeshBuf {
            positions: vec![
                [-1.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 6],
            uvs: vec![[0.0, 0.0]; 6],
        };
        let px = raster(
            &[Part {
                mesh: &quad,
                texture: None,
            }],
            0.0,
            32,
        );
        let alpha = |x: usize, y: usize| px[(y * 32 + x) * 4 + 3];
        assert_eq!(alpha(16, 16), 255);
        assert_eq!(alpha(0, 0), 0);
    }
}
