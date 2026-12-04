use super::*;
use crate::planet_gen::{TerrainConfig, biome_at, surface_altitude};

fn sphere(n: usize) -> impl Iterator<Item = Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * i as f32;
        Vec3::new(r * a.cos(), y, r * a.sin())
    })
}

/// Solaria v4's land, sampled: (place on the sphere, height, biome).
fn land(n: usize) -> Vec<(Vec3, f32, Biome)> {
    let cfg = TerrainConfig::SOLARIA_V4;
    sphere(n)
        .filter_map(|d| {
            let h = surface_altitude(&cfg, d);
            (h >= cfg.sea_level_m).then(|| (d * cfg.radius_m, h, biome_at(&cfg, d, h.floor())))
        })
        .collect()
}

fn hue(rgb: [f32; 3]) -> f32 {
    let [r, g, b] = rgb;
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = (mx - mn).max(1e-6);
    let h = if mx == r {
        60.0 * ((g - b) / d)
    } else if mx == g {
        60.0 * ((b - r) / d) + 120.0
    } else {
        60.0 * ((r - g) / d) + 240.0
    };
    h.rem_euclid(360.0)
}

fn to_srgb(l: f32) -> f32 {
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// Design 54: the green spreads. On Solaria's lime ground the meadows take
/// all three stops, the shade's hue spreads over tens of degrees where the
/// one sheet drew one, and the green biomes differ: jungle darker than the
/// fields on average.
#[test]
fn solaria_v4_greens_spread_by_biome_height_and_patch() {
    // the lime ground's mean, linear
    let lime = [113.0f32, 172.0, 37.0].map(|c| {
        let c = c / 255.0;
        ((c + 0.055) / 1.055).powf(2.4)
    });
    let mut hues = Vec::new();
    let (mut fields, mut jungle) = ((0.0, 0), (0.0, 0));
    let mut stops = [0; 3];
    for (p, h, b) in land(6_000) {
        let Some(wet) = wetness(p, h, b) else {
            continue;
        };
        stops[usize::from(wet >= DRY_EASE.1 - 0.05) + usize::from(wet >= WOODS_EASE.1 - 0.05)] += 1;
        let s = shade(p, h, b);
        let c: [f32; 3] = std::array::from_fn(|k| to_srgb(lime[k] * s[k]));
        hues.push(hue(c));
        let v = c[0].max(c[1]).max(c[2]);
        match b {
            Biome::Fields => fields = (fields.0 + v, fields.1 + 1),
            Biome::Jungle => jungle = (jungle.0 + v, jungle.1 + 1),
            _ => {}
        }
    }
    assert!(
        stops.iter().all(|&n| n > 50),
        "every stop is used: {stops:?}"
    );
    hues.sort_by(f32::total_cmp);
    let (lo, hi) = (hues[hues.len() / 20], hues[hues.len() * 19 / 20]);
    assert!(hi - lo > 15.0, "hue 5-95 % {lo:.0} to {hi:.0}");
    assert!(lo > 55.0 && hi < 115.0, "still green: {lo:.0} to {hi:.0}");
    let (f, j) = (fields.0 / fields.1 as f32, jungle.0 / jungle.1 as f32);
    assert!(j < f * 0.92, "jungle {j:.2} darker than fields {f:.2}");
}

/// Wildflowers grow in patches on the drier green meadows only, and a patch is a patch:
/// places a few metres apart share their share.
#[test]
fn wildflowers_are_patches_on_drier_meadows() {
    let mut flowered = 0;
    let land = land(6_000);
    for &(p, h, b) in &land {
        let s = flower_share(p, h, b);
        if biome_wet(b).is_none() {
            assert_eq!(s, 0.0);
        }
        if s > 0.3 {
            flowered += 1;
            assert!(wetness(p, h, b).unwrap() < FLOWER_WET.1);
            assert!((flower_share(p + Vec3::splat(1.0), h, b) - s).abs() < 0.3);
        }
    }
    let share = flowered as f32 / land.len() as f32;
    assert!((0.01..0.25).contains(&share), "{share}");
}

/// A world without meadows draws its greens as they were; the shade is
/// ones off the green biomes.
#[test]
fn only_a_world_with_meadows_is_shaded() {
    let p = Vec3::new(4_800.0, 0.0, 0.0);
    for b in [Biome::Fields, Biome::Jungle, Biome::Swamp] {
        assert_eq!(shade_for(None, p, 10.0, b), [1.0; 3]);
        assert_ne!(shade_for(Some(Meadows::SOLARIA), p, 10.0, b), [1.0; 3]);
    }
    for b in [
        Biome::Desert,
        Biome::Beach,
        Biome::Mountains,
        Biome::Tundra,
        Biome::Ocean,
    ] {
        assert_eq!(shade(p, 10.0, b), [1.0; 3]);
    }
}

/// The shade over Solaria v4's sphere, pinned (CLAUDE.md, "every version a
/// save can name is carried": none names it, but what it draws is held).
#[test]
fn solaria_v4_keeps_its_shade() {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (p, h, b) in land(4_000) {
        let s = shade(p, h, b);
        let f = flower_share(p, h, b);
        for v in [s[0], s[1], s[2], f] {
            for byte in ((v * 4096.0).round() as i32).to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    assert_eq!(hash, SOLARIA_V4_SHADE_DIGEST, "{hash}");
}

const SOLARIA_V4_SHADE_DIGEST: u64 = 15898017993658883499;

/// The shader draws the same shade (`planet_surface.wgsl`'s `meadow_*`,
/// ported line for line): its constants are these.
#[test]
fn the_shader_holds_the_meadow_constants() {
    let wgsl = include_str!("../../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    let f = |name: &str, v: f32| format!("const {name}: f32 = {v:?};");
    let v3 = |name: &str, c: [f32; 3]| {
        format!(
            "const {name} = vec3<f32>({:?}, {:?}, {:?});",
            c[0], c[1], c[2]
        )
    };
    let lines = [
        f("MEADOW_BROAD_M", BROAD_M),
        f("MEADOW_FINE_M", FINE_M),
        f("MEADOW_JITTER_M", JITTER_M),
        f("MEADOW_JITTER", JITTER),
        f("MEADOW_FLOWER_M", FLOWER_M),
        format!("const MEADOW_FLOWER_BAND = vec2<f32>({:?}, {:?});", FLOWER_BAND.0, FLOWER_BAND.1),
        f("MEADOW_FLOWER_MOST", FLOWER_MOST),
        format!("const MEADOW_FLOWER_WET = vec2<f32>({:?}, {:?});", FLOWER_WET.0, FLOWER_WET.1),
        format!(
            "const MEADOW_SALTS = array<u32, 5>({:#x}u, {:#x}u, {:#x}u, {:#x}u, {:#x}u);",
            SALTS[0], SALTS[1], SALTS[2], SALTS[3], SALTS[4]
        ),
        format!("const MEADOW_BIOME_WET = vec3<f32>({WET_FIELDS:?}, {WET_JUNGLE:?}, {WET_SWAMP:?});"),
        f("MEADOW_DRY_M", DRY_M),
        f("MEADOW_DRY_K", DRY_K),
        f("MEADOW_LOW_M", LOW_M),
        f("MEADOW_LOW_K", LOW_K),
        v3("MEADOW_DRY", DRY),
        v3("MEADOW_WOODS", WOODS),
        format!("const MEADOW_DRY_EASE = vec2<f32>({:?}, {:?});", DRY_EASE.0, DRY_EASE.1),
        format!("const MEADOW_WOODS_EASE = vec2<f32>({:?}, {:?});", WOODS_EASE.0, WOODS_EASE.1),
        f("MEADOW_CROWN", CROWN),
        f("MEADOW_PLANT_VALUE", PLANT_VALUE),
        f("MEADOW_PLANT_HUE", PLANT_HUE),
        "let n = 0.55*city_noise(p/MEADOW_BROAD_M, MEADOW_SALTS[0]) + 0.45*city_noise(p/MEADOW_FINE_M, MEADOW_SALTS[1]);".into(),
        "let dry = clamp(height/MEADOW_DRY_M, 0.0, 1.0)*MEADOW_DRY_K;".into(),
        "let low = (1.0 - clamp(height/MEADOW_LOW_M, 0.0, 1.0))*MEADOW_LOW_K;".into(),
        "return clamp(n + b - dry + low, 0.0, 1.0);".into(),
        "let v = 1.0 - MEADOW_JITTER + 2.0*MEADOW_JITTER*city_noise(p/MEADOW_JITTER_M, MEADOW_SALTS[2]);".into(),
    ];
    for line in lines {
        assert!(wgsl.contains(&line), "the shader has: {line}");
    }
    assert_eq!(MEADOW, [1.0; 3], "the meadow stop is the tile as drawn");
}
