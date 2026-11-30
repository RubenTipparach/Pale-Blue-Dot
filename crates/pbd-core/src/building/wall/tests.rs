use super::*;
use crate::building::cut::cut;
use crate::building::plan::Charted;
use crate::building::presets::Presets;
use crate::building::rules::placing_order;
use crate::building::site::{SiteBody, Size, site_record, sites};
use crate::building::{Cells, Site};
use crate::column::layer_altitude;
use crate::roads::{centre, nearest_key, neighbours};
use crate::settlement::chart::Patch;
use crate::topology::DualCell;
use glam::Vec3;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The game's body: the gold standard's tile on the finest level.
const RADIUS: f32 = 4_800.0;
const GROUND: u16 = 150;

fn here() -> (Vec3, Vec3, Vec3) {
    let d = Vec3::new(0.31, 0.62, 0.72).normalize();
    let east = Vec3::Y.cross(d).normalize();
    let north = d.cross(east);
    (d, east, north)
}

/// The finest cell `east` and `north` metres from the test's middle.
fn key(east: f32, north: f32) -> u32 {
    let (d, e, n) = here();
    nearest_key((d + e * (east / RADIUS) + n * (north / RADIUS)).normalize()).unwrap()
}

/// The finest cells within `reach_m` of the middle as a patch, keyed by
/// their real keys, each cell's neighbours in turn round it and its corners
/// between them, as the game's lattice lays them.
fn patch_of(reach_m: f32) -> Patch {
    let (d, _, _) = here();
    let start = nearest_key(d).unwrap();
    let reach = (reach_m / RADIUS).cos();
    let mut keys = vec![start];
    let mut seen: BTreeSet<u32> = keys.iter().copied().collect();
    let mut i = 0;
    while i < keys.len() {
        for n in neighbours(keys[i]) {
            if centre(n).is_some_and(|c| c.dot(d) > reach) && seen.insert(n) {
                keys.push(n);
            }
        }
        i += 1;
    }
    let index: BTreeMap<u32, usize> = keys.iter().enumerate().map(|(i, &k)| (k, i)).collect();
    let cells = keys
        .iter()
        .map(|&k| {
            let c = centre(k).unwrap();
            let east = c.any_orthonormal_vector();
            let north = c.cross(east);
            let mut ns: Vec<u32> = neighbours(k);
            ns.sort_by(|a, b| {
                let ang = |n: u32| {
                    let v = centre(n).unwrap() - c;
                    v.dot(north).atan2(v.dot(east))
                };
                ang(*a).total_cmp(&ang(*b))
            });
            let m = ns.len();
            let corners = (0..m)
                .map(|s| {
                    (c + centre(ns[(s + m - 1) % m]).unwrap() + centre(ns[s]).unwrap()).normalize()
                })
                .collect();
            DualCell {
                direction: c,
                corners,
                neighbors: ns
                    .iter()
                    .map(|n| index.get(n).copied().unwrap_or(usize::MAX))
                    .collect(),
            }
        })
        .collect();
    Patch { cells, keys }
}

fn patch() -> &'static Patch {
    static P: OnceLock<Patch> = OnceLock::new();
    P.get_or_init(|| patch_of(70.0))
}

fn tun() -> Tunables {
    Tunables::shipped()
}

fn presets() -> Presets {
    Presets::shipped()
}

/// A ring of six stakes round the middle, `r` metres out.
fn ring(r: f32) -> Vec<u32> {
    (0..6)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            key(r * a.cos(), r * a.sin())
        })
        .collect()
}

/// A wall plan of `preset` through `stakes`, closed with a gate on its
/// line's fourth cell, its ground flat.
fn closed(preset: &str, stakes: &[u32]) -> WallPlan {
    let mut plan = WallPlan::new(preset);
    for &s in stakes {
        assert_eq!(plan.drive(s), Driven::Added);
    }
    assert_eq!(plan.drive(stakes[0]), Driven::Closed);
    let line = trace(&plan);
    plan.gate = Some(line[3]);
    with_ground(&plan, &line, &|_| Some(GROUND))
}

fn charted(plan: &WallPlan) -> Charted {
    let p = presets();
    let cells = Cells::new(patch());
    chart(
        plan,
        p.wall(&plan.preset).unwrap(),
        &tun().walls,
        &cells,
        &trace(plan),
    )
}

