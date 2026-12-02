//! Town growth in the game (`town-growth` tasks 2, 3 and 3.4 of
//! `infrastructure-missions`): the steward steps every world town once a
//! world day by `pbd_core::town_growth`'s rules, its wants go on the town's
//! board as missions, and a stage reached is the `grow` mission's event.
//!
//! - **First met**, a world town gets its `town_life` and `town_plan`
//!   records, written by the world's creation: its stage by its kind, its
//!   people as households in its template houses. An old world's towns
//!   start where they are; nothing is relaid.
//! - **Each world day** the `town-growth` process steps every town that has
//!   a record, in site order, its `town_life` proposed through the yield
//!   set under `@wtown-growth:town_life/<site>`. It writes no cell, site or
//!   piece (G21).
//! - **Food sold** at a town's market is tallied in the player's own
//!   `town_sold` record as it is sold, so the world's step only reads it.

use crate::construction::Sites;
use crate::economy::jobs_of;
use crate::missions::{Did, Happenings};
use crate::saves::WorldSave;
use crate::towns::{Held, Towns};
use bevy::prelude::*;
use pbd_core::economy::jobs::Job;
use pbd_core::economy::values::{Group, Values};
use pbd_core::missions::Kind;
use pbd_core::records::steward::Steward;
use pbd_core::records::{Author, Proposal, Record};
use pbd_core::town_growth::{
    self as growth, Inputs, LIFE_KIND, PLAN_KIND, SCHEMA, Stage, TownLife, TownPlan, Tunables,
};
use std::collections::BTreeMap;

/// The player's tally of food sold at each town's market.
pub const SOLD_KIND: &str = "town_sold";
pub const SOLD_SCHEMA: u32 = 1;
pub const SOLD_ID: u64 = 0;

/// `assets/config/town_growth.ron`, validated.
#[derive(Resource, Clone, Debug)]
pub struct GrowthTunables(pub Tunables);

impl Default for GrowthTunables {
    fn default() -> Self {
        Self(tunables().clone())
    }
}

/// The file, read once.
pub fn tunables() -> &'static Tunables {
    static T: std::sync::OnceLock<Tunables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let path = crate::config::config_dir().join("town_growth.ron");
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Tunables::parse(&text).unwrap_or_else(|e| panic!("{e}"))
    })
}

/// The world process's author for one town.
pub fn author(site: u32) -> Author {
    Author::World {
        process: growth::PROCESS.into(),
        kind: LIFE_KIND.into(),
        id: u64::from(site),
    }
}

pub fn life_of(save: &WorldSave, site: u32) -> Option<TownLife> {
    save.records
        .get(LIFE_KIND, u64::from(site))
        .and_then(|r| r.read())
}

pub fn plan_of(save: &WorldSave, site: u32) -> Option<TownPlan> {
    save.records
        .get(PLAN_KIND, u64::from(site))
        .and_then(|r| r.read())
}

/// The food sold at each town so far.
pub fn sold_of(save: &WorldSave) -> BTreeMap<u32, f32> {
    save.records
        .get(SOLD_KIND, SOLD_ID)
        .and_then(|r| r.read())
        .unwrap_or_default()
}

/// The goods that feed a town and that the market trades, for its food
/// want.
pub fn food_codes(t: &Tunables, values: &Values) -> Vec<String> {
    t.food
        .keys()
        .filter(|c| values.get(c).is_some())
        .cloned()
        .collect()
}

/// The want missions on a town's board today, leaving out any taken or
/// handed in.
pub fn want_jobs(save: &WorldSave, site: u32, t: &Tunables, values: &Values) -> Vec<Job> {
    let Some(life) = life_of(save, site) else {
        return Vec::new();
    };
    let gone = jobs_of(save).gone();
    growth::wants_to_missions(site, &life, t, &food_codes(t, values))
        .into_iter()
        .filter(|j| !gone.contains(&j.id))
        .collect()
}

