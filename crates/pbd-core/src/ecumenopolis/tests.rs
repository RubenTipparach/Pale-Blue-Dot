use super::*;
use crate::cell_key::{self, Address};
use crate::planet_gen::{TerrainConfig, worlds};

const ECO: Ecumenopolis = Ecumenopolis::METROPOLINE;

/// The lots of a patch of the lot level round `(ci, cj)` on one face,
/// `rings` rings out along the face's own (i, j) axes, with their
/// neighbours: a face's interior only, as a test grid (the game reads the
/// lattice's own cells).
fn patch(cfg: &TerrainConfig, face: u8, ci: u32, cj: u32, rings: i32) -> Vec<LotIn> {
    let level = cfg.finest_level - ECO.lot_levels;
    let at = |i: i32, j: i32| Address {
        face,
        level,
        i: (ci as i32 + i) as u32,
        j: (cj as i32 + j) as u32,
    };
    let offsets = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
    let mut keys = Vec::new();
    for i in -rings..=rings {
        for j in -rings..=rings {
            if (i + j).abs() <= rings {
                keys.push((i, j));
            }
        }
    }
    let index = |i: i32, j: i32| keys.iter().position(|&k| k == (i, j));
    keys.iter()
        .map(|&(i, j)| LotIn {
            address: cell_key::canonical(at(i, j)),
            direction: cell_key::direction(at(i, j)),
            neighbours: offsets
                .iter()
                .map(|&(di, dj)| {
                    (
                        index(i + di, j + dj),
                        cell_key::direction(at(i + di, j + dj)),
                    )
                })
                .collect(),
        })
        .collect()
}

/// Generators 4004 and 4005 (design 52, more sea) lay it; no other world
/// has an ecumenopolis.
#[test]
fn only_metropoline_v4_and_v5_are_built_over() {
    for id in worlds::ALL {
        let cfg = TerrainConfig::for_generator(id).expect("carried");
        assert_eq!(
            cfg.ecumenopolis.is_some(),
            id == worlds::METROPOLINE_V4 || id == worlds::METROPOLINE_V5,
            "{id}"
        );
    }
    assert!(TerrainConfig::TENEBRIS.ecumenopolis.is_none());
}

/// The same seed lays the same city; every dry, gentle lot that is not a
/// spire's plaza carries a building, none on water, and no two clusters
/// overlap.
#[test]
fn every_dry_lot_is_built_on_and_none_overlap() {
    let cfg = TerrainConfig::METROPOLINE_V4;
    let mut built = 0;
    let mut dry_lots = 0;
    let mut kinds = [0usize; 3];
    for (face, ci, cj) in [
        (0u8, 200u32, 150u32),
        (5, 120, 300),
        (11, 250, 180),
        (17, 90, 90),
        (3, 64, 64),
    ] {
        let lots = patch(&cfg, face, ci, cj, 8);
        let inner = |i: usize| {
            let a = cell_key::canonical(Address {
                face,
                level: cfg.finest_level - ECO.lot_levels,
                i: ci,
                j: cj,
            });
            lots[i].direction.angle_between(cell_key::direction(a)) * cfg.radius_m < 120.0
        };
        let laid = lay(&ECO, &cfg, &lots, inner);
        let again = lay(&ECO, &cfg, &lots, inner);
        assert_eq!(
            laid.buildings, again.buildings,
            "the same seed, the same city"
        );
        for (i, lot) in lots.iter().enumerate().filter(|(i, _)| inner(*i)) {
            let b = laid.buildings.iter().find(|b| b.lot == i);
            if let Some(b) = b {
                built += 1;
                dry_lots += 1;
                kinds[PROTOTYPES[b.proto].kind as usize] += 1;
                assert!(dry(&cfg, lot.direction), "never on water");
                assert!((2.4..3.3).contains(&b.cell_m), "a cell {} m", b.cell_m);
                assert!(b.drop_m <= ECO.plinth_m);
                continue;
            }
            if !dry(&cfg, lot.direction) {
                continue;
            }
            dry_lots += 1;
            let plaza = lot
                .neighbours
                .iter()
                .any(|(n, _)| n.is_some_and(|n| spire(&ECO, cfg.seed, lots[n].address).is_some()));
            if plaza {
                continue;
            }
            // Unbuilt dry ground: only by a wet or steep corner.
            let wet = lot.neighbours.iter().any(|(_, n)| {
                (1..=5).any(|k| !dry(&cfg, slerp(lot.direction, *n, k as f32 / 8.0)))
            });
            let g: Vec<f32> = lot
                .neighbours
                .iter()
                .map(|(_, n)| ground_m(&cfg, slerp(lot.direction, *n, 0.6)))
                .collect();
            let steep = g.iter().cloned().fold(f32::MIN, f32::max)
                - g.iter().cloned().fold(f32::MAX, f32::min)
                > ECO.plinth_m * 0.5;
            assert!(
                wet || steep,
                "a dry, gentle lot left bare at {:?}",
                lot.address
            );
        }
        // No two buildings' clusters overlap: along the grid, cells k and
        // k' steps out from two lots meet only when the lots are k + k' + 1
        // cells apart or more.
        for (x, a) in laid.buildings.iter().enumerate() {
            for b in &laid.buildings[x + 1..] {
                let apart = a.direction.angle_between(b.direction) * cfg.radius_m / a.cell_m;
                let reach = (PROTOTYPES[a.proto].k + PROTOTYPES[b.proto].k) as f32;
                assert!(apart >= reach + 0.9, "{apart} cells apart, reach {reach}");
            }
        }
    }
    eprintln!("{built} of {dry_lots} dry lots built: {kinds:?} hab, tower, spire");
    assert!(built * 10 >= dry_lots * 7, "most dry lots carry a building");
    assert!(
        kinds[0] > kinds[1] && kinds[1] > 0,
        "hab blocks the bulk, towers among them"
    );
}

