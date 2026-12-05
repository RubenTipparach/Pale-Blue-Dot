use super::*;
use crate::flora::{
    EDGE_LEVELS, EDGE_OTHER_SHIFT, EDGE_SAPLING, KRUMMHOLZ_BIT, TREE_LINE_SHIFT, edge_level,
    edge_other, krummholz, sapling, shader_hash, word_density,
};
use crate::planet_gen::worlds;

fn sphere(n: usize) -> impl Iterator<Item = Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let t = golden * i as f32;
        Vec3::new(r * t.cos(), y, r * t.sin())
    })
}

fn here(cfg: &TerrainConfig, d: Vec3) -> (f32, Biome) {
    let h = crate::column::natural_surface_m(cfg, d).floor();
    (h, biome_at(cfg, d, h))
}

/// The density a cell stands at as the record carries it: the band's
/// level, or the table's.
fn record_density(cfg: &TerrainConfig, d: Vec3) -> (f32, Biome, bool) {
    let (h, b) = here(cfg, d);
    let word = word_bits(cfg, d, h, b) | (b as u32) << 8;
    let banded = word >> TREE_LINE_SHIFT & 0xf != 0;
    (
        word_density(cfg.trees.density[b as usize], word) as f32,
        b,
        banded,
    )
}

#[test]
fn the_new_worlds_are_the_old_ground_with_a_band() {
    let s4 = TerrainConfig::SEQUOIA_V4;
    let s5 = TerrainConfig::SOLARIA_V5;
    assert_eq!(TerrainConfig::for_generator(worlds::SEQUOIA_V4), Some(s4));
    assert_eq!(TerrainConfig::for_generator(worlds::SOLARIA_V5), Some(s5));
    assert_eq!(TerrainConfig::for_version(worlds::SEQUOIA_V4), None);
    assert_eq!(
        TerrainConfig {
            forest_edge: None,
            ..s4
        },
        TerrainConfig::SEQUOIA_V3
    );
    assert_eq!(
        TerrainConfig {
            forest_edge: None,
            ..s5
        },
        TerrainConfig::SOLARIA_V4
    );
    // Nothing of the ground reads the band: the same tops, cell for cell.
    for d in sphere(3_000) {
        for (new, old) in [
            (&s4, &TerrainConfig::SEQUOIA_V3),
            (&s5, &TerrainConfig::SOLARIA_V4),
        ] {
            let (h, b) = here(new, d);
            assert_eq!((h, b), here(old, d));
            assert_eq!(
                crate::planet_gen::top_material(new, d, h),
                crate::planet_gen::top_material(old, d, h)
            );
        }
    }
}

#[test]
fn a_world_without_the_band_writes_none() {
    for cfg in [
        TerrainConfig::TENEBRIS,
        TerrainConfig::SEQUOIA_V3,
        TerrainConfig::SOLARIA_V4,
    ] {
        for d in sphere(4_000) {
            let (h, b) = here(&cfg, d);
            assert_eq!(word_bits(&cfg, d, h, b), 0);
        }
    }
}