/// What a town has today: its template's share and the player's finished
/// buildings in its claim.
#[allow(clippy::too_many_arguments)]
pub fn inputs_for(
    held: &Held,
    life: &TownLife,
    plan: &TownPlan,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    sold: f32,
    t: &Tunables,
    radius_m: f32,
) -> Inputs {
    let names: Vec<String> = held
        .town
        .buildings
        .iter()
        .map(|b| b.name.to_lowercase())
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut inputs = growth::template_inputs(
        life,
        t,
        names
            .iter()
            .any(|n| t.template_inn_words.iter().any(|w| n.contains(w.as_str()))),
        names.iter().any(|n| {
            t.template_workshop_words
                .iter()
                .any(|w| n.contains(w.as_str()))
        }),
    );
    inputs.houses = growth::template_houses(&refs, t);
    inputs.sold = sold;
    let claim_m = plan.radius as f32 * growth::CELL_M;
    for (id, s) in &sites.by_id {
        if s.body.cleared {
            continue;
        }
        let Some(at) = pbd_core::cell_key::key_direction(s.body.chart.origin) else {
            continue;
        };
        if held.site.direction.angle_between(at) * radius_m > claim_m {
            continue;
        }
        if !pbd_core::building::site::progress(&s.charted, s.body.marked.len(), pieces).finished {
            continue;
        }
        let (preset, _) = pbd_core::missions::infrastructure::raised(&s.body);
        if s.body.wall.is_some() {
            inputs.walled = true;
        }
        let Some(c) = t.buildings.get(&preset) else {
            continue;
        };
        if c.beds > 0 {
            inputs.houses.push(growth::House {
                // A player's site, kept apart from the template's indices.
                id: *id | 1 << 63,
                beds: c.beds,
                template: false,
            });
        }
        inputs.jobs += c.jobs;
        inputs.well_water += c.water;
        inputs.market |= c.market;
        inputs.workshop |= c.workshop;
        inputs.inn |= c.inn;
    }
    inputs
}

/// Tally the food sold at each town's market this frame into the player's
/// `town_sold` record.
pub fn tally_sold(
    heard: Res<Happenings>,
    save: Option<ResMut<WorldSave>>,
    t: Option<Res<GrowthTunables>>,
    cfg: Option<Res<crate::economy::EconomyConfig>>,
) {
    let (Some(mut save), Some(t), Some(cfg)) = (save, t, cfg) else {
        return;
    };
    let mut sold = None::<BTreeMap<u32, f32>>;
    for h in heard.0.iter().filter(|h| h.kind == Kind::Sell) {
        let Some((site, code)) = h.what.split_once(':') else {
            continue;
        };
        let Ok(site) = site.parse::<u32>() else {
            continue;
        };
        let dish = cfg.values.get(code).is_some_and(|v| v.group == Group::Dish);
        let food = t.0.food_of(code, dish) * h.count as f32;
        if food > 0.0 {
            *sold
                .get_or_insert_with(|| sold_of(&save))
                .entry(site)
                .or_default() += food;
        }
    }
    if let Some(sold) = sold {
        let record = Record::of(SOLD_KIND, SOLD_ID, SOLD_SCHEMA, &sold);
        if save.store(&Author::Player(0), vec![record]).is_some() {
            save.note_record_kinds(&[(SOLD_KIND, SOLD_SCHEMA)]);
        }
    }
}

/// Run the town-growth process for every due world day.
#[allow(clippy::too_many_arguments)]
pub fn steward(
    sun: Option<Res<crate::sky::Sun>>,
    save: Option<ResMut<WorldSave>>,
    towns: Res<Towns>,
    sites: Option<Res<Sites>>,
    builds: Option<Res<crate::builds::Builds>>,
    t: Res<GrowthTunables>,
    mut did: MessageWriter<Did>,
    mut seen: Local<Option<(u64, u64, usize)>>,
) {
    let (Some(sun), Some(mut save)) = (sun, save) else {
        return;
    };
    let today = sun.clock.day();
    let key = (save.serial(), today, towns.held.len());
    if *seen == Some(key) || towns.held.is_empty() {
        return;
    }
    *seen = Some(key);
    let empty_sites = Sites::default();
    let sites = sites.as_deref().unwrap_or(&empty_sites);
    let empty_pieces = BTreeMap::new();
    let pieces = builds.as_deref().map_or(&empty_pieces, |b| &b.pieces);
    for h in step_towns(&mut save, &towns, sites, pieces, &t.0, today) {
        did.write(Did(h));
    }
}

