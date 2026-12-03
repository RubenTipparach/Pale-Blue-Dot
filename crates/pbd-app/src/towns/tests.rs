use super::*;
use crate::sites::{list_spawn, load_rules};

/// `roof-speckle`: at the game's radius, no level room face in a light's
/// reach lies within a centimetre of its band's edges as `field_lit.wgsl`'s
/// `room_lights` measures them, in f32 and widened by the slack. With no
/// slack the Fieldstone house's newel sconces end their bands exactly on its
/// top ceiling and on its stair, and the faces flipped in and out of the
/// light pixel by pixel.
#[test]
fn no_room_face_lies_on_a_lights_band_edge() {
    use pbd_core::settlement::pieces::BAND_SLACK_M;
    let site = holbrook();
    let config = *crate::planet::terrain_config();
    let town = lay_out(&site, &load_template("village"), &config).unwrap();
    let laid = build(&site, &town, None, &load_kits(), &|_: &str| 2.0, &config).unwrap();
    let on_edge = |slack: f32| {
        let mut found = Vec::new();
        for (lights, rooms) in laid.lights.iter().zip(&laid.rooms) {
            for l in lights {
                let up = l.at.normalize();
                let edges = [-l.below_m - slack, l.above_m + slack];
                for (name, m) in rooms {
                    for t in m.positions.chunks(3) {
                        let v: Vec<Vec3> = t.iter().map(|p| Vec3::from_array(*p)).collect();
                        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
                        if n.dot(up).abs() < 0.9 {
                            continue;
                        }
                        let centre = (v[0] + v[1] + v[2]) / 3.0;
                        if (centre - l.at).length() >= l.kind.reach_m() {
                            continue;
                        }
                        for p in &v {
                            let rise = (*p - l.at).dot(up);
                            if edges.iter().any(|e| (rise - e).abs() < 0.01) {
                                found.push(format!("{:?} {name} rise {rise:.4}", l.kind));
                            }
                        }
                    }
                }
            }
        }
        found
    };
    println!("faces on an edge with no slack: {}", on_edge(0.0).len());
    let found = on_edge(BAND_SLACK_M);
    assert!(found.is_empty(), "faces on a band's edge: {found:?}");
}

/// Holbrook, as a new world's list places it.
fn holbrook() -> Site {
    let list = pbd_core::sites::generate(
        &load_rules(),
        crate::planet::terrain_config(),
        list_spawn(),
        4,
    );
    list.sites
        .into_iter()
        .find(|s| s.home)
        .expect("a home town")
}

/// Slice 1: the village template is laid at Holbrook on the game's own
/// cells: every layout cell charted, the ground terraced under what it
/// builds and eased round it, and every building cut, standing on the
/// terrace.
#[test]
fn holbrook_is_laid_out_on_its_own_ground() {
    let site = holbrook();
    assert_eq!(site.kind, SiteKind::Village);
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let kits = load_kits();
    let repeats = load_repeats();
    let repeat = |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0);
    let town = lay_out(&site, &template, &config).unwrap_or_else(|e| panic!("{e}"));
    let laid = build(&site, &town, None, &kits, &repeat, &config).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        laid.chart.cells.len(),
        town.cells.len(),
        "every footprint cell charted from the record"
    );
    for b in &town.buildings {
        for [c, r] in &b.cells {
            assert!(laid.chart.cell(*c, *r).is_some(), "{}: ({c}, {r})", b.name);
        }
    }
    let (footprint, margin) = laid.ground.counts();
    assert!(footprint > 300, "{footprint} footprint cells");
    let anchor = laid.patch.cells[laid
        .chart
        .cell(laid.chart.anchor.0, laid.chart.anchor.1)
        .unwrap()]
    .direction;
    let at = laid
        .ground
        .at(anchor)
        .expect("the anchor is on the town's ground");
    assert_eq!(at.ring, 0);
    assert_eq!(at.height(laid.terrace_m + 3.0), laid.terrace_m);
    assert!(laid.terrace_m > config.sea_level_m, "dry");
    let _ = margin;
    let triangles: usize = laid.meshes.values().map(|m| m.positions.len() / 3).sum();
    assert!(triangles > 5_000, "{triangles}");
    for (name, m) in &laid.meshes {
        assert!(repeats.contains_key(name), "{name} has no texture");
        for p in &m.positions {
            let h = Vec3::from_array(*p).length() - config.radius_m - laid.terrace_m;
            assert!(
                (-0.5..16.0).contains(&h),
                "{name}: {h:.2} m over the terrace"
            );
        }
    }
}

fn temporary(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pbd-towns-{name}-{}-{}",
        std::process::id(),
        crate::saves::now_unix_s()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Slice 3a: a world's first open stores its town, buildings first and
/// the settlement last, as the world's creation. Every later open builds
/// the stored town and writes nothing, even with the template changed; the
/// changed template is what a new world would get.
#[test]
fn a_world_stores_its_town_once_and_keeps_it_when_the_template_changes() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("keep");
    let slot = saves::create(&root, "Holbrook", 41).unwrap();
    let config = *crate::planet::terrain_config();
    let site = holbrook();
    let template = load_template("village");
    let made = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        assert_eq!(stored(&save, site.id), Stored::None, "no town yet");
        let (town, seq) = ensure(&mut save, &site, &template, &config).expect("laid");
        let town = town.expect("a town, not an unsettled site");
        assert!(seq > 0, "queued to the disk");
        save.drain();
        assert!(save.committed() >= seq, "and on it");
        town
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c building "))
            .count(),
        template.buildings.len(),
        "a line per building, the creation's"
    );
    let last = text.trim_end().lines().last().unwrap();
    assert!(
        last.starts_with(&format!("rec @c settlement {} 1 ", site.id)),
        "the settlement last"
    );
    let identity = saves::read_identity(&root.join(&slot.id)).expect("an identity");
    assert_eq!(identity.records.get("settlement"), Some(&1));
    assert_eq!(identity.records.get("building"), Some(&1));

    let mut revised = template.clone();
    revised.buildings.remove(0);
    revised.buildings[0].storeys += 1;
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    let (kept, seq) = ensure(&mut reopened, &site, &revised, &config).expect("kept");
    assert_eq!(kept, Some(made.clone()), "the world keeps its town");
    assert_eq!(seq, 0, "and nothing is written");
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    assert_ne!(
        lay_out(&site, &revised, &config).unwrap(),
        made,
        "a new world would get the revision"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// `playtest-fixes` design 6 (the owner's survey P5, 2026-11-26): a village
/// stored at layout 2 is raised to layout 4 the first time it is read, by
/// the world through the durable path, its smithy standing and everything
/// else of its record as it was; it is not raised again. One with a block
/// on a smithy cell stays at layout 2 with nothing written, and a layout-3
/// town writes nothing.
#[test]
fn an_old_town_gains_its_forge_unless_something_is_built_on_it() {
    use crate::saves::WorldSave;
    use pbd_core::edits::Edit;
    use pbd_core::terrain::Material;
    let site = holbrook();
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let old_save = || {
        let mut save = WorldSave::memory_only();
        let (town, _) = ensure(&mut save, &site, &template, &config).expect("laid");
        let town = town.expect("a town");
        assert_eq!(town.layout, record::FORGE_LAYOUT);
        // Nothing to raise at layout 3.
        let lines = save.records.len();
        let (again, seq) = ensure(&mut save, &site, &template, &config).expect("kept");
        assert_eq!((again.as_ref(), seq), (Some(&town), 0));
        assert_eq!(save.records.len(), lines);
        let old = Town {
            layout: 2,
            ..town.clone()
        };
        save.store(&Author::Creation, vec![record::settlement_record(&old)])
            .expect("set back to layout 2");
        (save, old)
    };
    let solids = |t: &Town| {
        build(
            &site,
            t,
            Some(&template),
            &load_kits(),
            &|_: &str| 2.0,
            &config,
        )
        .expect("built")
        .solids
        .len()
    };
    // Raised.
    let (mut save, old) = old_save();
    // A save with no disk behind it waits on nothing; the record is what
    // says it was written.
    let (raised, _) = ensure(&mut save, &site, &template, &config).expect("read");
    let raised = raised.expect("a town");
    assert_eq!(raised.layout, record::RAISED_CHORD_LAYOUT);
    assert_eq!(
        Town {
            layout: 2,
            ..raised.clone()
        },
        old,
        "only its layout"
    );
    assert_eq!(
        stored(&save, site.id),
        Stored::Town(raised.clone()),
        "in the save"
    );
    assert_eq!(
        save.records
            .get(record::SETTLEMENT_RECORD, u64::from(site.id))
            .map(|r| r.body.clone()),
        Some(record::settlement_record(&raised).body),
    );
    assert_eq!(solids(&raised), solids(&old) + 1, "its smithy stands");
    let (ground_old, ground_new) = (
        record::ground_of(
            &old,
            &patch_round(site.direction, config.radius_m, patch_m(site.kind)),
            config.radius_m,
            natural(&config),
        )
        .unwrap()
        .1,
        record::ground_of(
            &raised,
            &patch_round(site.direction, config.radius_m, patch_m(site.kind)),
            config.radius_m,
            natural(&config),
        )
        .unwrap()
        .1,
    );
    for c in old.cells.iter() {
        let d = pbd_core::cell_key::key_direction(c.2).unwrap();
        assert_eq!(
            ground_old.at(d).map(|g| g.height(0.0)),
            ground_new.at(d).map(|g| g.height(0.0)),
            "the ground stays, cell for cell"
        );
    }
    let lines = save.records.len();
    let (again, seq) = ensure(&mut save, &site, &template, &config).expect("kept");
    assert_eq!((again, seq), (Some(raised), 0), "raised once");
    assert_eq!(save.records.len(), lines);
    // A block on one of the smithy's cells: left as it is.
    let (mut save, old) = old_save();
    let key = *record::smithy_keys(&old, &template)
        .expect("smithy cells")
        .iter()
        .next()
        .unwrap();
    save.edits.set(Edit {
        cell: key,
        layer: 60,
        material: Material::Stone,
    });
    let before = save
        .records
        .get(record::SETTLEMENT_RECORD, u64::from(site.id))
        .cloned();
    let (kept, seq) = ensure(&mut save, &site, &template, &config).expect("read");
    assert_eq!(
        (kept, seq),
        (Some(old), 0),
        "no smithy over the player's block"
    );
    assert_eq!(
        save.records
            .get(record::SETTLEMENT_RECORD, u64::from(site.id))
            .cloned(),
        before,
        "nothing written"
    );
}

/// A settlement record this build cannot read is never taken for no town:
/// no town is built and nothing is written over it.
#[test]
fn a_damaged_settlement_is_neither_built_nor_written_over() {
    use crate::saves::WorldSave;
    use pbd_core::records::Record;
    let site = holbrook();
    let config = *crate::planet::terrain_config();
    let mut save = WorldSave::memory_only();
    save.store(
        &Author::Creation,
        vec![Record {
            kind: record::SETTLEMENT_RECORD.into(),
            id: u64::from(site.id),
            schema: record::RECORD_SCHEMA + 1,
            body: "(later: true)".into(),
        }],
    )
    .expect("stored");
    let before = save.records.len();
    let made = ensure(&mut save, &site, &load_template("village"), &config);
    assert!(made.is_err(), "{made:?}");
    assert_eq!(save.records.len(), before, "nothing written");
}

/// The town's ground is generation (the design's slice 3a): the terrace
/// over its footprint and the margin eased to the natural ground. It is
/// pinned here as a generator version's ground is, so a change to the
/// easing is a new rule for new towns and never reshapes a made one.
///
/// A Holbrook stored at layout 1 keeps that ground; one laid now, at layout
/// 2, finds its cells by chord (design, "Finding: a column can take its
/// neighbour's ground") and is pinned apart.
#[test]
fn holbrooks_ground_is_pinned() {
    let site = holbrook();
    // On the ground its pins were taken on: version 7's. A version 8 world's
    // Holbrook eases its margin to a river's valley where one runs by
    // (`ocean-environments` design 13); a made town keeps its world's ground.
    let config = pbd_core::planet_gen::TerrainConfig::TENEBRIS_V7;
    let town = lay_out(&site, &load_template("village"), &config).unwrap();
    assert_eq!(town.layout, record::LAYOUT_VERSION);
    let mut stored = town.clone();
    stored.layout = 1;
    for (town, pinned) in [(&stored, HOLBROOK_GROUND), (&town, HOLBROOK_GROUND_V2)] {
        let laid = build(&site, town, None, &load_kits(), &|_: &str| 2.0, &config).unwrap();
        let digest = Ground::new(config, vec![laid.ground.clone()]).digest();
        let (footprint, margin) = laid.ground.counts();
        println!(
            "Holbrook's ground at layout {}: terrace {} m, {footprint} + {margin} cells, digest {digest:#018x}",
            town.layout, town.terrace
        );
        assert_eq!(digest, pinned, "layout {}", town.layout);
    }
}

/// Measured 2026-09-30 on generator 6: a terrace at 74 m over 799 cells, eased
/// over 2051.
const HOLBROOK_GROUND: u64 = 0xc331_13d0_7b63_82f3;
/// Holbrook laid at layout 2 (2026-10-02): the same cells, found by chord.
const HOLBROOK_GROUND_V2: u64 = 0x0fe7_1d41_aa16_a736;

/// A measurement instrument, run by hand: where to stand in Holbrook for
/// the shots set beside the mockup's, as `--at` and `--yaw` for a capture.
/// Outside the Fieldstone house's door looking at it, inside looking out of
/// it (slice 2a's shot), and on the lane looking along it.
#[test]
#[ignore]
fn print_where_to_stand_for_the_mockup_shots() {
    let site = holbrook();
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let repeats = load_repeats();
    let repeat = |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0);
    let town = lay_out(&site, &template, &config).unwrap();
    let laid = build(&site, &town, None, &load_kits(), &repeat, &config).unwrap();
    let radius = config.radius_m;
    // `--at` and `--yaw` for standing at `stand` looking along `toward`.
    let spot = |name: &str, stand: Vec3, toward: Vec3| {
        let up = stand.normalize();
        let heading = Vec3::Y.cross(up).normalize();
        let flat = (toward - up * toward.dot(up)).normalize();
        let angle = heading.cross(flat).dot(up).atan2(heading.dot(flat));
        let (lat, lon) = pbd_core::geo::lat_lon(up).degrees();
        println!(
            "{name}: --at {lat:.5} {lon:.5} --yaw {:.1}",
            (-angle).to_degrees()
        );
    };
    let house = &template.buildings[0];
    let [c, r, d, _] = house.doors[0];
    let side = laid.chart.side(c, r, d as usize).unwrap();
    let cell = &laid.patch.cells[laid.chart.cell(c, r).unwrap()];
    let (a, e) = (cell.corners[side], cell.corners[(side + 1) % 6]);
    let door = ((a + e) * 0.5).normalize() * radius;
    let out = ((a + e) * 0.5 - cell.direction).normalize();
    spot(
        &format!("outside the {}", house.name),
        door + out * 3.5,
        -out,
    );
    spot(&format!("inside the {}", house.name), door - out * 1.6, out);
    // The lane at layout cell (20, 17), looking along the mockup's +x.
    let lane = &laid.patch.cells[laid.chart.cell(20, 17).unwrap()];
    let (lc, lr) = pbd_core::settlement::neighbour(20, 17, 0);
    let ahead = laid.patch.cells[laid.chart.cell(lc, lr).unwrap()].direction - lane.direction;
    spot("the lane at (20, 17)", lane.direction * radius, ahead);
    // Slice 2b: the Fieldstone house's newel, from the room beside its
    // doorway, below (`--up 0`) and above (`--up 3.2`); the first
    // half-timbered house's flight, from before its foot and from its
    // landing (`--up 3.2`).
    use pbd_core::settlement::pieces::Surface;
    let plan = |b: &pbd_core::settlement::pieces::BuildingSolids, p: Vec2| {
        b.frame.world(Vec3::new(p.x, 0.0, p.y))
    };
    let dir = |b: &pbd_core::settlement::pieces::BuildingSolids, d: Vec2| {
        b.frame.x * d.x + b.frame.z * d.y
    };
    let b = &laid.solids[0];
    if let Some(&Surface::Newel { centre, start, .. }) = b
        .surfaces
        .iter()
        .find(|s| matches!(s, Surface::Newel { .. }))
    {
        let entry = Vec2::new(start.cos(), start.sin());
        spot(
            "the newel, from the room beside it",
            plan(b, centre + entry * 2.6),
            dir(b, -entry),
        );
    }
    let (n, b) = laid
        .solids
        .iter()
        .enumerate()
        .find(|(_, b)| {
            b.surfaces
                .iter()
                .any(|s| matches!(s, Surface::Flight { .. }))
        })
        .expect("a flight");
    if let Some(&Surface::Flight {
        foot, dir: up, len, ..
    }) = b
        .surfaces
        .iter()
        .find(|s| matches!(s, Surface::Flight { .. }))
    {
        let name = &template.buildings[n].name;
        spot(
            &format!("the {name}'s flight, from before its foot"),
            plan(b, foot - up * 1.4),
            dir(b, up),
        );
        spot(
            &format!("the {name}'s flight, from its landing"),
            plan(b, foot + up * (len - 0.35)),
            dir(b, -up),
        );
    }
}