/// `player/building-planner`, "A ring of six stakes": the line is the six
/// hex lines between them, closed, each cell a neighbour of the one before,
/// with a gate of two runs; every cell of the line has its pieces.
#[test]
fn a_ring_of_six_stakes_is_six_hex_lines_closed() {
    let stakes = ring(18.0);
    let plan = closed("stone-wall", &stakes);
    let line = trace(&plan);
    let mut want: Vec<u32> = Vec::new();
    for k in 0..6 {
        for c in hex_line(stakes[k], stakes[(k + 1) % 6]) {
            if want.last() != Some(&c) {
                want.push(c);
            }
        }
    }
    want.pop();
    assert_eq!(line, want);
    for (i, &c) in line.iter().enumerate() {
        let next = line[(i + 1) % line.len()];
        assert!(neighbours(c).contains(&next), "cell {i} and the next touch");
    }
    let gate = gate_cells(&plan, &line).unwrap();
    assert_eq!(gate, [line[3], line[4]]);
    assert_eq!(
        check(&plan, &tun(), &line, &|_| Some(GROUND), &|_| false),
        Ok(())
    );
    let pieces = charted(&plan);
    let walled: BTreeSet<u32> = pieces.iter().flat_map(|(_, p)| p.shape.cells()).collect();
    assert_eq!(walled, line.iter().copied().collect(), "every cell a ghost");
    // The gate's runs stand over a 4-layer passage.
    for (_, p) in &pieces {
        if let Shape::Rampart { cell, base, .. } = p.shape
            && gate.contains(&cell)
        {
            assert!(base >= GROUND + 4, "the gate's passage is open");
        }
    }
}

/// `player/building-planner`, "A closed wall without a gate": "No way in",
/// and an open wall needs none.
#[test]
fn a_closed_wall_without_a_gate_has_no_way_in() {
    let mut plan = closed("stone-wall", &ring(18.0));
    plan.gate = None;
    let line = trace(&plan);
    let flat = |_: u32| Some(GROUND);
    let refused = check(&plan, &tun(), &line, &flat, &|_| false).unwrap_err();
    assert_eq!(refused.0, WallRefusal::NoWayIn);
    assert_eq!(refused.0.key(), "wall.refused.no_way_in");
    let mut open = WallPlan::new("stone-wall");
    open.drive(key(0.0, 0.0));
    open.drive(key(30.0, 0.0));
    let line = trace(&open);
    assert_eq!(check(&open, &tun(), &line, &flat, &|_| false), Ok(()));
}

/// Design 15: driving a stake on the first of three or more closes the
/// ring; a closed ring takes no more, and a stake never goes twice.
#[test]
fn a_stake_on_the_first_closes_the_ring() {
    let s = ring(18.0);
    let mut plan = WallPlan::new("palisade");
    assert_eq!(plan.drive(s[0]), Driven::Added);
    assert_eq!(plan.drive(s[1]), Driven::Added);
    assert_eq!(plan.drive(s[0]), Driven::Refused, "two stakes do not close");
    assert_eq!(plan.drive(s[2]), Driven::Added);
    assert_eq!(plan.drive(s[1]), Driven::Refused);
    assert_eq!(plan.drive(s[0]), Driven::Closed);
    assert!(plan.closed);
    assert_eq!(plan.drive(s[3]), Driven::Refused);
}

