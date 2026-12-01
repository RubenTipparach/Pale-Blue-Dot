//! Early power in the world (`early-power` design 13): the host's tick, the
//! work clock a powered station's queue runs on, and the electric lamps'
//! light.
//!
//! The rules are `pbd_core::power`'s; this only gathers what they read. The
//! nodes are the power blocks an edit placed; the networks are derived from
//! them when the edits change. Each world second (`tick_s`) the host samples
//! each water mill's flow and each windmill's wind, keeps their minute
//! means, asks each appliance whether it works, and runs the core's tick;
//! the shares go out through the in-process server (`Server::publish_power`)
//! to every joined player. A joined game never runs the tick: it reads the
//! shares the host sent, on networks it derives from the same edits.
//!
//! A powered station (the electric stove, the boiler, the windmill) keeps a
//! `power-clock` record, one line when its share changes, and its queue
//! runs on that clock ([`station_now`]) in place of world time.

use crate::config::Recipes;
use crate::planet::{PLANET_RADIUS, PlanetContact, PlanetFine};
use crate::saves::WorldSave;
use bevy::math::DVec3;
use bevy::prelude::*;
use pbd_core::column;
use pbd_core::power::{
    self, Mean, NetState, Networks, Node, NodeKind, PowerSettings, Shares, WorkClock,
};
use pbd_core::records::Author;
use pbd_core::station::{HAND_RECORD_ID, STATION_KIND, StationState};
use pbd_core::terrain::Material;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// `power.ron`, read once.
pub fn settings() -> &'static PowerSettings {
    static SETTINGS: OnceLock<PowerSettings> = OnceLock::new();
    SETTINGS.get_or_init(crate::config::power_settings)
}

/// Recipe seconds a world second at full share for a powered station's
/// block, or `None` for a block that runs on world time.
pub fn station_speed(material: Material, s: &PowerSettings) -> Option<f64> {
    match material {
        Material::Windmill => Some(1.0),
        // `early-automation` A3: the saw bench's recipe time is its own,
        // its draw `automation.ron`'s.
        Material::SawBench => Some(1.0),
        m => power::appliance_code(m)
            .filter(|_| pbd_core::station::station_of(m).is_some())
            .and_then(|code| s.appliance(code))
            .map(|a| a.speed()),
    }
}

/// The block an edit placed at `(cell, layer)`.
pub fn material_at(save: &WorldSave, cell: u32, layer: u16) -> Option<Material> {
    save.edits
        .for_cell(cell)
        .iter()
        .find(|&&(l, _)| l == layer)
        .map(|&(_, m)| m)
}

/// The clock station `id`'s queue runs on at world second `now_s`: its work
/// clock for a powered station, world time for every other.
pub fn station_now(save: &WorldSave, id: u64, now_s: f64) -> f64 {
    if id == HAND_RECORD_ID {
        return now_s;
    }
    let (cell, layer) = ((id >> 16) as u32, (id & 0xffff) as u16);
    let s = settings();
    match material_at(save, cell, layer).and_then(|m| station_speed(m, s)) {
        Some(speed) => power::work_clock(&save.records, id).at(now_s, s.full(), speed),
        None => now_s,
    }
}

/// The world author a station's work clock is written under.
fn clock_author(id: u64) -> Author {
    Author::World {
        process: "power".into(),
        kind: power::CLOCK_KIND.into(),
        id,
    }
}

/// The power as it stands: the nodes, their networks and the shares.
#[derive(Resource, Default)]
pub struct PowerNow {
    /// The edits' revision and the world's opening the nodes were read at.
    seen: Option<(u64, u64)>,
    pub nodes: Vec<Node>,
    pub networks: Networks,
    /// Each network's share, as published (the host) or as sent (a guest).
    pub shares: Shares,
    /// Each network's supply and demand at the last tick (the host only).
    pub states: BTreeMap<u64, NetState>,
    /// Each windmill's wind share, in steps, by node id.
    pub windmills: BTreeMap<u64, u8>,
    /// What each water mill made at the last tick, kW (the host only).
    pub supply: BTreeMap<u64, f32>,
    flow: BTreeMap<u64, Mean>,
    wind: BTreeMap<u64, Mean>,
    next_s: Option<f64>,
    /// The switches open now (`early-automation` A7): levers set off and
    /// daylight switches by day. Derived, never saved.
    pub open: std::collections::BTreeSet<u64>,
    /// Each daylight switch's state at the last tick, for its hysteresis.
    daylight: BTreeMap<u64, bool>,
    /// What the infrastructure tree's watch has counted this opening.
    pub watch: pbd_core::missions::infrastructure::events::PowerWatch,
    /// The missions' events since they were last raised
    /// (`infrastructure-missions` 3.5): the tick fills it, the automation's
    /// [`crate::automation::raise_events`] empties it.
    pub happened: Vec<pbd_core::missions::Happened>,
}