/// The prototypes are whole storeys, and only a spire (whose neighbours are
/// its plaza) is wider than three cells out.
#[test]
fn the_prototypes_fit_the_lots() {
    for p in PROTOTYPES {
        assert_eq!((p.height_m / 3.0).fract(), 0.0, "{}", p.name);
        assert!(p.name.starts_with(match p.kind {
            Kind::Hab => "hab",
            Kind::Tower => "tower",
            Kind::Spire => "spire",
        }));
        assert!(p.k <= 3 || p.kind == Kind::Spire, "{}", p.name);
        // Two neighbours' clusters leave a street between them.
        assert!(2 * p.k as u32 + 1 < ECO.lot_cells() || p.kind == Kind::Spire);
    }
}

/// No lot's ordinary building stands over [`tallest_m`] there (the bound
/// the traffic's lanes keep over, `intro-cutscene` design 29).
#[test]
fn no_building_stands_over_its_bound() {
    let cfg = crate::planet_gen::TerrainConfig::for_generator(4004).unwrap();
    let eco = cfg.ecumenopolis.unwrap();
    let level = cfg.finest_level - eco.lot_levels;
    let mut n = 0;
    crate::cell_key::each_point(level, |a| {
        n += 1;
        if n % 97 != 0 {
            return;
        }
        let a = crate::cell_key::canonical(a);
        let d = crate::cell_key::direction(a);
        let h = PROTOTYPES[pick(&eco, &cfg, a, d)].height_m;
        assert!(h <= tallest_m(&eco, &cfg, d), "{h} m at {a:?}");
    });
}

