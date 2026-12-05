use super::*;
use crate::planet_gen::{TerrainConfig, surface_altitude, top_material, worlds};
use crate::terrain::Material;

fn sphere(n: usize) -> impl Iterator<Item = Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * i as f32;
        Vec3::new(r * a.cos(), y, r * a.sin())
    })
}

#[test]
fn the_shipped_data_validates() {
    let data = FarmsData::shipped();
    data.validate(&crate::building::presets::Presets::shipped())
        .unwrap();
    assert_eq!(
        data.generators,
        vec![worlds::SOLARIA_V3, worlds::SOLARIA_V4, worlds::SOLARIA_V5]
    );
}

#[test]
fn only_solaria_v3_to_v5_have_farms() {
    for id in worlds::ALL {
        let cfg = TerrainConfig::for_generator(id).unwrap();
        let farmed =
            id == worlds::SOLARIA_V3 || id == worlds::SOLARIA_V4 || id == worlds::SOLARIA_V5;
        assert_eq!(cfg.farms.is_some(), farmed, "{id}");
    }
    for v in 4..=crate::terrain::GENERATOR_VERSION {
        assert!(TerrainConfig::for_version(v).is_none_or(|c| c.farms.is_none()));
    }
    assert_eq!(
        TerrainConfig {
            farms: None,
            ..TerrainConfig::SOLARIA_V3
        },
        TerrainConfig::SOLARIA_V2
    );
}

/// The farms change tops only: every height is v2's, and every top that
/// moved moved from a grass to tilled soil.
#[test]
fn solaria_v3_is_v2_with_its_fields_tilled() {
    let (v2, v3) = (TerrainConfig::SOLARIA_V2, TerrainConfig::SOLARIA_V3);
    let mut tilled = 0;
    for d in sphere(20_000) {
        let h = surface_altitude(&v3, d);
        assert_eq!(h, surface_altitude(&v2, d));
        let f = h.floor();
        let (a, b) = (top_material(&v2, d, f), top_material(&v3, d, f));
        if a != b {
            assert!(
                matches!(
                    a,
                    Material::Grass | Material::JungleGrass | Material::DryGrass
                ),
                "{a:?}"
            );
            assert_eq!(b, Material::Tilled);
            tilled += 1;
        }
    }
    // Enough to read from orbit, not the whole land.
    assert!((100..6_000).contains(&tilled), "{tilled} of 20,000 tilled");
}

#[test]
fn a_farm_has_fields_round_a_yard_and_lanes_between() {
    let cfg = TerrainConfig::SOLARIA_V3;
    let farms = cfg.farms.unwrap();
    let all = farms.all(&cfg);
    assert!(all.len() > 50, "{} farms", all.len());
    let farm = all[0];
    // The yard is never tilled, nor a lane.
    assert_eq!(farms.kind(&farm, 1, 1), PlotKind::Yard);
    assert_eq!(farms.kind(&farm, 2, 2), PlotKind::Yard);
    let lane = farms.plot_middle(0, 0) + Vec2::new(farms.plot_m.0 * 0.5 + farms.lane_m * 0.5, 0.0);
    assert_eq!(farms.plot_of(lane), None);
    assert_eq!(farms.plot_of(farms.plot_middle(3, 1)), Some((3, 1)));
    // A plot's middle is found back on its farm.
    let d = farms.direction(&farm, farms.plot_middle(3, 0), cfg.radius_m);
    let at = farms.plot_at(&cfg, d).unwrap();
    assert_eq!((at.farm, at.col, at.row), (farm, 3, 0));
    // The local frame turns with the farm.
    let back = farms.local(&farm, d, cfg.radius_m);
    assert!(back.distance(farms.plot_middle(3, 0)) < 0.05, "{back}");
}

#[test]
fn the_same_seed_lays_the_same_farm() {
    let cfg = TerrainConfig::SOLARIA_V3;
    let farms = cfg.farms.unwrap();
    let data = FarmsData::shipped();
    let all = farms.all(&cfg);
    let mut kinds = std::collections::HashSet::new();
    for farm in all.iter().take(12) {
        let a = lay(farm, &farms, &cfg, &data);
        assert_eq!(a, lay(farm, &farms, &cfg, &data));
        for item in &a {
            kinds.insert(std::mem::discriminant(&item.kind));
            if let Kind::Pylon { next } = item.kind {
                assert!(matches!(a[next].kind, Kind::Pylon { .. }));
            }
        }
    }
    // Twelve farms stand houses, windmills, fields, trees, a tower and pylons.
    for k in [
        Kind::Windmill,
        Kind::Tree,
        Kind::Tower,
        Kind::Pylon { next: 0 },
        Kind::House {
            preset: String::new(),
            kit: String::new(),
        },
        Kind::Field {
            col: 0,
            row: 0,
            crop: String::new(),
            ripe: true,
        },
    ] {
        assert!(kinds.contains(&std::mem::discriminant(&k)), "{k:?}");
    }
}

/// Solaria v3's top blocks, pinned under its own id (CLAUDE.md, "every
/// version a save can name is carried": none names it, but its ground is
/// held as every world's is).
///
/// Solaria v4 (`intro-cutscene` design 54) is v3's ground cell for cell:
/// the same digest.
#[test]
fn solaria_v3_keeps_its_top_blocks() {
    for cfg in [
        TerrainConfig::SOLARIA_V3,
        TerrainConfig::SOLARIA_V4,
        TerrainConfig::SOLARIA_V5,
    ] {
        assert_eq!(top_blocks_digest(&cfg), SOLARIA_V3_TOP_DIGEST);
    }
}

fn top_blocks_digest(cfg: &TerrainConfig) -> u64 {
    let cfg = *cfg;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for d in sphere(4_000) {
        let surface = surface_altitude(&cfg, d).floor();
        let top = top_material(&cfg, d, surface) as u64;
        for byte in (u64::from(surface.to_bits()) ^ (top << 32)).to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

const SOLARIA_V3_TOP_DIGEST: u64 = 7880846867856748652;