impl PowerNow {
    /// Read the nodes again and rebuild the networks when the edits moved.
    pub fn refresh(&mut self, save: &WorldSave) -> bool {
        let seen = (save.edits.revision(), save.serial());
        if self.seen == Some(seen) {
            return false;
        }
        self.seen = Some(seen);
        self.nodes = power::nodes_of(&save.edits);
        self.rebuild();
        true
    }

    /// The networks again, with the switches open now.
    fn rebuild(&mut self) {
        self.networks = power::networks_with(
            &self.nodes,
            &settings().line,
            pbd_core::roads::neighbours,
            &self.open,
        );
    }

    /// Open the switches the levers and the sun say (`early-automation`
    /// A7), rebuilding the networks when that changed.
    pub fn set_switches(&mut self, save: &WorldSave, clock: pbd_core::daylight::Clock) -> bool {
        let before = std::mem::take(&mut self.daylight);
        let mut was = before.clone();
        let open = crate::automation::open_switches(save, &self.nodes, clock, &mut was);
        // Lamps lit at dusk by a daylight switch (`infrastructure-missions`
        // 3.6).
        self.happened
            .extend(pbd_core::missions::infrastructure::events::dusk(
                &before, &was,
            ));
        self.daylight = was;
        if open == self.open {
            return false;
        }
        self.open = open;
        self.rebuild();
        true
    }

    /// The share a node runs at now: its network's, its own wind for a
    /// windmill, none off any network.
    pub fn share_of(&self, node: u64) -> u8 {
        if let Some(&s) = self.windmills.get(&node) {
            return s;
        }
        power::node_share(&self.networks, &self.shares, node)
    }

    /// A node's network state, the host's.
    pub fn state_of(&self, node: u64) -> Option<NetState> {
        self.networks
            .network(node)
            .and_then(|n| self.states.get(&n).copied())
    }
}

/// Where a cell's layer is, planet-centred (a query, never stored).
fn at_layer(cell: u32, layer: u16, up_m: f32) -> Option<DVec3> {
    let d = pbd_core::cell_key::key_direction(cell)?
        .as_dvec3()
        .normalize();
    Some(d * f64::from(PLANET_RADIUS + column::layer_altitude(usize::from(layer)) + up_m))
}

/// The surface flow beside a water mill, m/s: the fastest fresh water in its
/// cell or a neighbour's at its layer or the one under. `None` with no
/// moving water there.
pub fn flow_at(contact: &PlanetContact, cell: u32, layer: u16) -> Option<f32> {
    let mut cells = vec![cell];
    cells.extend(pbd_core::roads::neighbours(cell));
    let mut best: Option<f32> = None;
    for c in cells {
        for l in [layer, layer.saturating_sub(1)] {
            let Some(point) = at_layer(c, l, 0.5) else {
                continue;
            };
            if let Some(fresh) = crate::vehicles::fresh_water(contact, point) {
                let v = fresh.current.length() as f32;
                best = Some(best.map_or(v, |b| b.max(v)));
            }
        }
    }
    best
}

/// The 10 m wind at a windmill, m/s.
fn wind_at(
    air: &crate::atmosphere::Air,
    weather: &crate::config::WeatherSettings,
    cell: u32,
    layer: u16,
    now_s: f64,
) -> f32 {
    let Some(point) = at_layer(cell, layer, 10.0) else {
        return 0.0;
    };
    let direction = point.normalize().as_vec3();
    let sample = air.now.sample(direction);
    let here = pbd_core::wind::AirHere {
        wind: sample.wind,
        upper: sample.upper,
        rain_mmh: sample.rain_rate * 3600.0,
        over_land: true,
    };
    pbd_core::wind::wind_at(&weather.gusts, &here, point.as_vec3(), 10.0, now_s).length()
}

