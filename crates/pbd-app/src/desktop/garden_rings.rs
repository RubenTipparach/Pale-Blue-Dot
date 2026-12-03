//! Solaria's garden rings drawn (`intro-cutscene` design 26): twelve
//! stations on edge round the garden world, only while it is the live
//! planet, from `pbd_core::garden_ring`.
//!
//! - The deck is the game's cells on a cylinder band, meshed off the main
//!   thread in 19 arcs of 28 cells; each arc carries the lamps over it as
//!   night-only room lights. Solaria's orchard tree (the baked `orchard.glb`
//!   through `tree_kit`) and the baked `electric_lamp` are scattered on it,
//!   merged into the arc's meshes.
//! - The hull, glazing, hub and spokes are swept from the D-section.
//! - Far off a station is one cheap mesh (shared by all twelve); the
//!   nearest within `full_within_m` is drawn in full.
//! - All of it is lit as the terrain is (`LitByField`, `LitLikeTerrain`);
//!   the hull's windows glow only while the station is in Solaria's shadow.
//!
//! Where: in the cutscene, on a circle laid through where the camera comes
//! down past `orbit_m` (the nearest station `pass_m` round from it), in the
//! visited world's frame; on a `--generator` launch of Solaria, on the
//! equator's circle. Turned by the world clock, two turns a game day.
//! Nothing here is saved.

use super::farm::cutout;
use super::regrow_view::tile_image;
use bevy::asset::RenderAssetUsages;
use bevy::math::{DQuat, DVec3};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_app::field_light::{Faded, InOrbit, LitByField, LitLikeTerrain, RoomLights};
use pbd_core::garden_ring::{self as ring, Buf, Deck, DeckMat, HullMat, Spec, Thing};
use pbd_core::settlement::pieces::{LightKind, RoomLight};
use pbd_core::tree_kit::{self, Species};
use std::sync::Arc;

const POWER_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");

/// Cells round the ring in one arc of the deck's meshes.
const SECTION_CELLS: u32 = 28;
/// The lamp's light, over its foot, m (the baked lamp is 2.26 m tall).
const LAMP_LIGHT_M: f32 = 2.1;
/// An orchard tree on the deck against its baked size.
const TREE_SCALE: f32 = 0.85;
/// Solaria's yellow-green on the gardens' greens (design 25), linear.
const GREEN: Color = Color::srgb(0.886, 1.0, 0.353);
/// The stations' turns set apart, radians each.
const PHASE: f64 = 0.37;
/// The full station's cross-fade with its far mesh, s.
const FADE_S: f32 = 0.6;
/// How far the far mesh's glow stands off its hull, m: seen from kilometres
/// off, so further out than the full station's 4 cm.
const FAR_GLOW_PROUD_M: f32 = 0.3;
/// The station's lamps follow its turn only where the sun stands lower than
/// this over its radial (a sine): toward and through the night.
const LAMPS_FROM_SUN_SINE: f64 = 0.3;
/// The landing whose world wears the rings, by its id.
const SOLARIA: &str = "solaria";
/// Solaria's generators are 3000 and up, under 4000.
const SOLARIA_GENERATORS: std::ops::Range<u32> = 3000..4000;

/// A part of a deck arc's meshes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Deck(DeckMat),
    Bark,
    Leaf,
    Lamp,
}

/// One arc of the deck, meshed.
struct Section {
    parts: Vec<(Part, Buf)>,
    /// Its lamps' lights, station frame.
    lamps: Vec<Vec3>,
}

/// Everything meshed off the main thread.
struct Bufs {
    sections: Vec<Section>,
    hull: Vec<(HullMat, Buf)>,
    hub: Vec<(HullMat, Buf)>,
    far: Buf,
    /// The far mesh's lit windows (design 28): its hull again, a little
    /// proud, for the unlit additive glow.
    far_glow: Buf,
}

