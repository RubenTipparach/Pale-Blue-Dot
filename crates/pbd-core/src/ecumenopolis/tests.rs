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

/// Generator 4004 lays it; no other world has an ecumenopolis.
#[test]
fn only_metropoline_v4_is_built_over() {
    for id in worlds::ALL {
        let cfg = TerrainConfig::for_generator(id).expect("carried");
        assert_eq!(
            cfg.ecumenopolis.is_some(),
            id == worlds::METROPOLINE_V4,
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