/// Each world second: the networks, the supply and demand, the shares, the
/// powered stations' clocks and the lamps' light. The host decides; a
/// joined game reads what it was sent.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut now: ResMut<PowerNow>,
    mut save: ResMut<WorldSave>,
    sun: Option<Res<crate::sky::Sun>>,
    contact: Option<ResMut<PlanetContact>>,
    fine: Option<ResMut<PlanetFine>>,
    air: Option<Res<crate::atmosphere::Air>>,
    weather: Option<Res<crate::config::WeatherSettings>>,
    recipes: Option<Res<Recipes>>,
    automation: Option<Res<crate::automation::AutomationNow>>,
) {
    let Some(sun) = sun else { return };
    let s = settings();
    let now_s = sun.clock.seconds;
    let tick_s = f64::from(s.network.tick_s);
    match now.next_s {
        // The clock went back (a world reopened): start the ticks again.
        Some(next) if now_s < next && next - now_s <= tick_s => return,
        _ => {}
    }
    now.next_s = Some(now_s + tick_s);
    now.refresh(&save);
    now.set_switches(&save, sun.clock);
    watch_missions(&mut now, &save, sun.clock);
    if save.joined() {
        now.shares = save.remote_power().clone();
        now.states.clear();
    } else {
        decide(
            &mut now,
            &mut save,
            now_s,
            contact.as_deref(),
            air.as_deref(),
            weather.as_deref(),
            recipes.as_deref(),
            automation.as_deref(),
        );
    }
    if let Some(fine) = fine {
        light_lamps(&now, fine, contact);
    }
}

/// The Power branch's events from the nodes as they stand
/// (`infrastructure-missions` 3.5): a windmill or a water mill set, a pole
/// joined to a mill's line, a line strung, a sluice shut at night.
fn watch_missions(now: &mut PowerNow, save: &WorldSave, clock: pbd_core::daylight::Clock) {
    use pbd_core::missions::infrastructure::events::{PowerLook, power_seen};
    let sluice = |id: u64| power::sluice_open(&save.records, id);
    let night = |cell: u32| {
        let up = pbd_core::cell_key::key_direction(cell).unwrap_or(Vec3::Y);
        clock.is_dusk_lit(up, false)
    };
    let nodes = std::mem::take(&mut now.nodes);
    let got = power_seen(
        &mut now.watch,
        &PowerLook {
            serial: save.serial(),
            nodes: &nodes,
            networks: &now.networks,
            sluice_open: &sluice,
            night: &night,
            neighbours: &pbd_core::roads::neighbours,
        },
    );
    now.nodes = nodes;
    now.happened.extend(got);
}

