//! The M23 page's numbers, reproduced from `ships.ron`'s presets: each
//! value below is what `docs/mockups/drydock.html`'s `hydro` and `checks`
//! give for the same preset.

use super::checks::{Check, Verdict, check};
use super::float::{float, samples};
use super::hydro::solve;
use super::*;
use crate::sea::{COMPONENTS, Component, LocalSea};
use crate::vehicle::body::RigidBody;
use crate::vehicle::hull::Water;
use glam::{DQuat, DVec3, Vec3};

fn config() -> ShipConfig {
    ShipConfig::shipped().expect("ships.ron is valid")
}

fn preset(id: &str) -> ShipDesign {
    config()
        .preset(id)
        .unwrap_or_else(|| panic!("no preset {id}"))
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} against the page's {b}");
}

#[test]
fn the_shipped_block_set_is_valid_and_names_every_block_once() {
    let c = config();
    assert_eq!(c.blocks.len(), Block::ALL.len());
    assert_eq!(c.presets.len(), 8);
    assert_eq!(c.kind(Block::Keel), BlockKind::Solid);
    assert_eq!(c.by_glyph('E'), Some(Block::Helm));
}

#[test]
fn a_ship_cell_is_a_ground_cell() {
    // CLAUDE.md, "Hex size is fixed": 2.833 m flat to flat, 1 m a layer.
    let a = ShipCell::new(0, 0, 0);
    let b = a.around();
    for n in b {
        let d = ((n.x() - a.x()).powi(2) + (n.z() - a.z()).powi(2)).sqrt();
        close(d, 2.833, 1e-9, "centre to centre");
    }
    close(CELL_AREA, 6.95, 0.01, "plan area");
}

#[test]
fn every_preset_floats_where_the_page_floats_it() {
    // (preset, mass t, waterline, GM, freeboard, sail m^2, reach m/s, top m/s)
    let page = [
        ("launch", 20.93, 0.2260, 17.9879, 1.774, 0.0, 0.0, 2.035),
        ("sloop", 38.72, 0.4529, 5.4676, 2.5471, 147.316, 5.978, 0.0),
        ("steam", 90.28, 1.2124, 5.7626, 3.7876, 0.0, 0.0, 5.955),
        ("oil", 83.7, 1.1099, 7.4423, 3.8901, 0.0, 0.0, 6.608),
        ("fission", 180.93, 1.5499, 3.193, 4.4501, 0.0, 0.0, 10.36),
        ("battery", 72.93, 1.1017, 7.4832, 3.8983, 0.0, 0.0, 7.582),
        ("trader", 79.15, 1.2163, 5.1699, 3.7837, 90.656, 2.467, 0.0),
        (
            "threemaster",
            143.8,
            1.3917,
            2.3984,
            4.6083,
            215.308,
            4.704,
            0.0,
        ),
    ];
    let c = config();
    for (id, mass, d, gm, fb, sa, reach, top) in page {
        let s = solve(&c, &preset(id));
        assert!(!s.sinks, "{id} sinks");
        close(s.mass_t, mass, 1e-6, &format!("{id} mass"));
        close(s.waterline, d, 1e-3, &format!("{id} waterline"));
        close(s.draft_m, d, 1e-3, &format!("{id} draft"));
        close(s.gm, gm, 1e-3, &format!("{id} GM"));
        close(s.freeboard_m, fb, 1e-3, &format!("{id} freeboard"));
        close(s.sail_area_m2, sa, 1e-2, &format!("{id} sail area"));
        close(s.reach_speed, reach, 1e-2, &format!("{id} reach speed"));
        close(s.top_speed, top, 1e-2, &format!("{id} top speed"));
    }
}

#[test]
fn the_page_counts_holds_berths_power_and_levels_the_same() {
    let c = config();
    let steam = solve(&c, &preset("steam"));
    assert_eq!(steam.shaft_kw, 400.0);
    close(steam.endurance_h, 16.666_666, 1e-3, "steam hours");
    assert_eq!(steam.berths, 24);
    close(steam.hold_m3, 69.506, 1e-2, "steam hold");
    assert_eq!(steam.level, 3);
    assert_eq!(steam.compartments, 2);
    let fission = solve(&c, &preset("fission"));
    assert_eq!(fission.shaft_kw, 4000.0);
    assert_eq!(fission.endurance_h, 200.0);
    assert_eq!(fission.rows, 5);
    let sloop = solve(&c, &preset("sloop"));
    assert_eq!(sloop.level, 2);
    assert_eq!(sloop.main_deck, 2);
    let launch = solve(&c, &preset("launch"));
    assert!(launch.endurance_h.is_infinite(), "oars have no fuel limit");
    assert_eq!(launch.level, 1);
}

