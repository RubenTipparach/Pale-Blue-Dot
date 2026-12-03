//! Mip chains for pixel textures seen far off (`intro-cutscene` design 28):
//! a PNG loads with one level, so a 32 px tile minified across a city at
//! 2 km sparkles; with a chain the far texels average out, and up close the
//! sampler still magnifies nearest, so the pixels stay crisp.
//!
//! [`load`] loads a texture with that sampler and asks for its chain; the
//! chain is made on the CPU once the image is in (a box filter in linear
//! light over sRGB bytes), before its first upload is drawn from.

use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::collections::BTreeSet;

/// The images still waiting for their chain.
#[derive(Resource, Default)]
pub struct WantMips(BTreeSet<AssetId<Image>>);

pub struct MipsPlugin;

impl Plugin for MipsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WantMips>()
            .add_systems(PostUpdate, make_chains);
    }
}

/// Load `path` repeating, nearest up close and trilinear far off, and ask
/// for its mip chain.
pub fn load(world: &mut World, path: String) -> Handle<Image> {
    let handle =
        world
            .resource::<AssetServer>()
            .load_with_settings(path, |s: &mut ImageLoaderSettings| {
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    address_mode_w: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Nearest,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    ..default()
                });
            });
    world
        .get_resource_or_init::<WantMips>()
        .0
        .insert(handle.id());
    handle
}

fn make_chains(mut want: ResMut<WantMips>, mut images: ResMut<Assets<Image>>) {
    if want.0.is_empty() {
        return;
    }
    let ready: Vec<AssetId<Image>> = want
        .0
        .iter()
        .copied()
        .filter(|id| images.get(*id).is_some())
        .collect();
    for id in ready {
        want.0.remove(&id);
        let Some(image) = images.get_mut(id) else {
            continue;
        };
        let desc = &image.texture_descriptor;
        let srgb = match desc.format {
            TextureFormat::Rgba8UnormSrgb => true,
            TextureFormat::Rgba8Unorm => false,
            _ => continue,
        };
        if desc.mip_level_count > 1 || desc.size.depth_or_array_layers != 1 {
            continue;
        }
        let (w, h) = (desc.size.width, desc.size.height);
        let Some(data) = image.data.as_ref() else {
            continue;
        };
        let (chain, levels) = chain(data, w, h, srgb);
        image.data = Some(chain);
        image.texture_descriptor.mip_level_count = levels;
    }
}

fn to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(l: f32) -> u8 {
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

/// The whole chain, level 0 first, each level half the last (a box of up
/// to four texels, in linear light where `srgb`), down to 1 x 1; and how
/// many levels.
pub fn chain(level0: &[u8], w: u32, h: u32, srgb: bool) -> (Vec<u8>, u32) {
    let mut out = level0.to_vec();
    let (mut cw, mut ch) = (w as usize, h as usize);
    let mut cur: Vec<[f32; 4]> = level0
        .chunks_exact(4)
        .map(|p| {
            let c = |v: u8| {
                if srgb {
                    to_linear(v)
                } else {
                    f32::from(v) / 255.0
                }
            };
            [c(p[0]), c(p[1]), c(p[2]), f32::from(p[3]) / 255.0]
        })
        .collect();
    let mut levels = 1;
    while cw > 1 || ch > 1 {
        let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1));
        let mut next = vec![[0.0f32; 4]; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0.0f32; 4];
                let mut n = 0.0;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let (sx, sy) = ((x * 2 + dx).min(cw - 1), (y * 2 + dy).min(ch - 1));
                        let p = cur[sy * cw + sx];
                        // colour weighted by its cover, so a cutout's clear
                        // texels do not darken its edge
                        for k in 0..3 {
                            sum[k] += p[k] * p[3];
                        }
                        sum[3] += p[3];
                        n += 1.0;
                    }
                }
                let a = sum[3] / n;
                let c = |k: usize| if sum[3] > 0.0 { sum[k] / sum[3] } else { 0.0 };
                next[y * nw + x] = [c(0), c(1), c(2), a];
            }
        }
        for p in &next {
            let c = |v: f32| {
                if srgb {
                    to_srgb(v)
                } else {
                    (v * 255.0).round().clamp(0.0, 255.0) as u8
                }
            };
            out.extend_from_slice(&[
                c(p[0]),
                c(p[1]),
                c(p[2]),
                (p[3] * 255.0).round().clamp(0.0, 255.0) as u8,
            ]);
        }
        cur = next;
        (cw, ch) = (nw, nh);
        levels += 1;
    }
    (out, levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32 px tile's chain: six levels, 32 to 1, each the average of the
    /// last; a checker of black and white is mid grey in linear light.
    #[test]
    fn a_tile_s_chain_averages_in_linear_light() {
        let mut level0 = Vec::new();
        for y in 0..32u32 {
            for x in 0..32u32 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                level0.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let (data, levels) = chain(&level0, 32, 32, true);
        assert_eq!(levels, 6);
        let bytes: usize = (0..6).map(|l| (32usize >> l).pow(2) * 4).sum();
        assert_eq!(data.len(), bytes);
        // level 1's first texel: half white in linear light, sRGB 188
        let first = 32 * 32 * 4;
        assert_eq!(data[first], 188);
        assert_eq!(data[first + 3], 255);
        // the last level is the same grey
        assert_eq!(data[bytes - 4], 188);
    }
}