/// Design 15: a step of more than `max_footing` layers between two runs is
/// "Too steep for a wall"; the walk steps with the ground below that.
#[test]
fn a_step_of_more_than_max_footing_is_too_steep_for_a_wall() {
    let mut plan = WallPlan::new("stone-wall");
    plan.drive(key(0.0, 0.0));
    plan.drive(key(40.0, 0.0));
    let line = trace(&plan);
    let t = tun();
    let step = |by: u16| {
        let cut = line[line.len() / 2];
        let line = line.clone();
        move |c: u32| {
            let i = line.iter().position(|&x| x == c)?;
            let j = line.iter().position(|&x| x == cut)?;
            Some(if i >= j { GROUND + by } else { GROUND })
        }
    };
    assert_eq!(
        check(&plan, &t, &line, &step(t.max_footing), &|_| false),
        Ok(())
    );
    let refused = check(&plan, &t, &line, &step(t.max_footing + 1), &|_| false).unwrap_err();
    assert_eq!(refused.0, WallRefusal::Steep);
    assert_eq!(refused.0.key(), "wall.refused.steep");
    assert_eq!(
        refused.1,
        vec![line[line.len() / 2]],
        "the step's high side"
    );
    // The walk steps with the ground.
    let stepped = with_ground(&plan, &line, &step(2));
    let pieces = charted(&stepped);
    let walk = |c: u32| {
        pieces
            .iter()
            .filter_map(|(_, p)| match p.shape {
                Shape::Rampart { cell, top, .. } if cell == c => Some(top),
                _ => None,
            })
            .max()
    };
    assert_eq!(walk(line[0]), Some(GROUND + 5));
    assert_eq!(walk(line[line.len() - 1]), Some(GROUND + 7));
}

/// Design 15: no wall longer than `max_wall_cells`, and none that crosses
/// itself.
#[test]
fn a_wall_is_never_too_long_and_never_crosses_itself() {
    let t = tun();
    let mut long = WallPlan::new("palisade");
    long.drive(key(-140.0, 0.0));
    long.drive(key(140.0, 0.0));
    let line = trace(&long);
    assert!(line.len() > t.walls.max_wall_cells);
    let flat = |_: u32| Some(GROUND);
    assert_eq!(
        check(&long, &t, &line, &flat, &|_| false).unwrap_err().0,
        WallRefusal::TooLong
    );
    let mut bow = WallPlan::new("palisade");
    for s in [
        key(0.0, 0.0),
        key(20.0, 0.0),
        key(10.0, 10.0),
        key(10.0, -10.0),
    ] {
        bow.drive(s);
    }
    let line = trace(&bow);
    assert_eq!(
        check(&bow, &t, &line, &flat, &|_| false).unwrap_err().0,
        WallRefusal::Crosses
    );
    assert_eq!(WallRefusal::TooLong.key(), "wall.refused.too_long");
}

/// Design 15: on a preset with towers, a tower at every turn and every
/// `tower_every` cells of a straight run; the player can add or take one
/// away; never on the gate. Presets without towers have none.
#[test]
fn towers_stand_at_every_turn_and_every_eight_cells() {
    let p = presets();
    let t = tun().walls;
    assert_eq!(t.tower_every, 8);
    let mut open = WallPlan::new("stone-wall-towers");
    open.drive(key(0.0, 0.0));
    open.drive(key(55.0, 0.0));
    let line = trace(&open);
    assert!(line.len() > 17);
    let preset = p.wall("stone-wall-towers").unwrap();
    let got = towers(&open, preset, &t, &line);
    let mut want: BTreeSet<u32> = [line[0], line[line.len() - 1]].into();
    let mut at = 8;
    while at + 4 < line.len() {
        want.insert(line[at]);
        at += 8;
    }
    assert_eq!(got, want);
    assert!(towers(&open, p.wall("stone-wall").unwrap(), &t, &line).is_empty());
    // Added, taken away, and never on the gate.
    open.towers_added.insert(line[3]);
    open.towers_removed.insert(line[8]);
    open.gate = Some(line[0]);
    let got = towers(&open, preset, &t, &line);
    assert!(got.contains(&line[3]) && !got.contains(&line[8]));
    assert!(
        !got.contains(&line[0]) && !got.contains(&line[1]),
        "the gate"
    );
    // A closed ring: one at each of its six turns.
    let ring6 = closed("stone-wall-towers", &ring(18.0));
    let line = trace(&ring6);
    let got = towers(&ring6, preset, &t, &line);
    let gate: BTreeSet<u32> = gate_cells(&ring6, &line).unwrap().into();
    for s in &ring6.stakes {
        assert_eq!(got.contains(s), !gate.contains(s), "a tower at every turn");
    }
}

