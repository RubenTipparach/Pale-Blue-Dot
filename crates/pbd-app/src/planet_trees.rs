//! The detailed trees' kit on the GPU (`flora-v2` design 10.2): the near
//! models, the anchors, the kit's own tiles and the baked impostors,
//! built once by `pbd_core::tree_kit` behind the loading screen and pulled
//! by `planet_surface.wgsl` from one read-only storage buffer.

use std::sync::LazyLock;
use std::time::Instant;

use bevy::log::info;
use pbd_core::tree_kit::{self, Kit, Textures};

/// Near-tree list entries per species (design 10.5): the most finest cells
/// inside `tree_near_m`'s 60 m ceiling, twice over for a landing's
/// dissolve, is about 3,300. `NEAR_CAP` in both shaders.
pub const NEAR_CAP: u32 = 4096;
/// The near draws' first vertex: `NEAR_TREE_FIRST_VERTEX` in the surface
/// shader, the species in the bits over 16.
pub const NEAR_FIRST_VERTEX: u32 = 1 << 20;
/// Vertices a near tree carries for its fruit after its model: four
/// hanging, two crossed cards each, and two fallen.
pub const FRUIT_VERTICES: u32 = 4 * 12 + 2 * 6;

fn assets() -> std::path::PathBuf {
    crate::config::config_dir().join("..")
}

pub fn read_textures() -> Textures {
    let atlas = image::open(assets().join("tilesets/atlas.png"))
        .expect("assets/tilesets/atlas.png decodes")
        .to_rgb8();
    let size = atlas.width();
    let tiles = tree_kit::KIT_TILES
        .iter()
        .map(|path| {
            let tile = image::open(assets().join(path))
                .unwrap_or_else(|e| panic!("assets/{path}: {e}"))
                .to_rgba8();
            assert_eq!(
                tile.dimensions(),
                (32, 32),
                "assets/{path} is a 32 x 32 tile"
            );
            tile.into_raw()
        })
        .collect();
    Textures {
        atlas: atlas.into_raw(),
        atlas_size: size,
        tiles,
    }
}

static KIT: LazyLock<Kit> = LazyLock::new(|| {
    let start = Instant::now();
    let kit = tree_kit::build_kit(&read_textures());
    info!(
        "tree kit: {} models, {} KiB, built in {:.0} ms; near vertices per species {:?}",
        kit.models.len(),
        kit.words.len() * 4 / 1024,
        start.elapsed().as_secs_f64() * 1000.0,
        tree_kit::SPECIES
            .iter()
            .zip(kit.vertex_max)
            .map(|(s, n)| format!("{} {}", s.name(), n + FRUIT_VERTICES))
            .collect::<Vec<_>>()
    );
    kit
});

/// Start building the kit on a thread of its own, so it is ready by the
/// time the planet's buffers are made (the loading screen covers it).
pub fn prepare() {
    std::thread::Builder::new()
        .name("tree kit".into())
        .spawn(|| {
            LazyLock::force(&KIT);
        })
        .expect("the tree kit thread");
}

/// The built kit, waiting for its thread if it is not done.
pub fn kit() -> &'static Kit {
    &KIT
}

