use super::*;
use crate::building::Opening;
use crate::building::cut::{COURSE_M, cut, cut_ruin};
use crate::building::plan::flat_patch;
use crate::building::presets::Presets;
use crate::building::{Cells, Piece};
use crate::planet_gen::worlds;
use crate::settlement::Kits;

fn kits() -> Kits {
    ron::from_str(include_str!("../../../../assets/config/kits.ron")).expect("kits.ron parses")
}

/// The shipped data on Necromoria's sized ground (2002), for placement
/// before its own generator is the roster's.
fn on_necromoria() -> (RuinsData, TerrainConfig, u32) {
    let mut data = RuinsData::shipped();
    data.generators.push(worlds::NECROMORIA_V2);
    let cfg = TerrainConfig::for_generator(worlds::NECROMORIA_V2).expect("2002 is carried");
    (data, cfg, worlds::NECROMORIA_V2)
}

#[test]
fn the_shipped_data_is_valid_and_names_only_necromoria() {
    let data = RuinsData::shipped();
    data.validate(&Presets::shipped())
        .expect("ruins.ron is valid");
    let kits = kits();
    for k in &data.kits {
        assert!(kits.get(k).is_some(), "no kit {k}");
    }
    // An explicit roster: Necromoria's ids only, never Tenebris's.
    for g in &data.generators {
        assert_eq!(g / 1000, 2, "{g} is not Necromoria's");
    }
    for v in 0..=crate::terrain::GENERATOR_VERSION {
        assert!(!data.on(v));
    }
}

#[test]
fn no_other_world_has_ruins() {
    let data = RuinsData::shipped();
    for g in (0..=crate::terrain::GENERATOR_VERSION).chain(worlds::ALL) {
        let Some(cfg) = TerrainConfig::for_generator(g) else {
            continue;
        };
        if !data.on(g) {
            assert!(sites(g, &cfg, &data).is_empty(), "{g} has ruins");
        }
    }
}

#[test]
fn sites_are_drawn_from_the_seed_on_dry_flat_ground() {
    let (data, cfg, g) = on_necromoria();
    let a = sites(g, &cfg, &data);
    assert_eq!(a, sites(g, &cfg, &data), "the same world, the same ruins");
    assert!(a.len() > 50, "{} sites", a.len());
    for s in &a {
        assert!(flat(&cfg, s.direction, data.flat_reach_m, data.flat_rise_m));
    }
    // Another seed, other places.
    let other = TerrainConfig {
        seed: cfg.seed ^ 0x1234_5678,
        ..cfg
    };
    assert_ne!(a, sites(g, &other, &data));
}

#[test]
fn a_site_lays_houses_windmills_and_dead_trees_apart() {
    let (data, cfg, g) = on_necromoria();
    let all = sites(g, &cfg, &data);
    let mut houses = 0;
    let mut mills = 0;
    let mut trunks = 0;
    for s in all.iter().take(40) {
        let items = lay(s, &cfg, &data);
        assert_eq!(items, lay(s, &cfg, &data));
        for (i, a) in items.iter().enumerate() {
            match a.kind {
                Kind::House { .. } => houses += 1,
                Kind::Windmill { .. } => mills += 1,
                Kind::Trunk { .. } => trunks += 1,
                _ => {}
            }
            assert!(a.direction.is_normalized());
            for b in &items[i + 1..] {
                let d = a.direction.angle_between(b.direction) * cfg.radius_m;
                let need = room(&a.kind).0 + room(&b.kind).0;
                assert!(
                    d >= need * 0.99,
                    "{:?} and {:?} {d} m apart",
                    a.kind,
                    b.kind
                );
            }
        }
    }
    assert!(
        houses >= 40 && mills >= 20 && trunks >= 60,
        "{houses} {mills} {trunks}"
    );
}

/// A ruined preset on the flat stand-in patch, every cell's ground layer 10.
fn ruin_on_flat(preset: &str, kit: &str) -> (Vec<Piece>, crate::settlement::chart::Patch) {
    let patch = flat_patch(5);
    let presets = Presets::shipped();
    let pieces = ruined_pieces(&patch, 0, 0, presets.get(preset).unwrap(), kit, &|_| {
        Some(10)
    })
    .expect("charts");
    (pieces, patch)
}