/// Across the coast the density eases: where the old rule stepped from
/// the beach's to the land's in one cell, the band takes several, and the
/// beach's top stands outliers.
#[test]
fn the_forest_thins_into_the_beach_over_cells() {
    for cfg in [TerrainConfig::SEQUOIA_V4, TerrainConfig::SOLARIA_V5] {
        let e = cfg.forest_edge.unwrap();
        let cell = cfg.cell_width_m() / cfg.radius_m;
        let (mut steps_old, mut steps_new, mut n) = (0.0f32, 0.0f32, 0u32);
        let (mut beach_trees_old, mut beach_trees_new, mut beach_cells) = (0.0, 0.0, 0u32);
        for (i, d) in sphere(1_200).enumerate() {
            let t = d
                .cross(if i % 2 == 0 { Vec3::Y } else { Vec3::X })
                .normalize();
            let at = |k: i32| {
                let a = k as f32 * cell;
                (d * a.cos() + t * a.sin()).normalize()
            };
            let mut prev = (at(0), here(&cfg, at(0)));
            for k in 1..60 {
                let p = at(k);
                let cur = here(&cfg, p);
                let crosses = (prev.1.1 == Biome::Beach) != (cur.1 == Biome::Beach)
                    && prev.1.0 >= cfg.sea_level_m
                    && cur.0 >= cfg.sea_level_m;
                if crosses {
                    let old = |b: Biome| cfg.trees.density[b as usize] as f32;
                    steps_old += (old(cur.1) - old(prev.1.1)).abs();
                    steps_new += (record_density(&cfg, p).0 - record_density(&cfg, prev.0).0).abs();
                    n += 1;
                }
                if cur.1 == Biome::Beach && cur.0 >= cfg.sea_level_m {
                    beach_cells += 1;
                    beach_trees_old += e.cover(cfg.trees.density[Biome::Beach as usize] as f32);
                    beach_trees_new += e.cover(record_density(&cfg, p).0);
                }
                prev = (p, cur);
            }
        }
        assert!(n > 50, "{n} crossings");
        let (old, new) = (steps_old / n as f32, steps_new / n as f32);
        println!("coast step {old} -> {new}, beach {beach_trees_old} -> {beach_trees_new}");
        assert!(
            new < 0.65 * old,
            "the step across the coast: {old} before, {new} after"
        );
        assert!(
            beach_trees_new > 1.1 * beach_trees_old,
            "outliers on the beach: {beach_trees_old} before, {beach_trees_new} after ({beach_cells} cells)"
        );
    }
}

/// The band is a rim: most of the land stands its own table's density.
#[test]
fn the_interior_keeps_the_table() {
    for cfg in [TerrainConfig::SEQUOIA_V4, TerrainConfig::SOLARIA_V5] {
        let (mut land, mut banded) = (0u32, 0u32);
        for d in sphere(20_000) {
            let (h, b) = here(&cfg, d);
            if h < cfg.sea_level_m || b == Biome::Ocean {
                continue;
            }
            land += 1;
            if band(&cfg, d, h, b).is_some() {
                banded += 1;
            }
        }
        let share = banded as f32 / land as f32;
        assert!(
            (0.02..0.35).contains(&share),
            "{share} of the land in a band"
        );
    }
}

#[test]
fn the_wet_band_eases_fields_into_jungle() {
    let cfg = TerrainConfig::SOLARIA_V5;
    let e = cfg.forest_edge.unwrap();
    let fields = cfg.trees.density[Biome::Fields as usize] as f32;
    let jungle = cfg.trees.density[Biome::Jungle as usize] as f32;
    let mut seen = 0;
    for d in sphere(40_000) {
        let (h, b) = here(&cfg, d);
        if !matches!(b, Biome::Fields | Biome::Jungle) || h < cfg.sea_level_m + 8.0 {
            continue;
        }
        let m = moisture(&cfg, d);
        let x = (m - cfg.wet_above) / e.wet_band;
        if x.abs() < 0.3 {
            // Near the line, the land's density is between the two.
            let Some(band) = band(&cfg, d, h, b) else {
                continue;
            };
            if band.other == Biome::Beach {
                continue;
            }
            assert!(
                band.density > fields + 1.0 && band.density < jungle - 1.0,
                "{band:?} at x {x}"
            );
            seen += 1;
        }
        if x.abs() > 2.0 + e.wet_wander / e.wet_band
            && h > cfg.sea_level_m + cfg.beach_band_m + e.coast_m.1 + e.coast_wander_m
        {
            // Far from it, and from the coast, the table's own (or a swamp's).
            if let Some(band) = band(&cfg, d, h, b) {
                assert_eq!(band.other, Biome::Swamp, "{band:?} at x {x}");
            }
        }
    }
    assert!(seen > 20, "{seen} cells by the line");
}