/// Design 17: the three presets as drawn. A palisade is a bank and its
/// logs, no walk; a stone wall four courses to a walk at 5, merlons only on
/// its walk and only outward; with towers, the walk at 8 and a tower of the
/// `tower` kit at each turn.
#[test]
fn the_three_wall_presets_are_cut_as_drawn() {
    let p = presets();
    assert_eq!(
        p.walls.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
        ["palisade", "stone-wall", "stone-wall-towers"]
    );
    for w in &p.walls {
        w.validate().unwrap();
    }
    let stakes = ring(18.0);
    let line = trace(&closed("palisade", &stakes));
    let plain = line
        .iter()
        .copied()
        .find(|c| {
            !gate_cells(&closed("palisade", &stakes), &line)
                .unwrap()
                .contains(c)
        })
        .unwrap();
    let of = |plan: &WallPlan, c: u32| -> Vec<Piece> {
        charted(plan)
            .into_iter()
            .map(|(_, p)| p)
            .filter(|p| p.shape.cells() == vec![c])
            .collect()
    };
    let pal = of(&closed("palisade", &stakes), plain);
    assert_eq!(pal.len(), 2);
    assert_eq!(pal[0].kit, BANK_KIT);
    assert_eq!(pal[1].kit, PALISADE_KIT);
    assert!(matches!(pal[1].shape, Shape::Rampart { top, .. } if top == GROUND + 4));
    let stone = of(&closed("stone-wall", &stakes), plain);
    let spans: Vec<(u16, u16, usize)> = stone
        .iter()
        .map(|p| match &p.shape {
            Shape::Rampart {
                base, top, merlons, ..
            } => (base - GROUND, top - GROUND, merlons.len()),
            _ => panic!("a course"),
        })
        .collect();
    assert_eq!(spans.len(), 4);
    assert_eq!(
        spans.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(),
        [(0, 1), (1, 3), (3, 4), (4, 5)]
    );
    assert!(
        spans[..3].iter().all(|s| s.2 == 0),
        "merlons on the walk only"
    );
    assert!(spans[3].2 > 0, "merlons outward");
    let cells = Cells::new(patch());
    // Outward: no merlon faces the ring's middle.
    let middle = centre(key(0.0, 0.0)).unwrap();
    if let Shape::Rampart { merlons, .. } = &stone[3].shape {
        let c = centre(plain).unwrap();
        for &m in merlons {
            let n = cells.neighbours(plain)[usize::from(m)].unwrap();
            assert!(
                centre(n).unwrap().dot(middle) < c.dot(middle) + 1e-7,
                "a merlon toward the middle"
            );
        }
    }
    let towered = closed("stone-wall-towers", &stakes);
    let all = charted(&towered);
    let towers_cut: Vec<&Piece> = all
        .iter()
        .map(|(_, p)| p)
        .filter(|p| matches!(p.shape, Shape::Tower { .. }))
        .collect();
    assert!(towers_cut.len() >= 5);
    for t in towers_cut {
        assert_eq!(t.kit, TOWER_KIT);
        assert!(matches!(t.shape, Shape::Tower { base, top, .. } if top - base == 10));
    }
    assert!(all.iter().any(|(_, p)| matches!(
        p.shape,
        Shape::Rampart { top, .. } if top == GROUND + 8
    )));
}

/// Design 16: a wall is built piece by piece by build mode's own rules, in
/// courses along its whole length: every course of every cell can be placed
/// once those under it stand, and none before.
#[test]
fn a_wall_is_built_course_by_course_by_the_building_rules() {
    let cells = Cells::new(patch());
    let flat = |_: u32| Some(GROUND);
    let site = Site {
        cells: &cells,
        ground: &flat,
    };
    for preset in ["palisade", "stone-wall", "stone-wall-towers"] {
        let plan = closed(preset, &ring(18.0));
        let pieces: Vec<Piece> = charted(&plan).into_iter().map(|(_, p)| p).collect();
        let order = placing_order(&site, &[], &pieces).expect("buildable");
        assert_eq!(order.len(), pieces.len(), "{preset}");
        // The charted order is a building order already.
        let mut so_far = Vec::new();
        for p in &pieces {
            assert!(
                crate::building::rules::can_place(&site, &so_far, p).is_ok(),
                "{preset}: {p:?} in order"
            );
            so_far.push(p.clone());
        }
        // A walk course alone is not held up.
        if let Some(top) = pieces
            .iter()
            .find(|p| matches!(p.shape, Shape::Rampart { base, .. } if base > GROUND + 4))
        {
            assert!(crate::building::rules::can_place(&site, &[], top).is_err());
        }
    }
}