#[test]
fn every_preset_passes_its_checks_and_walks_gangway_to_helm() {
    // The places a walker reaches from the gangway, from the page.
    let reach = [
        ("launch", 13),
        ("sloop", 16),
        ("steam", 29),
        ("oil", 34),
        ("fission", 66),
        ("battery", 29),
        ("trader", 26),
        ("threemaster", 60),
    ];
    let c = config();
    for (id, places) in reach {
        let d = preset(id);
        let r = check(&c, &d, &solve(&c, &d));
        let failing: Vec<_> = r.failing().collect();
        assert!(r.passes(), "{id} fails {failing:?}");
        assert!(r.walk.ok, "{id}: the helm is not reached");
        assert_eq!(r.walk.reach.len(), places, "{id} places to stand");
    }
    // The page warns of one cramped hold on the sloop and the freighter.
    for id in ["sloop", "fission"] {
        let d = preset(id);
        let r = check(&c, &d, &solve(&c, &d));
        assert!(r.has(&Check::Cramped { count: 1 }), "{id}");
    }
}

fn failing(d: &ShipDesign) -> Vec<Check> {
    let c = config();
    check(&c, d, &solve(&c, d)).failing().cloned().collect()
}

#[test]
fn a_one_cell_wide_hull_is_refused() {
    let mut d = ShipDesign::default();
    for q in 0..4 {
        d.cells.insert(ShipCell::new(q, 0, 0), Block::Hull);
    }
    assert!(failing(&d).contains(&Check::TooNarrow));
}

#[test]
fn an_unreachable_helm_is_refused() {
    // The sloop with its hatch and every way down to the helm's deck walled:
    // lift the helm onto a deck of its own, two layers up, with no ladder.
    let mut d = preset("sloop");
    let helm = *d.cells.iter().find(|(_, b)| **b == Block::Helm).unwrap().0;
    d.cells.remove(&helm);
    d.cells.insert(helm.up(1), Block::Deck);
    d.cells.insert(helm.up(2), Block::Deck);
    d.cells.insert(helm.up(3), Block::Helm);
    let f = failing(&d);
    assert!(f.contains(&Check::HelmUnreachable), "{f:?}");
}

#[test]
fn a_top_heavy_design_capsizes_with_its_gm() {
    // Ballast hung high on a mast over the sloop's deck.
    let mut d = preset("sloop");
    for layer in 4..=9 {
        for q in [2, 3] {
            d.cells.insert(ShipCell::new(q, -1, layer), Block::Ballast);
            d.cells.insert(ShipCell::new(q, 1, layer), Block::Ballast);
        }
    }
    let c = config();
    let s = solve(&c, &d);
    let f = failing(&d);
    assert!(
        f.iter().any(
            |x| matches!(x, Check::Capsizes { gm } if *gm < 0.0 && (*gm - s.gm).abs() < 1e-12)
        ) || f.iter().any(|x| matches!(x, Check::Sinks { .. })),
        "{f:?}, GM {}",
        s.gm
    );
}

#[test]
fn the_other_checks_each_fail_on_their_own_fault() {
    let without = |id: &str, b: Block| {
        let mut d = preset(id);
        d.cells.retain(|_, x| *x != b);
        d
    };
    assert!(failing(&without("sloop", Block::Helm)).contains(&Check::NoHelm));
    assert!(failing(&without("sloop", Block::Rudder)).contains(&Check::NoRudder));
    assert!(failing(&without("sloop", Block::Gangway)).contains(&Check::NoGangway));
    assert!(failing(&without("steam", Block::CoalBunker)).contains(&Check::NoCoal));
    assert!(failing(&without("steam", Block::Turbine)).contains(&Check::NoTurbine));
    assert!(failing(&without("steam", Block::Propeller)).contains(&Check::NoPropeller));
    assert!(failing(&without("steam", Block::Funnel)).contains(&Check::NoFunnel));
    assert!(failing(&without("oil", Block::OilTank)).contains(&Check::NoOil));
    assert!(failing(&without("battery", Block::Battery)).contains(&Check::NoBattery));
    // A mast stepped on a hold, not the keel.
    let mut d = preset("sloop");
    let foot = *d
        .cells
        .iter()
        .filter(|(_, b)| **b == Block::Mast)
        .map(|(c, _)| c)
        .min_by_key(|c| c.layer)
        .unwrap();
    d.cells.insert(foot.up(-1), Block::Hold);
    assert!(failing(&d).iter().any(|x| matches!(
        x,
        Check::MastNotStepped {
            under: Some(Block::Hold),
            ..
        }
    )));
    // A loose cell off the side.
    let mut d = preset("sloop");
    d.cells.insert(ShipCell::new(40, 0, 0), Block::Hull);
    assert!(failing(&d).contains(&Check::Loose { count: 1 }));
    // A sail with no mast on its layer.
    let mut d = preset("sloop");
    d.cells.insert(ShipCell::new(0, 0, 5), Block::Sail);
    assert!(
        failing(&d)
            .iter()
            .any(|x| matches!(x, Check::SailsUnhung { .. }))
    );
    // An unshielded reactor side.
    let mut d = preset("fission");
    let shield = *d
        .cells
        .iter()
        .find(|(_, b)| **b == Block::Shielding)
        .unwrap()
        .0;
    d.cells.remove(&shield);
    let f = failing(&d);
    assert!(
        f.iter().any(|x| matches!(x, Check::ReactorBare { .. })),
        "{f:?}"
    );
    // A rudder above the water.
    let mut d = without("launch", Block::Rudder);
    let stern = d
        .cells
        .keys()
        .copied()
        .filter(|c| c.r == 0 && c.layer == 1)
        .min_by_key(|c| c.q)
        .unwrap();
    d.cells
        .insert(ShipCell::new(stern.q - 1, 0, 1), Block::Rudder);
    assert!(failing(&d).contains(&Check::RudderDry));
}

