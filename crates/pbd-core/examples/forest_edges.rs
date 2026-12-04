//! Measurement instrument (`intro-cutscene` design 58): how forest edges fall
//! on each world: transects at the finest cell's width, the tree density per
//! cell (the table's rule), and every step across one cell.
use glam::Vec3;
use pbd_core::planet_gen::{Biome, TerrainConfig, biome_at, top_material};
use pbd_core::terrain::Material;
use std::collections::BTreeMap;

fn dens(cfg: &TerrainConfig, d: Vec3) -> (u32, Biome, f32, Material) {
    let h = pbd_core::column::natural_surface_m(cfg, d).floor();
    let b = biome_at(cfg, d, h);
    let m = top_material(cfg, d, h);
    let grass = matches!(
        m,
        Material::Grass | Material::DryGrass | Material::JungleGrass
    );
    let sand = matches!(m, Material::Sand) && h >= cfg.sea_level_m;
    let t = &cfg.trees;
    let ok = grass
        || (sand && t.ground[b as usize] & 2 != 0)
        || (matches!(m, Material::Snow) && t.ground[b as usize] & 64 != 0);
    let (thin, _) = pbd_core::mountain::tree_line(cfg, h, b);
    let dd = if ok && h >= cfg.sea_level_m {
        t.density[b as usize] * (15 - thin) / 15
    } else {
        0
    };
    (dd, b, h, m)
}

fn main() {
    let worlds = [
        ("tenebris", TerrainConfig::TENEBRIS),
        ("sequoia", TerrainConfig::SEQUOIA_V3),
        ("solaria", TerrainConfig::SOLARIA_V4),
    ];
    for (name, cfg) in worlds {
        let cell = cfg.cell_width_m() / cfg.radius_m;
        let mut rng = 0x1234_5678u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut steps: BTreeMap<String, (u32, i64)> = BTreeMap::new();
        let mut land = BTreeMap::new();
        let mut forest_cells = 0;
        let mut dm = Vec::new();
        let mut rise = vec![Vec::new(); 8];
        let mut total = 0;
        for _ in 0..1500 {
            let d = Vec3::new(next() * 2. - 1., next() * 2. - 1., next() * 2. - 1.).normalize();
            let t = d
                .cross(Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5))
                .normalize();
            let mut prev = dens(&cfg, d);
            for k in 1..80 {
                let a = k as f32 * cell;
                let p = (d * a.cos() + t * a.sin()).normalize();
                let cur = dens(&cfg, p);
                if cur.2 >= cfg.sea_level_m {
                    *land.entry(format!("{:?}", cur.1)).or_insert(0u32) += 1;
                    total += 1;
                    if cur.0 >= 40 {
                        forest_cells += 1;
                    }
                }
                let jump = cur.0 as i64 - prev.0 as i64;
                if matches!(
                    (prev.1, cur.1),
                    (Biome::Fields, Biome::Jungle) | (Biome::Jungle, Biome::Fields)
                ) {
                    let m0 = pbd_core::planet_gen::moisture(&cfg, p);
                    let a1 = (k - 1) as f32 * cell;
                    let m1 = pbd_core::planet_gen::moisture(
                        &cfg,
                        (d * a1.cos() + t * a1.sin()).normalize(),
                    );
                    dm.push((m0 - m1).abs());
                }
                if prev.1 == Biome::Beach && cur.1 != Biome::Beach && cur.1 != Biome::Ocean {
                    for (j, r) in rise.iter_mut().enumerate() {
                        let a2 = (k + j) as f32 * cell;
                        let q = (d * a2.cos() + t * a2.sin()).normalize();
                        let h = pbd_core::column::natural_surface_m(&cfg, q).floor();
                        r.push(h - cfg.sea_level_m - cfg.beach_band_m);
                    }
                }
                if jump.abs() >= 20 {
                    let (lo, hi) = if jump > 0 { (prev, cur) } else { (cur, prev) };
                    let key = format!("{:?}({:?}) -> {:?}({:?})", lo.1, lo.3, hi.1, hi.3);
                    let e = steps.entry(key).or_insert((0, 0));
                    e.0 += 1;
                    e.1 += jump.abs();
                }
                prev = cur;
            }
        }
        println!(
            "== {name}: cell {:.2} m, density {:?}",
            cfg.cell_width_m(),
            cfg.trees.density
        );
        println!(
            "land cells {total}, dense (>=40/256) {:.1}%",
            100.0 * forest_cells as f32 / total.max(1) as f32
        );
        dm.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if !dm.is_empty() {
            println!(
                "  wet edge |dm| per cell: median {:.4}, p90 {:.4} (n {}), wet_above {}",
                dm[dm.len() / 2],
                dm[dm.len() * 9 / 10],
                dm.len(),
                cfg.wet_above
            );
        }
        for (j, r) in rise.iter_mut().enumerate() {
            r.sort_by(|a, b| a.partial_cmp(b).unwrap());
            if !r.is_empty() {
                println!(
                    "  coast: {j} cells inland of the beach, height over its top: p25 {:.0} median {:.0} p75 {:.0}",
                    r[r.len() / 4],
                    r[r.len() / 2],
                    r[r.len() * 3 / 4]
                );
            }
        }
        let mut l: Vec<_> = land.into_iter().collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (b, n) in l {
            println!("  land {b}: {:.1}%", 100.0 * n as f32 / total as f32);
        }
        let mut s: Vec<_> = steps.into_iter().collect();
        s.sort_by_key(|x| std::cmp::Reverse(x.1.0));
        let all: u32 = s.iter().map(|x| x.1.0).sum();
        for (k, (n, j)) in s.iter().take(10) {
            println!(
                "  step {k}: {:.1}% of steps, mean jump {}",
                100.0 * *n as f32 / all as f32,
                j / *n as i64
            );
        }
    }
}