/// `player/building-planner`, "A stake moved half built": the runs still on
/// the line keep what is built, the new cells are ghosts, and the built runs
/// off the line are marked for removal, giving their goods back when taken
/// down.
#[test]
fn a_stake_moved_half_built_marks_the_runs_left_off_the_line() {
    let p = presets();
    let t = tun();
    let costs = crate::building::costs::CostTable::shipped();
    let cells = Cells::new(patch());
    let plan = closed("stone-wall", &ring(18.0));
    let body = site_body(plan.clone(), "blueprint.preset.stone-wall");
    // Built to half height: the first two courses everywhere.
    let all: Vec<Piece> = site_pieces(&body, &p, &t, &cells)
        .unwrap()
        .into_iter()
        .map(|(_, p)| p)
        .collect();
    let standing: BTreeMap<u64, Piece> = all
        .iter()
        .filter(|p| matches!(p.shape, Shape::Rampart { top, .. } if top <= GROUND + 3))
        .map(|p| (p.id(), p.clone()))
        .collect();
    assert!(!standing.is_empty());
    let mut moved = plan.clone();
    // The stake across the ring from the gate, two cells in.
    moved.stakes[3] = key(-18.0 + 5.7, 0.0);
    let (after, d) = change(
        &body,
        &moved,
        &p,
        &t,
        &cells,
        &|_| Some(GROUND),
        &standing,
        &costs,
    )
    .unwrap();
    let old_line: BTreeSet<u32> = trace(&plan).into_iter().collect();
    let new_line: BTreeSet<u32> = trace(&moved).into_iter().collect();
    assert!(!new_line.is_subset(&old_line), "the line moved");
    for p in &d.unchanged {
        assert!(new_line.contains(&p.shape.cells()[0]));
    }
    // Built pieces still on the line stay built and are not marked.
    for (id, p) in &standing {
        let c = p.shape.cells()[0];
        if new_line.contains(&c) && old_line.contains(&c) {
            assert!(!after.marked.contains_key(id), "kept {c}");
        }
    }
    // Built runs off the line are marked; new cells are ghosts.
    let off: Vec<&Piece> = standing
        .values()
        .filter(|p| !new_line.contains(&p.shape.cells()[0]))
        .collect();
    assert!(!off.is_empty());
    for p in &off {
        assert!(after.marked.contains_key(&p.id()));
    }
    assert!(
        d.new
            .iter()
            .any(|p| !old_line.contains(&p.shape.cells()[0]))
    );
    assert!(
        d.refund.get("stone").copied().unwrap_or(0) > 0,
        "goods back"
    );
    assert_eq!(after.wall.as_ref().unwrap().stakes, moved.stakes);
}

/// Design 17: every wall and well piece has its cost, and every good is one
/// the game makes.
#[test]
fn every_wall_and_well_piece_has_a_cost() {
    let p = presets();
    let t = tun();
    let costs = crate::building::costs::CostTable::shipped();
    costs.validate().unwrap();
    let cells = Cells::new(patch());
    for w in &p.walls {
        let plan = closed(&w.id, &ring(18.0));
        let pieces = charted(&plan);
        let bill = costs
            .bill(pieces.iter().map(|(_, p)| p), t.cost_scale)
            .unwrap();
        assert!(!bill.is_empty(), "{}", w.id);
    }
    let well = crate::building::well::WellPlan {
        preset: "well".into(),
        cell: key(0.0, 0.0),
        ground: GROUND,
    };
    let mut body = site_body(WallPlan::default(), "x");
    body.wall = None;
    body.well = Some(well);
    let bill = costs
        .bill(
            site_pieces(&body, &p, &t, &cells)
                .unwrap()
                .iter()
                .map(|(_, p)| p),
            t.cost_scale,
        )
        .unwrap();
    // Laid in cement since townsfolk design 41b.
    assert_eq!(bill.get("stone"), Some(&7));
    assert_eq!(bill.get("crushed-stone"), Some(&2));
    assert_eq!(bill.get("cement"), Some(&2));
    assert_eq!(bill.get("log"), Some(&2));
    assert_eq!(bill.get("rope"), Some(&1));
    assert_eq!(bill.get("bucket"), Some(&1));
}