/// The host's half of a tick (design 13.3): sample, decide, publish, and
/// move the powered stations' clocks.
#[allow(clippy::too_many_arguments)]
fn decide(
    now: &mut PowerNow,
    save: &mut WorldSave,
    now_s: f64,
    contact: Option<&PlanetContact>,
    air: Option<&crate::atmosphere::Air>,
    weather: Option<&crate::config::WeatherSettings>,
    recipes: Option<&Recipes>,
    automation: Option<&crate::automation::AutomationNow>,
) {
    let s = settings();
    let steps = s.full();
    let mut supply = BTreeMap::new();
    let mut loads = BTreeMap::new();
    let mut windmills = BTreeMap::new();
    let nodes = now.nodes.clone();
    for node in &nodes {
        let layer = (node.id & 0xffff) as u16;
        let material = material_at(save, node.cell, layer);
        match node.kind {
            NodeKind::Mill => {
                let flow = contact
                    .and_then(|c| flow_at(c, node.cell, layer))
                    .unwrap_or(0.0);
                let mean = now.flow.entry(node.id).or_default().push(
                    now_s,
                    flow,
                    s.water_mill.flow_mean_s,
                );
                let open = power::sluice_open(&save.records, node.id);
                supply.insert(node.id, power::mill_kw(&s.water_mill, mean, open, false));
            }
            NodeKind::Windmill => {
                let v = match (air, weather) {
                    (Some(air), Some(weather)) => wind_at(air, weather, node.cell, layer, now_s),
                    _ => 0.0,
                };
                let mean =
                    now.wind
                        .entry(node.id)
                        .or_default()
                        .push(now_s, v, s.windmill.wind_mean_s);
                windmills.insert(node.id, power::wind_steps(s, mean));
            }
            NodeKind::Appliance => {
                let hand_busy = || {
                    recipes.is_some_and(|book| {
                        save.records
                            .get(STATION_KIND, node.id)
                            .and_then(|r| r.read::<StationState>())
                            .is_some_and(|st| {
                                st.working(&book.0, station_now(save, node.id, now_s))
                            })
                    })
                };
                // `early-automation`'s loads: the saw bench, a belt's drive
                // and the fence draw by `automation.ron`.
                if let (Some(auto), Some(m)) = (automation, material)
                    && let Some(kw) =
                        crate::automation::draw_kw(auto, save, m, node.id, hand_busy())
                {
                    loads.insert(node.id, kw);
                    continue;
                }
                let Some(row) = material
                    .and_then(power::appliance_code)
                    .and_then(|c| s.appliance(c))
                else {
                    continue;
                };
                // A lamp is on while it stands (a switch is early-automation's);
                // a station while it has a job in hand.
                let working = match material.and_then(|m| station_speed(m, s)) {
                    None => true,
                    Some(_) => recipes.is_some_and(|book| {
                        save.records
                            .get(STATION_KIND, node.id)
                            .and_then(|r| r.read::<StationState>())
                            .is_some_and(|st| {
                                st.working(&book.0, station_now(save, node.id, now_s))
                            })
                    }),
                };
                loads.insert(node.id, power::draw_kw(row, working));
            }
            NodeKind::Pole | NodeKind::Switch => {}
        }
    }
    // What the water mills made, for "Make power" (`infrastructure-missions`
    // 3.5): their supply.
    let made: f32 = nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Mill)
        .filter_map(|n| supply.get(&n.id))
        .sum();
    if let Some(h) = pbd_core::missions::infrastructure::events::power_made(
        &mut now.watch,
        made,
        f64::from(s.network.tick_s),
    ) {
        now.happened.push(h);
    }
    let states = power::tick(&now.networks, &supply, &loads, s);
    let supply_kw = supply.clone();
    let shares: Shares = states.iter().map(|(k, v)| (*k, v.share)).collect();
    save.serve_power(&shares);
    now.states = states;
    now.shares = shares;
    now.windmills = windmills;
    now.supply = supply_kw;
    let live: std::collections::BTreeSet<u64> = nodes.iter().map(|n| n.id).collect();
    now.flow.retain(|k, _| live.contains(k));
    now.wind.retain(|k, _| live.contains(k));
    // Each powered station's clock: one line when its share moved.
    for node in &nodes {
        let layer = (node.id & 0xffff) as u16;
        let Some(speed) = material_at(save, node.cell, layer).and_then(|m| station_speed(m, s))
        else {
            continue;
        };
        let share = now.share_of(node.id);
        let mut clock: WorkClock = power::work_clock(&save.records, node.id);
        if clock.reshare(now_s, share, steps, speed) {
            let record = power::clock_record(node.id, &clock);
            if save.store(&clock_author(node.id), vec![record]).is_none() {
                warn!("power: the save did not take station {}'s clock", node.id);
            }
        }
    }
}

/// The electric lamps in the fine set at their shares' light (design 13.7):
/// the column tier relights only when a lamp's level moved.
fn light_lamps(
    now: &PowerNow,
    mut fine: ResMut<PlanetFine>,
    contact: Option<ResMut<PlanetContact>>,
) {
    let s = settings();
    let full = Material::ElectricLamp.emission();
    let mut want: Vec<(u32, u16, u8)> = now
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Appliance)
        .filter(|n| fine.set.finest_index_of(n.cell).is_some())
        .filter_map(|n| {
            let layer = (n.id & 0xffff) as u16;
            let level = power::lamp_level(full, now.share_of(n.id), s.full());
            (level > 0).then_some((n.cell, layer, level))
        })
        .collect();
    want.sort_unstable();
    if fine.set.columns.power() == want.as_slice() {
        return;
    }
    let mut set = (*fine.set).clone();
    set.columns.set_power(want);
    let set = Arc::new(set);
    if let Some(mut contact) = contact {
        contact.set_fine(&set);
    }
    fine.set = set;
    fine.version += 1;
}