/// A measurement instrument, run by hand: the rain over Holbrook at 11:00,
/// on a new world's first days and after each hour of `--weather-at`, along
/// the capture's own path (`Air::open`, then `run`). Picks a dry sky for the
/// town's shots: `--rain 0` forces no storm, but the weather still rains.
#[test]
#[ignore]
fn print_the_rain_over_holbrook() {
    use pbd_core::atmosphere::AtmosphereSettings;
    use pbd_core::daylight::Clock;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/config/atmosphere.ron"
    );
    let settings: AtmosphereSettings =
        ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let here = pbd_core::geo::direction(pbd_core::geo::LatLon {
        lat: 29.70f32.to_radians(),
        lon: 1.36f32.to_radians(),
    });
    let hour = (3600.0 / settings.dt_s).ceil() as u32;
    for (day, at) in (0..3).flat_map(|d| [(d, 11.0), (d, 22.5)]) {
        let clock = Clock::at(day, at);
        let mut air = crate::atmosphere::Air::open(
            settings,
            crate::planet::terrain_config().seed,
            None,
            clock.seconds,
        );
        let mut line = format!("--day {day} --time {at}, --weather-at 0, 3600, ...:");
        for k in 0..6 {
            if k > 0 {
                air.run(hour, &[]);
            }
            line += &format!(" {:.2}", pbd_core::weather::rain_at(&air.now, here));
        }
        println!("{line}");
    }
}

/// Slice 2b: a door the player opened is written to the save as theirs, and
/// a reopened world finds it open, and every other door shut.
#[test]
fn a_door_opened_is_open_when_the_world_is_opened_again() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("door");
    let slot = saves::create(&root, "Doors", 43).unwrap();
    let config = *crate::planet::terrain_config();
    let site = holbrook();
    let template = load_template("village");
    let town = lay_out(&site, &template, &config).unwrap();
    let laid = build(&site, &town, None, &load_kits(), &|_: &str| 2.0, &config).unwrap();
    let door = record::door_id(
        record::building_id(site.id, 0),
        laid.solids[0].doors[0].index,
    );
    {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        save.store(&Author::Player(0), vec![record::door_record(door, true)])
            .expect("stored");
        save.drain();
    }
    let text = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
    assert!(
        text.lines()
            .any(|l| l.starts_with(&format!("rec @p door {door} 1 "))),
        "the player's line: {text}"
    );
    let reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    let mut solids = laid.solids.clone();
    door_states(&mut solids, site.id, Some(&reopened.records), false);
    assert!(solids[0].doors[0].open, "open again");
    let shut = solids
        .iter()
        .flat_map(|b| &b.doors)
        .filter(|d| !d.open)
        .count();
    assert_eq!(
        shut,
        solids.iter().map(|b| b.doors.len()).sum::<usize>() - 1
    );
    door_states(&mut solids, site.id, None, true);
    assert!(
        solids.iter().flat_map(|b| &b.doors).all(|d| d.open),
        "--open-doors"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// `sun-shadows` decision 7 and task 5.1: every Holbrook building has rooms
/// drawn apart from the town's outside, a room takes the shut share of the
/// sky until a door of its building opens and the open share after, and the
/// town casts every triangle of both.
#[test]
fn holbrooks_rooms_take_their_share_of_the_sky_and_the_town_casts() {
    let site = holbrook();
    let config = *crate::planet::terrain_config();
    let town = lay_out(&site, &load_template("village"), &config).unwrap();
    let laid = build(&site, &town, None, &load_kits(), &|_: &str| 2.0, &config).unwrap();
    assert_eq!(laid.rooms.len(), laid.solids.len());
    for (b, rooms) in laid.rooms.iter().enumerate() {
        assert!(!rooms.is_empty(), "building {b} has no rooms");
    }
    let triangles = |m: &Meshes| m.values().map(|b| b.positions.len()).sum::<usize>();
    let outside = triangles(&laid.meshes);
    let inside: usize = laid.rooms.iter().map(triangles).sum();
    // The rooms carry the furniture (`furniture` design 9), shaped and
    // shaded smooth, so they now outweigh the shells: both are drawn.
    assert!(
        inside > 1000 && outside > 1000,
        "{inside} inside, {outside} outside"
    );
    let flames = laid
        .rooms
        .iter()
        .filter_map(|m| m.get(FLAME))
        .map(|b| b.positions.len())
        .sum::<usize>();
    assert!(flames > 0, "the hearths and sconces burn");
    // The forge's coals and flame (`townsfolk` design 26b) cast nothing.
    let fire_outside = laid
        .meshes
        .iter()
        .filter(|(name, _)| is_fire(name))
        .map(|(_, b)| b.positions.len())
        .sum::<usize>();
    assert_eq!(
        casting(&laid, crate::planet::shadow::CASCADE_COUNT)
            .positions
            .len(),
        outside + inside - flames - fire_outside
    );
    // Decision 7a: a building's rooms carry its lights, a house's hearth
    // first, into their material.
    let lights = crate::field_light::RoomLights(laid.lights[0].clone()).pack();
    assert!(lights.len() >= 2, "a hearth and a sconce at least");
    assert_eq!(lights[0].colour.w, 0.0, "a fire first");
    for light in &lights {
        let at = light.at;
        assert!(at.w > 4.0 && (at.truncate().length() - 4800.0).abs() < 400.0);
        assert!(light.span.x < 0.0 && light.span.y > 0.0);
    }

    let shut = SkyShare {
        sky: ROOM_SKY_SHUT,
        bounce: ROOM_BOUNCE,
    };
    let open = SkyShare {
        sky: ROOM_SKY_OPEN,
        bounce: ROOM_BOUNCE,
    };
    let mut world = World::new();
    world.insert_resource(Structures(laid.solids.clone()));
    world.insert_resource(Towns::standing_alone(site.id, laid.solids.len()));
    let room = world
        .spawn((
            TownRoom {
                site: site.id,
                building: 0,
            },
            shut,
        ))
        .id();
    let other = world
        .spawn((
            TownRoom {
                site: site.id,
                building: 1,
            },
            shut,
        ))
        .id();
    let mut follow = IntoSystem::into_system(rooms_follow_doors);
    follow.initialize(&mut world);
    follow.run((), &mut world).unwrap();
    assert_eq!(world.get::<SkyShare>(room), Some(&shut));
    world.resource_mut::<Structures>().0[0].doors[0].open = true;
    follow.run((), &mut world).unwrap();
    assert_eq!(world.get::<SkyShare>(room), Some(&open));
    assert_eq!(
        world.get::<SkyShare>(other),
        Some(&shut),
        "another building's door is not this one's"
    );
}

/// Every village site of a new world's list, by id.
fn villages() -> Vec<Site> {
    let mut sites: Vec<Site> = pbd_core::sites::generate(
        &load_rules(),
        crate::planet::terrain_config(),
        list_spawn(),
        4,
    )
    .sites
    .into_iter()
    .filter(|s| s.kind == SiteKind::Village)
    .collect();
    sites.sort_by_key(|s| s.id);
    sites
}

/// Slice 4a: every village site of the shipped seed lays and cuts on its
/// own ground, dry, turned by its seed, and the grounds of two never meet.
#[test]
fn every_village_lays_and_cuts_on_its_own_ground() {
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let kits = load_kits();
    let villages = villages();
    assert!(villages.len() >= 10, "{} villages", villages.len());
    let mut turns = std::collections::BTreeSet::new();
    for site in &villages {
        let started = std::time::Instant::now();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let (footprint, margin) = laid.ground.counts();
        println!(
            "{}: turn {}, a terrace at {} m over {footprint} cells eased over {margin}, laid and cut in {:.2} s",
            site.name,
            if site.home { 0 } else { record::turn(site.id) },
            town.terrace,
            started.elapsed().as_secs_f32()
        );
        assert!(footprint > 300, "{}: {footprint} cells", site.name);
        // Every building, and from layout 3 its smithy (`townsfolk` 26a).
        assert_eq!(
            laid.solids.len(),
            template.buildings.len() + template.smithies.len(),
            "{}",
            site.name
        );
        assert!(laid.terrace_m > config.sea_level_m, "{} is dry", site.name);
        if !site.home {
            turns.insert(record::turn(site.id));
        }
    }
    assert!(
        turns.len() >= 3,
        "the villages face several ways: {turns:?}"
    );
    for (i, a) in villages.iter().enumerate() {
        for b in &villages[i + 1..] {
            let apart = a.direction.angle_between(b.direction) * config.radius_m;
            assert!(
                apart > 2.0 * PATCH_M,
                "{} and {}: {apart} m",
                a.name,
                b.name
            );
        }
    }
}

/// Slice 4a: a new world stores every village once, and opening it again
/// writes nothing.
#[test]
fn a_world_stores_every_village_once() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("villages");
    let slot = saves::create(&root, "Villages", 41).unwrap();
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let villages = villages();
    let made: Vec<Town> = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let made = villages
            .iter()
            .map(|site| {
                let (town, seq) = ensure(&mut save, site, &template, &config).expect("laid");
                assert!(seq > 0, "{} queued to the disk", site.name);
                town.expect("a town")
            })
            .collect();
        save.drain();
        made
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c settlement "))
            .count(),
        villages.len(),
        "a settlement line a village"
    );
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    for (site, town) in villages.iter().zip(&made) {
        let (kept, seq) = ensure(&mut reopened, site, &template, &config).expect("kept");
        assert_eq!(kept.as_ref(), Some(town), "{} kept", site.name);
        assert_eq!(seq, 0, "{}: nothing written", site.name);
    }
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Task 4.4: a village whose ground the player changed before it was laid
/// is left unsettled, and stays so once the edit is gone.
#[test]
fn a_village_on_the_players_work_is_left_unsettled() {
    use crate::saves::WorldSave;
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let site = villages()
        .into_iter()
        .find(|s| !s.home)
        .expect("a village away from home");
    let patch = patch_round(site.direction, config.radius_m, PATCH_M);
    let cell = patch.keys[patch.nearest(site.direction).unwrap()];
    let mut save = WorldSave::memory_only();
    save.edits.set(pbd_core::edits::Edit {
        cell,
        layer: 60,
        material: pbd_core::terrain::Material::Air,
    });
    let (town, _) = ensure(&mut save, &site, &template, &config).expect("decided");
    assert!(town.is_none(), "no town on the player's work");
    assert_eq!(stored(&save, site.id), Stored::Unsettled);
    save.edits = pbd_core::edits::Edits::new();
    let (town, seq) = ensure(&mut save, &site, &template, &config).expect("decided");
    assert!(
        town.is_none() && seq == 0,
        "unsettled for good, and nothing written"
    );
}

