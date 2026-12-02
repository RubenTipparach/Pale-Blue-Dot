//! The ground of a generator as an equirectangular grid, for a world's map
//! seen from afar (`intro-cutscene` design 23t; `tools/art/world_maps.py`
//! colours it): `cargo run -p pbd-core --example body_map -- <generator>
//! <width> <height> <out>`. Each cell is its biome (one byte) and its
//! altitude in metres (an f32, little-endian), row by row from the north.
//!
//! The grid is laid as Bevy's UV sphere lays its texture, turned so its
//! pole is the planet's +Y: column `u` is the angle `2 pi u` from +X toward
//! -Z, row `v` the latitude from +90 down to -90 degrees.

use glam::Vec3;
use pbd_core::planet_gen::{TerrainConfig, biome_at, surface_altitude};
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let generator: u32 = args[1].parse().expect("a generator id");
    let (w, h): (usize, usize) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let cfg = TerrainConfig::for_generator(generator).expect("a carried generator");
    let mut out = Vec::with_capacity(w * h * 5);
    for row in 0..h {
        for col in 0..w {
            let lat =
                std::f32::consts::FRAC_PI_2 - (row as f32 + 0.5) / h as f32 * std::f32::consts::PI;
            let lon = (col as f32 + 0.5) / w as f32 * std::f32::consts::TAU;
            // Bevy's sphere: (cos lat cos lon, cos lat sin lon, sin lat), its
            // +Z turned onto +Y: (x, y, z) -> (x, z, -y)
            let m = Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
            let d = Vec3::new(m.x, m.z, -m.y).normalize();
            let a = surface_altitude(&cfg, d);
            out.push(biome_at(&cfg, d, a) as u8);
            out.extend_from_slice(&a.to_le_bytes());
        }
    }
    std::fs::File::create(&args[4])
        .and_then(|mut f| f.write_all(&out))
        .expect("the grid written");
}
