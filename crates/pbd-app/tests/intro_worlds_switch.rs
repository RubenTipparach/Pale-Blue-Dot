//! The intro cutscene visits other worlds by switching the engine's planet
//! to their generators and back (`intro-cutscene` design 23t). A world
//! saved before it, on an old Tenebris version, reads exactly as it did
//! once the cutscene puts its generator back: no height, biome or top block
//! moves. In a process of its own, as `generator_switch.rs`, since the
//! chosen generator is global.

use bevy::math::Vec3;
use pbd_app::planet::{generator_version, surface_code, surface_height, switch_generator};
use pbd_core::planet_gen::{TerrainConfig, biome_at, worlds};

fn directions() -> impl Iterator<Item = Vec3> {
    let n = 2_000;
    let golden = std::f32::consts::PI * (3.0 - 5_f32.sqrt());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * i as f32;
        Vec3::new(r * a.cos(), y, r * a.sin())
    })
}

/// The ground as the process reads it now: every height and every record
/// word (top block and biome).
fn ground() -> Vec<(f32, u32)> {
    directions()
        .map(|d| {
            let h = surface_height(d);
            (h, surface_code(d, h))
        })
        .collect()
}

#[test]
fn an_old_world_reads_the_same_after_the_cutscene_visits_every_world() {
    // An old world opens on its own version, as a load switches it.
    assert_eq!(switch_generator(4), Ok(true));
    let before = ground();
    for id in worlds::ALL {
        // A visit: the world's own ground, whole.
        assert_eq!(switch_generator(id), Ok(true), "generator {id}");
        let cfg = TerrainConfig::for_generator(id).expect("carried");
        assert!(directions().all(|d| {
            let h = surface_height(d);
            h == pbd_core::column::surface_m(&cfg, d)
                && (surface_code(d, h) >> 8) & 0xff == biome_at(&cfg, d, h) as u32
        }));
    }
    // Home: the world's own version again, and its ground as it was.
    assert_eq!(switch_generator(4), Ok(true));
    assert_eq!(generator_version(), 4);
    assert_eq!(ground(), before, "the old world's ground, cell for cell");
    // And no save can name a visited world's generator.
    for id in worlds::ALL {
        assert_eq!(TerrainConfig::for_version(id), None);
    }
}