#[test]
fn the_level_encoding_round_trips() {
    for k in 2..16u32 {
        assert_eq!(edge_level(EDGE_LEVELS[k as usize] as f32), k);
    }
    assert_eq!(EDGE_LEVELS[edge_level(0.0) as usize], 0);
    assert!(EDGE_LEVELS.windows(2).skip(1).all(|w| w[0] < w[1]));
    // Every table density a world has is within a level's reach.
    for d in 0..=175u32 {
        let k = edge_level(d as f32);
        assert!(
            (EDGE_LEVELS[k as usize] as i32 - d as i32).abs() <= 18,
            "{d}"
        );
    }
    // Off the mountains, nought is the table's; on them, the tree line's.
    let field = |b: u32, k: u32| b << 8 | k << TREE_LINE_SHIFT;
    assert_eq!(word_density(60, field(4, 0)), 60);
    assert_eq!(word_density(60, field(4, 9)), EDGE_LEVELS[9]);
    assert_eq!(word_density(60, field(6, 5)), 60 * 10 / 15);
    assert_eq!(edge_other(field(4, 9) | 1 << EDGE_OTHER_SHIFT), Some(1));
    assert_eq!(edge_other(field(4, 0) | 1 << EDGE_OTHER_SHIFT), None);
    assert_eq!(edge_other(field(6, 9) | 1 << EDGE_OTHER_SHIFT), None);
}

/// A band's other biome rides in the krummholz bit off the mountains; it
/// is never read as krummholz.
#[test]
fn the_krummholz_is_read_on_the_mountains_only() {
    let roster = crate::flora_kit::Roster::TENEBRIS;
    let table = crate::flora::TreeTable::V15;
    for biome in 0..8u32 {
        let word = 3 | biome << 8 | 9 << TREE_LINE_SHIFT | 1 << KRUMMHOLZ_BIT;
        assert_eq!(krummholz(word), biome == 6, "{biome}");
        for id in 0..2_000 {
            if let (Some(p), Some(q)) = (
                crate::tree_kit::pick_word(id, word),
                crate::tree_kit::pick_in(&roster, id, crate::flora::tree_biome(word)),
            ) && biome != 6
            {
                assert_eq!(p.species, q.species);
            }
            if biome != 6
                && let Some(p) = crate::tree_kit::pick_word_in(&roster, &table, id, word)
            {
                assert_ne!(p.species, crate::tree_kit::Species::Krummholz);
            }
        }
    }
}

/// A sapling is a tree past the edge: its roll is over its own biome's
/// density, and it stands only because of the band; it is smaller.
#[test]
fn only_the_band_s_outliers_are_saplings() {
    let roster = crate::flora_kit::Roster::SEQUOIA;
    let table = TerrainConfig::SEQUOIA_V4.trees;
    let beach = table.density[1];
    let banded = 1 | 1 << 8 | 7 << TREE_LINE_SHIFT | 4 << EDGE_OTHER_SHIFT;
    let plain = 1 | 1 << 8;
    let mut young = 0;
    for id in 0..20_000u32 {
        let roll = shader_hash(id) & 0xff;
        assert!(!sapling(beach, id, plain));
        assert_eq!(sapling(beach, id, banded), roll >= beach, "{id}");
        if crate::flora::grows_tree(&table, id, banded) {
            let p = crate::tree_kit::pick_word_in(&roster, &table, id, banded).unwrap();
            let q = crate::tree_kit::pick_in(&roster, id, 1).unwrap();
            if roll >= beach {
                assert!((p.size - q.size * EDGE_SAPLING).abs() < 1e-6);
                young += 1;
            } else {
                assert_eq!(p.size, q.size);
            }
        }
    }
    assert!(young > 0);
}

#[test]
fn the_ground_weight_peaks_at_the_line() {
    assert_eq!(ground_weight(6.0, 60.0, 6.0), 0.0);
    assert!((ground_weight(6.0, 60.0, 33.0) - GROUND).abs() < 1e-6);
    assert!((ground_weight(6.0, 60.0, 19.5) - GROUND * 0.5).abs() < 1e-6);
    assert!((ground_weight(60.0, 6.0, 46.5) - GROUND * 0.5).abs() < 1e-6);
    assert_eq!(ground_weight(34.0, 34.0, 20.0), 0.0);
}