/// The stations drawn.
struct Built {
    /// Each station's root (place and spin), its far mesh under it, and the
    /// far mesh's windows' glow (shown while that station is in the shadow).
    roots: Vec<(Entity, Entity, Entity)>,
    /// The full station's root, shown at the nearest.
    near: Entity,
    /// The deck's arc meshes with their lamps, and the hull's meshes.
    lit: Vec<(Entity, Vec<Vec3>)>,
    /// The windows' glow over the hull, shown by night (the field-lit
    /// material draws no emissive map, so the lit windows are their own
    /// unlit, additive layer).
    glow: Vec<Entity>,
    night: bool,
    /// The station the full one stands at, and where its lights were packed.
    near_at: Option<usize>,
    /// How far the full station has faded in over its far mesh, 0..1: a
    /// cross-fade of [`FADE_S`] each way, never a cut (`detail-fade`).
    weight: f32,
    lights_at: Option<(usize, DVec3, f64)>,
}

#[derive(Resource, Default)]
pub struct GardenRings {
    spec: Option<Arc<Spec>>,
    making: Option<std::thread::JoinHandle<Bufs>>,
    built: Option<Built>,
    /// The cutscene's circle, system frame, for its voyage.
    circle: Option<(usize, Vec<(DVec3, DQuat)>)>,
}

/// Mesh the station: the deck's arcs with their trees and lamps, the hull,
/// the hub and the far mesh. Pure, for a thread.
fn make(spec: &Spec) -> Bufs {
    let began = std::time::Instant::now();
    let deck = Deck::lay(spec);
    let trees: Vec<Vec<tree_kit::TreeVertex>> = (0..tree_kit::VARIANTS)
        .map(|v| tree_kit::build(Species::Orchard, v).vertices)
        .collect();
    let bark_of: Vec<usize> = (0..tree_kit::VARIANTS)
        .map(|v| tree_kit::build(Species::Orchard, v).bark)
        .collect();
    let lamp = pbd_app::models::read_glb(POWER_PROPS)
        .ok()
        .and_then(|m| m.into_iter().find(|m| m.name == "electric_lamp"));
    let n = spec.cells_round;
    let sections = (0..n.div_ceil(SECTION_CELLS))
        .map(|s| {
            let (i0, i1) = (s * SECTION_CELLS, ((s + 1) * SECTION_CELLS).min(n));
            let mut parts: Vec<(Part, Buf)> = ring::mesh_deck(spec, &deck, i0, i1)
                .into_iter()
                .map(|(m, b)| (Part::Deck(m), b))
                .collect();
            let (mut bark, mut leaf, mut lamps_buf) =
                (Buf::default(), Buf::default(), Buf::default());
            let mut lamps = Vec::new();
            for &(i, _, thing, at) in &deck.things {
                if i < i0 || i >= i1 {
                    continue;
                }
                // the deck's frame at the foot: up toward the axis, x round, z across
                let foot = spec.warp(at[0], at[1], at[2]);
                let up = spec.deck_up(at[0]);
                let round = spec.deck_forward(at[0]);
                let turn =
                    DQuat::from_mat3(&bevy::math::DMat3::from_cols(round, up, round.cross(up)))
                        .as_quat();
                let place = |b: &mut Buf, p: [f32; 3], nrm: [f32; 3], uv: [f32; 2], s: f32| {
                    let at = foot.as_vec3() + turn * (Vec3::from(p) * s);
                    b.positions.push(at.to_array());
                    b.normals.push((turn * Vec3::from(nrm)).to_array());
                    b.uvs.push(uv);
                    b.colours.push([1.0; 4]);
                    b.indices.push(b.positions.len() as u32 - 1);
                };
                match thing {
                    Thing::Tree(v) => {
                        let verts = &trees[v as usize];
                        let split = bark_of[v as usize];
                        // a turn of its own about the deck's up, so no two read alike
                        let yaw = Quat::from_rotation_y(i as f32 * 2.399 + at[2] as f32);
                        for (k, tv) in verts.iter().enumerate() {
                            let b = if k < split { &mut bark } else { &mut leaf };
                            let p = yaw * Vec3::from(tv.position);
                            let nrm = yaw * Vec3::from(tv.normal);
                            place(b, p.to_array(), nrm.to_array(), tv.uv, TREE_SCALE);
                        }
                    }
                    Thing::Lamp => {
                        if let Some(m) = &lamp {
                            for &ix in &m.indices {
                                let k = ix as usize;
                                place(&mut lamps_buf, m.positions[k], m.normals[k], m.uvs[k], 1.0);
                            }
                        }
                        lamps.push(foot.as_vec3() + up.as_vec3() * LAMP_LIGHT_M);
                    }
                }
            }
            for (p, b) in [
                (Part::Bark, bark),
                (Part::Leaf, leaf),
                (Part::Lamp, lamps_buf),
            ] {
                if !b.is_empty() {
                    parts.push((p, b));
                }
            }
            Section { parts, lamps }
        })
        .collect();
    let bufs = Bufs {
        sections,
        hull: spec.mesh_hull(spec.cells_round, true),
        hub: spec.mesh_hub(),
        far: spec.mesh_far(),
        far_glow: proud(
            spec.mesh_hull(ring::FAR_STEPS, false)
                .into_iter()
                .find(|(m, _)| *m == HullMat::Hull)
                .map(|(_, b)| b)
                .unwrap_or_default(),
            FAR_GLOW_PROUD_M,
        ),
    };
    info!(
        "GARDEN_RINGS meshed in {:.0} ms: {} arcs, {} trees, {} lamps",
        began.elapsed().as_secs_f64() * 1e3,
        bufs.sections.len(),
        deck.things
            .iter()
            .filter(|t| matches!(t.2, Thing::Tree(_)))
            .count(),
        deck.things.iter().filter(|t| t.2 == Thing::Lamp).count(),
    );
    bufs
}