/// Slice 4a: a town stands within 1.2 km of the viewer and goes past
/// 1.5 km, and between the two it stays as it was; each way it fades over a
/// second, a frame's share at a time.
#[test]
fn a_town_stands_in_range_goes_past_it_and_fades_each_way() {
    assert!(wanted(STAND_M - 1.0) && !wanted(STAND_M + 1.0));
    assert!(!leaving(DROP_M - 1.0, false), "standing, and in the gap");
    assert!(leaving(DROP_M + 1.0, false), "past the drop");
    assert!(leaving(DROP_M - 1.0, true), "going, and in the gap");
    assert!(!leaving(STAND_M - 1.0, true), "back in range");
    let frame = 1.0 / 60.0;
    for going in [false, true] {
        let mut shown = if going { 1.0 } else { 0.0 };
        let mut frames = 0;
        while shown != if going { 0.0 } else { 1.0 } {
            let next = faded(shown, going, frame);
            assert!((next - shown).abs() <= frame / FADE_S + 1e-6, "a step");
            shown = next;
            frames += 1;
        }
        assert!((59..=61).contains(&frames), "{frames} frames");
    }
    assert_eq!(
        faded(0.0, false, 0.4),
        0.4,
        "a hitch is a longer step, not a jump"
    );
}

/// Slice 4a, in a running app: a village stands, cut on the pool and faded
/// in, when the walker comes within range, and gives the walker its
/// buildings; it fades out and is taken down, buildings and all, when the
/// walker goes on past.
#[test]
fn a_village_stands_as_the_walker_comes_and_is_taken_down_as_it_leaves() {
    use bevy::time::TimeUpdateStrategy;
    let config = *crate::planet::terrain_config();
    let site = villages()
        .into_iter()
        .find(|s| !s.home)
        .expect("a village away from home");
    let town = lay_out(&site, &load_template("village"), &config).unwrap();
    let held = Held {
        site: site.clone(),
        town,
    };
    let point = held.point(config.radius_m) + site.direction * 1.6;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f32(1.0 / 60.0),
        ))
        .insert_resource(TownAssets {
            kits: Arc::new(load_kits()),
            village: load_template("village"),
            walled: load_template("town"),
            harbour: load_template("coast"),
            desert: load_template("desert"),
            tundra: load_template("tundra"),
            jungle: load_template("jungle"),
            repeats: Arc::new(load_repeats()),
            draw: load_town_draw(),
        })
        .insert_resource(Towns {
            held: vec![held],
            ..default()
        })
        .insert_resource(Structures::default())
        .add_systems(Update, stand_in_range);
    let walker = app
        .world_mut()
        .spawn((Walker, avian3d::prelude::Position(point)))
        .id();
    let standing = |app: &App| app.world().resource::<Towns>().standing.clone();
    let mut frames = 0;
    while standing(&app).is_empty() {
        assert!(frames < 3000, "the village never stood");
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
        frames += 1;
    }
    let root = standing(&app)[0].entity;
    assert!(
        app.world().get::<Faded>(root).is_some_and(|f| f.0 > 0.9),
        "it comes in faded"
    );
    assert_eq!(
        app.world().resource::<Structures>().0.len(),
        load_template("village").buildings.len() + load_template("village").smithies.len(),
        "the walker has its buildings and its smithy"
    );
    for _ in 0..70 {
        app.update();
    }
    assert_eq!(
        app.world().get::<Faded>(root),
        Some(&Faded(0.0)),
        "whole in a second"
    );
    // Past the drop: it fades out and goes.
    let (_, east) = pbd_core::geo::north_east(site.direction);
    app.world_mut()
        .get_mut::<avian3d::prelude::Position>(walker)
        .unwrap()
        .0 = point + east * (DROP_M + 100.0);
    app.update();
    assert!(!standing(&app).is_empty(), "not gone in one frame");
    for _ in 0..70 {
        app.update();
    }
    assert!(standing(&app).is_empty(), "gone after its fade");
    assert!(app.world().get_entity(root).is_err(), "its meshes with it");
    assert!(
        app.world().resource::<Structures>().0.is_empty(),
        "and its buildings"
    );
}

/// A measurement instrument, run by hand (slice 4a): what a height costs
/// with every village's ground installed, against none. A height in no town
/// pays one dot product a town. It installs the ground for the whole
/// process, so it is run alone:
/// `cargo test --release -p pbd-app --lib print_the_cost_of_a_height_with_the_villages -- --ignored --nocapture`
#[test]
#[ignore]
fn print_the_cost_of_a_height_with_the_villages() {
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let grounds: Vec<TownGround> = villages()
        .iter()
        .map(|site| {
            let town = lay_out(site, &template, &config).unwrap();
            let patch = patch_round(site.direction, config.radius_m, PATCH_M);
            record::ground_of(&town, &patch, config.radius_m, natural(&config))
                .unwrap()
                .1
        })
        .collect();
    let count = grounds.len();
    // Directions spread over the sphere, as the far terrain asks them.
    let directions: Vec<Vec3> = (0..200_000u32)
        .map(|i| {
            let t = (i as f32 + 0.5) / 200_000.0;
            let z = 1.0 - 2.0 * t;
            let r = (1.0 - z * z).sqrt();
            let a = i as f32 * 2.399_963;
            Vec3::new(r * a.cos(), z, r * a.sin())
        })
        .collect();
    let time = |label: &str| {
        let started = std::time::Instant::now();
        let mut sum = 0.0f32;
        for d in &directions {
            sum += pbd_core::column::surface_m(&config, *d);
        }
        let ns = started.elapsed().as_nanos() as f64 / directions.len() as f64;
        println!("{label}: {ns:.0} ns a height ({sum:.0})");
        ns
    };
    ground::install(None);
    let none = time("no towns");
    let home = villages().iter().position(|s| s.home).unwrap();
    ground::install(Some(Ground::new(config, vec![grounds[home].clone()])));
    let one = time("the home village alone");
    ground::install(Some(Ground::new(config, grounds)));
    let all = time(&format!("{count} villages"));
    ground::install(None);
    println!(
        "{:+.1}% a height with the home village, {:+.1}% with all",
        (one / none - 1.0) * 100.0,
        (all / none - 1.0) * 100.0
    );
}

/// A measurement instrument, run by hand (`frame-budget` 2.5): a height's
/// cost from one thread and from every core at once, with no ground installed
/// and with every village's. Opening a world rebuilt the planet in 9.2 s with
/// the towns' ground against 0.8 s without; this names how much of that is
/// the process-wide lock and config compare every height takes, and how much
/// the towns' own lookup. Installs ground for the process, so run alone:
/// `cargo test --release -p pbd-app --lib print_the_cost_of_a_height_from_every_core -- --ignored --nocapture`
#[test]
#[ignore]
fn print_the_cost_of_a_height_from_every_core() {
    let config = *crate::planet::terrain_config();
    let template = load_template("village");
    let grounds: Vec<TownGround> = villages()
        .iter()
        .map(|site| {
            let town = lay_out(site, &template, &config).unwrap();
            let patch = patch_round(site.direction, config.radius_m, PATCH_M);
            record::ground_of(&town, &patch, config.radius_m, natural(&config))
                .unwrap()
                .1
        })
        .collect();
    let directions: Vec<Vec3> = (0..400_000u32)
        .map(|i| {
            let t = (i as f32 + 0.5) / 400_000.0;
            let z = 1.0 - 2.0 * t;
            let r = (1.0 - z * z).sqrt();
            let a = i as f32 * 2.399_963;
            Vec3::new(r * a.cos(), z, r * a.sin())
        })
        .collect();
    let cores = std::thread::available_parallelism().map_or(8, |n| n.get());
    // Every thread reads all the directions, as every build thread reads its
    // own share of the sphere's heights at once.
    let time = |threads: usize| {
        let started = std::time::Instant::now();
        let sum: f32 = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        directions
                            .iter()
                            .map(|d| pbd_core::column::surface_m(&config, *d))
                            .sum::<f32>()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).sum()
        });
        let wall = started.elapsed().as_secs_f64();
        // Per height as one thread sees it: wall time over its own share.
        (wall * 1e9 / directions.len() as f64, sum)
    };
    let ground = Ground::new(config, grounds);
    // The towns' lookup alone, no lock: what a snapshot of the ground costs.
    let bare = {
        let started = std::time::Instant::now();
        let mut hits = 0usize;
        for d in &directions {
            hits += usize::from(ground.at(*d).is_some());
        }
        (
            started.elapsed().as_nanos() as f64 / directions.len() as f64,
            hits,
        )
    };
    for (label, installed) in [("no towns", None), ("every village", Some(ground.clone()))] {
        ground::install(installed);
        let (one, _) = time(1);
        let (all, sum) = time(cores);
        println!(
            "{label}: {one:.0} ns a height on 1 thread, {all:.0} ns on each of {cores} at once \
             ({:.1}x) ({sum:.0})",
            all / one
        );
    }
    ground::install(None);
    println!(
        "the towns' lookup alone, no lock: {:.0} ns a direction ({} of {} in a town)",
        bare.0,
        bare.1,
        directions.len()
    );
}

/// Slice 4b: every walled site of the shipped seed lays and cuts the walled
/// town on its own ground, on its levels, dry.
#[test]
fn every_walled_town_lays_and_cuts_on_its_levels() {
    let config = *crate::planet::terrain_config();
    let template = load_template("town");
    let kits = load_kits();
    let mut sites: Vec<Site> = pbd_core::sites::generate(
        &load_rules(),
        crate::planet::terrain_config(),
        list_spawn(),
        4,
    )
    .sites
    .into_iter()
    .filter(|s| s.kind == SiteKind::Walled)
    .collect();
    sites.sort_by_key(|s| s.id);
    assert!(!sites.is_empty(), "walled sites");
    for site in &sites {
        let started = std::time::Instant::now();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let (footprint, margin) = laid.ground.counts();
        let levels: std::collections::BTreeSet<i8> = town.levels.iter().copied().collect();
        let (lat, lon) = pbd_core::geo::lat_lon(site.direction).degrees();
        println!(
            "{}{}: --at {lat:.5} {lon:.5}, turn {}, a terrace at {} m on levels {levels:?}, {footprint} cells eased over {margin}, laid and cut in {:.2} s",
            site.name,
            if site.capital { " (the capital)" } else { "" },
            record::turn(site.id),
            town.terrace,
            started.elapsed().as_secs_f32()
        );
        assert_eq!(
            laid.solids.len(),
            template.buildings.len() + 12 + template.smithies.len() + template.masonry.len(),
            "{}: every building, its 12 path stairs, its smithy and every cell of the wall",
            site.name
        );
        assert!(levels.len() >= 3, "{}: levels {levels:?}", site.name);
        let lowest = town.terrace as f32 + f32::from(*levels.first().unwrap());
        assert!(lowest > config.sea_level_m, "{} is dry", site.name);
    }
}