/// What the eye on a power block reads (design 13.7): `Power 85%`, `No
/// power`, `Sluice shut` on a shut mill, `Wind 85%` or `No wind` on a
/// windmill; held with the readout key, `6.0 of 7.0 kW`.
pub fn look_line(
    now: &PowerNow,
    save: &WorldSave,
    node: &Node,
    detail: bool,
) -> pbd_core::locale::Localized {
    let s = settings();
    let pct = |share: u8| (s.fraction(share) * 100.0).round() as u32;
    match node.kind {
        NodeKind::Windmill => {
            let share = now.share_of(node.id);
            if share == 0 {
                pbd_core::locale::tr("power.no_wind")
            } else {
                pbd_core::locale::tr_with("power.wind", &[("percent", &pct(share))])
            }
        }
        _ if node.kind == NodeKind::Mill && !power::sluice_open(&save.records, node.id) => {
            pbd_core::locale::tr("power.sluice_shut")
        }
        _ => {
            if detail && let Some(state) = now.state_of(node.id) {
                let kw = |v: f32| format!("{v:.1}");
                return pbd_core::locale::tr_with(
                    "power.kw",
                    &[
                        ("supply", &kw(state.supply_kw.min(s.line.capacity_kw))),
                        ("demand", &kw(state.demand_kw)),
                    ],
                );
            }
            let share = now.share_of(node.id);
            if share == 0 {
                pbd_core::locale::tr("power.no_power")
            } else {
                pbd_core::locale::tr_with("power.share", &[("percent", &pct(share))])
            }
        }
    }
}