/// A mesh pushed `by` metres out along its normals.
fn proud(mut b: Buf, by: f32) -> Buf {
    for (p, n) in b.positions.iter_mut().zip(&b.normals) {
        *p = (Vec3::from(*p) + Vec3::from(*n) * by).to_array();
    }
    b
}

fn to_mesh(b: Buf) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, b.colours)
    .with_inserted_indices(Indices::U32(b.indices))
}

/// A settlement texture's material.
fn material(
    world: &mut World,
    texture: &str,
    tint: Color,
    glow: Option<&str>,
    glass: bool,
) -> Handle<StandardMaterial> {
    let image = pbd_app::mips::load(world, format!("textures/settlement/{texture}.png"));
    let emissive = glow.map(|g| pbd_app::mips::load(world, format!("textures/settlement/{g}.png")));
    world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(image),
            emissive: if emissive.is_some() {
                LinearRgba::WHITE
            } else {
                LinearRgba::BLACK
            },
            emissive_texture: emissive,
            perceptual_roughness: if glass { 0.2 } else { 0.95 },
            reflectance: 0.1,
            alpha_mode: if glass {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            cull_mode: if glass {
                None
            } else {
                Some(bevy::render::render_resource::Face::Back)
            },
            double_sided: glass,
            ..default()
        })
}

