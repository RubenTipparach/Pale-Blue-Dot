//! A train's smoke, lamp and sound (`land-transport` design 29 to 31).
//!
//! All of it is drawn and heard only; no rule reads it and nothing here is
//! saved. An engine that steams puffs from its chimney: a puff with every
//! chuff while it runs, tied to the distance its wheels have turned, and a
//! slow one while it stands. The puffs are the boiler's baked smoke cards
//! (`steam_props.glb`), left where they were let go and moved by code. Its
//! lamp is one more moving light on the list a raft's lantern is in
//! (`carried_light::gather`), the post lantern's light from the one table,
//! burning from dusk to dawn while there is a fire in the firebox. Its
//! sounds are placed at the engine in the body's frame.

use super::{Rails, facing, now_s, settings};
use crate::audio::{Sfx, Where};
use crate::planet::PlanetRenderFrame;
use bevy::prelude::*;
use pbd_core::DVec3;
use pbd_core::inventory::Item;
use pbd_core::light::{Carried, carried_light};
use pbd_core::rail::train::{CarKind, CarPose};
use pbd_core::terrain::Material;
use std::collections::BTreeMap;

/// The chimney's mouth in the engine's model, m: along it and up.
const CHIMNEY: (f64, f64) = (2.2, 2.8);
/// The lamp on the smokebox door, m: along the engine and up.
const LAMP: (f64, f64) = (2.7, 1.95);
/// How far the wheels turn between chuffs, m.
pub const CHUFF_M: f64 = 0.66;
/// The most chuffs heard in a second: a fast train blurs, it does not buzz.
const CHUFFS_PER_S: f32 = 8.0;
/// Seconds between the puffs of an engine standing in steam.
const IDLE_PUFF_S: f32 = 1.6;
/// The most puffs one engine has in the air.
const PUFFS: usize = 12;
/// How long a puff takes from the chimney's mouth to gone, s.
pub const PUFF_S: f32 = 3.2;
/// How high a puff climbs in that time, m.
pub const PUFF_RISE_M: f32 = 2.4;
/// The slowest a train is heard rolling, m/s.
const ROLLING_M_S: f64 = 0.15;

/// Where a puff is in its climb, `t` from 0 at the mouth to 1 gone: how
/// high above the mouth, m, and how big, as a share of its baked metre. It
/// swells as it climbs and thins to nothing at the top, so it never
/// appears or vanishes whole. The boiler's smoke rises by the same rule.
pub fn puff_pose(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let swell = 0.25 + 0.75 * t;
    let thin = ((1.0 - t) / 0.3).min(1.0) * (t / 0.1).min(1.0);
    (PUFF_RISE_M * t, swell * thin)
}

/// The chimney's mouth of an engine standing at `pose`, in the body's
/// frame.
pub fn chimney(pose: &CarPose) -> DVec3 {
    pose.at + pose.forward * CHIMNEY.0 + pose.up * CHIMNEY.1
}

/// The lamp of an engine standing at `pose`, in the body's frame.
pub fn lamp_at(pose: &CarPose) -> DVec3 {
    pose.at + pose.forward * LAMP.0 + pose.up * LAMP.1
}

/// The engine's lamp as a light: the placed post lantern's, lit from dusk
/// to dawn (`dusk`, the town lamps' switch) while the firebox has fuel.
pub fn lamp(pose: &CarPose, fire: bool, dusk: bool) -> Option<Carried> {
    let light = carried_light(Item::Block(Material::LanternPost))?;
    (fire && light.lit(dusk)).then(|| Carried {
        at: lamp_at(pose).as_vec3(),
        colour: light.colour(),
    })
}

/// How many chuffs `moved_m` of running lets go, with the distance carried
/// from one frame to the next in `carry_m`.
pub fn chuffs(carry_m: &mut f64, moved_m: f64) -> u32 {
    *carry_m += moved_m.abs();
    let n = (*carry_m / CHUFF_M).floor();
    *carry_m -= n * CHUFF_M;
    n as u32
}

/// The engine lamps burning this frame, for `carried_light::gather`.
#[derive(Resource, Clone, Default, Debug, PartialEq)]
pub struct RailLamps(pub Vec<Carried>);