/// Design 52: boats only on open sea deep enough for them, buoys only on a
/// lot by the shore, neither on a lot that carries a building; the same
/// seed floats the same craft, and Metropoline v5's seas have both.
#[test]
fn boats_on_the_sea_and_buoys_by_the_shore() {
    let cfg = TerrainConfig::METROPOLINE_V5;
    let (mut boats, mut buoys) = (0, 0);
    for face in 0u8..20 {
        for (ci, cj) in [
            (64u32, 64u32),
            (200, 150),
            (120, 300),
            (300, 120),
            (250, 250),
        ] {
            let lots = patch(&cfg, face, ci, cj, 8);
            let laid = lay(&ECO, &cfg, &lots, |_| true);
            let again = lay(&ECO, &cfg, &lots, |_| true);
            assert_eq!(laid.craft, again.craft, "the same seed, the same craft");
            for c in &laid.craft {
                let lot = lots
                    .iter()
                    .position(|l| l.direction == c.direction)
                    .expect("on a lot");
                assert!(
                    !laid.buildings.iter().any(|b| b.lot == lot),
                    "never on a built lot"
                );
                let depth =
                    cfg.sea_level_m - crate::planet_gen::surface_altitude(&cfg, c.direction);
                let shore = lots[lot].neighbours.iter().any(|(_, n)| dry(&cfg, *n));
                assert!(c.heading.dot(c.direction).abs() < 1e-3, "level");
                match c.kind {
                    CraftKind::Boat(i) => {
                        assert!(i < BOATS.len());
                        assert!(depth >= BOAT_DEPTH_M && !shore, "a boat on open sea");
                        boats += 1;
                    }
                    CraftKind::Buoy(i) => {
                        assert!(i < BUOYS.len());
                        assert!(depth >= BUOY_DEPTH_M && shore, "a buoy by the shore");
                        buoys += 1;
                    }
                }
            }
        }
    }
    assert!(boats > 3 && buoys > 10, "boats {boats}, buoys {buoys}");
}

fn sphere_points(n: usize, radius: f32) -> impl Iterator<Item = glam::Vec3> {
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let a = i as f32 * 2.399_963;
        glam::Vec3::new(r * a.cos(), y, r * a.sin()) * radius
    })
}

/// Design 52: a district's light is the same for the same place, spread
/// over every palette, and dims some districts and brightens others.
#[test]
fn district_light_spreads_over_the_palettes() {
    let mut counts = [0usize; 5];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let n = 20_000;
    for p in sphere_points(n, 9_600.0) {
        let i = district_palette(p);
        counts[i] += 1;
        let k = district_level(p);
        lo = lo.min(k);
        hi = hi.max(k);
        assert_eq!(
            district_light(p),
            DISTRICT_PALETTE[i].map(|c| c * k),
            "palette times level"
        );
    }
    for (i, c) in counts.iter().enumerate() {
        assert!(*c as f32 / n as f32 > 0.05, "palette {i}: {counts:?}");
    }
    assert!(lo < 0.7 && hi > 1.2, "levels {lo} to {hi}");
    // places a few metres apart share a district: districts, not noise
    let same = sphere_points(2_000, 9_600.0)
        .filter(|p| district_palette(*p) == district_palette(*p + glam::Vec3::splat(5.0)))
        .count();
    assert!(same > 1_900, "{same}");
}

/// Design 52: the terrain's painted field reads the same districts: the
/// shader's hash, value noise, palette and shares are the Rust ones.
#[test]
fn the_painted_field_holds_the_district_constants() {
    let wgsl = include_str!("../../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    for line in [
        "var h = x*747796405u+2891336453u;",
        "h = ((h >> ((h >> 28u)+4u))^h)*277803737u;",
        "let h = hash((bitcast<u32>(c.x)*0x8da6b343u) ^ (bitcast<u32>(c.y)*0xd8163841u)",
        "^ (bitcast<u32>(c.z)*0xcb1ab31fu) ^ salt);",
        "let district = 0.6*city_noise(p/900.0, 0x51u) + 0.4*city_noise(p/170.0, 0x77u);",
        "let share = smoothstep(0.44, 0.70, district);",
        "^ (bitcast<u32>(q.z)*0xc2b2ae35u) ^ 0xd1u) & 1023u;",
        "return 0.6 + 0.8*share;",
    ] {
        assert!(wgsl.contains(line), "the shader has: {line}");
    }
    for (i, c) in DISTRICT_PALETTE.iter().enumerate() {
        let lit = format!("vec3<f32>({:.2}, {:.2}, {:.2})", c[0], c[1], c[2]);
        assert!(wgsl.contains(&lit), "palette {i}: {lit}");
    }
    let s = DISTRICT_SHARES;
    let shares = format!(
        "const DISTRICT_SHARES = array<u32, 5>({}u, {}u, {}u, {}u, {}u);",
        s[0], s[1], s[2], s[3], s[4]
    );
    assert!(wgsl.contains(&shares), "{shares}");
    let size = format!("const DISTRICT_LIGHT_M: f32 = {DISTRICT_LIGHT_M:.1};");
    assert!(wgsl.contains(&size), "{size}");
}
