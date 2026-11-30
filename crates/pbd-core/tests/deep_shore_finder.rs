//! An offline finder, not a check: the dry banks 0.3 to 10 m over the sea with
//! water at least `DEEP` m deep by the height field on every sample 2 to 8 m
//! out in one direction, nearest first from a start. The soft-landing
//! showcase (`survival-mode` design, run 10) starts at one, so the fall into
//! deep water is tested where the water is deep, rather than walked to.
//!
//! `cargo test --release -p pbd-core --test deep_shore_finder -- --ignored --nocapture`
//! Optional `PBD_FIND_FROM="lat,lon"` (frame degrees, as a showcase's `at`).

use glam::Vec3;
use pbd_core::column::surface_m;
use pbd_core::geo::{LatLon, direction, lat_lon, north_east};
use pbd_core::planet_gen::TerrainConfig;
use pbd_core::terrain::GENERATOR_VERSION;

const RADIUS: f32 = 4800.0;
const DEEP: f32 = 2.5;

#[test]
#[ignore = "an offline finder; run by hand"]
fn find_deep_water_banks() {
    let config = TerrainConfig::for_version(GENERATOR_VERSION).unwrap();
    let from = std::env::var("PBD_FIND_FROM").unwrap_or_else(|_| "12.4029,-22.5515".into());
    let mut it = from.split(',').map(|v| v.trim().parse::<f32>().unwrap());
    let (lat0, lon0) = (it.next().unwrap(), it.next().unwrap());
    let start = direction(LatLon {
        lat: lat0.to_radians(),
        lon: lon0.to_radians(),
    });
    let h = |d: Vec3| surface_m(&config, d);
    // A 12 m grid over the band within 40 degrees of the equator.
    let step = 12.0 / RADIUS;
    let mut found: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    let mut lat = -40f32.to_radians();
    while lat < 40f32.to_radians() {
        let dlon = step / lat.cos();
        let mut lon = -std::f32::consts::PI;
        while lon < std::f32::consts::PI {
            let d = direction(LatLon { lat, lon });
            let here = h(d);
            if (0.3..10.0).contains(&here) {
                let (north, east) = north_east(d);
                for k in 0..24 {
                    let a = k as f32 / 24.0 * std::f32::consts::TAU;
                    let along = north * a.cos() + east * a.sin();
                    let at = |m: f32| (d * RADIUS + along * m).normalize();
                    let deep = [3.0, 4.0, 5.0, 6.0, 8.0].iter().all(|&m| h(at(m)) < -DEEP)
                        && [-1.5f32, 1.5].iter().all(|&s| {
                            let side = d.cross(along).normalize();
                            [3.0, 5.0].iter().all(|&m| {
                                h((d * RADIUS + along * m + side * s * 2.0).normalize()) < -DEEP
                            })
                        });
                    if deep {
                        let ll = lat_lon(d).degrees();
                        let dist = d.angle_between(start) * RADIUS;
                        found.push((dist, ll.0, ll.1, here, h(at(4.0))));
                        break;
                    }
                }
            }
            lon += dlon;
        }
        lat += step;
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("{} banks; nearest to {lat0},{lon0}:", found.len());
    for (dist, lat, lon, here, out) in found.iter().take(15) {
        println!("  {dist:7.0} m  at ({lat:.4}, {lon:.4})  bank {here:.0} m, 4 m out {out:.0} m");
    }
}

#[test]
#[ignore = "an offline survey; run by hand"]
fn survey_coast_steepness() {
    let config = TerrainConfig::for_version(GENERATOR_VERSION).unwrap();
    let h = |d: Vec3| surface_m(&config, d);
    let step = 12.0 / RADIUS;
    let (mut n, mut dry, mut sea) = (0u32, 0u32, 0u32);
    let mut drops = [0u32; 12];
    let mut lat = -40f32.to_radians();
    while lat < 40f32.to_radians() {
        let dlon = step / lat.cos();
        let mut lon = -std::f32::consts::PI;
        while lon < std::f32::consts::PI {
            let d = direction(LatLon { lat, lon });
            let here = h(d);
            n += 1;
            if here < 0.0 {
                sea += 1;
            } else {
                dry += 1;
                let (north, east) = north_east(d);
                let mut lowest = f32::MAX;
                for k in 0..12 {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    let along = north * a.cos() + east * a.sin();
                    lowest = lowest.min(h((d * RADIUS + along * 5.0).normalize()));
                }
                if lowest < 0.0 {
                    drops[((-lowest) as usize).min(11)] += 1;
                }
            }
            lon += dlon;
        }
        lat += step;
    }
    println!("samples {n}, dry {dry}, sea {sea}; dry cells by depth 5 m off: {drops:?}");
}