/// MEASUREMENT (`town-gates`): where to stand for each walled town's gate
/// shots. Prints, for the north gate (cells 19 and 20 of row 6) and the
/// south gate (row 31), a spot outside looking in, a spot in the passage
/// looking along it, and a spot in the passage looking at the wall beside
/// it.
#[test]
fn walled_town_gate_spots() {
    let config = *crate::planet::terrain_config();
    let template = load_template("town");
    let kits = load_kits();
    let cell_m = template.grid.cell_m;
    for site in &sites_of(SiteKind::Walled) {
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let point = |x: f32, z: f32| sea::point(&laid.chart, &laid.patch, x, z, cell_m).unwrap();
        let between = |a: (i32, i32), b: (i32, i32)| {
            let (ax, az) = sea::centre(a.0, a.1, cell_m);
            let (bx, bz) = sea::centre(b.0, b.1, cell_m);
            point((ax + bx) / 2.0, (az + bz) / 2.0)
        };
        let mid = |c: i32, r: i32| {
            let (x, z) = sea::centre(c, r, cell_m);
            point(x, z)
        };
        let at = |d: Vec3| {
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let yaw = |from: Vec3, to: Vec3| {
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        for (gate, row, outside, inside) in [("north", 6, 4, 9), ("south", 31, 33, 28)] {
            let passage = between((19, row), (20, row));
            let out = between((19, outside), (20, outside));
            let into = between((19, inside), (20, inside));
            println!(
                "{} {gate} gate: outside {} --yaw {:.1}; passage {} --yaw {:.1}; side wall --yaw {:.1}",
                site.name,
                at(out),
                yaw(out, passage),
                at(passage),
                yaw(passage, into),
                yaw(passage, mid(21, row)),
            );
        }
    }
}

fn harbours() -> Vec<Site> {
    sites_of(SiteKind::Harbour)
}

/// The shipped seed's sites of `kind`, in id order.
fn sites_of(kind: SiteKind) -> Vec<Site> {
    let mut sites: Vec<Site> = pbd_core::sites::generate(
        &load_rules(),
        crate::planet::terrain_config(),
        list_spawn(),
        4,
    )
    .sites
    .into_iter()
    .filter(|s| s.kind == kind)
    .collect();
    sites.sort_by_key(|s| s.id);
    sites
}

/// Slice 4d: every harbour site of the shipped seed lies with its sea over
/// the planet's, stands on the sea with its quay a metre over the water,
/// and cuts whole: its buildings, its piers' stretches, its light, its
/// dressing and its cog.
#[test]
fn every_harbour_lays_on_its_sea_and_cuts() {
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let kits = load_kits();
    let sites = harbours();
    assert!(!sites.is_empty(), "harbour sites");
    for site in &sites {
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let at = patch.nearest(site.direction).unwrap();
        let (_, east) = pbd_core::geo::north_east(patch.cells[at].direction);
        let d0 = (patch.side_toward(at, east) + record::turn(site.id)) % 6;
        let started = std::time::Instant::now();
        let (_, _, share) = sea::placement(
            &template,
            &patch,
            at,
            d0,
            record::template_anchor(&template),
            natural(&config),
            config.sea_level_m,
        )
        .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let placed = started.elapsed().as_secs_f32();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let (lat, lon) = pbd_core::geo::lat_lon(site.direction).degrees();
        println!(
            "{}: --at {lat:.5} {lon:.5}, {:.0}% of its cells agree about the sea, placed in {placed:.2} s, laid and cut in {:.2} s, {} pieces",
            site.name,
            share * 100.0,
            started.elapsed().as_secs_f32(),
            laid.solids.len()
        );
        assert!(share >= 0.75, "{}: {:.0}% agree", site.name, share * 100.0);
        assert_eq!(
            town.terrace as f32,
            config.sea_level_m.floor(),
            "{}",
            site.name
        );
        let quay = town
            .cells
            .iter()
            .position(|c| (c.0, c.1) == (20, 15))
            .unwrap_or_else(|| panic!("{}: no quay", site.name));
        assert_eq!(town.terrace_of(quay), 1.0, "{}: the quay", site.name);
        assert!(
            laid.solids.len() > template.buildings.len() + template.piers.len(),
            "{}: buildings, piers and the light",
            site.name
        );
        // Task 4.2c: its dressing, every thing on its chart, and the
        // shipyard's hull, planks and slip.
        assert_eq!(
            laid.dressing,
            (template.dressing.len() + 3, 0),
            "{}: its dressing",
            site.name
        );
        a_towns_casters_are_its_triangles_in_chunks(&laid);
    }
}

/// `crab-breeze-lessons` rank 5: a town's casters, chunked, are every
/// triangle the flat list held, once each, whole; each chunk's bounds hold
/// its triangles; and the dressing's, and only the dressing's, cast into
/// fewer cascades.
fn a_towns_casters_are_its_triangles_in_chunks(laid: &Laid) {
    let all = crate::planet::shadow::CASCADE_COUNT;
    let flat = casting(laid, all);
    let fewer = casting(laid, 2);
    let key = |t: &[[f32; 3]]| {
        t.iter()
            .flat_map(|v| v.map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    let triangles = |c: &crate::planet::shadow::TownCasting| {
        let mut t: Vec<_> = c.positions.chunks_exact(3).map(key).collect();
        t.sort();
        t
    };
    assert_eq!(
        triangles(&flat),
        triangles(&fewer),
        "{}: the same triangles",
        laid.name
    );
    let mut covered = 0;
    for chunk in &fewer.chunks {
        assert_eq!(
            chunk.first as usize, covered,
            "{}: chunks in order",
            laid.name
        );
        assert_eq!(chunk.count % 3, 0, "{}: whole triangles", laid.name);
        covered += chunk.count as usize;
        for v in &fewer.positions[chunk.first as usize..(chunk.first + chunk.count) as usize] {
            let v = Vec3::from(*v);
            assert!(v.cmpge(chunk.low).all() && v.cmple(chunk.high).all());
        }
    }
    assert_eq!(covered, fewer.positions.len());
    let props: usize = laid.props.values().map(|(from, to)| to - from).sum();
    let cut = cut_textures();
    let cut_props: usize = laid
        .props
        .iter()
        .filter(|(name, _)| cut.contains(*name))
        .map(|(_, (from, to))| to - from)
        .sum();
    assert!(props > 0, "{}: its dressing is marked", laid.name);
    let fewer_vertices: usize = fewer
        .chunks
        .iter()
        .filter(|c| c.cascades == 2)
        .map(|c| c.count as usize)
        .sum();
    assert_eq!(
        fewer_vertices,
        props - cut_props,
        "{}: the dressing, cast nearer",
        laid.name
    );
    assert!(flat.chunks.iter().all(|c| usize::from(c.cascades) == all));
}

/// Slice 4d: a world stores each harbour once, in schema 3, and a second
/// open writes nothing.
#[test]
fn a_world_stores_every_harbour_once() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("harbours");
    let slot = saves::create(&root, "Harbours", 41).unwrap();
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let sites = harbours();
    let made: Vec<Town> = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let made = sites
            .iter()
            .map(|site| {
                let (town, seq) = ensure(&mut save, site, &template, &config).expect("laid");
                assert!(seq > 0, "{} queued to the disk", site.name);
                town.expect("a town")
            })
            .collect();
        save.drain();
        made
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c settlement "))
            .count(),
        sites.len(),
        "a settlement line a harbour"
    );
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    for (site, town) in sites.iter().zip(&made) {
        let (kept, seq) = ensure(&mut reopened, site, &template, &config).expect("kept");
        assert_eq!(kept.as_ref(), Some(town), "{} kept", site.name);
        assert_eq!(seq, 0, "{}: nothing written", site.name);
    }
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// An instrument for the slice 4d shots: where a harbour's pieces stand on
/// the shipped seed, as `--at` takes them. A harbour lies up to its shift
/// from its site's marker, so its shots are taken from where it stands.
#[test]
#[ignore = "an instrument: prints where to stand for the harbour shots"]
fn print_where_the_harbours_stand() {
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let kits = load_kits();
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let laid = build(
            &site,
            &town,
            Some(&template),
            &kits,
            &|_: &str| 2.0,
            &config,
        )
        .unwrap();
        let at = |d: Vec3| {
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let cell = |c: i32, r: i32| laid.patch.cells[laid.chart.cell(c, r).unwrap()].direction;
        let cell_m = template.grid.cell_m;
        let pier = &template.piers[0];
        let head = sea::point(&laid.chart, &laid.patch, pier.to[0], pier.to[2], cell_m).unwrap();
        let quay =
            sea::point(&laid.chart, &laid.patch, pier.from[0], pier.from[2], cell_m).unwrap();
        // `--yaw` from one point toward another, as the walker's start reads
        // it: its heading is `Y x up` turned by `-yaw` about up.
        let yaw = |from: Vec3, to: Vec3| {
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        let point = |x: f32, z: f32| sea::point(&laid.chart, &laid.patch, x, z, cell_m).unwrap();
        let mid = |c: i32, r: i32| sea::centre(c, r, cell_m);
        println!(
            "{}: footprint {}; quay {} --yaw {:.1}; pier head {}; fish hut {}; boathouse {}; marker {}",
            site.name,
            at(laid.ground.anchor()),
            at(quay),
            yaw(quay, head),
            at(head),
            at(cell(4, 9)),
            at(cell(9, 12)),
            at(site.direction)
        );
        // Task 4.2c: where to stand for the fish market (from the harbour
        // street, over a stall to the racks on the beach) and the shipyard
        // (the mockup's own view of it).
        let ((sx, sz), (tx, tz)) = (mid(21, 16), mid(16, 14));
        let (street, racks) = (point(sx, sz), point(tx, tz));
        println!("   market {} --yaw {:.1}", at(street), yaw(street, racks));
        if let Some(c) = &template.cog {
            println!("   cog {}", at(point(c.x, c.z)));
        }
        if let Some(y) = &template.shipyard {
            let from = point(y.x - 7.0, mid(0, 14).1 + 0.9);
            let hull = point(y.x, y.z);
            println!("   shipyard {} --yaw {:.1}", at(from), yaw(from, hull));
        }
        // Holes: a cell left unlaid with every neighbour laid, or one laid
        // lower than all of its own.
        let level: std::collections::BTreeMap<(i32, i32), f32> = town
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| ((c.0, c.1), town.terrace_of(i)))
            .collect();
        for g in &template.ground {
            let (c, r) = (g.c, g.r);
            let around: Vec<Option<f32>> = (0..6)
                .map(|d| {
                    let n = pbd_core::settlement::neighbour(c, r, d);
                    level.get(&n).copied()
                })
                .collect();
            if around.iter().all(|a| a.is_some()) {
                match level.get(&(c, r)) {
                    None => println!("   hole at ({c}, {r}), template {} {}", g.h, g.top),
                    Some(&l) if around.iter().all(|a| a.unwrap() > l) => {
                        println!("   pit at ({c}, {r}) level {l}, template {} {}", g.h, g.top)
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Task 4.2b: each harbour of the shipped seed moors its boats once, each
/// afloat at its berth, anchored and tagged with its berth; the berths over
/// land or too shallow, and the retired kinds' (the sailing boats',
/// `retire-tern`, and the rowboats', `retire-rowboat-and-cog`), are skipped
/// and counted; asked again, it makes none.
#[test]
fn every_harbours_boats_are_made_once_at_their_berths() {
    use crate::vehicles::harbour::boats_for;
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let fleet = crate::vehicles::Fleet::new(crate::config::VehiclesConfig::default().0);
    // The drawn sea, which the game's boats float on.
    let sea_radius = config.radius_m + sheet_m(&config, &crate::config::WaterSettings::default());
    let mut total = 0;
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let mut next = 1;
        let (made, skipped) = boats_for(
            site.id,
            &town,
            &template,
            &patch,
            sea_radius,
            &Default::default(),
            &fleet.specs,
            &fleet.hulls,
            &mut next,
            crate::vehicles::place::floor,
        );
        println!(
            "{}: {} boats moored, {skipped} berths skipped",
            site.name,
            made.len(),
        );
        assert_eq!(made.len() + skipped, template.boats.len(), "{}", site.name);
        // Each boat is its berth's kind, and only a canoe's berth makes one:
        // the Tern and the rowboat are retired (`retire-tern` decision 3,
        // `retire-rowboat-and-cog` decision 5).
        for c in &made {
            let (_, n) = c.berth.expect("tagged with its berth");
            let boat = &template.boats[n as usize].kind;
            assert_eq!(boat, "canoe", "{}: berth {n} made a {boat}", site.name);
            assert_eq!(c.kind, pbd_core::vehicle::Kind::Loon);
            let want = crate::vehicles::harbour::kind_of(boat);
            assert_eq!(Some(c.kind), want, "{}: berth {n}", site.name);
        }
        let berths: std::collections::BTreeSet<(u32, u32)> =
            made.iter().filter_map(|c| c.berth).collect();
        assert_eq!(berths.len(), made.len(), "{}: a berth a boat", site.name);
        for c in &made {
            assert!(
                c.mooring.is_some_and(|m| m.anchored),
                "{}: anchored",
                site.name
            );
            let afloat = c.reference_position().length() - f64::from(sea_radius);
            assert!(
                afloat.abs() < 0.5,
                "{}: at the sea, {afloat:.2} m",
                site.name
            );
        }
        assert_eq!(next, made.len() as u64 + 1);
        let all: std::collections::BTreeSet<(u32, u32)> = (0..template.boats.len() as u32)
            .map(|n| (site.id, n))
            .collect();
        let (again, _) = boats_for(
            site.id,
            &town,
            &template,
            &patch,
            sea_radius,
            &all,
            &fleet.specs,
            &fleet.hulls,
            &mut next,
            crate::vehicles::place::floor,
        );
        assert!(again.is_empty(), "{}: made once", site.name);
        total += made.len();
    }
    assert!(total > 0, "some boats moored");
}

/// An instrument for the finding in Coringport's beach (2026-10-01): how
/// many of each town's footprint cells the planet's worms open within the
/// top two layers of the town's ground, where a cave mouth or a hole shows.
#[test]
#[ignore = "an instrument: counts cave mouths in towns' ground"]
fn print_where_caves_open_into_towns() {
    use pbd_core::column::layer_at;
    let config = *crate::planet::terrain_config();
    let field = pbd_core::worms::WormField::DEFAULT;
    let assets_village = load_template("village");
    let assets_walled = load_template("town");
    let assets_coast = load_template("coast");
    let sites: Vec<Site> = pbd_core::sites::generate(&load_rules(), &config, list_spawn(), 4)
        .sites
        .into_iter()
        .filter(|s| {
            matches!(
                s.kind,
                SiteKind::Village | SiteKind::Walled | SiteKind::Harbour
            )
        })
        .collect();
    let mut opened_towns = 0;
    for site in &sites {
        let template = match site.kind {
            SiteKind::Village => &assets_village,
            SiteKind::Walled => &assets_walled,
            _ => &assets_coast,
        };
        let town = lay_out(site, template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (chart, _) =
            record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
        let worms = pbd_core::worms::gather(&field, &config, site.direction, 250.0);
        let mut opened = Vec::new();
        for (i, c) in town.cells.iter().enumerate() {
            let d = patch.cells[chart.cell(c.0, c.1).unwrap()].direction;
            let terrace = town.terrace_of(i);
            let top: Vec<usize> = [terrace - 0.5, terrace - 1.5]
                .iter()
                .filter_map(|&a| layer_at(a))
                .collect();
            let mut hit = false;
            worms.carve(&config, d, field.floor_layers, |index| {
                hit |= top.contains(&index)
            });
            if hit {
                opened.push((c.0, c.1));
            }
        }
        if let Some(&(c, r)) = opened.first() {
            let d = patch.cells[chart.cell(c, r).unwrap()].direction;
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            println!("   the first at --at {lat:.5} {lon:.5}");
        }
        if !opened.is_empty() {
            opened_towns += 1;
            println!(
                "{} ({:?}): {} of {} footprint cells open to a cave in their top two layers, {:?}",
                site.name,
                site.kind,
                opened.len(),
                town.cells.len(),
                &opened[..opened.len().min(6)]
            );
        }
    }
    println!("{opened_towns} of {} towns", sites.len());
}

/// Instrument (`cities-in-the-world` task 4.2b, found 2026-10-01): the
/// seabed under each harbour's berths, the planet's own and as the
/// harbour's ground, with its margin eased to its terrace, has it.
#[test]
#[ignore = "instrument: prints the seabed under each harbour's berths"]
fn print_the_seabed_under_the_harbours_berths() {
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let sea_m = config.sea_level_m;
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (chart, ground) =
            record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
        let nat = natural(&config);
        let (mut raised, mut shallow_then, mut shallow_now) = (0, 0, 0);
        for boat in &template.boats {
            let Some((d, _)) = sea::boat_pose(&chart, &patch, boat, template.grid.cell_m) else {
                continue;
            };
            let n = nat(d);
            let eased = ground.at(d).map_or(n, |g| g.height(n));
            if eased > n + 0.01 {
                raised += 1;
            }
            shallow_then += usize::from(sea_m - n.floor() < 1.0);
            shallow_now += usize::from(sea_m - eased.floor() < 1.0);
        }
        println!(
            "{}: {} berths, {raised} with the seabed raised by the margin; under a metre of water: {shallow_then} on the planet's own seabed, {shallow_now} on the harbour's",
            site.name,
            template.boats.len()
        );
    }
}

#[test]
#[ignore = "instrument: the pose each harbour boat is made in, upright or not"]
fn print_the_pose_of_holinghavens_boats() {
    use crate::vehicles::harbour::boats_for;
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let fleet = crate::vehicles::Fleet::new(crate::config::VehiclesConfig::default().0);
    let sea_radius = config.radius_m + sheet_m(&config, &crate::config::WaterSettings::default());
    for site in harbours().into_iter().filter(|s| s.name == "Holinghaven") {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (made, _) = boats_for(
            site.id,
            &town,
            &template,
            &patch,
            sea_radius,
            &Default::default(),
            &fleet.specs,
            &fleet.hulls,
            &mut 1,
            crate::vehicles::place::floor,
        );
        for c in made {
            let up = c.reference_position().normalize();
            let deck = c.body.axis(pbd_core::DVec3::Y);
            let bow = c.body.axis(pbd_core::vehicle::FORWARD);
            println!(
                "berth {:?} {}: deck up . up {:+.3}, bow . up {:+.3}, waterline {:+.3} m",
                c.berth,
                c.kind.name(),
                deck.dot(up),
                bow.dot(up),
                c.reference_position().length() - f64::from(sea_radius)
            );
        }
    }
}

/// The mockup's overview of a scene (its `ORB`: yaw -1.9, pitch 0.72 round
/// the scene's centre) as a column view's spot, yaw, height and pitch. The
/// game's lens is wider than the mockup's 50 degrees, so it stands at 0.7
/// of the scene's distance. The centre may be off the town's chart (a
/// tundra camp's is open ground), so the template's axes are read at a
/// spot on it and carried there.
fn overview(
    point: &dyn Fn(f32, f32) -> Vec3,
    (sx, sz): (f32, f32),
    (tx, tz): (f32, f32),
    dist_m: f32,
) -> String {
    let radius_m = crate::planet::terrain_config().radius_m;
    let (yaw, pitch) = (-1.9f32, 0.72f32);
    let (out, up) = (0.7 * dist_m * pitch.cos(), 0.7 * dist_m * pitch.sin());
    // The template's x and z on the planet, at the spot and so at the centre.
    let spot = point(sx, sz);
    let x = (point(sx + 1.0, sz) - spot).normalize();
    let z = (point(sx, sz + 1.0) - spot).normalize();
    let target = (spot + (x * (tx - sx) + z * (tz - sz)) / radius_m).normalize();
    let from = (target - (x * yaw.cos() + z * yaw.sin()) * out / radius_m).normalize();
    // Turned as a walker's `--yaw` turns it: off east about the up.
    let east = Vec3::Y.cross(from).normalize();
    let along = target - from;
    let t = (along - from * along.dot(from)).normalize();
    let turn = -east.cross(t).dot(from).atan2(east.dot(t)).to_degrees();
    let (lat, lon) = pbd_core::geo::lat_lon(from).degrees();
    format!(
        "--view column --at {lat:.5} {lon:.5} --yaw {turn:.1} --height {up:.0} --pitch {:.1}",
        -pitch.to_degrees()
    )
}

/// Slice 4e: every desert site of the shipped seed lays and cuts whole: its
/// buildings, its five roof stairs and its dressing, every thing on its
/// chart. It prints where to stand for the desert's shots.
#[test]
fn every_desert_lays_and_cuts() {
    let config = *crate::planet::terrain_config();
    let template = load_template("desert");
    let kits = load_kits();
    let sites = sites_of(SiteKind::Desert);
    assert!(!sites.is_empty(), "desert sites");
    let cell_m = template.grid.cell_m;
    for site in &sites {
        let started = std::time::Instant::now();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        assert_eq!(
            laid.solids.len(),
            template.buildings.len() + template.stairs.len() + template.dressing.len(),
            "{}: buildings, roof stairs and dressing",
            site.name
        );
        assert_eq!(
            laid.dressing,
            (template.dressing.len(), 0),
            "{}: its dressing",
            site.name
        );
        let point = |x: f32, z: f32| sea::point(&laid.chart, &laid.patch, x, z, cell_m).unwrap();
        let mid = |c: i32, r: i32| {
            let (x, z) = sea::centre(c, r, cell_m);
            point(x, z)
        };
        let at = |d: Vec3| {
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let yaw = |from: Vec3, to: Vec3| {
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        // The mockup's own spots: the plaza toward the oasis, the second
        // house's roof stair from its foot, a domed house from the plaza's
        // side, and the caravan hall from its arch.
        let (plaza, oasis) = (mid(25, 13), mid(25, 17));
        let s = &template.stairs[1];
        let (foot, head) = (point(s.from[0] + 1.0, s.from[2]), point(s.to[0], s.to[2]));
        let (house, door) = (mid(14, 14), mid(16, 14));
        let (hall, arch) = (mid(35, 23), mid(32, 23));
        let (rx, rz) = sea::centre(21, 9, cell_m);
        let roof = point(rx, rz + 1.2);
        // The mockup's overview: round the oasis's row 17 at column 25, 115 m.
        println!(
            "{}: overview {}",
            site.name,
            overview(
                &point,
                sea::centre(25, 17, cell_m),
                (cell_m * 25.0, cell_m * 0.75f32.sqrt() * 17.0),
                115.0
            )
        );
        println!(
            "{}: laid and cut in {:.2} s; plaza {} --yaw {:.1}; roof stair {} --yaw {:.1}; roof {} --yaw {:.1}; domed house {} --yaw {:.1}; hall {} --yaw {:.1}",
            site.name,
            started.elapsed().as_secs_f32(),
            at(plaza),
            yaw(plaza, oasis),
            at(foot),
            yaw(foot, head),
            at(roof),
            yaw(roof, oasis),
            at(door),
            yaw(door, house),
            at(arch),
            yaw(arch, hall),
        );
    }
}

/// Slice 4e: a world stores each desert town once, in schema 2, and a
/// second open writes nothing.
#[test]
fn a_world_stores_every_desert_once() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("deserts");
    let slot = saves::create(&root, "Deserts", 41).unwrap();
    let config = *crate::planet::terrain_config();
    let template = load_template("desert");
    let sites = sites_of(SiteKind::Desert);
    let made: Vec<Town> = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let made = sites
            .iter()
            .map(|site| {
                let (town, seq) = ensure(&mut save, site, &template, &config).expect("laid");
                assert!(seq > 0, "{} queued to the disk", site.name);
                town.expect("a town")
            })
            .collect();
        save.drain();
        made
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c settlement "))
            .count(),
        sites.len(),
        "a settlement line a desert town"
    );
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    for (site, town) in sites.iter().zip(&made) {
        let (kept, seq) = ensure(&mut reopened, site, &template, &config).expect("kept");
        assert_eq!(kept.as_ref(), Some(town), "{} kept", site.name);
        assert_eq!(seq, 0, "{}: nothing written", site.name);
    }
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Slice 4g: every tundra site of the shipped seed lays and cuts whole: its
/// buildings, its lake's ice and its wall. It prints where to stand for the
/// tundra's shots.
#[test]
fn every_tundra_camp_lays_and_cuts() {
    let config = *crate::planet::terrain_config();
    let template = load_template("tundra");
    let kits = load_kits();
    let sites = sites_of(SiteKind::Tundra);
    assert!(!sites.is_empty(), "tundra sites");
    let cell_m = template.grid.cell_m;
    for site in &sites {
        let started = std::time::Instant::now();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        assert_eq!(
            laid.solids.len(),
            template.buildings.len() + 1 + template.masonry.len(),
            "{}: buildings, the lake's ice and the wall",
            site.name
        );
        assert_eq!(
            laid.dressing,
            (0, 0),
            "{}: nothing off its chart",
            site.name
        );
        let point = |x: f32, z: f32| sea::point(&laid.chart, &laid.patch, x, z, cell_m).unwrap();
        let mid = |c: i32, r: i32| {
            let (x, z) = sea::centre(c, r, cell_m);
            point(x, z)
        };
        let at = |d: Vec3| {
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let yaw = |from: Vec3, to: Vec3| {
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        // The mockup's own spots: the camp from beside its fire, an igloo
        // from out along its tunnel, the longhouse at its door, the castle
        // gate from 4.5 m out, and the frozen lake from its north shore.
        let fire = mid(13, 12);
        let (cx, cz) = sea::centre(13, 12, cell_m);
        let camp = point(cx - 2.0, cz + 2.5);
        // Out from a cell's edge `d`, as the mockup's `outsideDoor` and
        // `dvec` put it.
        let off = |c: i32, r: i32, d: i32, m: f32| {
            let (x, z) = sea::centre(c, r, cell_m);
            let a = d as f32 * std::f32::consts::FRAC_PI_3;
            point(x + a.cos() * m, z + a.sin() * m)
        };
        let first = template
            .buildings
            .iter()
            .find(|b| b.kit == "igloo")
            .unwrap();
        let [ic, ir, id, _] = first.doors[0];
        let (igloo, out) = (mid(ic, ir), off(ic, ir, id, 5.3));
        let (house, door) = (
            off(22, 12, 1, cell_m / 2.0),
            off(22, 12, 1, cell_m / 2.0 + 1.8),
        );
        let (gx, gz) = sea::centre(31, 16, cell_m);
        let (gate, keep) = (point(gx - 4.5, gz), mid(35, 16));
        let (lake, shore) = (mid(12, 27), mid(12, 22));
        // The keep's roof, as the mockup's `keepRoof`: on its door's cell,
        // looking on out past the door, at the roof's height plus an eye
        // over the keep's ground (a column view).
        let (rx, rz) = sea::centre(34, 16, cell_m);
        let (roof, beyond) = (point(rx - 0.3, rz), mid(33, 16));
        let keep_top = template
            .buildings
            .iter()
            .find_map(|b| b.newel.as_ref().filter(|_| b.name == "The ice keep"))
            .unwrap()
            .top_m;
        let roof_m = keep_top - record::datum(&template) as f32 + EYE_HEIGHT;
        // The mockup's overview: round column 24, row 16, at 125 m.
        println!(
            "{}: overview {}",
            site.name,
            overview(
                &point,
                sea::centre(13, 12, cell_m),
                (cell_m * 24.0, cell_m * 0.75f32.sqrt() * 16.0),
                125.0
            )
        );
        println!(
            "{}: keep roof {} --yaw {:.1} --height {roof_m:.2}",
            site.name,
            at(roof),
            yaw(roof, beyond),
        );
        println!(
            "{}: laid and cut in {:.2} s; camp {} --yaw {:.1}; igloo {} --yaw {:.1}; longhouse {} --yaw {:.1}; gate {} --yaw {:.1}; lake {} --yaw {:.1}",
            site.name,
            started.elapsed().as_secs_f32(),
            at(camp),
            yaw(camp, fire),
            at(out),
            yaw(out, igloo),
            at(door),
            yaw(door, house),
            at(gate),
            yaw(gate, keep),
            at(shore),
            yaw(shore, lake),
        );
    }
}

/// Slice 4g: a world stores each tundra camp once, in schema 2, and a
/// second open writes nothing.
#[test]
fn a_world_stores_every_tundra_camp_once() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("tundras");
    let slot = saves::create(&root, "Tundras", 41).unwrap();
    let config = *crate::planet::terrain_config();
    let template = load_template("tundra");
    let sites = sites_of(SiteKind::Tundra);
    let made: Vec<Town> = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let made = sites
            .iter()
            .map(|site| {
                let (town, seq) = ensure(&mut save, site, &template, &config).expect("laid");
                assert!(seq > 0, "{} queued to the disk", site.name);
                town.expect("a town")
            })
            .collect();
        save.drain();
        made
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c settlement "))
            .count(),
        sites.len(),
        "a settlement line a tundra camp"
    );
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    for (site, town) in sites.iter().zip(&made) {
        let (kept, seq) = ensure(&mut reopened, site, &template, &config).expect("kept");
        assert_eq!(kept.as_ref(), Some(town), "{} kept", site.name);
        assert_eq!(seq, 0, "{}: nothing written", site.name);
    }
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Slice 4i: every jungle site of the shipped seed lays and cuts whole: its
/// huts and tower, its kapoks, its platforms and its bridges' spans, every
/// one on its chart. It prints where to stand for the jungle's shots.
#[test]
fn every_jungle_village_lays_and_cuts() {
    let config = *crate::planet::terrain_config();
    let template = load_template("jungle");
    let kits = load_kits();
    let sites = sites_of(SiteKind::Jungle);
    assert!(!sites.is_empty(), "jungle sites");
    let cell_m = template.grid.cell_m;
    let spans: usize = template
        .bridges
        .iter()
        .map(|b| ((b.length() / 1.4).round() as usize).max(2))
        .sum();
    let datum = record::datum(&template) as f32;
    for site in &sites {
        let started = std::time::Instant::now();
        let town =
            lay_out(site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
        let laid = build(site, &town, Some(&template), &kits, &|_: &str| 2.0, &config)
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
        assert_eq!(
            laid.solids.len(),
            template.buildings.len() + template.kapoks.len() + template.platforms.len() + spans,
            "{}: huts and tower, kapoks, platforms and bridge spans",
            site.name
        );
        assert_eq!(
            laid.dressing,
            (0, 0),
            "{}: nothing off its chart",
            site.name
        );
        let point = |x: f32, z: f32| sea::point(&laid.chart, &laid.patch, x, z, cell_m).unwrap();
        let at = |(x, z): (f32, f32)| {
            let (lat, lon) = pbd_core::geo::lat_lon(point(x, z)).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let yaw = |(fx, fz): (f32, f32), (tx, tz): (f32, f32)| {
            let (from, to) = (point(fx, fz), point(tx, tz));
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        // The mockup's own spots (its `GOTO`, the mockup's metres): the
        // clearing looking up at the first kapok, the tower's door, the
        // first platform looking to the second tree, the first bridge from
        // its start, a tree hut's door and the lookout. A spot on the
        // platforms is a column view at their height plus an eye. The column
        // view stands its eye over the ground it finds when it starts, the
        // natural ground before the town's is installed, so the height is
        // taken from that ground.
        let natural = natural(&config);
        let up = |(x, z): (f32, f32), walk: f32| {
            town.terrace as f32 + walk - datum + EYE_HEIGHT - natural(point(x, z))
        };
        // A spot: its name, where it stands and looks, its pitch, and
        // whether it is up on the platforms.
        type Spot<'a> = (&'a str, (f32, f32), (f32, f32), f32, bool);
        let spots: [Spot; 6] = [
            ("clearing", (56.993, 47.569), (45.328, 44.162), 22.9, false),
            ("tower", (40.370, 42.935), (41.079, 41.709), 0.0, false),
            ("platform", (43.912, 41.709), (72.242, 31.895), 0.0, true),
            ("bridge", (50.286, 40.973), (69.409, 34.348), 0.0, true),
            ("treehut", (73.658, 29.441), (70.825, 29.441), 0.0, true),
            ("lookout", (79.324, 58.883), (80.741, 56.429), 0.0, true),
        ];
        println!(
            "{}: laid and cut in {:.2} s; overview {}",
            site.name,
            started.elapsed().as_secs_f32(),
            overview(&point, sea::centre(21, 20, cell_m), (62.326, 44.162), 90.0)
        );
        for (name, from, to, pitch, raised) in spots {
            if raised {
                // The bridge's spot is a tenth of the way along its walk.
                let walk = if name == "bridge" {
                    template.bridges[0].height(0.1)
                } else {
                    9.0
                };
                println!(
                    "{}: {name} --view column {} --yaw {:.1} --height {:.2} --pitch {pitch:.1}",
                    site.name,
                    at(from),
                    yaw(from, to),
                    up(from, walk)
                );
            } else {
                println!(
                    "{}: {name} --walk {} --yaw {:.1} --pitch {pitch:.1}",
                    site.name,
                    at(from),
                    yaw(from, to)
                );
            }
        }
    }
}

/// Slice 4i: a world stores each jungle village once, and a second open
/// writes nothing.
#[test]
fn a_world_stores_every_jungle_village_once() {
    use crate::saves::{self, LOG, WorldSave};
    let root = temporary("jungles");
    let slot = saves::create(&root, "Jungles", 43).unwrap();
    let config = *crate::planet::terrain_config();
    let template = load_template("jungle");
    let sites = sites_of(SiteKind::Jungle);
    let made: Vec<Town> = {
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let made = sites
            .iter()
            .map(|site| {
                let (town, seq) = ensure(&mut save, site, &template, &config).expect("laid");
                assert!(seq > 0, "{} queued to the disk", site.name);
                town.expect("a town")
            })
            .collect();
        save.drain();
        made
    };
    let path = root.join(&slot.id).join(LOG);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("rec @c settlement "))
            .count(),
        sites.len(),
        "a settlement line a jungle village"
    );
    let mut reopened = WorldSave::open(root.clone(), saves::list(&root)[0].clone());
    for (site, town) in sites.iter().zip(&made) {
        let (kept, seq) = ensure(&mut reopened, site, &template, &config).expect("kept");
        assert_eq!(kept.as_ref(), Some(town), "{} kept", site.name);
        assert_eq!(seq, 0, "{}: nothing written", site.name);
    }
    reopened.drain();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Every town's lamps on the shipped seed, each with its town's ground
/// (task 5.2), by the template it was laid from.
fn every_towns_lamps(mut each: impl FnMut(&Site, &Ground, &[ground::Lamp])) {
    let config = *crate::planet::terrain_config();
    for (kind, name) in [
        (SiteKind::Village, "village"),
        (SiteKind::Walled, "town"),
        (SiteKind::Harbour, "coast"),
        (SiteKind::Desert, "desert"),
        (SiteKind::Tundra, "tundra"),
        (SiteKind::Jungle, "jungle"),
    ] {
        let template = load_template(name);
        for site in sites_of(kind) {
            let town = lay_out(&site, &template, &config).unwrap();
            let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
            let (chart, g) =
                record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
            let lamps = record::lamps_of(&town, &template, &chart, &patch);
            each(
                &site,
                &Ground::new(config, vec![g.with_lamps(lamps.clone())]),
                &lamps,
            );
        }
    }
}

/// Instrument (design, "Finding: a column can take its neighbour's
/// ground"): over every footprint and margin column of every town on the
/// shipped seed, how many find another cell by the ground's dot-product
/// lookup than by the nearest chord, and how many of those would take
/// another height, top, crust or clearing.
#[test]
#[ignore = "an instrument"]
fn print_the_ground_lookup_against_the_chord() {
    let config = *crate::planet::terrain_config();
    let natural = natural(&config);
    for (kind, name) in [
        (SiteKind::Village, "village"),
        (SiteKind::Walled, "town"),
        (SiteKind::Harbour, "coast"),
        (SiteKind::Desert, "desert"),
        (SiteKind::Tundra, "tundra"),
        (SiteKind::Jungle, "jungle"),
    ] {
        let template = load_template(name);
        let (mut columns, mut other, mut changed, mut towns) = (0, 0, 0, 0);
        for site in sites_of(kind) {
            let town = lay_out(&site, &template, &config).unwrap();
            let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
            let (_, g) = record::ground_of(&town, &patch, config.radius_m, &natural).unwrap();
            let cells = g.cells();
            let mut here = 0;
            for cell in cells.iter().filter(|c| c.ring != ground::GroundAt::OUTSIDE) {
                let d = cell.centre;
                columns += 1;
                let by_dot = g.at(d);
                let by_chord = cells
                    .iter()
                    .min_by(|a, b| {
                        (a.centre - d)
                            .length_squared()
                            .total_cmp(&(b.centre - d).length_squared())
                    })
                    .filter(|c| c.ring != ground::GroundAt::OUTSIDE);
                if by_dot.map(|c| c.centre) == by_chord.map(|c| c.centre) {
                    continue;
                }
                other += 1;
                let n = natural(d);
                let outcome = |c: Option<&ground::GroundAt>| {
                    c.map(|c| {
                        (
                            c.height(n).to_bits(),
                            c.top,
                            c.crust().map(f32::to_bits),
                            c.ring == 0,
                        )
                    })
                };
                if outcome(by_dot) != outcome(by_chord) {
                    changed += 1;
                    here += 1;
                }
            }
            towns += usize::from(here > 0);
        }
        println!(
            "{name}: {columns} columns; {other} find another cell by dot than by chord; {changed} of them would take another ground, in {towns} towns"
        );
    }
}

/// Survey T14 on the shipped seed: no worm opens a layer within
/// `CRUST_LAYERS` of any town's footprint ground, where 32 of 46 towns had
/// cave mouths in theirs (design, "Finding: caves open into towns'
/// ground"). It asks each town's own ground, not the installed one.
#[test]
fn no_cave_opens_into_a_towns_ground() {
    use pbd_core::column::{CRUST_LAYERS, Column, LAYERS, carve_worms, layer_altitude};
    let config = *crate::planet::terrain_config();
    let field = pbd_core::worms::WormField::DEFAULT;
    let (mut opened, mut towns, mut cells) = (0, 0, 0);
    for (kind, name) in [
        (SiteKind::Village, "village"),
        (SiteKind::Walled, "town"),
        (SiteKind::Harbour, "coast"),
        (SiteKind::Desert, "desert"),
        (SiteKind::Tundra, "tundra"),
        (SiteKind::Jungle, "jungle"),
    ] {
        let template = load_template(name);
        for site in sites_of(kind) {
            let town = lay_out(&site, &template, &config).unwrap();
            let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
            let (chart, g) =
                record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
            let ground = Ground::new(config, vec![g]);
            let worms = pbd_core::worms::gather(&field, &config, site.direction, 250.0);
            let mut open_here = 0;
            for c in &town.cells {
                let d = patch.cells[chart.cell(c.0, c.1).unwrap()].direction;
                let top = ground
                    .crust(d)
                    .unwrap_or_else(|| panic!("{}: ({}, {}) has no crust", site.name, c.0, c.1));
                let band = |i: usize| {
                    let centre = layer_altitude(i) + 0.5;
                    centre < top && centre > top - CRUST_LAYERS as f32
                };
                let carve = |crust: Option<f32>| {
                    let mut column = Column::bedrock();
                    for i in 1..LAYERS {
                        column.set(i, pbd_core::terrain::Material::Stone);
                    }
                    carve_worms(&mut column, &worms, &field, &config, d, crust);
                    (1..LAYERS).any(|i| band(i) && !column.solid(i))
                };
                assert!(
                    !carve(Some(top)),
                    "{}: a cave opens into ({}, {})",
                    site.name,
                    c.0,
                    c.1
                );
                open_here += usize::from(carve(None));
                cells += 1;
            }
            towns += 1;
            opened += usize::from(open_here > 0);
        }
    }
    println!("{cells} footprint cells of {towns} towns crusted; {opened} towns had a cave open");
    assert!(opened > 0, "the worms do reach some towns' ground");
}

/// Task 5.2 on the shipped seed: the ground answers every lamp of every
/// town at its own column, over the ground there. On the game's planet the
/// lookup by dot product found half of them (design, "Finding: half of
/// every town's lamps stand nowhere"). It asks the ground it is given, not
/// the installed one, so it runs beside every other test.
#[test]
fn every_towns_lamps_are_found_at_their_columns() {
    let config = *crate::planet::terrain_config();
    let natural = natural(&config);
    let mut found = 0;
    let mut missing = Vec::new();
    every_towns_lamps(|site, ground, lamps| {
        for l in lamps {
            let under = natural(l.direction);
            let surface = ground.at(l.direction).map_or(under, |at| at.height(under));
            if ground.lamp(l.direction) == Some(l) && surface <= l.altitude_m {
                found += 1;
            } else {
                let (lat, lon) = pbd_core::geo::lat_lon(l.direction).degrees();
                missing.push(format!(
                    "{} {:?} at {lat:.5} {lon:.5}, ground at {surface}",
                    site.name, l.material
                ));
            }
        }
    });
    println!("{found} lamps found");
    assert!(found > 500, "{found} lamps");
    assert!(
        missing.is_empty(),
        "{} missing: {missing:#?}",
        missing.len()
    );
}

/// Instrument (slices 4e and 4g, 2026-10-02): every lamp read from the
/// column the planet generates at it, with its town's ground installed.
/// It installs the ground for the whole process, so it is run alone:
/// `cargo test -p pbd-app --lib print_the_lamps_in_their_columns -- --ignored --nocapture`
#[test]
#[ignore = "an instrument: installs the ground for the whole process"]
fn print_the_lamps_in_their_columns() {
    use pbd_core::column::{generate_solid, layer_at};
    let config = *crate::planet::terrain_config();
    let (mut stood, mut missing) = (0, 0);
    every_towns_lamps(|site, ground, lamps| {
        ground::install(Some(ground.clone()));
        for l in lamps {
            let i = layer_at(l.altitude_m + 0.5).unwrap();
            let there = generate_solid(&config, l.direction).material(i);
            if there == l.material {
                stood += 1;
            } else {
                missing += 1;
                let (lat, lon) = pbd_core::geo::lat_lon(l.direction).degrees();
                println!(
                    "{} {:?} at {lat:.5} {lon:.5}: {there:?}",
                    site.name, l.material
                );
            }
        }
        ground::install(None);
    });
    println!("{stood} lamps stand in their columns, {missing} do not");
}

/// `pier-landfall`: an instrument. For each harbour of the shipped seed and
/// each of its piers, the highest ground under each of its stretches (as
/// `harbour::pier` cuts them), across the deck's width, as the column has
/// it (the town's where laid or eased, the planet's elsewhere, on its
/// layer), against the deck's top. A stretch whose ground reaches the deck
/// has its planks inside the ground.
#[test]
#[ignore = "instrument: the ground under each harbour pier's stretches"]
fn print_the_ground_under_the_harbour_piers() {
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let cell_m = template.grid.cell_m;
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (chart, ground) =
            record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
        let nat = natural(&config);
        for (i, p) in template.piers.iter().enumerate() {
            let deck = town.terrace as f32 + p.from[1];
            let (dx, dz) = (p.to[0] - p.from[0], p.to[2] - p.from[2]);
            let len = (dx * dx + dz * dz).sqrt();
            let (ux, uz) = (dx / len, dz / len);
            let stretches = ((len / 2.2).round() as usize).max(1);
            let mut tops = Vec::new();
            for k in 0..stretches {
                let (s0, s1) = (
                    len * k as f32 / stretches as f32,
                    len * (k + 1) as f32 / stretches as f32,
                );
                let mut top = f32::MIN;
                let mut s = s0;
                while s <= s1 + 1e-3 {
                    for w in [-0.5f32, 0.0, 0.5] {
                        let w = w * p.width_m;
                        let (x, z) = (p.from[0] + ux * s - uz * w, p.from[2] + uz * s + ux * w);
                        if let Some(d) = sea::point(&chart, &patch, x, z, cell_m) {
                            let n = nat(d);
                            top = top.max(ground.at(d).map_or(n, |g| g.height(n)).floor());
                        }
                    }
                    s += 0.25;
                }
                tops.push(top - deck);
            }
            if tops.iter().any(|&t| t >= 0.0) {
                let text: Vec<String> = tops.iter().map(|t| format!("{t:+.0}")).collect();
                println!(
                    "{} pier {i} ({len:.1} m): ground under each stretch against the deck at {deck}: {}",
                    site.name,
                    text.join(" ")
                );
                // And how the pier is cut now: each piece, its top.
                let under = |d: Vec3| {
                    let n = nat(d);
                    ground.at(d).map_or(n, |g| g.height(n))
                };
                let terrace = town.terrace as f32;
                let cut = pbd_core::settlement::pieces::harbour::stretches(
                    &patch, &chart, p, cell_m, terrace, &under,
                );
                let text: Vec<String> = cut
                    .iter()
                    .map(|t| format!("{:.2}-{:.2} at {:.2}", t.s0, t.s1, t.top_m))
                    .collect();
                println!("   cut: {}", text.join(", "));
            }
        }
    }
}

/// `pier-landfall`: on every harbour of the shipped seed, every pier
/// stretch's planks are over the ground under it (read finer than the cut
/// reads it): on the beach they lie on it, and over the water they stand at
/// the template's deck, a metre over the sea.
#[test]
fn every_harbours_piers_lie_on_their_ground_never_in_it() {
    use pbd_core::settlement::pieces::harbour;
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let cell_m = template.grid.cell_m;
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (chart, ground) =
            record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
        let nat = natural(&config);
        let under = |d: Vec3| {
            let n = nat(d);
            ground.at(d).map_or(n, |g| g.height(n))
        };
        let terrace = town.terrace as f32;
        let (mut lying, mut standing) = (0, 0);
        for p in &template.piers {
            let len = harbour::along(p, p.to[0], p.to[2]);
            let (ux, uz) = ((p.to[0] - p.from[0]) / len, (p.to[2] - p.from[2]) / len);
            for t in harbour::stretches(&patch, &chart, p, cell_m, terrace, &under) {
                let (s0, s1, top) = (t.s0, t.s1, t.top_m);
                let mut high = f32::MIN;
                for i in 0..=40 {
                    let s = s0 + (s1 - s0) * i as f32 / 40.0;
                    for j in 0..=8 {
                        let w = (j as f32 / 8.0 - 0.5) * p.width_m;
                        let (x, z) = (p.from[0] + ux * s - uz * w, p.from[2] + uz * s + ux * w);
                        if let Some(d) = sea::point(&chart, &patch, x, z, cell_m) {
                            high = high.max(under(d));
                        }
                    }
                }
                assert!(
                    top - 0.12 >= high - 1e-4,
                    "{}: planks at {top} under the ground at {high}",
                    site.name
                );
                if top > terrace + p.from[1] {
                    lying += 1;
                } else {
                    assert_eq!(top, terrace + p.from[1], "{}", site.name);
                    standing += 1;
                }
            }
        }
        println!(
            "{}: {lying} pier stretches lie on the beach, {standing} stand on piles",
            site.name
        );
        assert!(lying > 0 && standing > lying, "{}", site.name);
    }
}

/// `path-stairs` (an instrument): where to stand for the shots of each
/// harbour's up street, from the lane below its first street steps, (22, 19)
/// and (23, 19), looking up the street through (22, 21) and (23, 21).
#[test]
#[ignore]
fn print_the_harbours_up_street_spots() {
    let config = *crate::planet::terrain_config();
    let template = load_template("coast");
    let cell_m = template.grid.cell_m;
    for site in harbours() {
        let town = lay_out(&site, &template, &config).unwrap();
        let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
        let (chart, _) =
            record::ground_of(&town, &patch, config.radius_m, natural(&config)).unwrap();
        let point = |x: f32, z: f32| sea::point(&chart, &patch, x, z, cell_m).unwrap();
        let between = |a: (i32, i32), b: (i32, i32)| {
            let (ax, az) = sea::centre(a.0, a.1, cell_m);
            let (bx, bz) = sea::centre(b.0, b.1, cell_m);
            point((ax + bx) / 2.0, (az + bz) / 2.0)
        };
        let at = |d: Vec3| {
            let (lat, lon) = pbd_core::geo::lat_lon(d).degrees();
            format!("--at {lat:.5} {lon:.5}")
        };
        let yaw = |from: Vec3, to: Vec3| {
            let up = from.normalize();
            let base = Vec3::Y.cross(up).normalize();
            let along = to - from;
            let t = (along - up * along.dot(up)).normalize();
            -base.cross(t).dot(up).atan2(base.dot(t)).to_degrees()
        };
        let below = between((22, 18), (23, 18));
        let steps = between((22, 21), (23, 21));
        let side = between((20, 20), (21, 20));
        println!(
            "{} up street: below {} --yaw {:.1}; beside {} --yaw {:.1}",
            site.name,
            at(below),
            yaw(below, steps),
            at(side),
            yaw(side, steps),
        );
    }
}

/// `path-stairs`: every town of the shipped seed, of every kind, as a
/// world lays it and cuts it: each riser between two of its path cells has
/// a stair and none is left bare (no edits), and the harbours' piers stand
/// a stair at each end of a raised stretch: two at Marenstrand's bank, and
/// none on any other pier.
#[test]
fn every_towns_path_risers_have_their_stairs() {
    use pbd_core::settlement::pieces::{harbour, steps};
    let config = *crate::planet::terrain_config();
    let kits = load_kits();
    for (kind, name) in [
        (SiteKind::Village, "village"),
        (SiteKind::Walled, "town"),
        (SiteKind::Harbour, "coast"),
        (SiteKind::Desert, "desert"),
        (SiteKind::Tundra, "tundra"),
        (SiteKind::Jungle, "jungle"),
    ] {
        let template = load_template(name);
        let cell_m = template.grid.cell_m;
        let (mut towns, mut edges, mut stairs) = (0, 0, 0);
        for site in sites_of(kind) {
            let town =
                lay_out(&site, &template, &config).unwrap_or_else(|e| panic!("{}: {e}", site.name));
            let patch = patch_round(site.direction, config.radius_m, patch_m(site.kind));
            let built = record::build_town(
                &town,
                Some(&template),
                &patch,
                &kits,
                &|_: &str| 2.0,
                config.radius_m,
                natural(&config),
            )
            .unwrap_or_else(|e| panic!("{}: {e}", site.name));
            assert_eq!(built.stairs_yielded, 0, "{}", site.name);
            for r in steps::risers(&town, &template) {
                for &(d, _) in &r.ups {
                    assert!(
                        built
                            .stairs
                            .iter()
                            .any(|(_, c)| c.cell == r.cell && c.edges.contains(&d)),
                        "{} {:?} edge {d}: no stair",
                        site.name,
                        r.cell
                    );
                    edges += 1;
                }
            }
            stairs += built.stairs.len();
            towns += 1;
            if template.sea {
                let nat = natural(&config);
                let under = |d: Vec3| {
                    let n = nat(d);
                    built.ground.at(d).map_or(n, |g| g.height(n))
                };
                for (i, p) in template.piers.iter().enumerate() {
                    let cut = harbour::stretches(
                        &patch,
                        &built.chart,
                        p,
                        cell_m,
                        town.terrace as f32,
                        &under,
                    );
                    let n = harbour::stairs(&cut).len();
                    let want = if site.name == "Marenstrand" && i == 0 {
                        2
                    } else {
                        0
                    };
                    assert_eq!(n, want, "{} pier {i}: its stairs", site.name);
                }
            }
        }
        println!("{name}: {towns} towns, {edges} risers, {stairs} path stairs");
        let (e, s) = match name {
            "town" => (18, 12),
            "coast" => (12, 6),
            _ => (0, 0),
        };
        assert_eq!((edges, stairs), (e * towns, s * towns), "{name}");
    }
}

/// A measurement instrument, run by hand (`townsfolk` 2.1, 3.2): where to
/// stand for the townsfolk's captures. Holbrook's smith from a metre in
/// front of him and from three metres off his side, and the walled town's
/// people (Linenleigh's) from beside its first stallholder, looking at the middle of the
/// people within 20 m. Each as `--at` and `--yaw`.
#[test]
#[ignore]
fn print_where_to_stand_for_the_townsfolk_shots() {
    use bevy::math::DVec3;
    let config = *crate::planet::terrain_config();
    let radius = f64::from(config.radius_m);
    let spot = |name: &str, stand: DVec3, toward: DVec3| {
        let up = stand.normalize().as_vec3();
        let toward = toward.as_vec3();
        let heading = Vec3::Y.cross(up).normalize();
        let flat = (toward - up * toward.dot(up)).normalize();
        let angle = heading.cross(flat).dot(up).atan2(heading.dot(flat));
        let (lat, lon) = pbd_core::geo::lat_lon(up).degrees();
        println!(
            "{name}: --at {lat:.6} {lon:.6} --yaw {:.1}",
            (-angle).to_degrees()
        );
    };
    let people = |site: &Site, template: &Template| {
        let town = lay_out(site, template, &config).unwrap();
        let laid = build(
            site,
            &town,
            Some(template),
            &load_kits(),
            &|_: &str| 2.0,
            &config,
        )
        .unwrap();
        println!("{}: terrace {} m", site.name, laid.terrace_m);
        pbd_core::townsfolk::people_of(
            &town,
            template,
            &laid.chart,
            &laid.patch,
            pbd_core::terrain::GENERATOR_VERSION,
        )
    };
    let village = load_template("village");
    let folk = people(&holbrook(), &village);
    let smith = folk.iter().find(|p| p.role == "smith").unwrap();
    let at = smith.at(0.0, radius);
    let up = at.feet.normalize();
    let side = up.cross(at.forward);
    println!(
        "the smith's feet {:.2} m over the radius",
        at.feet.length() - radius
    );
    spot(
        "a metre in front of the smith",
        at.feet + at.forward * 1.0,
        -at.forward,
    );
    let off = at.forward * 1.6 + side * 2.4;
    spot("off the smith's side", at.feet + off, -off);
    // The forge (`townsfolk` design 26a): from 2 m past the anvil on the
    // line from the forge through it, looking at the forge.
    {
        let site = holbrook();
        let town = lay_out(&site, &village, &config).unwrap();
        let laid = build(
            &site,
            &town,
            Some(&village),
            &load_kits(),
            &|_: &str| 2.0,
            &config,
        )
        .unwrap();
        let smithy = &village.smithies[0];
        let (c, r) = smithy.forge_cell(village.grid.cell_m);
        let dir = |c: i32, r: i32| {
            laid.patch.cells[laid.chart.cell(c, r).unwrap()]
                .direction
                .as_dvec3()
        };
        let ground = at.feet.length();
        let (forge, anvil) = (dir(c, r) * ground, dir(c - 1, r) * ground);
        let back = (anvil - forge).normalize();
        let stand = anvil + back * 2.0;
        spot("the forge, past the anvil", stand, forge - stand);
        // And from its side, 3.5 m off the line from the anvil to the forge,
        // so the smith (0.6 m past the anvil) and the forge are in view.
        let middle = (forge + anvil) * 0.5;
        let across = middle.normalize().cross(forge - anvil).normalize();
        for (name, s) in [("left", 1.0), ("right", -1.0)] {
            let stand = middle + across * (3.5 * s);
            spot(&format!("the forge from its {name}"), stand, middle - stand);
            // Close up (design 26b): 1.2 m off the anvil's side and a little
            // back from it, looking past it to the hearth.
            let stand = anvil + across * (1.2 * s) + back * 0.4;
            let look = anvil + (forge - anvil) * 0.4;
            spot(&format!("the anvil close, its {name}"), stand, look - stand);
        }
    }
    let walled = load_template("town");
    // Linenleigh, the walled town nearest Holbrook (Ashenham, the first by
    // id, stands in water on today's ground).
    let site = sites_of(SiteKind::Walled)
        .into_iter()
        .find(|s| s.name == "Linenleigh")
        .unwrap();
    let folk = people(&site, &walled);
    let first = folk
        .iter()
        .find(|p| p.role == "stallholder")
        .unwrap()
        .at(0.0, radius);
    let near: Vec<DVec3> = folk
        .iter()
        .map(|p| p.at(0.0, radius).feet)
        .filter(|f| (*f - first.feet).length() < 20.0)
        .collect();
    let middle = near.iter().sum::<DVec3>() / near.len() as f64;
    let up = middle.normalize();
    let back = (first.feet - middle) - up * (first.feet - middle).dot(up);
    let stand = middle + back.normalize() * ((first.feet - middle).length() + 4.0);
    println!(
        "{} people within 20 m of {}'s first stallholder",
        near.len(),
        site.name
    );
    spot("the walled town's market", stand, middle - stand);
    // Face to face with its trader (its merchant, first of `jobs.ron`'s
    // trader roles) and its job giver (its reeve), 1.6 m off, for the talk,
    // trade and board captures (`townsfolk` design 35).
    for role in ["merchant", "reeve"] {
        if let Some(p) = folk.iter().find(|p| p.role == role) {
            let at = p.at(0.0, radius);
            spot(
                &format!("face to face with {}'s {role}", site.name),
                at.feet + at.forward * 1.6,
                -at.forward,
            );
        }
    }
    // Face to face with the first person at a post wearing each beard
    // (`townsfolk` design 36), Linenleigh's or else Holbrook's, 2 m off so
    // the head and shoulders are in view (design 36a).
    let holbrook_folk = people(&holbrook(), &village);
    for beard in [
        pbd_core::townsfolk::look::Beard::Goatee,
        pbd_core::townsfolk::look::Beard::FullFront,
    ] {
        if let Some(p) = folk
            .iter()
            .chain(&holbrook_folk)
            .find(|p| p.look.beard == beard && p.work().is_some())
        {
            let at = p.at(0.0, radius);
            spot(
                &format!("face to face with a {beard:?} ({} {})", p.role, p.id.site),
                at.feet + at.forward * 2.0,
                -at.forward,
            );
        }
    }
    // The idle look (`townsfolk` task 2.2) is shot at the merchant, who
    // idles at his post, from the talk captures' spot 1.1 m back along the
    // look from his face-to-face one (`capture_talk.sh`'s `STALL_FAR`). The
    // gate guard's and the bearded stallholder's spots show a door and a
    // back since the towns were laid again.
    let guard = folk
        .iter()
        .find(|p| p.role == "guard")
        .unwrap()
        .at(0.0, radius);
    spot(
        "the gate guard",
        guard.feet + guard.forward * 2.5,
        -guard.forward,
    );
}

/// A measurement instrument, run by hand (`town-missions-tree` task 6.3,
/// `townsfolk` task 12.4): the first game days on which Linenleigh's board
/// (the job giver the talk captures stand at) posts a lost villager, in the
/// memory-only world the captures play, so a capture can be taken on one.
#[test]
#[ignore]
fn print_the_days_linenleighs_board_posts_a_lost_villager() {
    use pbd_core::economy::jobs::{Board, JobKind, Town};
    let site = sites_of(SiteKind::Walled)
        .into_iter()
        .find(|s| s.name == "Linenleigh")
        .unwrap();
    let cfg = crate::economy::EconomyConfig::load();
    let board = Board {
        jobs: &cfg.jobs,
        trade: &cfg.trade,
        values: &cfg.values,
        seed: crate::saves::WorldSave::memory_only().seed(),
    };
    let town = Town {
        site: site.id,
        kind: site.kind,
        neighbours: &[],
        roads_to: &[],
    };
    let mut found = 0;
    for day in 0..200 {
        let jobs = board.posted(town, day, 0, &Default::default());
        if let Some(place) = jobs.iter().position(|j| j.kind == JobKind::Lost) {
            println!(
                "day {day}: a lost villager, row {place} of {} on the board",
                jobs.len()
            );
            found += 1;
            if found == 5 {
                break;
            }
        }
    }
}

/// A measurement instrument, run by hand (playtest-fixes design 7,
/// `townsfolk` design 47): the first game days on which Linenleigh's board
/// posts a delivery, in the memory-only world the captures play, so a
/// capture of a parcel's pick-up can be taken on one.
#[test]
#[ignore]
fn print_the_days_linenleighs_board_posts_a_delivery() {
    use pbd_core::economy::jobs::{Board, JobKind, Town};
    let site = sites_of(SiteKind::Walled)
        .into_iter()
        .find(|s| s.name == "Linenleigh")
        .unwrap();
    let cfg = crate::economy::EconomyConfig::load();
    let board = Board {
        jobs: &cfg.jobs,
        trade: &cfg.trade,
        values: &cfg.values,
        seed: crate::saves::WorldSave::memory_only().seed(),
    };
    let town = Town {
        site: site.id,
        kind: site.kind,
        neighbours: &[1, 2, 3],
        roads_to: &[],
    };
    let mut found = 0;
    for day in 0..200 {
        let jobs = board.posted(town, day, 0, &Default::default());
        if let Some(place) = jobs.iter().position(|j| j.kind == JobKind::Deliver) {
            println!(
                "day {day}: a delivery, row {place} of {} on the board",
                jobs.len()
            );
            found += 1;
            if found == 5 {
                break;
            }
        }
    }
}

/// Every texture the settlement manifest lists is on disk at the size it
/// lists, the forge's new ones (`townsfolk` design 26b) among them; the
/// forge's flame is cut out and its coals are not.
#[test]
fn the_settlement_textures_are_there_at_their_listed_sizes() {
    let manifest = load_manifest();
    for t in &manifest.textures {
        let path = asset(&format!("textures/settlement/{}.png", t.name));
        let (w, h) =
            image::image_dimensions(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!((w, h), (t.width, t.height), "{}", t.name);
    }
    for name in [
        smithy::EMBERS,
        smithy::FORGEFIRE,
        smithy::ANVIL,
        smithy::ANVIL_FACE,
    ] {
        assert!(manifest.textures.iter().any(|t| t.name == name), "{name}");
    }
    assert!(cut_textures().contains(smithy::FORGEFIRE));
    assert!(!cut_textures().contains(smithy::EMBERS));
    assert!(is_fire(smithy::FORGEFIRE) && is_fire(smithy::EMBERS) && is_fire(FLAME));
    assert!(!is_fire(smithy::ANVIL) && !is_fire("net"));
}

/// Metropoline's towns (`intro-cutscene` design 23y) are laid and cut on
/// its own level-12 cells, whichever world is live: a level-11 patch left
/// every layout cell off it. Its towns' ground is paved.
#[test]
fn a_level_12_city_lays_and_cuts_its_towns() {
    let config = pbd_core::planet_gen::TerrainConfig::METROPOLINE_V3;
    let list = pbd_core::sites::generate(&load_rules(), &config, list_spawn(), 4);
    let assets = TownAssets::load();
    let mut held = Vec::new();
    for site in list
        .sites
        .iter()
        .filter(|s| matches!(s.kind, SiteKind::Walled | SiteKind::Village))
        .take(3)
    {
        let template = assets.template_for(site.kind).expect("a template");
        let town = lay_out(site, template, &config).unwrap_or_else(|e| panic!("{e}"));
        let laid = build(
            site,
            &town,
            Some(template),
            &assets.kits,
            &assets.repeat(),
            &config,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(laid.chart.cells.len(), town.cells.len());
        assert!(!laid.solids.is_empty());
        held.push(Held {
            site: site.clone(),
            town,
        });
    }
    let (grounds, kept) = grounds_of(held, &assets, &config);
    assert_eq!(kept.len(), 3);
    for g in &grounds {
        assert!(
            g.cells()
                .iter()
                .filter(|c| c.ring != pbd_core::settlement::ground::GroundAt::OUTSIDE)
                .all(|c| c.top == Some(pbd_core::terrain::Material::Stone)),
            "a city town's ground is paved"
        );
    }
}