#[test]
fn a_ruined_house_keeps_only_its_ground_walls_and_floors() {
    let (pieces, _) = ruin_on_flat("house", "stone");
    assert!(!pieces.is_empty());
    let mut walls = 0;
    for p in &pieces {
        match p.shape {
            Shape::Wall { layer, .. } => {
                walls += 1;
                assert_eq!(layer, 10)
            }
            Shape::Floor { layer, .. } => assert_eq!(layer, 10),
            ref other => panic!("a ruin kept {other:?}"),
        }
        assert_eq!(p.kit, "stone");
    }
    assert!(walls >= 6);
    assert!(
        pieces.iter().any(|p| matches!(
            p.shape,
            Shape::Wall {
                opening: Opening::Door,
                ..
            }
        )),
        "its doorway is kept, open"
    );
}

#[test]
fn a_ruin_is_cut_lower_than_the_house_and_strewn_with_rubble() {
    let (pieces, patch) = ruin_on_flat("house", "brick");
    let cells = Cells::new(&patch);
    let kits = kits();
    let refs: Vec<&Piece> = pieces.iter().collect();
    let whole = cut(&cells, patch.keys[0], &refs, &kits, &|_| 2.0, 300.0).unwrap();
    let ruin = cut_ruin(
        &cells,
        patch.keys[0],
        &refs,
        &kits,
        &|_| 2.0,
        300.0,
        &|_| None,
        7,
    )
    .unwrap();
    let top = |c: &crate::building::cut::Cut| {
        c.solids
            .solids
            .iter()
            .map(|s| s.y1)
            .fold(f32::MIN, f32::max)
    };
    let floor = ruin
        .solids
        .solids
        .iter()
        .map(|s| s.y0)
        .fold(f32::MAX, f32::min);
    assert!(top(&ruin) < top(&whole) + 1e-3);
    // Its walls stop at uneven heights, in courses over the floor.
    let heights: std::collections::BTreeSet<i32> = ruin
        .solids
        .solids
        .iter()
        .map(|s| ((s.y1 - floor) / COURSE_M).round() as i32)
        .collect();
    assert!(heights.len() >= 4, "{heights:?}");
    assert!(ruin.meshes.contains_key("rubble"), "rubble on its floors");
    assert!(
        ruin.meshes.contains_key("tile"),
        "a fallen slab of its tile roof"
    );
    assert!(!whole.meshes.contains_key("rubble"));
    // The same ruin, the same cut.
    let again = cut_ruin(
        &cells,
        patch.keys[0],
        &refs,
        &kits,
        &|_| 2.0,
        300.0,
        &|_| None,
        7,
    )
    .unwrap();
    assert_eq!(ruin.meshes.len(), again.meshes.len());
    for (k, m) in &ruin.meshes {
        assert_eq!(m.positions, again.meshes[k].positions);
        assert_eq!(m.positions.len(), m.normals.len());
        assert_eq!(m.positions.len() % 3, 0);
        assert!(m.positions.iter().flatten().all(|v| v.is_finite()));
    }
}

#[test]
fn a_dead_tree_is_the_kits_bark_with_no_leaves() {
    let model = crate::tree_kit::build(crate::tree_kit::Species::Oak, 0);
    let (bark, wood) = dead_trunk(&model, None);
    assert_eq!(bark.len(), model.bark);
    assert!(wood.is_empty());
    let (snapped, wood) = dead_trunk(&model, Some((1.6, 3)));
    assert!(!snapped.is_empty() && snapped.len() % 3 == 0);
    assert!(
        !wood.is_empty() && wood.len() % 3 == 0,
        "the break is closed"
    );
    for (p, n, _) in snapped.iter().chain(&wood) {
        assert!(p[1] <= 1.6 + 0.2, "{p:?} over the break");
        assert!(n.iter().all(|v| v.is_finite()));
    }
}