/// `player/building-planner`, "Beside the world's wall": a player's stone
/// run is cut by the world's own masonry cut, so its solids are a world wall
/// cell's of the same height; two runs side by side draw no side between
/// them.
#[test]
fn a_players_run_is_cut_as_the_worlds_masonry() {
    use crate::settlement::chart::chart_reach;
    use crate::settlement::pieces::cut_masonry;
    use crate::settlement::{MasonryCell, MasonryMaterial};
    let patch = patch();
    let cells = Cells::new(patch);
    let at = 0usize;
    let k = patch.keys[at];
    let chart = chart_reach(patch, (0, 0), at, 0, &[(0, 0)].into());
    let ground_m = layer_altitude(usize::from(GROUND));
    let top_m = layer_altitude(usize::from(GROUND + 5));
    let world_cell = MasonryCell {
        c: 0,
        r: 0,
        from: 0,
        to: 5,
        merlons: vec![2],
    };
    let mut meshes = Default::default();
    let world = cut_masonry(
        &mut meshes,
        &|_| 2.0,
        patch,
        &chart,
        &world_cell,
        &|_| None,
        RADIUS,
        ground_m,
        ground_m,
        top_m,
        &MasonryMaterial::default(),
    )
    .unwrap();
    let side = chart.side(0, 0, 2).unwrap() as u8;
    // The run in four courses, merged as built.
    let courses: Vec<Piece> = [
        (0, 1, vec![]),
        (1, 3, vec![]),
        (3, 4, vec![]),
        (4, 5, vec![side]),
    ]
    .into_iter()
    .map(|(b, t, m)| Piece::new(RAMPART_KIT, Shape::rampart(k, GROUND + b, GROUND + t, m)))
    .collect();
    let refs: Vec<&Piece> = courses.iter().collect();
    let kits = crate::building::tests::kits();
    let mine = cut(&cells, k, &refs, &kits, &|_| 2.0, RADIUS).unwrap();
    let world_of = |frame: &crate::settlement::pieces::Frame,
                    s: &crate::settlement::pieces::Solid| {
        let mut pts: Vec<[i64; 3]> = s
            .outline
            .iter()
            .flat_map(|p| [s.y0, s.y1].map(|y| frame.world(Vec3::new(p.x, y, p.y))))
            .map(|w| {
                [
                    (w.x * 100.0).round() as i64,
                    (w.y * 100.0).round() as i64,
                    (w.z * 100.0).round() as i64,
                ]
            })
            .collect();
        pts.sort_unstable();
        pts
    };
    let a: Vec<_> = world
        .solids
        .iter()
        .map(|s| world_of(&world.frame, s))
        .collect();
    let b: Vec<_> = mine
        .solids
        .solids
        .iter()
        .map(|s| world_of(&mine.solids.frame, s))
        .collect();
    assert_eq!(a.len(), 3, "the column and two merlons");
    assert_eq!(b.len(), 3);
    // Each of the world's solids is one of the run's, to the centimetre.
    let near = |p: &[i64; 3], q: &[i64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() <= 2);
    for s in &a {
        assert!(
            b.iter()
                .any(|t| s.iter().all(|p| t.iter().any(|q| near(p, q)))),
            "the same solids as the world's wall cell"
        );
    }
    // Two runs side by side: no side drawn between them.
    let n = cells.neighbours(k)[0].unwrap();
    let pair: Vec<Piece> = [k, n]
        .iter()
        .map(|&c| Piece::new(RAMPART_KIT, Shape::rampart(c, GROUND, GROUND + 5, vec![])))
        .collect();
    let faces = |pieces: &[Piece]| {
        let refs: Vec<&Piece> = pieces.iter().collect();
        let c = cut(&cells, k, &refs, &kits, &|_| 2.0, RADIUS).unwrap();
        c.meshes.get("rubble").map_or(0, |m| m.positions.len())
    };
    assert_eq!(
        faces(&pair),
        faces(&pair[..1]) * 2 - 2 * 6,
        "the shared side"
    );
}