/// Make the stations' entities from the meshes, hidden.
fn spawn(world: &mut World, spec: &Spec, bufs: Bufs) -> Built {
    let began = std::time::Instant::now();
    let mut deck_mats = std::collections::BTreeMap::new();
    for m in DeckMat::ALL {
        let tint = if m.green() { GREEN } else { Color::WHITE };
        deck_mats.insert(m, material(world, m.texture(), tint, None, false));
    }
    let tex = pbd_app::planet::tree_textures();
    let look = tree_kit::look(Species::Orchard);
    let bark_image = world
        .resource_mut::<Assets<Image>>()
        .add(tile_image(&tex, look.bark, None, false));
    let bark = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(bark_image),
            perceptual_roughness: 0.95,
            reflectance: 0.1,
            ..default()
        });
    let leaf = look.leaf.map(|l| {
        let image = world.resource_mut::<Assets<Image>>().add(tile_image(
            &tex,
            l,
            Some(look.mask),
            look.olive,
        ));
        world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(cutout(image))
    });
    let iron = material(world, "iron", Color::WHITE, None, false);
    let hull_day = material(world, "ring_hull", Color::WHITE, None, false);
    let glow_image = pbd_app::mips::load(world, "textures/settlement/ring_hull_glow.png".into());
    let hull_glow = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(glow_image),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
    let glass = material(world, "ring_glass", Color::WHITE, None, true);
    let far_mat = hull_day.clone();
    let hidden = (Transform::default(), Visibility::Hidden);
    let add = |world: &mut World, parent: Entity, buf: Buf, mat: Handle<StandardMaterial>| {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(to_mesh(buf));
        let e = world
            .spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default()))
            .id();
        world.entity_mut(parent).add_child(e);
        e
    };
    // the full station
    let near = world
        .spawn((
            Name::new("Garden ring (full)"),
            LitByField,
            LitLikeTerrain,
            InOrbit,
            hidden,
        ))
        .id();
    let mut lit = Vec::new();
    for section in bufs.sections {
        for (part, buf) in section.parts {
            let mat = match part {
                Part::Deck(m) => deck_mats[&m].clone(),
                Part::Bark => bark.clone(),
                Part::Leaf => leaf.clone().unwrap_or_else(|| bark.clone()),
                Part::Lamp => iron.clone(),
            };
            let e = add(world, near, buf, mat);
            world.entity_mut(e).insert(RoomLights(Vec::new()));
            lit.push((e, section.lamps.clone()));
        }
    }
    let mut glow = Vec::new();
    for (part, buf) in bufs.hull.into_iter().chain(bufs.hub) {
        let mat = match part {
            HullMat::Hull => hull_day.clone(),
            HullMat::Glass => glass.clone(),
            HullMat::Iron => iron.clone(),
        };
        if part == HullMat::Hull {
            // the lit windows a few centimetres proud of the hull, along its normals
            let e = add(world, near, proud(buf.clone(), 0.04), hull_glow.clone());
            world.entity_mut(e).insert(Visibility::Hidden);
            glow.push(e);
        }
        add(world, near, buf, mat);
    }
    // the far stations, one shared mesh
    let far_mesh = world.resource_mut::<Assets<Mesh>>().add(to_mesh(bufs.far));
    let far_glow_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(to_mesh(bufs.far_glow));
    let roots = (0..spec.count)
        .map(|k| {
            let root = world
                .spawn((
                    Name::new(format!("Garden ring {k}")),
                    LitByField,
                    LitLikeTerrain,
                    InOrbit,
                    hidden,
                ))
                .id();
            let far = world
                .spawn((
                    Mesh3d(far_mesh.clone()),
                    MeshMaterial3d(far_mat.clone()),
                    Transform::default(),
                ))
                .id();
            world.entity_mut(root).add_child(far);
            let glow = world
                .spawn((
                    Mesh3d(far_glow_mesh.clone()),
                    MeshMaterial3d(hull_glow.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            world.entity_mut(root).add_child(glow);
            (root, far, glow)
        })
        .collect();
    info!(
        "GARDEN_RINGS spawned in {:.0} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    Built {
        roots,
        near,
        lit,
        glow,
        night: false,
        near_at: None,
        weight: 0.0,
        lights_at: None,
    }
}

/// Where the stations stand this frame.
struct Places {
    /// Each station's place, planet frame, and its turn before the spin.
    at: Vec<(DVec3, DQuat)>,
    /// The black hold's stand-in in front of the camera.
    warming: bool,
    /// The clock the spin reads, s: the world's, or in the cutscene (which
    /// holds the world's) the held hour plus the seconds into the voyage, so
    /// the wheels turn while it plays at the same rate (design 28).
    spin_s: f64,
}

/// Where each station stands this frame (see [`Places`]).
fn places(world: &mut World, spec: &Spec) -> Option<Places> {
    let clock_s = world
        .get_resource::<pbd_app::sky::Sun>()
        .map_or(0.0, |s| s.clock.seconds);
    let intro = world.get_resource::<super::intro::IntroCutscene>()?;
    if intro.driving() {
        let now = world.get_resource::<super::intro::IntroNow>()?.0?;
        let voyage = intro.voyage()?.clone();
        let k = voyage.landings.iter().position(|l| l.id == SOLARIA)?;
        let warming = intro.state == super::intro::IntroState::Warming;
        if warming {
            // the black hold: one stands in front of the camera, unseen, so its
            // pipelines are compiled before play
            let physics = world.resource::<pbd_app::PhysicsFrame>().0.origin;
            let render = world
                .resource::<pbd_app::planet::PlanetRenderFrame>()
                .origin;
            let cam = now.cam_render.as_dvec3() + physics + render;
            let ahead = (now.cam_rot * Vec3::NEG_Z).as_dvec3();
            let at = cam + ahead * 600.0;
            let turn = DQuat::from_rotation_arc(DVec3::Y, ahead);
            return Some(Places {
                at: vec![(at, turn)],
                warming: true,
                spin_s: clock_s,
            });
        }
        if now.visit != Some(k) {
            return None;
        }
        let frame = intro.live.visit?;
        let mut rings = world.resource_mut::<GardenRings>();
        if rings.circle.as_ref().is_none_or(|(c, _)| *c != k) {
            let (at, crossed) = spec.cutscene_stations(&voyage, k);
            if let Some(v) = crossed {
                info!(
                    "GARDEN_RINGS laid: the camera comes down past {:.0} m {v:.2} s into the voyage",
                    spec.orbit_m
                );
            }
            rings.circle = Some((k, at));
        }
        let circle = &rings.circle.as_ref().expect("laid").1;
        return Some(Places {
            at: circle
                .iter()
                .map(|(p, t)| (frame.planet(*p), frame.turn * *t))
                .collect(),
            warming: false,
            spin_s: clock_s + now.v,
        });
    }
    if !SOLARIA_GENERATORS.contains(&pbd_app::planet::generator_version()) {
        return None;
    }
    Some(Places {
        at: spec.stations(DVec3::ZERO, DVec3::X, DVec3::NEG_Z),
        warming: false,
        spin_s: clock_s,
    })
}

/// The active 3D camera's render place.
fn camera(world: &mut World) -> Option<Vec3> {
    let mut q = world.query_filtered::<(&Camera, &Transform), With<Camera3d>>();
    q.iter(world)
        .find(|(c, _)| c.is_active)
        .map(|(_, t)| t.translation)
}

/// Each frame: mesh the station once (on a thread, from the first frame the
/// cutscene plans a visit to Solaria or Solaria is live), place the twelve,
/// stand the full one at the nearest, and light it.
pub fn sync(world: &mut World) {
    if !world.contains_resource::<GardenRings>() {
        world.init_resource::<GardenRings>();
    }
    let spec = world
        .resource_mut::<GardenRings>()
        .spec
        .get_or_insert_with(|| Arc::new(Spec::shipped()))
        .clone();
    let places = places(world, &spec);
    let wanted = places.is_some()
        || world
            .get_resource::<super::intro::IntroCutscene>()
            .is_some_and(|i| {
                i.driving()
                    && i.voyage()
                        .is_some_and(|v| v.landings.iter().any(|l| l.id == SOLARIA))
            });
    // mesh it once, off the main thread
    {
        let mut rings = world.resource_mut::<GardenRings>();
        if wanted && rings.built.is_none() && rings.making.is_none() {
            let s = spec.clone();
            rings.making = Some(
                std::thread::Builder::new()
                    .name("garden_rings".into())
                    .spawn(move || make(&s))
                    .expect("the garden rings' thread"),
            );
        }
    }
    let finished = world
        .resource::<GardenRings>()
        .making
        .as_ref()
        .is_some_and(|t| t.is_finished());
    if finished {
        let thread = world
            .resource_mut::<GardenRings>()
            .making
            .take()
            .expect("a thread");
        let bufs = match thread.join() {
            Ok(b) => b,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let built = spawn(world, &spec, bufs);
        world.resource_mut::<GardenRings>().built = Some(built);
    }
    let Some(mut built) = world.resource_mut::<GardenRings>().built.take() else {
        return;
    };
    place(world, &spec, &mut built, places);
    world.resource_mut::<GardenRings>().built = Some(built);
}

/// MEASUREMENT (`intro-cutscene` design 26's stills): `PBD_RINGS_VIEW=
/// <orbit|close|inside>,<day|night>` on a `--generator` launch of Solaria
/// holds the camera on the rings: the whole ring of them from 26 km, one
/// from 560 m outside with the planet through its spokes, or on its path
/// looking along the deck; by day on a station in the sun, by night on one
/// in Solaria's shadow. Where the camera is: eye, forward, up, planet frame.
fn still_view(spec: &Spec, at: &[(DVec3, DQuat)], sun: DVec3) -> Option<(DVec3, DVec3, DVec3)> {
    let spec_env = std::env::var("PBD_RINGS_VIEW").ok()?;
    let mut parts = spec_env.split(',');
    let (view, time) = (parts.next()?.trim(), parts.next().unwrap_or("day").trim());
    let night = time == "night";
    // by day one with the sun 50 degrees off its axis, so its walls and deck
    // take the light across them (on the axis it grazes all of them)
    let score = |q: &(DVec3, DQuat)| {
        let c = q.0.normalize().dot(sun);
        if night { -c } else { -(c - 0.64).abs() }
    };
    let pick = at.iter().max_by(|a, b| score(a).total_cmp(&score(b)))?;
    let (p, t) = *pick;
    let out = p.normalize();
    match view {
        "orbit" => {
            let normal = at
                .get(1)
                .map_or(DVec3::Y, |q| at[0].0.cross(q.0).normalize());
            let side = if night { -sun } else { sun };
            let flat = (side - normal * side.dot(normal)).normalize_or(out);
            let eye = (flat * 0.75 + normal * 0.6).normalize() * 26_000.0;
            Some((eye, -eye.normalize(), normal))
        }
        "close" => {
            let across = out.any_orthonormal_vector();
            let eye = p + out * 560.0 + across * 140.0;
            Some((eye, (p - eye).normalize(), across.cross(out).normalize()))
        }
        // three-quarters on from beside the wheel: its rim, the hull's
        // walls and the gardens through the glazing
        "side" => {
            let across = (t * DVec3::X).normalize();
            let eye = p + across * 420.0 + out * 260.0 - (t * DVec3::Z) * 300.0;
            Some((eye, (p - eye).normalize(), out))
        }
        "inside" => {
            let x = pbd_core::garden_ring::CELL_M * 30.0;
            let z = pbd_core::garden_ring::row_m();
            let eye = p + t * spec.warp(x, 1.7, z);
            let up = t * spec.deck_up(x);
            let ahead = t * spec.deck_forward(x);
            let look = (ahead * 0.2f64.cos() + up * 0.2f64.sin()).normalize();
            Some((eye, look, up))
        }
        _ => None,
    }
}

/// Whether a station at `p` (planet frame) is in the planet's shadow.
fn in_shadow(p: DVec3, sun: DVec3) -> bool {
    let along = p.dot(sun);
    along < 0.0 && (p - sun * along).length() < f64::from(pbd_app::planet::planet_radius())
}

fn set_shown(world: &mut World, e: Entity, on: bool) {
    let want = if on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Some(mut v) = world.get_mut::<Visibility>(e)
        && *v != want
    {
        *v = want;
    }
}

fn place(world: &mut World, spec: &Spec, built: &mut Built, places: Option<Places>) {
    let Some(Places {
        at: places,
        warming,
        spin_s: seconds,
    }) = places
    else {
        for &(root, _, _) in &built.roots {
            set_shown(world, root, false);
        }
        set_shown(world, built.near, false);
        built.near_at = None;
        return;
    };
    let physics = world.resource::<pbd_app::PhysicsFrame>().0.origin;
    let render = world
        .resource::<pbd_app::planet::PlanetRenderFrame>()
        .origin;
    let to_render = |p: DVec3| (p - physics - render).as_vec3();
    let sun = world
        .get_resource::<pbd_app::sky::Sun>()
        .map_or(DVec3::Y, |s| s.direction().as_dvec3());
    // each station's place and turn now
    let at: Vec<(DVec3, DQuat)> = places
        .iter()
        .enumerate()
        .map(|(k, (p, t))| {
            (
                *p,
                ring::spun(*t, spec.spin_angle(seconds, k as f64 * PHASE)),
            )
        })
        .collect();
    if !warming && let Some(view) = still_view(spec, &at, sun) {
        // a clean still: the HUD and the readout put away
        let mut ui = world.query_filtered::<&mut Visibility, (With<Node>, Without<ChildOf>)>();
        for mut v in ui.iter_mut(world) {
            *v = Visibility::Hidden;
        }
        let mut q = world.query_filtered::<(&Camera, &mut Transform), With<Camera3d>>();
        for (c, mut tr) in q.iter_mut(world) {
            if c.is_active {
                *tr = Transform::from_translation(to_render(view.0))
                    .looking_to(view.1.as_vec3(), view.2.as_vec3());
            }
        }
    }
    let eye = camera(world).unwrap_or(Vec3::ZERO);
    let nearest = at
        .iter()
        .enumerate()
        .map(|(k, (p, _))| (k, to_render(*p).distance(eye)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| warming || f64::from(*d) < spec.full_within_m)
        .map(|(k, _)| k);
    // the full station cross-fades with the far mesh where it stands: out
    // from the one it leaves, then in at the next
    let step = world
        .get_resource::<Time>()
        .map_or(1.0, |t| t.delta_secs() / FADE_S);
    if warming {
        built.near_at = nearest;
        built.weight = 1.0;
    } else if built.near_at == nearest {
        built.weight = (built.weight + step).min(1.0);
    } else if built.near_at.is_some() && built.weight > 0.0 {
        built.weight = (built.weight - step).max(0.0);
    } else {
        built.near_at = nearest;
        built.weight = 0.0;
    }
    let weight = built.weight;
    for (k, &(root, far, far_glow)) in built.roots.iter().enumerate() {
        let on = k < at.len();
        set_shown(world, root, on);
        if !on {
            continue;
        }
        let (p, t) = at[k];
        if let Some(mut tr) = world.get_mut::<Transform>(root) {
            tr.translation = to_render(p);
            tr.rotation = t.as_quat();
        }
        let mine = built.near_at == Some(k);
        set_shown(world, far, !mine || weight < 1.0 || warming);
        let faded = if mine && !warming { weight } else { 0.0 };
        world.entity_mut(far).insert(Faded(faded));
        // its windows by night, over the far mesh while that is the one shown
        // (the glow is unlit, so it hands over at the fade's middle); in the
        // black hold, unseen, so its pipeline is compiled before play
        set_shown(
            world,
            far_glow,
            (in_shadow(p, sun) && (!mine || weight < 0.5)) || warming,
        );
    }
    let Some(k) = built.near_at else {
        set_shown(world, built.near, false);
        return;
    };
    set_shown(world, built.near, weight > 0.0);
    world.entity_mut(built.near).insert(Faded(1.0 - weight));
    let (p, t) = at[k];
    if let Some(mut tr) = world.get_mut::<Transform>(built.near) {
        tr.translation = to_render(p);
        tr.rotation = t.as_quat();
    }
    // the windows lit while the station is in Solaria's shadow, over the
    // full station once it is the one shown
    let night = (in_shadow(p, sun) && weight >= 0.5) || warming;
    if night != built.night {
        built.night = night;
        for e in built.glow.clone() {
            set_shown(world, e, night);
        }
    }
    // the lamps' lights, planet frame, packed again only when it has moved:
    // a metre round the deck as it turns (design 28: packed on every frame of
    // a turning wheel they cost the pass its frames), and only toward and
    // through the night, the only time they burn
    let angle = spec.spin_angle(seconds, k as f64 * PHASE);
    let dusk = p.normalize().dot(sun) < LAMPS_FROM_SUN_SINE;
    let moved = built.lights_at.is_none_or(|(n, q, a)| {
        n != k || q.distance(p) > 0.2 || (dusk && (a - angle).abs() * spec.deck_radius_m() > 1.0)
    });
    if moved {
        built.lights_at = Some((k, p, angle));
        let tq = t.as_quat();
        let pv = p;
        for (e, lamps) in &built.lit {
            let lights = lamps
                .iter()
                .map(|l| RoomLight {
                    kind: LightKind::Lamp,
                    at: (pv + (tq * *l).as_dvec3()).as_vec3(),
                    power: 1.3,
                    below_m: 60.0,
                    above_m: 60.0,
                })
                .collect();
            if let Some(mut r) = world.get_mut::<RoomLights>(*e) {
                r.0 = lights;
            }
        }
    }
}
