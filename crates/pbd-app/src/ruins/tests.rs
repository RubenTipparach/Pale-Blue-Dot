use super::*;

#[test]
fn every_part_a_ruin_draws_is_baked() {
    let mut baked = read_props(POWER_PROPS, POWER_PROPS_RON).expect("power props");
    baked.extend(read_props(AUTOMATION_PROPS, AUTOMATION_PROPS_RON).expect("automation props"));
    for name in [
        "windmill_foot",
        "windmill_tower",
        "windmill_cap",
        "windmill_sails",
        "windmill_hub",
        "power_pole",
        "power_pole_arm",
        "power_pole_insulators",
        "water_mill_house",
        "water_mill_frame",
        "water_mill_roof",
        "water_mill_wheel",
        "water_mill_axle",
        "saw_bench",
        "saw_blade",
        "saw_motor",
    ] {
        let (mesh, texture) = baked.get(name).unwrap_or_else(|| panic!("no {name}"));
        assert!(!mesh.positions.is_empty() && !mesh.uvs.is_empty(), "{name}");
        assert!(
            crate::paths::assets_dir()
                .join(format!("textures/settlement/{texture}.png"))
                .exists(),
            "{name}'s {texture}"
        );
    }
    for texture in [BARK, WOOD, pbd_core::building::cut::RUBBLE] {
        assert!(
            crate::paths::assets_dir()
                .join(format!("textures/settlement/{texture}.png"))
                .exists(),
            "{texture}"
        );
    }
}

#[test]
fn a_piece_rests_on_its_ground_however_it_leans() {
    // A unit cube's corners standing on a cell: its lowest point is the
    // sink under the ground, upright or fallen.
    let points = Arc::new(
        (0..8)
            .map(|i| Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, (i >> 2) as f32))
            .collect::<Vec<_>>(),
    );
    let part = Part {
        mesh: Handle::default(),
        material: Handle::default(),
        at: Transform::IDENTITY,
        points,
    };
    let up = Vec3::new(0.3, 0.9, 0.2).normalize();
    for lean in [0.0, 0.2, 1.5] {
        let item = Item {
            kind: Kind::Pole,
            direction: up,
            yaw: 1.0,
            lean,
            sink_m: 0.1,
            seed: 0,
        };
        let (rotation, foot) = stance(&item, std::slice::from_ref(&part), 1.0);
        let ground = planet_radius() + crate::planet::surface_height(up);
        let lowest = part
            .points
            .iter()
            .map(|p| (foot + rotation * *p).dot(up))
            .fold(f32::MAX, f32::min);
        assert!(
            (lowest - (ground - 0.1)).abs() < 0.01,
            "{lean}: {lowest} {ground}"
        );
    }
}