/// The steward's work, for a test to call: first records for towns met for
/// the first time, then every due day stepped. The `grow` events raised.
pub fn step_towns(
    save: &mut WorldSave,
    towns: &Towns,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    t: &Tunables,
    today: u64,
) -> Vec<pbd_core::missions::Happened> {
    let radius_m = crate::planet::PLANET_RADIUS;
    let mut held: Vec<&Held> = towns.held.iter().collect();
    held.sort_by_key(|h| h.site.id);
    // First met: the world's creation writes both records.
    let mut created = Vec::new();
    for h in &held {
        let site = h.site.id;
        if life_of(save, site).is_some() {
            continue;
        }
        let names: Vec<String> = h
            .town
            .buildings
            .iter()
            .map(|b| b.name.to_lowercase())
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let houses = growth::template_houses(&refs, t);
        let people: u32 = houses.iter().map(|h| h.beds).sum::<u32>() * 2 / 3;
        let seed = pbd_core::economy::jobs::mix(save.seed() ^ u64::from(site));
        let life = growth::first_life(h.site.kind, &houses, people, today, seed, t);
        let plan = TownPlan {
            centre: u64::from(site),
            radius: growth::claim_radius(life.stage, h.town.cells.len(), t),
            plots: Vec::new(),
            streets: Vec::new(),
            growth_layout: growth::GROWTH_LAYOUT,
        };
        created.push(Record::of(LIFE_KIND, u64::from(site), SCHEMA, &life));
        created.push(Record::of(PLAN_KIND, u64::from(site), SCHEMA, &plan));
    }
    if !created.is_empty() && save.store(&Author::Creation, created).is_some() {
        save.note_record_kinds(&[(LIFE_KIND, SCHEMA), (PLAN_KIND, SCHEMA)]);
    }
    let mut steward = Steward::of(&save.records);
    let due = steward.due(growth::STEWARD, today);
    if due.is_empty() {
        return Vec::new();
    }
    let sold = sold_of(save);
    let handed = jobs_of(save).handed_in;
    let mut out = Vec::new();
    for day in due.clone() {
        for h in &held {
            let site = h.site.id;
            let (Some(mut life), Some(mut plan)) = (life_of(save, site), plan_of(save, site))
            else {
                continue;
            };
            if life.evaluated_through >= day {
                continue;
            }
            let served = growth::handed_in(site, &life, &handed);
            growth::serve(&mut life, &served);
            let inputs = inputs_for(
                h,
                &life,
                &plan,
                sites,
                pieces,
                sold.get(&site).copied().unwrap_or(0.0),
                t,
                radius_m,
            );
            let seed = pbd_core::economy::jobs::mix(save.seed() ^ u64::from(site));
            let stepped = growth::step(day, &life, &inputs, t, seed);
            let mut records = vec![Record::of(
                LIFE_KIND,
                u64::from(site),
                SCHEMA,
                &stepped.life,
            )];
            if let Some(stage) = stepped.reached {
                info!("TOWN {site} reached {stage:?}");
                out.push(pbd_core::missions::Happened::new(Kind::Grow, "stage", 1));
                // The claim grows with the stage, never shrinks.
                let r = growth::claim_radius(stage, h.town.cells.len(), t).max(plan.radius);
                if r != plan.radius {
                    plan.radius = r;
                    records.push(Record::of(PLAN_KIND, u64::from(site), SCHEMA, &plan));
                }
            }
            if let Err(why) = save.propose(
                &author(site),
                Proposal {
                    edits: Vec::new(),
                    records,
                },
            ) {
                warn!("town growth at {site} refused: {why:?}");
            }
        }
    }
    steward.stepped(growth::STEWARD, *due.end());
    let _ = save.store(
        &Author::World {
            process: growth::PROCESS.into(),
            kind: pbd_core::records::steward::STEWARD_KIND.into(),
            id: pbd_core::records::steward::STEWARD_ID,
        },
        vec![steward.record()],
    );
    save.note_record_kinds(&[(
        pbd_core::records::steward::STEWARD_KIND,
        pbd_core::records::steward::STEWARD_SCHEMA,
    )]);
    out
}

/// A town's stage, for whatever shows it.
pub fn stage_of(save: &WorldSave, site: u32) -> Option<Stage> {
    life_of(save, site).map(|l| l.stage)
}

#[cfg(test)]
mod tests;