/// Design 14: a tower is the `tower` kit's, with a doorway and a floor onto
/// each walk that meets it; a palisade's logs are baked props along the
/// line, solid where they stand; a well's windlass is a prop too.
#[test]
fn towers_logs_and_windlass_are_cut_and_placed() {
    let cells = Cells::new(patch());
    let kits = crate::building::tests::kits();
    let plan = closed("stone-wall-towers", &ring(18.0));
    let pieces: Vec<Piece> = charted(&plan).into_iter().map(|(_, p)| p).collect();
    let tower = pieces
        .iter()
        .find(|p| matches!(p.shape, Shape::Tower { .. }))
        .unwrap()
        .clone();
    let tc = tower.shape.cells()[0];
    let near: Vec<&Piece> = pieces
        .iter()
        .filter(|p| {
            let c = p.shape.cells()[0];
            c == tc || neighbours(tc).contains(&c)
        })
        .collect();
    let c = cut(&cells, tc, &near, &kits, &|_| 2.0, RADIUS).unwrap();
    assert!(c.meshes.contains_key("slate"), "the cone");
    assert!(c.meshes.contains_key("stone"), "the tower kit's walls");
    let walk = layer_altitude(usize::from(GROUND + 8));
    let floor = c.solids.surfaces.iter().any(|s| match s {
        crate::settlement::pieces::Surface::Floor { top, .. } => {
            let w = c.solids.frame.world(Vec3::new(0.0, *top, 0.0)).length() - RADIUS;
            (w - walk).abs() < 0.3
        }
        _ => false,
    });
    assert!(floor, "a floor across at the walk");
    let pal = closed("palisade", &ring(18.0));
    let logs: Vec<Piece> = charted(&pal)
        .into_iter()
        .map(|(_, p)| p)
        .filter(|p| p.kit == PALISADE_KIT)
        .collect();
    let refs: Vec<&Piece> = logs.iter().take(3).collect();
    let anchor = refs[0].shape.cells()[0];
    let c = cut(&cells, anchor, &refs, &kits, &|_| 2.0, RADIUS).unwrap();
    assert!(
        c.props.len() >= 3 * 8,
        "logs 0.32 m apart: {}",
        c.props.len()
    );
    assert!(
        c.props
            .iter()
            .all(|p| crate::building::cut::PALISADE_LOGS.contains(&p.model))
    );
    assert!(!c.solids.solids.is_empty());
    assert!(!c.meshes.contains_key("bark"), "no log built in code");
    let well = crate::building::well::windlass(anchor, GROUND);
    let c = cut(&cells, anchor, &[&well], &kits, &|_| 2.0, RADIUS).unwrap();
    assert_eq!(c.props.len(), 1);
    assert_eq!(c.props[0].model, crate::building::cut::WINDLASS);
}

/// `player/building-planner`, "An old site": a save's house site from
/// before town walls reads with no wall plan and is unchanged; a wall site
/// round-trips with its plan.
#[test]
fn an_old_site_reads_with_no_wall_plan_and_unchanged() {
    // A `building-site` record's body as this build's last release wrote
    // it: no `wall`, no `well`.
    let old = r#"(name:"blueprint.preset.cottage",preset:Some(("cottage",Standard)),plan:(kit:"timber",roof:Gable,storeys:[[(0,0),(1,0)]],edges:{},stairs:[],lanterns:[],slots:[]),chart:(origin:1234,turn:2,base:150),marked:{},scaffold:[],cleared:false)"#;
    let record = crate::records::Record {
        kind: crate::building::site::SITE_RECORD.into(),
        id: 1,
        schema: crate::building::site::SITE_SCHEMA,
        body: old.into(),
    };
    let body: SiteBody = record.read().expect("an old site reads");
    assert_eq!(body.wall, None);
    assert_eq!(body.well, None);
    assert_eq!(body.preset, Some(("cottage".into(), Size::Standard)));
    // Written back, it is the same bytes: nothing new rides on it.
    assert_eq!(site_record(1, &body).body, old);
    let mut records = crate::records::Records::default();
    let wall = site_body(
        closed("stone-wall", &ring(18.0)),
        "blueprint.preset.stone-wall",
    );
    records.put(site_record(1, &body));
    records.put(site_record(2, &wall));
    let back = sites(&records);
    assert_eq!(back[&1], body);
    assert_eq!(back[&2], wall);
}