/// The shaders' copies: the levels, the sapling's size and the ground's
/// weight, and the rule's lines (`flora::tests` holds the density rule).
#[test]
fn the_shaders_hold_the_band_s_numbers() {
    let levels = format!(
        "const EDGE_LEVELS = array<u32,16>({});",
        EDGE_LEVELS
            .iter()
            .map(|l| format!("{l}u"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let surface = include_str!("../../../../assets/shaders/planet_surface.wgsl");
    let visibility = include_str!("../../../../assets/shaders/planet_visibility.wgsl");
    for (name, src) in [("surface", surface), ("visibility", visibility)] {
        assert!(src.contains(&levels), "{name}: {levels}");
        for line in [
            "if ((word >> 8u) & 0xffu) == 6u { return density*(15u - field)/15u; }",
            "return ((word >> 8u) & 0xffu) == 6u && ((word >> KRUMMHOLZ_BIT) & 1u) == 1u;",
            "if krummholz_word(word) && params.flora_world.y != 0xffu {",
        ] {
            assert!(src.contains(line), "{name}: {line}");
        }
    }
    assert!(surface.contains(&format!("const EDGE_SAPLING: f32 = {EDGE_SAPLING:?};")));
    assert!(surface.contains(&format!("const EDGE_GROUND: f32 = {GROUND:?};")));
    assert!(surface.contains(&format!(
        "const EDGE_OTHER_SHIFT: u32 = {EDGE_OTHER_SHIFT}u;"
    )));
    for line in [
        "let f = clamp((f32(EDGE_LEVELS[field]) - own_d)/(other_d - own_d), 0.0, 1.0);",
        "let w = EDGE_GROUND*min(2.0*f, 1.0);",
        "if abs(other_d - own_d) < 0.5 { return albedo; }",
        "&& (hash(id) & 0xffu) >= own {",
        "size *= EDGE_SAPLING;",
    ] {
        assert!(surface.contains(line), "{line}");
    }
}

/// Each new world's bands, pinned: the band's bits over the sphere.
#[test]
fn the_bands_are_pinned() {
    for (cfg, pinned) in [
        (TerrainConfig::SEQUOIA_V4, SEQUOIA_V4_BAND_DIGEST),
        (TerrainConfig::SOLARIA_V5, SOLARIA_V5_BAND_DIGEST),
    ] {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for d in sphere(20_000) {
            let (s, b) = here(&cfg, d);
            for byte in word_bits(&cfg, d, s, b).to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(hash, pinned, "{hash}");
    }
}

const SEQUOIA_V4_BAND_DIGEST: u64 = 17111098475337979155;
const SOLARIA_V5_BAND_DIGEST: u64 = 4167864395150231721;

/// The far canopy (design 58, the seamless arrival): its shading is the
/// shader's, its cover grows with the density and the view's slant, and a
/// full cover is the crowns' shaded colour.
#[test]
fn the_far_canopy_is_the_shader_s() {
    use crate::tree_kit::{CANOPY_GAP_SHADE, CANOPY_SHADE, Canopy, canopy_cover, canopy_over};
    let surface = include_str!("../../../../assets/shaders/planet_surface.wgsl");
    for line in [
        format!("const CANOPY_SHADE: f32 = {CANOPY_SHADE:?};"),
        format!("const CANOPY_GAP_SHADE: f32 = {CANOPY_GAP_SHADE:?};"),
        "let cover = 1.0 - exp(-f32(density)/256.0*(c.w + side*tan_view));".to_string(),
        "let gaps = albedo*(1.0 - CANOPY_GAP_SHADE*k);".to_string(),
        "return mix(gaps, crown, k);".to_string(),
    ] {
        assert!(surface.contains(&line), "{line}");
    }
    let c = Canopy {
        colour: [0.4, 0.1, 0.05],
        top_m2: 40.0,
        side_m2: 30.0,
    };
    let cell = 3.9;
    assert_eq!(canopy_cover(0.0, &c, cell, 0.0), 0.0);
    let (a, b, slant) = (
        canopy_cover(20.0, &c, cell, 0.0),
        canopy_cover(60.0, &c, cell, 0.0),
        canopy_cover(20.0, &c, cell, 2.0),
    );
    assert!(0.0 < a && a < b && b < 1.0 && a < slant, "{a} {b} {slant}");
    let full = canopy_over([0.5; 3], c.colour, 1.0);
    for (f, k) in full.iter().zip(c.colour) {
        assert!((f - k * CANOPY_SHADE).abs() < 1e-6);
    }
    assert_eq!(canopy_over([0.5; 3], c.colour, 0.0), [0.5; 3]);
}