/// The near draws' vertex counts, one per species: its largest variant and
/// the fruit.
pub fn near_vertices() -> [u32; tree_kit::SPECIES.len()] {
    kit().vertex_max.map(|n| n + FRUIT_VERTICES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::tree_kit::{BIOME_TREES, SPECIES};

    const SURFACE: &str = include_str!("../../../assets/shaders/planet_surface.wgsl");
    const VISIBILITY: &str = include_str!("../../../assets/shaders/planet_visibility.wgsl");

    fn constant(source: &str, name: &str) -> u32 {
        let line = source
            .lines()
            .find(|l| l.starts_with(&format!("const {name}: u32 = ")))
            .unwrap_or_else(|| panic!("no const {name}"));
        line.split('=')
            .nth(1)
            .unwrap()
            .trim()
            .trim_end_matches(';')
            .trim_end_matches('u')
            .parse()
            .unwrap()
    }

    #[test]
    fn the_shaders_read_the_kit_as_it_is_packed() {
        assert_eq!(constant(SURFACE, "NEAR_CAP"), NEAR_CAP);
        assert_eq!(constant(VISIBILITY, "NEAR_CAP"), NEAR_CAP);
        assert_eq!(
            constant(SURFACE, "NEAR_TREE_FIRST_VERTEX"),
            NEAR_FIRST_VERTEX
        );
        assert_eq!(
            constant(SURFACE, "KIT_SPECIES_WORDS"),
            tree_kit::SPECIES_WORDS
        );
        assert_eq!(
            constant(SURFACE, "KIT_VARIANT_BASE"),
            tree_kit::VARIANT_BASE
        );
        assert_eq!(
            constant(SURFACE, "KIT_VARIANT_WORDS"),
            tree_kit::VARIANT_WORDS
        );
        assert_eq!(constant(SURFACE, "KIT_TILE_BASE"), tree_kit::TILE_BASE);
        assert_eq!(
            constant(SURFACE, "KIT_VERTEX_WORDS"),
            tree_kit::VERTEX_WORDS
        );
        assert_eq!(constant(SURFACE, "TREE_VARIANTS"), tree_kit::VARIANTS);
        assert_eq!(
            constant(SURFACE, "IMPOSTOR_VIEW_W"),
            pbd_core::tree_bake::VIEW_W as u32
        );
        assert_eq!(
            constant(SURFACE, "IMPOSTOR_H"),
            pbd_core::tree_bake::VIEW_H as u32
        );
        assert_eq!(
            constant(SURFACE, "IMPOSTOR_W"),
            pbd_core::tree_bake::STRIP_W as u32
        );
        assert_eq!(
            constant(SURFACE, "IMPOSTOR_RELIEF"),
            tree_kit::IMPOSTOR_RELIEF
        );
        for (name, salt) in [
            ("SALT_SPECIES", tree_kit::SALT_SPECIES),
            ("SALT_VARIANT", tree_kit::SALT_VARIANT),
            ("SALT_TURN", tree_kit::SALT_TURN),
            ("SALT_SIZE", tree_kit::SALT_SIZE),
        ] {
            assert!(
                SURFACE.contains(&format!("const {name}: u32 = 0x{salt:x}u;")),
                "{name}"
            );
        }
        assert!(VISIBILITY.contains(&format!(
            "const SALT_CACTUS: u32 = 0x{:x}u;",
            tree_kit::SALT_CACTUS
        )));
        // The cactus density is the world's (`intro-cutscene` 23y), in the
        // uniform; Tenebris's is still `CACTUS_DENSITY`.
        assert!(VISIBILITY.contains("< params.flora_world.x;"));
        assert_eq!(
            pbd_core::flora_kit::Roster::TENEBRIS.cactus_density,
            tree_kit::CACTUS_DENSITY
        );
        assert_eq!(
            constant(SURFACE, "KIT_LAST_SPECIES"),
            SPECIES.len() as u32 - 1
        );
        assert_eq!(
            constant(SURFACE, "KIT_TILES"),
            tree_kit::KIT_TILES.len() as u32
        );
        assert_eq!(constant(SURFACE, "SOLID_MASK"), tree_kit::SOLID_MASK);
        // `flora-v2` 12.13: the beach's back bit, in both passes.
        for source in [SURFACE, VISIBILITY] {
            assert_eq!(
                constant(source, "BEACH_BACK_BIT"),
                pbd_core::flora::BEACH_BACK_BIT
            );
        }
    }

    /// Both shaders pick a tree's species with the same function, from the
    /// world's table (`intro-cutscene` 23y), and that function on every
    /// roster's packed table is the core's `pick_in`; on Tenebris's it is
    /// today's `pick` (`flora_kit`'s own test holds that).
    #[test]
    fn the_species_pick_is_the_cores_mix() {
        let body = |source: &str| {
            let at = source.find("fn tree_species(").expect("tree_species");
            let end = source[at..].find("\n}").unwrap();
            source[at..at + end].to_string()
        };
        assert_eq!(body(SURFACE), body(VISIBILITY), "one function in both");
        // The shader's lines, step for step.
        let shader = |mix: [u32; 4], r: f32| -> u32 {
            let count = mix[0] & 0xf;
            if count == 0 {
                return 0;
            }
            let shares = [
                f32::from_bits(mix[1]),
                f32::from_bits(mix[2]),
                f32::from_bits(mix[3]),
            ];
            for k in 0..count - 1 {
                if k < 3 && r < shares[k as usize] {
                    return (mix[0] >> (4 + 4 * k)) & 0xf;
                }
            }
            (mix[0] >> (4 + 4 * (count - 1))) & 0xf
        };
        use pbd_core::flora_kit::FloraKit;
        for kit in [
            FloraKit::Tenebris,
            FloraKit::Sequoia,
            FloraKit::Solaria,
            FloraKit::Barren,
        ] {
            let roster = kit.roster();
            for biome in 0..8u32 {
                let mix = roster.packed_mix(biome as usize);
                for id in 0..4000 {
                    let r = tree_kit::roll(id, tree_kit::SALT_SPECIES);
                    let Some(p) = tree_kit::pick_in(roster, id, biome) else {
                        assert_eq!(mix[0] & 0xf, 0);
                        continue;
                    };
                    assert_eq!(shader(mix, r), p.species.index(), "{kit:?} {biome} {id}");
                }
            }
        }
        for id in 0..2000 {
            for biome in [1, 2, 3, 4, 5, 7] {
                let p = tree_kit::pick(id, biome).unwrap();
                let r = tree_kit::roll(id, tree_kit::SALT_SPECIES);
                let mix = BIOME_TREES[biome as usize];
                let expect = if mix.len() == 1 || r < mix[0].1 {
                    mix[0].0
                } else {
                    mix[1].0
                };
                assert_eq!(p.species, expect);
            }
        }
    }

    /// `intro-cutscene` design 49: each near draw reads its own species'
    /// region of the near list, the visited worlds' six as well. Clamped at
    /// the krummholz (8), Sequoia's and Solaria's trees read its region and
    /// no near model of theirs was ever drawn.
    #[test]
    fn the_near_draw_reads_every_species_region() {
        assert!(SURFACE.contains(
            "index = min(((vertex - NEAR_TREE_FIRST_VERTEX) >> 16u), KIT_LAST_SPECIES)*NEAR_CAP"
        ));
        assert!(!SURFACE.contains("8u)*NEAR_CAP"));
        assert_eq!(
            constant(SURFACE, "KIT_LAST_SPECIES") + 1,
            crate::planet::NEAR_SPECIES as u32
        );
        // The cull writes `near[species*NEAR_CAP + k]` for every species, so
        // it refuses a list without a region for each.
        assert_eq!(
            constant(VISIBILITY, "NEAR_SPECIES"),
            crate::planet::NEAR_SPECIES as u32
        );
        assert!(VISIBILITY.contains("if arrayLength(&near) < NEAR_SPECIES*NEAR_CAP { return; }"));
        assert_eq!(
            crate::planet::NEAR_LIST_BYTES,
            crate::planet::NEAR_SPECIES * NEAR_CAP as u64 * 4
        );
    }

    /// `intro-cutscene` design 49 (owner: "trees flickering in the distance,
    /// perhaps overlapping lod?"): in a band's ring a tree is the coarser
    /// level's or the finer's by a hard line, never both through the
    /// screen's dither; the ground keeps its dither.
    #[test]
    fn trees_take_the_bands_hard_line() {
        assert!(SURFACE.contains("const TREE_BAND_LINE: f32 = 0.5;"));
        assert!(
            SURFACE.contains("let band_mask = select(mask, TREE_BAND_LINE, input.kind == 2u);")
        );
        // The coarser record drops its tree where the finer level's share is
        // over the line; the finer record keeps its own only there.
        assert!(SURFACE.contains("if next_t > band_mask { return true; }"));
        assert!(
            SURFACE
                .contains("if min(input.fade_t.x, input.fade_t.y) <= band_mask { return true; }")
        );
        assert!(!SURFACE.contains("if next_t > mask { return true; }"));
    }
}