/// Whether a power block may be set at `(cell, layer)` (design 4, 5): a
/// windmill on a rise, a water mill on moving water; anything else, yes.
/// The rule is the core's; this reads the ground and the water for it.
pub fn may_place(
    fine: &PlanetFine,
    contact: Option<&PlanetContact>,
    material: Material,
    cell: u32,
    layer: u16,
) -> Result<(), power::Refused> {
    let s = settings();
    match material {
        Material::Windmill => {
            let top = |c: u32| {
                fine.set
                    .finest_index_of(c)
                    .and_then(|i| fine.set.columns.column(i))
                    .and_then(|col| col.surface())
                    .map(|t| t as i32)
            };
            let around: Vec<(u16, i32)> = power::within(
                cell,
                s.windmill.rise_radius_cells,
                &pbd_core::roads::neighbours,
            )
            .into_iter()
            .filter(|(c, _)| *c != cell)
            .filter_map(|(c, d)| top(c).map(|t| (d, t)))
            .collect();
            power::windmill_site(
                &s.windmill,
                i32::from(layer) - 1,
                around,
                std::iter::empty(),
            )
        }
        Material::WaterMill => {
            power::water_mill_site(&s.water_mill, contact.and_then(|c| flow_at(c, cell, layer)))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::edits::Edit;
    use pbd_core::inventory::Slots;

    fn ticked(save: WorldSave, seconds: &[f64]) -> (WorldSave, PowerNow) {
        let mut app = App::new();
        app.insert_resource(save)
            .insert_resource(crate::sky::Sun {
                clock: pbd_core::daylight::Clock::at_hour(12.0),
                running: false,
            })
            .init_resource::<PowerNow>()
            .add_systems(Update, tick);
        for &s in seconds {
            app.world_mut()
                .resource_mut::<crate::sky::Sun>()
                .clock
                .seconds = s;
            app.update();
        }
        let now = app.world_mut().remove_resource::<PowerNow>().unwrap();
        let save = app.world_mut().remove_resource::<WorldSave>().unwrap();
        (save, now)
    }

    /// CLAUDE.md, "Saved games survive every change" (`early-power` design
    /// 11, 13.8): a world from before power opens and plays with every byte
    /// of its journal and identity as they were, and writes nothing; a mill,
    /// a pole and a stove set in it come back after a restart with the
    /// sluice and the stove's clock as they were left.
    #[test]
    fn an_old_save_opens_unchanged_and_keeps_a_mill_and_a_stove() {
        let root = std::env::temp_dir().join(format!("pbd-power-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Powered", 32).unwrap();
        let identity_path = root.join(&slot.id).join(crate::saves::IDENTITY);
        let mut identity = crate::saves::format::Identity::legacy(32, 1);
        identity.tools = 1;
        std::fs::write(&identity_path, identity.to_ron()).unwrap();
        // An old build's forge queue, byte for byte.
        let line = pbd_core::records::Record {
            kind: STATION_KIND.into(),
            id: pbd_core::station::record_id(5, 150),
            schema: pbd_core::station::STATION_SCHEMA,
            body: r#"(station:"forge",jobs:[])"#.into(),
        }
        .line(&Author::Player(0));
        let log_path = root.join(&slot.id).join("edits.v1.log");
        std::fs::write(&log_path, format!("77 200 0\n{line}")).unwrap();
        let (log_before, identity_before) = (
            std::fs::read(&log_path).unwrap(),
            std::fs::read(&identity_path).unwrap(),
        );
        let save = WorldSave::open(root.clone(), slot.clone());
        let (save, now) = ticked(save, &[100.0, 101.0, 102.5, 104.0]);
        assert!(now.nodes.is_empty());
        save.drain();
        drop(save);
        assert_eq!(std::fs::read(&log_path).unwrap(), log_before, "the journal");
        assert_eq!(
            std::fs::read(&identity_path).unwrap(),
            identity_before,
            "the identity"
        );
        // Power set out: a mill, a pole beside it, a stove beside the pole.
        let mill = pbd_core::roads::nearest_key(Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
        let pole = pbd_core::roads::neighbours(mill)[0];
        let stove = *pbd_core::roads::neighbours(pole)
            .iter()
            .find(|c| **c != mill && !pbd_core::roads::neighbours(mill).contains(c))
            .unwrap();
        let mut save = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        for (cell, material) in [
            (mill, Material::WaterMill),
            (pole, Material::PowerPole),
            (stove, Material::ElectricStove),
        ] {
            assert!(save.accept(
                Edit {
                    cell,
                    layer: 151,
                    material,
                },
                None,
                &Slots::default(),
            ));
        }
        let mill_id = pbd_core::station::record_id(mill, 151);
        let stove_id = pbd_core::station::record_id(stove, 151);
        let shut = power::set_sluice(Material::WaterMill, mill, 151, false).unwrap();
        save.store(&Author::Player(0), vec![shut]).unwrap();
        let (save, now) = ticked(save, &[200.0, 201.0]);
        assert_eq!(now.nodes.len(), 3);
        assert_eq!(now.networks.ids().len(), 1, "one line");
        assert_eq!(now.share_of(stove_id), 20, "nothing draws: whole");
        let clock = power::work_clock(&save.records, stove_id);
        assert_eq!(clock.share(), 20, "the stove's clock, written once");
        save.drain();
        drop(save);
        let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        assert!(
            !power::sluice_open(&reopened.records, mill_id),
            "still shut"
        );
        assert_eq!(power::work_clock(&reopened.records, stove_id), clock);
        assert_eq!(
            reopened
                .records
                .get(STATION_KIND, pbd_core::station::record_id(5, 150))
                .unwrap()
                .body,
            r#"(station:"forge",jobs:[])"#,
            "the old queue as the old build wrote it"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The stove's queue runs on its clock; a campfire's on world time.
    #[test]
    fn a_powered_station_runs_on_its_clock() {
        let mut save = WorldSave::memory_only();
        save.edits.set(Edit {
            cell: 9,
            layer: 150,
            material: Material::ElectricStove,
        });
        save.edits.set(Edit {
            cell: 10,
            layer: 150,
            material: Material::Campfire,
        });
        let stove = pbd_core::station::record_id(9, 150);
        let fire = pbd_core::station::record_id(10, 150);
        assert_eq!(station_now(&save, fire, 500.0), 500.0);
        assert_eq!(station_now(&save, stove, 500.0), 0.0, "no power yet");
        let mut clock = WorkClock::default();
        clock.reshare(500.0, 10, 20, 1.0 / 0.6);
        save.records.put(power::clock_record(stove, &clock));
        let t = station_now(&save, stove, 506.0);
        assert!((t - 5.0).abs() < 1e-4, "half power, 0.6 of the time: {t}");
        assert_eq!(station_now(&save, HAND_RECORD_ID, 7.0), 7.0);
    }
}