/// What one engine's smoke and chuff remember between frames.
#[derive(Default)]
struct EngineFx {
    /// The train's run at the last frame, m.
    run_m: Option<f64>,
    carry_m: f64,
    since_chuff_s: f32,
    since_puff_s: f32,
}

/// A puff in the air: where it was let go in the body's frame, which way
/// is up there, and how long ago.
#[derive(Component)]
pub struct Puff {
    engine: u64,
    mouth: DVec3,
    up: Vec3,
    age_s: f32,
}

/// The railway's smoke and sound between frames.
#[derive(Resource, Default)]
pub struct RailFx {
    /// Engines whose whistle was pulled since the last frame, by car.
    pub(super) whistles: Vec<u64>,
    /// Engines a shovel stroke went into since the last frame, by car.
    pub(super) shovels: Vec<u64>,
    engines: BTreeMap<u64, EngineFx>,
    cards: Option<Vec<Handle<Mesh>>>,
}

static STEAM_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/steam_props.glb");

/// The boiler's baked smoke cards, loaded once.
fn cards(world: &mut World) -> Vec<Handle<Mesh>> {
    if let Some(cards) = world.resource::<RailFx>().cards.clone() {
        return cards;
    }
    let baked = crate::models::read_glb(STEAM_PROPS)
        .map_err(|e| warn!("rail: steam_props.glb: {e}"))
        .unwrap_or_default();
    let mut cards = Vec::new();
    if world.get_resource::<Assets<Mesh>>().is_some() {
        for mesh in baked.iter().filter(|m| m.name.starts_with("steam_smoke_")) {
            cards.push(world.resource_mut::<Assets<Mesh>>().add(mesh.to_mesh()));
        }
    }
    world.resource_mut::<RailFx>().cards = Some(cards.clone());
    cards
}

/// One engine this frame.
struct Seen {
    car: u64,
    pose: CarPose,
    run_m: f64,
    speed: f64,
    steaming: bool,
    fire: bool,
}