#[test]
fn an_empty_grid_is_refused() {
    let r = check(&config(), &ShipDesign::default(), &Hydro::default());
    assert_eq!(r.results, vec![(Verdict::No, Check::Empty)]);
}

use super::hydro::Hydro;

#[test]
fn fourteen_samples_hold_a_cell_and_stay_inside_it() {
    let cell = ShipCell::new(0, 0, 0);
    let s = samples([cell]);
    assert_eq!(s.len(), 14);
    let volume: f64 = s.iter().map(|x| x.volume).sum();
    close(volume, CELL_AREA, 1e-9, "volume");
    for x in &s {
        let flat = (x.at.x.powi(2) + x.at.z.powi(2)).sqrt();
        // Inside the inscribed circle: within the cell whichever way.
        assert!(flat <= CELL_W / 2.0, "{flat}");
        assert!(x.at.y > 0.0 && x.at.y < 1.0);
    }
}

fn calm() -> LocalSea {
    LocalSea {
        normal: Vec3::Y,
        count: 0,
        components: [Component::default(); COMPONENTS],
    }
}

/// A ship dropped onto calm sea at the pole of a body: how high its centre
/// of mass stands over the sea after `seconds`, and what the solve says it
/// should be, m.
fn settle(id: &str, seconds: f64) -> (f64, f64, RigidBody) {
    let c = config();
    let d = preset(id);
    let h = solve(&c, &d);
    let samples = samples(h.buoyant.iter().copied());
    // The centre of mass and the moments of inertia, from the cells.
    let mut com = DVec3::ZERO;
    let mut mass = 0.0;
    for (&cell, &b) in &d.cells {
        let m = c.spec(b).mass_t * 1000.0;
        com += (float::cell_foot(cell) + DVec3::Y * 0.5) * m;
        mass += m;
    }
    com /= mass;
    let mut inertia = DVec3::ZERO;
    for (&cell, &b) in &d.cells {
        let m = c.spec(b).mass_t * 1000.0;
        let p = float::cell_foot(cell) + DVec3::Y * 0.5 - com;
        inertia += DVec3::new(
            p.y * p.y + p.z * p.z,
            p.x * p.x + p.z * p.z,
            p.x * p.x + p.y * p.y,
        ) * m;
    }
    inertia += DVec3::splat(mass * 0.5);
    let radius = 1200.0;
    let g = crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
    let mut body = RigidBody::new(mass, inertia);
    body.orientation = DQuat::IDENTITY;
    // Dropped from a metre above its waterline.
    body.position = DVec3::Y * (radius + com.y + 1.0);
    let sea = calm();
    let water = Water {
        sea: &sea,
        radius,
        density: SEA_DENSITY_KG,
        gravity: g,
    };
    let dt = 1.0 / 240.0;
    for _ in 0..(seconds / dt) as usize {
        let up = body.position.normalize();
        body.push_centre(-up * mass * g);
        float(&mut body, &samples, com, &water, c.heave_damping);
        body.integrate(dt);
    }
    // How far the centre of mass stands over the sea, against the solved
    // KG less the waterline: trim about the centre of flotation leaves it.
    let over = body.position.length() - radius;
    (over, h.kg - h.waterline, body)
}

const SEA_DENSITY_KG: f64 = crate::vehicle::SEA_DENSITY;

#[test]
fn a_dropped_ship_settles_at_its_solved_draft() {
    for id in ["sloop", "steam", "threemaster"] {
        let (over, solved, body) = settle(id, 30.0);
        assert!(body.is_finite(), "{id}");
        close(
            over,
            solved,
            0.1,
            &format!("{id} centre of mass over the sea"),
        );
        assert!(
            body.velocity.length() < 0.05,
            "{id} still moving {}",
            body.velocity
        );
        // Upright: the deck's up within a few degrees of the local up.
        let tilt = body.axis(DVec3::Y).angle_between(body.position.normalize());
        assert!(tilt.to_degrees() < 2.0, "{id} heels {}", tilt.to_degrees());
    }
}