/// Smoke, lamp and sound for every engine, each frame.
pub fn run(world: &mut World) {
    if world.resource::<Rails>().loaded.is_none() {
        return;
    }
    let dt = world.get_resource::<Time>().map_or(0.0, |t| t.delta_secs());
    let s = settings();
    let now = now_s(world);
    let dusk = world
        .get_resource::<crate::planet::lod::DuskLamps>()
        .is_some_and(|d| d.lit);
    let mut rolling: Vec<(u64, DVec3, f64)> = Vec::new();
    let seen: Vec<Seen> = {
        let rails = world.resource::<Rails>();
        let mut seen = Vec::new();
        for r in rails.trains.values() {
            let Some(laid) = rails.tracks.get(&r.train.track) else {
                continue;
            };
            let t = &r.train;
            if t.speed.abs() >= ROLLING_M_S && !t.cars.is_empty() {
                let mid = t.pose(t.cars.len() / 2, &laid.line, s);
                rolling.push((t.id, mid.at, t.speed.abs()));
            }
            for (i, car) in t.cars.iter().enumerate() {
                if car.kind != CarKind::TankEngine {
                    continue;
                }
                let tender = car.tender.unwrap_or_default();
                seen.push(Seen {
                    car: car.id,
                    pose: t.pose(i, &laid.line, s),
                    run_m: t.run_m,
                    speed: t.speed,
                    steaming: tender.steaming(now),
                    fire: tender.left(now).0 > 0.0,
                });
            }
        }
        seen
    };
    // The lamps.
    let lamps: Vec<Carried> = seen
        .iter()
        .filter_map(|e| lamp(&e.pose, e.fire, dusk))
        .collect();
    if let Some(mut out) = world.get_resource_mut::<RailLamps>()
        && out.0 != lamps
    {
        out.0 = lamps;
    }
    // Chuffs and puffs.
    let (whistles, shovels) = {
        let mut fx = world.resource_mut::<RailFx>();
        fx.engines
            .retain(|car, _| seen.iter().any(|e| e.car == *car));
        (
            std::mem::take(&mut fx.whistles),
            std::mem::take(&mut fx.shovels),
        )
    };
    let mut sounds: Vec<(&'static str, DVec3, f32)> = Vec::new();
    let mut born: Vec<(u64, DVec3, DVec3, DVec3)> = Vec::new();
    for e in &seen {
        let mut fx = world.resource_mut::<RailFx>();
        let state = fx.engines.entry(e.car).or_default();
        let moved = state.run_m.map_or(0.0, |was| e.run_m - was);
        state.run_m = Some(e.run_m);
        state.since_chuff_s += dt;
        state.since_puff_s += dt;
        if !e.steaming {
            state.carry_m = 0.0;
            continue;
        }
        let mut puff = false;
        if chuffs(&mut state.carry_m, moved) > 0 && state.since_chuff_s >= 1.0 / CHUFFS_PER_S {
            state.since_chuff_s = 0.0;
            // A faster train chuffs a little higher.
            let rate = (0.9 + e.speed.abs() as f32 * 0.03).min(1.3);
            sounds.push(("train_chuff", e.pose.at, rate));
            puff = true;
        } else if e.speed.abs() < ROLLING_M_S && state.since_puff_s >= IDLE_PUFF_S {
            puff = true;
        }
        if puff {
            state.since_puff_s = 0.0;
            born.push((e.car, chimney(&e.pose), e.pose.forward, e.pose.up));
        }
    }
    for car in whistles {
        if let Some(e) = seen.iter().find(|e| e.car == car) {
            sounds.push(("train_whistle", e.pose.at, 1.0));
        }
    }
    for car in shovels {
        if let Some(e) = seen.iter().find(|e| e.car == car) {
            sounds.push(("shovel_coal", e.pose.at, 1.0));
        }
    }
    if let Some(mut sfx) = world.get_resource_mut::<Sfx>() {
        for (cue, at, rate) in sounds {
            sfx.play_with(cue, Where::At(at.as_vec3()), 0.0, rate);
        }
        for (train, at, speed) in rolling {
            let rate = (0.7 + speed as f32 * 0.05).min(1.4);
            sfx.keep(
                ("train_wheels", train),
                "train_wheels",
                Where::At(at.as_vec3()),
                0.0,
                rate,
            );
        }
    }
    puffs(world, dt, born);
}

/// Age the puffs in the air, let the new ones go and place them all.
fn puffs(world: &mut World, dt: f32, born: Vec<(u64, DVec3, DVec3, DVec3)>) {
    let Some(frame) = world.get_resource::<PlanetRenderFrame>().copied() else {
        return;
    };
    let mut gone = Vec::new();
    let mut count: BTreeMap<u64, usize> = BTreeMap::new();
    let mut query = world.query::<(Entity, &mut Puff, &mut Transform)>();
    for (entity, mut puff, mut transform) in query.iter_mut(world) {
        puff.age_s += dt;
        let t = puff.age_s / PUFF_S;
        if t >= 1.0 {
            gone.push(entity);
            continue;
        }
        *count.entry(puff.engine).or_default() += 1;
        let (rise, size) = puff_pose(t);
        transform.translation = (frame.center + puff.mouth).as_vec3() + puff.up * rise;
        transform.scale = Vec3::splat(size);
    }
    for entity in gone {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    if born.is_empty() {
        return;
    }
    let Some(smoke) = world
        .get_resource::<crate::wildfire::fx::Looks>()
        .map(|l| l.smoke.clone())
    else {
        return;
    };
    let cards = cards(world);
    if cards.is_empty() {
        return;
    }
    for (k, (engine, mouth, forward, up)) in born.into_iter().enumerate() {
        let had = count.entry(engine).or_default();
        if *had >= PUFFS {
            continue;
        }
        *had += 1;
        let card = cards[(*had + k) % cards.len()].clone();
        world.spawn((
            Name::new("Engine smoke"),
            Mesh3d(card),
            MeshMaterial3d(smoke.clone()),
            Transform::from_translation((frame.center + mouth).as_vec3())
                .with_rotation(facing(forward, up))
                .with_scale(Vec3::ZERO),
            Puff {
                engine,
                mouth,
                up: up.as_vec3(),
                age_s: 0.0,
            },
        ));
    }
}
