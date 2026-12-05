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
use crate::planet::{PlanetContact, PlanetFine, planet_radius};
use crate::saves::WorldSave;
use bevy::math::DVec3;
use bevy::prelude::*;
use pbd_core::column;
use pbd_core::power::shaft::{Piece, PieceKind, ShaftNets, ShaftState};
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

/// How station `id` (a `material` block) is driven: its own power, a
/// fitting's (`early-power`, "Fittings"), the windmill whose floor it is on,
/// or none (world time).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Driven {
    /// On its own share at this speed (a stove, a fitted grinder).
    Own(f64),
    /// On the share of the shaft network that reaches it, at this speed (a
    /// grinder or a mixer beside a shaft's end or a gearbox; design 16.2).
    Shaft(f64),
    /// On the windmill `id`'s share at this speed (a grinder on its floor).
    Floor(u64, f64),
}

impl Driven {
    pub fn speed(self) -> f64 {
        match self {
            Driven::Own(s) | Driven::Shaft(s) | Driven::Floor(_, s) => s,
        }
    }
}

/// How the station at `id` is driven now, by the records and the edits.
pub fn driven(save: &WorldSave, id: u64, material: Material) -> Option<Driven> {
    let s = settings();
    if let Some(speed) = station_speed(material, s) {
        return Some(Driven::Own(speed));
    }
    if let Some(code) =
        power::fitted_on(&save.records, id, material).and_then(|f| power::fit_code(material, f))
    {
        return s.appliance(code).map(|a| Driven::Own(a.speed()));
    }
    if matches!(material, Material::Grinder | Material::Mixer) {
        let (cell, layer) = ((id >> 16) as u32, (id & 0xffff) as u16);
        // A queue started on world time does not move onto the shaft's
        // clock under its jobs: a station joins a floor or a shaft empty.
        let clocked = save.records.get(power::CLOCK_KIND, id).is_some();
        if !clocked && !queue_empty(save, id) {
            return None;
        }
        if shaft_reaches(save, cell, layer) {
            return power::shaft::shaft_code(material)
                .and_then(|code| s.appliance(code))
                .map(|a| Driven::Shaft(a.speed()));
        }
        if material == Material::Grinder {
            return floor_of(save, cell, layer)
                .map(|w| Driven::Floor(w, f64::from(s.windmill.grinder_speed)));
        }
    }
    None
}

/// Whether a shaft's end or a gearbox meets the block at `(cell, layer)`
/// (`power::shaft::reaches`), read from the edits round it.
pub fn shaft_reaches(save: &WorldSave, cell: u32, layer: u16) -> bool {
    power::shaft::reaches(cell, layer, &pbd_core::roads::ring, &|c, l| {
        material_at(save, c, l)
    })
}

/// Whether station `id`'s queue holds no job.
pub fn queue_empty(save: &WorldSave, id: u64) -> bool {
    save.records
        .get(STATION_KIND, id)
        .and_then(|r| r.read::<StationState>())
        .is_none_or(|st| st.jobs.is_empty())
}

/// The windmill whose floor the grinder at `(cell, layer)` is on
/// (`power::on_floor`), read from the edits round it.
pub fn floor_of(save: &WorldSave, cell: u32, layer: u16) -> Option<u64> {
    let at = |c: u32, m: Material| material_at(save, c, layer) == Some(m);
    let around = pbd_core::roads::neighbours(cell);
    let windmills: Vec<Node> = around
        .iter()
        .filter(|&&c| at(c, Material::Windmill))
        .map(|&c| Node::new(c, layer, NodeKind::Windmill))
        .collect();
    if windmills.is_empty() {
        return None;
    }
    let mut grinders: Vec<(u32, u16)> = windmills
        .iter()
        .flat_map(|w| pbd_core::roads::neighbours(w.cell))
        .filter(|&c| {
            at(c, Material::Grinder)
                && power::fitted_on(
                    &save.records,
                    pbd_core::station::record_id(c, layer),
                    Material::Grinder,
                )
                .is_none()
        })
        .map(|c| (c, layer))
        .collect();
    grinders.sort_unstable();
    grinders.dedup();
    power::on_floor(
        cell,
        layer,
        &windmills,
        &grinders,
        &pbd_core::roads::neighbours,
    )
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
    match material_at(save, cell, layer).and_then(|m| driven(save, id, m)) {
        Some(d) => power::work_clock(&save.records, id).at(now_s, s.full(), d.speed()),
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
    seen: Option<(u64, u64, u64)>,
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
    /// What each appliance drew at the last tick, kW (the host only).
    pub loads: BTreeMap<u64, f32>,
    flow: BTreeMap<u64, Mean>,
    wind: BTreeMap<u64, Mean>,
    next_s: Option<f64>,
    /// The switches open now (`early-automation` A7): levers set off and
    /// daylight switches by day. Derived, never saved.
    pub open: std::collections::BTreeSet<u64>,
    /// Each daylight switch's state at the last tick, for its hysteresis.
    daylight: BTreeMap<u64, bool>,
    /// The shaft pieces, their networks and each network's state
    /// (`early-power` design 15.5): derived as the line's are, never saved.
    /// A shaft network's share is in [`PowerNow::shares`] under its own id.
    pub pieces: Vec<Piece>,
    /// Each trestle an edit placed, `(cell, layer)`: it carries nothing,
    /// and is only drawn.
    pub trestles: Vec<(u32, u16)>,
    pub shaft: ShaftNets,
    pub shaft_states: BTreeMap<u64, ShaftState>,
    /// What each source gave its shaft network at the last tick, kW.
    pub shaft_supply: BTreeMap<u64, f32>,
    /// The steam boilers steaming at the last tick, by record id
    /// (`steam-and-coal-power` design 4): the host only.
    pub steaming: std::collections::BTreeSet<u64>,
    /// Each pump house on a shaft, by its piece id: its shipyard's site.
    pub pumps: BTreeMap<u64, u64>,
    /// Each faced windmill's facing share, in steps, and where each
    /// windmill's mean wind blows (planet-local, m/s): the panel's rose.
    pub facing: BTreeMap<u64, u8>,
    pub wind_to: BTreeMap<u64, Vec3>,
    wind_east: BTreeMap<u64, Mean>,
    wind_north: BTreeMap<u64, Mean>,
    /// What the shaft networks were derived from: the nodes' key and the
    /// fine set's version.
    shaft_seen: Option<((u64, u64, u64), u64, usize)>,
    /// What the infrastructure tree's watch has counted this opening.
    pub watch: pbd_core::missions::infrastructure::events::PowerWatch,
    /// The missions' events since they were last raised
    /// (`infrastructure-missions` 3.5): the tick fills it, the automation's
    /// [`crate::automation::raise_events`] empties it.
    pub happened: Vec<pbd_core::missions::Happened>,
}

impl PowerNow {
    /// Whether appliance `node` drew at the last tick: a fitted station
    /// at work.
    pub fn drawing(&self, node: u64) -> bool {
        self.loads.get(&node).is_some_and(|kw| *kw > 0.0)
    }

    /// Read the nodes again and rebuild the networks when the edits moved.
    pub fn refresh(&mut self, save: &WorldSave) -> bool {
        let fits = save.records.of_kind(power::FIT_KIND).count() as u64;
        let seen = (save.edits.revision(), save.serial(), fits);
        if self.seen == Some(seen) {
            return false;
        }
        self.seen = Some(seen);
        self.nodes = power::nodes_of_fitted(&save.edits, &save.records);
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

    /// The share a node runs at now: its shaft network's when a shaft
    /// reaches it (a shaft wins over the line), its own wind for a
    /// windmill on none, its line's otherwise, none off any network.
    pub fn share_of(&self, node: u64) -> u8 {
        if let Some(net) = self.shaft.network(node) {
            return self.shares.get(&net).copied().unwrap_or(0);
        }
        if let Some(&s) = self.windmills.get(&node) {
            return s;
        }
        power::node_share(&self.networks, &self.shares, node)
    }

    /// The share a windmill's sails turn at: its wind times its facing,
    /// whatever its shafts are asked for.
    pub fn sails_share(&self, node: u64) -> u8 {
        self.windmills.get(&node).copied().unwrap_or(0)
    }

    /// A piece's shaft network state, the host's.
    pub fn shaft_state_of(&self, piece: u64) -> Option<ShaftState> {
        self.shaft
            .network(piece)
            .and_then(|n| self.shaft_states.get(&n).copied())
    }

    /// Whether the shaft network `piece` is on turns: something drives it.
    /// A joined game, which is not sent the supply, reads its share.
    pub fn shaft_turns(&self, piece: u64) -> bool {
        match self.shaft_state_of(piece) {
            Some(state) => state.turns(),
            None => self
                .shaft
                .network(piece)
                .is_some_and(|n| self.shares.get(&n).is_some_and(|s| *s > 0)),
        }
    }

    /// How fast the shaft network `piece` is on turns, 0 to 1: by what its
    /// sources make of what a wooden shaft carries, never a crawl while
    /// anything drives it, and none when nothing does (design 15.5, "What
    /// turns").
    pub fn shaft_speed(&self, piece: u64) -> f32 {
        if !self.shaft_turns(piece) {
            return 0.0;
        }
        match self.shaft_state_of(piece) {
            Some(state) => (state.made_kw / settings().shaft.cap_kw).clamp(0.2, 1.0),
            None => 0.5,
        }
    }

    /// Derive the shaft networks again when the blocks, the fittings, the
    /// pump houses or the ground under them moved (design 15.5).
    pub fn refresh_shafts(
        &mut self,
        save: &WorldSave,
        fine: Option<&PlanetFine>,
        pumps: &[(u32, u16, u64)],
    ) -> bool {
        let Some(seen) = self.seen else {
            return false;
        };
        let key = (seen, fine.map_or(0, |f| f.version), pumps.len());
        if self.shaft_seen == Some(key) {
            return false;
        }
        // The blocks are read again only when the edits, the fittings or
        // the pump houses moved; the ground under them alone moving (the
        // fine set following the player) only derives the networks again,
        // and not at all with no shaft anywhere.
        let blocks_moved = self
            .shaft_seen
            .is_none_or(|was| (was.0, was.2) != (key.0, key.2));
        self.shaft_seen = Some(key);
        if blocks_moved {
            // A fitted motor wins over a shaft (design 15.4).
            let mut pieces: Vec<Piece> = power::shaft::pieces_of(&save.edits)
                .into_iter()
                .filter(|p| {
                    material_at(save, p.cell, p.layer)
                        .is_none_or(|m| power::fitted_on(&save.records, p.id, m).is_none())
                })
                .collect();
            self.pumps.clear();
            for &(cell, layer, site) in pumps {
                let piece = Piece::pump_house(cell, layer);
                self.pumps.insert(piece.id, site);
                pieces.push(piece);
            }
            pieces.sort();
            self.pieces = pieces;
            self.trestles = save
                .edits
                .all()
                .into_iter()
                .filter(|e| e.material == Material::ShaftTrestle)
                .map(|e| (e.cell, e.layer))
                .collect();
            self.trestles.sort_unstable();
        }
        if !self.pieces.iter().any(|p| p.kind.is_link()) {
            let had = !self.shaft.of.is_empty();
            self.shaft = ShaftNets::default();
            return blocks_moved || had;
        }
        self.shaft = power::shaft::networks_on_planet(&self.pieces, &settings().shaft, |c, l| {
            holds_up(save, fine, c, l)
        });
        true
    }

    /// A node's network state, the host's.
    pub fn state_of(&self, node: u64) -> Option<NetState> {
        self.networks
            .network(node)
            .and_then(|n| self.states.get(&n).copied())
    }
}

/// Whether the block at `(cell, layer)` holds a shaft up: a block an edit
/// placed, or the ground the fine set knows; ground out of its sight is
/// taken as there, so a far run does not fall apart unseen.
pub fn holds_up(save: &WorldSave, fine: Option<&PlanetFine>, cell: u32, layer: u16) -> bool {
    if let Some(m) = material_at(save, cell, layer) {
        return !(m == Material::Air || m.is_water() || m.is_lamp());
    }
    match fine.and_then(|f| {
        f.set
            .finest_index_of(cell)
            .and_then(|i| f.set.columns.column(i))
    }) {
        Some(column) => column.solid(usize::from(layer)),
        None => true,
    }
}

/// Where a cell's layer is, planet-centred (a query, never stored).
fn at_layer(cell: u32, layer: u16, up_m: f32) -> Option<DVec3> {
    let d = pbd_core::cell_key::key_direction(cell)?
        .as_dvec3()
        .normalize();
    Some(d * f64::from(planet_radius() + column::layer_altitude(usize::from(layer)) + up_m))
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

/// The 10 m wind at a windmill, m/s, planet-local: where it blows to.
fn wind_at(
    air: &crate::atmosphere::Air,
    weather: &crate::config::WeatherSettings,
    cell: u32,
    layer: u16,
    now_s: f64,
) -> Vec3 {
    let Some(point) = at_layer(cell, layer, 10.0) else {
        return Vec3::ZERO;
    };
    let direction = point.normalize().as_vec3();
    let sample = air.now.sample(direction);
    let here = pbd_core::wind::AirHere {
        wind: sample.wind,
        upper: sample.upper,
        rain_mmh: sample.rain_rate * 3600.0,
        over_land: true,
    };
    pbd_core::wind::wind_at(&weather.gusts, &here, point.as_vec3(), 10.0, now_s)
}

/// A windmill's up and the level direction to its cell's side 0
/// (`roads::ring`'s first), which its facing is counted from (design
/// 15.1). A query on the planet's own cells, never stored.
pub fn mill_frame(cell: u32) -> Option<(Vec3, Vec3)> {
    let up = pbd_core::cell_key::key_direction(cell)?.try_normalize()?;
    let first = *pbd_core::roads::ring(cell).first()?;
    let to = pbd_core::cell_key::key_direction(first)?.try_normalize()? - up;
    Some((up, (to - up * to.dot(up)).try_normalize()?))
}

/// The level direction a windmill in `cell` facing `facing` looks.
pub fn facing_direction(cell: u32, facing: u8) -> Vec3 {
    mill_frame(cell).map_or(Vec3::ZERO, |(up, side0)| {
        power::facing_direction(&settings().windmill, up, side0, facing)
    })
}

/// The shipyards' pump houses and their drives, as the power tick reads
/// and writes them (`vehicle-yards` design 16, `early-power` 15.4).
#[derive(bevy::ecs::system::SystemParam)]
pub struct Docks<'w> {
    sites: Option<Res<'w, crate::construction::Sites>>,
    data: Option<Res<'w, crate::construction::PlannerData>>,
    builds: Option<Res<'w, crate::builds::Builds>>,
    drives: Option<ResMut<'w, crate::dock::DockDrives>>,
}

impl Docks<'_> {
    fn pump_houses(&self) -> Vec<(u32, u16, u64)> {
        match (&self.sites, &self.data, &self.builds) {
            (Some(sites), Some(data), Some(builds)) => {
                crate::dock::pump_houses(sites, &data.presets, &builds.pieces)
            }
            _ => Vec::new(),
        }
    }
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
    mut docks: Docks,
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
    now.refresh_shafts(&save, fine.as_deref(), &docks.pump_houses());
    now.set_switches(&save, sun.clock);
    watch_missions(&mut now, &save, sun.clock);
    if save.joined() {
        now.shares = save.remote_power().clone();
        now.states.clear();
        now.shaft_states.clear();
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
        drive_pumps(&now, docks.drives.as_deref_mut());
    }
    if let Some(fine) = fine {
        light_lamps(&now, fine, contact);
    }
}

/// Give each shipyard's pump the share of the shaft network that reaches
/// its pump house (`vehicle-yards` design 16.3): none with no shaft, or
/// with nothing turning it, and then the pump is the hand's.
fn drive_pumps(now: &PowerNow, drives: Option<&mut crate::dock::DockDrives>) {
    let Some(drives) = drives else { return };
    let s = settings();
    let fed: BTreeMap<u64, f32> = now
        .pumps
        .iter()
        .filter(|(piece, _)| now.shaft_turns(**piece))
        .map(|(piece, site)| (*site, s.fraction(now.share_of(*piece))))
        .collect();
    let gone: Vec<u64> = drives
        .shares
        .keys()
        .copied()
        .filter(|site| !fed.contains_key(site))
        .collect();
    for site in gone {
        drives.set_share(site, 0.0);
    }
    for (site, share) in fed {
        drives.set_share(site, share);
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
    let mut driven = driven_stations(save, &nodes);
    driven.extend(shaft_driven(now, save, &nodes));
    driven.sort_unstable();
    driven.dedup_by_key(|d| d.0);
    let got = power_seen(
        &mut now.watch,
        &PowerLook {
            serial: save.serial(),
            nodes: &nodes,
            networks: &now.networks,
            sluice_open: &sluice,
            night: &night,
            neighbours: &pbd_core::roads::neighbours,
            driven: &driven,
        },
    );
    now.nodes = nodes;
    now.happened.extend(got);
}

/// How many shaft cells a run joined to a mill needs for "Run a shaft"
/// (`early-power` design 16.5), with a gearbox.
pub const RUN_SHAFTS: u32 = 6;

/// What the shafts count for the missions now (`early-power` design 16.5),
/// each by an id of its own: `drive facing` for a windmill a player has
/// turned, `drive shaft` for a network with a source, a gearbox and
/// [`RUN_SHAFTS`] shaft cells, and `drive pump | saw | shaft-grinder |
/// shaft-mixer` for each of those on a network with a source.
pub fn shaft_driven(now: &PowerNow, save: &WorldSave, nodes: &[Node]) -> Vec<(u64, &'static str)> {
    let mut out = Vec::new();
    for n in nodes.iter().filter(|n| n.kind == NodeKind::Windmill) {
        if power::mill_record(&save.records, n.id).facing.is_some() {
            out.push((n.id, "facing"));
        }
    }
    let sourced: std::collections::BTreeSet<u64> = now
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Source)
        .filter_map(|p| now.shaft.network(p.id))
        .collect();
    // `steam-and-coal-power` design 8: a boiler seen steaming, and an
    // engine giving a shaft network its steam.
    out.extend(now.steaming.iter().map(|id| (*id, "boiler")));
    for p in now.pieces.iter().filter(|p| p.kind == PieceKind::Source) {
        if material_at(save, p.cell, p.layer) == Some(Material::SteamEngine)
            && now.shaft.network(p.id).is_some()
            && now.shaft_supply.get(&p.id).is_some_and(|kw| *kw > 0.0)
        {
            out.push((p.id, "steam"));
        }
    }
    for &net in &sourced {
        let count = |m: &BTreeMap<u64, u32>| m.get(&net).copied().unwrap_or(0);
        if count(&now.shaft.shafts) >= RUN_SHAFTS && count(&now.shaft.gearboxes) >= 1 {
            out.push((net, "shaft"));
        }
    }
    for p in now.pieces.iter().filter(|p| p.kind == PieceKind::Consumer) {
        if !now
            .shaft
            .network(p.id)
            .is_some_and(|n| sourced.contains(&n))
        {
            continue;
        }
        let name = if now.pumps.contains_key(&p.id) {
            Some("pump")
        } else {
            material_at(save, p.cell, p.layer).and_then(power::shaft::drive_name)
        };
        out.extend(name.map(|n| (p.id, n)));
    }
    out
}

/// Every station driven now, with its `drive` name: each fitted appliance
/// node, and each grinder on a windmill's floor.
pub fn driven_stations(save: &WorldSave, nodes: &[Node]) -> Vec<(u64, &'static str)> {
    let mut out = Vec::new();
    for n in nodes {
        let layer = (n.id & 0xffff) as u16;
        let Some(m) = material_at(save, n.cell, layer) else {
            continue;
        };
        if n.kind == NodeKind::Appliance && power::fitted_on(&save.records, n.id, m).is_some() {
            out.extend(power::drive_name(m).map(|d| (n.id, d)));
        }
        if n.kind == NodeKind::Windmill {
            for c in pbd_core::roads::neighbours(n.cell) {
                let id = pbd_core::station::record_id(c, layer);
                if material_at(save, c, layer) == Some(Material::Grinder)
                    && matches!(driven(save, id, Material::Grinder), Some(Driven::Floor(w, _)) if w == n.id)
                {
                    out.push((id, "grinder"));
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// What each steam engine gives its shaft, kW, and the boilers steaming
/// (`steam-and-coal-power` design 5): a boiler steams while a firing is
/// worked (`steaming`), and its steam is split among the engines in the
/// cells beside it at its layer, by `steam::engine_kw`. The rule is the
/// core's; this reads the blocks for it.
pub fn steam_supply(
    save: &WorldSave,
    pieces: &[Piece],
    steaming: impl Fn(u64) -> bool,
) -> (BTreeMap<u64, f32>, std::collections::BTreeSet<u64>) {
    let is = |c: u32, l: u16, m: Material| material_at(save, c, l) == Some(m);
    let engines: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Source && is(p.cell, p.layer, Material::SteamEngine))
        .collect();
    // Each boiler beside an engine, once, with every engine beside it.
    let mut boilers: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for e in &engines {
        for c in pbd_core::roads::neighbours(e.cell) {
            if !is(c, e.layer, Material::SteamBoiler) {
                continue;
            }
            let id = pbd_core::station::record_id(c, e.layer);
            boilers.entry(id).or_insert_with(|| {
                let mut beside: Vec<u64> = pbd_core::roads::neighbours(c)
                    .into_iter()
                    .filter(|n| is(*n, e.layer, Material::SteamEngine))
                    .map(|n| pbd_core::station::record_id(n, e.layer))
                    .collect();
                beside.sort_unstable();
                beside
            });
        }
    }
    let lit: std::collections::BTreeSet<u64> =
        boilers.keys().copied().filter(|id| steaming(*id)).collect();
    let beside: Vec<Vec<u64>> = boilers
        .iter()
        .filter(|(id, _)| lit.contains(id))
        .map(|(_, e)| e.clone())
        .collect();
    let ids: Vec<u64> = engines.iter().map(|e| e.id).collect();
    let supply =
        pbd_core::steam::engine_kw(pbd_core::steam::SteamSettings::shipped(), &ids, &beside)
            .into_iter()
            .collect();
    (supply, lit)
}

/// What the eye on a steam engine reads (`steam-and-coal-power` design 5):
/// `No steam` when no boiler beside it steams, and how its shaft turns
/// otherwise. A joined game, which is not sent the supply, reads its shaft.
pub fn engine_line(
    now: &PowerNow,
    save: &WorldSave,
    piece: u64,
    detail: bool,
) -> pbd_core::locale::Localized {
    let dry = now.shaft_supply.get(&piece).is_none_or(|kw| *kw <= 0.0);
    if dry && !save.joined() {
        return pbd_core::locale::tr("power.no_steam");
    }
    shaft_line(now, piece, detail)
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
    let mut shaft_supply: BTreeMap<u64, f32> = BTreeMap::new();
    let mut shaft_loads: BTreeMap<u64, f32> = BTreeMap::new();
    let mut facing: BTreeMap<u64, u8> = BTreeMap::new();
    let mut wind_to: BTreeMap<u64, Vec3> = BTreeMap::new();
    let nodes = now.nodes.clone();
    let working = |save: &WorldSave, id: u64| {
        recipes.is_some_and(|book| {
            save.records
                .get(STATION_KIND, id)
                .and_then(|r| r.read::<StationState>())
                .is_some_and(|st| st.working(&book.0, station_now(save, id, now_s)))
        })
    };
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
                let record = power::mill_record(&save.records, node.id);
                let kw = power::mill_kw(&s.water_mill, mean, record.sluice_open, false);
                // The clutch picks the line or the shaft, never both
                // (design 15.4); a mill with none is on the line.
                if record.clutch == Some(power::Clutch::Shaft) {
                    supply.insert(node.id, 0.0);
                    shaft_supply.insert(node.id, kw);
                } else {
                    supply.insert(node.id, kw);
                }
            }
            NodeKind::Wheel => {
                // The water wheel: the mill's wheel with no dynamo, for a
                // shaft network only (design 16.2).
                let flow = contact
                    .and_then(|c| flow_at(c, node.cell, layer))
                    .unwrap_or(0.0);
                let mean = now.flow.entry(node.id).or_default().push(
                    now_s,
                    flow,
                    s.water_mill.flow_mean_s,
                );
                shaft_supply.insert(node.id, power::mill_kw(&s.water_mill, mean, true, false));
            }
            NodeKind::Windmill => {
                let wind = match (air, weather) {
                    (Some(air), Some(weather)) => wind_at(air, weather, node.cell, layer, now_s),
                    _ => Vec3::ZERO,
                };
                let window = s.windmill.wind_mean_s;
                let speed = now
                    .wind
                    .entry(node.id)
                    .or_default()
                    .push(now_s, wind.length(), window);
                // The minute mean of the wind's level vector, in the mill
                // cell's own east and north (design 15.2).
                let up = pbd_core::cell_key::key_direction(node.cell).unwrap_or(Vec3::Y);
                let (north, east) = pbd_core::geo::north_east(up);
                let e =
                    now.wind_east
                        .entry(node.id)
                        .or_default()
                        .push(now_s, wind.dot(east), window);
                let n =
                    now.wind_north
                        .entry(node.id)
                        .or_default()
                        .push(now_s, wind.dot(north), window);
                let mean = east * e + north * n;
                wind_to.insert(node.id, mean);
                let record = power::mill_record(&save.records, node.id);
                let cell = node.cell;
                let share = power::windmill_share(
                    &s.windmill,
                    &record,
                    speed,
                    mean,
                    |f| facing_direction(cell, f),
                    now_s,
                );
                if let Some(f) = record.facing {
                    let face = power::facing_share(&s.windmill, facing_direction(cell, f), mean);
                    facing.insert(node.id, power::steps_of(face, steps));
                }
                windmills.insert(node.id, power::steps_of(share, steps));
                if now.shaft.network(node.id).is_some() {
                    // On a shaft network it is a source, and its own stones
                    // a consumer while they grind (design 15.4).
                    shaft_supply.insert(node.id, s.windmill.shaft_kw * share);
                    if let Some(row) = s.appliance(power::MILLSTONES) {
                        shaft_loads.insert(node.id, power::draw_kw(row, working(save, node.id)));
                    }
                }
            }
            // A shaft reaches it: it draws on the shaft network, below, and
            // on no line (design 16.2).
            NodeKind::Appliance if now.shaft.network(node.id).is_some() => {}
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
                    .and_then(|m| {
                        power::appliance_code_fitted(m, power::fitted_on(&save.records, node.id, m))
                    })
                    .and_then(|c| s.appliance(c))
                else {
                    continue;
                };
                // A lamp is on while it stands (a switch is early-automation's);
                // a station while it has a job in hand.
                let working = match material.and_then(|m| driven(save, node.id, m)) {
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
    // What each shaft network's consumers ask (design 15.4, 16.2): a
    // grinder, a mixer or a saw bench with a job, a belt carrying, the
    // dock's pump while it drains.
    let consumers: Vec<Piece> = now
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Consumer && now.shaft.network(p.id).is_some())
        .copied()
        .collect();
    for piece in &consumers {
        if let Some(&site) = now.pumps.get(&piece.id) {
            let draining =
                crate::dock::dock_of(save, site).works == pbd_core::building::dock::Works::Drain;
            if let Some(row) = s.appliance(power::DOCK_PUMP) {
                shaft_loads.insert(piece.id, power::draw_kw(row, draining));
            }
            continue;
        }
        let Some(material) = material_at(save, piece.cell, piece.layer) else {
            continue;
        };
        let kw = match material {
            Material::BeltDrive => automation
                .and_then(|auto| crate::automation::draw_kw(auto, save, material, piece.id, false)),
            Material::SawBench => {
                let runs = working(save, piece.id)
                    || automation.is_some_and(|auto| {
                        crate::automation::draw_kw(auto, save, material, piece.id, false)
                            .is_some_and(|kw| kw > 0.0)
                    });
                s.appliance(power::SHAFT_SAW)
                    .map(|row| power::draw_kw(row, runs))
            }
            _ => power::shaft::shaft_code(material)
                .and_then(|code| s.appliance(code))
                .map(|row| power::draw_kw(row, working(save, piece.id))),
        };
        if let Some(kw) = kw {
            shaft_loads.insert(piece.id, kw);
        }
    }
    // Steam (`steam-and-coal-power` design 5): each engine gives its shaft
    // what the boilers steaming beside it are worth.
    let (steam, steaming) = steam_supply(save, &now.pieces, |id| working(save, id));
    shaft_supply.extend(steam);
    now.steaming = steaming;
    let states = power::tick(&now.networks, &supply, &loads, s);
    let shaft_states = power::shaft::tick(&now.shaft, &shaft_supply, &shaft_loads, s);
    now.loads = loads.clone();
    now.loads.extend(shaft_loads);
    let supply_kw = supply.clone();
    // One publication for both kinds: a shaft network's id is a shaft's or
    // a gearbox's, never a line node's, so the two never meet.
    let mut shares: Shares = states.iter().map(|(k, v)| (*k, v.share)).collect();
    shares.extend(shaft_states.iter().map(|(k, v)| (*k, v.share)));
    save.serve_power(&shares);
    now.states = states;
    now.shaft_states = shaft_states;
    now.shares = shares;
    now.windmills = windmills;
    now.facing = facing;
    now.wind_to = wind_to;
    now.supply = supply_kw;
    now.shaft_supply = shaft_supply;
    let live: std::collections::BTreeSet<u64> = nodes.iter().map(|n| n.id).collect();
    now.flow.retain(|k, _| live.contains(k));
    now.wind.retain(|k, _| live.contains(k));
    now.wind_east.retain(|k, _| live.contains(k));
    now.wind_north.retain(|k, _| live.contains(k));
    // Each powered station's clock: one line when its share moved. A
    // grinder on a windmill's floor runs on the windmill's share.
    let mut clocked: Vec<(u64, u8, f64)> = Vec::new();
    for node in &nodes {
        let layer = (node.id & 0xffff) as u16;
        let Some(d) = material_at(save, node.cell, layer).and_then(|m| driven(save, node.id, m))
        else {
            continue;
        };
        clocked.push((node.id, now.share_of(node.id), d.speed()));
        if node.kind == NodeKind::Windmill {
            for c in pbd_core::roads::neighbours(node.cell) {
                let id = pbd_core::station::record_id(c, layer);
                if material_at(save, c, layer) == Some(Material::Grinder)
                    && let Some(Driven::Floor(w, speed)) = driven(save, id, Material::Grinder)
                    && w == node.id
                {
                    clocked.push((id, now.share_of(w), speed));
                }
            }
        }
    }
    // A grinder or a mixer a shaft drives is no line node: its clock runs
    // on its shaft network's share.
    for piece in &consumers {
        if let Some(Driven::Shaft(speed)) =
            material_at(save, piece.cell, piece.layer).and_then(|m| driven(save, piece.id, m))
        {
            clocked.push((piece.id, now.share_of(piece.id), speed));
        }
    }
    clocked.sort_by_key(|c| c.0);
    clocked.dedup_by_key(|c| c.0);
    for (id, share, speed) in clocked {
        let mut clock: WorkClock = power::work_clock(&save.records, id);
        if clock.reshare(now_s, share, steps, speed) {
            let record = power::clock_record(id, &clock);
            if save.store(&clock_author(id), vec![record]).is_none() {
                warn!("power: the save did not take station {id}'s clock");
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
            // Held with the readout key, a faced windmill reads its facing
            // (design 15.6): `Facing 87%`, or `Side on`.
            if detail && let Some(&face) = now.facing.get(&node.id) {
                return if face == 0 {
                    pbd_core::locale::tr("power.side_on")
                } else {
                    pbd_core::locale::tr_with("power.facing", &[("percent", &pct(face))])
                };
            }
            let record = power::mill_record(&save.records, node.id);
            let share = now.sails_share(node.id);
            if now.facing.get(&node.id) == Some(&0) && record.facing.is_some() {
                pbd_core::locale::tr("power.side_on")
            } else if share == 0 {
                pbd_core::locale::tr("power.no_wind")
            } else {
                pbd_core::locale::tr_with("power.wind", &[("percent", &pct(share))])
            }
        }
        NodeKind::Wheel => shaft_line(now, node.id, detail),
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

/// What the eye on a shaft, a gearbox, a water wheel or anything a shaft
/// drives reads (design 15.6): `Turning 85%`, `Still`, `Needs a support`
/// on a shaft with nothing to rest on; held with the readout key, `7.5 of
/// 2.0 kW`.
pub fn shaft_line(now: &PowerNow, piece: u64, detail: bool) -> pbd_core::locale::Localized {
    let s = settings();
    if now.shaft.unsupported.contains(&piece) {
        return pbd_core::locale::tr("power.needs_support");
    }
    if detail && let Some(state) = now.shaft_state_of(piece) {
        let kw = |v: f32| format!("{v:.1}");
        return pbd_core::locale::tr_with(
            "power.kw",
            &[
                ("supply", &kw(state.sent_kw)),
                ("demand", &kw(state.demand_kw)),
            ],
        );
    }
    let share = now.share_of(piece);
    if !now.shaft_turns(piece) || share == 0 {
        pbd_core::locale::tr("power.shaft_still")
    } else {
        let pct = (s.fraction(share) * 100.0).round() as u32;
        pbd_core::locale::tr_with("power.shaft_share", &[("percent", &pct)])
    }
}

/// What the eye on a pump house reads (design 15.6): `Pump 85%` on a
/// turning shaft, `By hand` with none.
pub fn pump_line(now: &PowerNow, site: u64) -> pbd_core::locale::Localized {
    let s = settings();
    let piece = now.pumps.iter().find(|(_, s)| **s == site).map(|(p, _)| *p);
    match piece.filter(|p| now.shaft_turns(*p) && now.share_of(*p) > 0) {
        Some(p) => {
            let pct = (s.fraction(now.share_of(p)) * 100.0).round() as u32;
            pbd_core::locale::tr_with("power.pump", &[("percent", &pct)])
        }
        None => pbd_core::locale::tr("power.by_hand"),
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
        // The water wheel stands where a water mill may (design 16.2).
        Material::WaterMill | Material::WaterWheel => {
            power::water_mill_site(&s.water_mill, contact.and_then(|c| flow_at(c, cell, layer)))
        }
        _ => Ok(()),
    }
}

/// Whether a shaft piece may be set at `(cell, layer)` (design 15.3): a
/// level shaft not in a pentagon, not across another's end, and on a
/// support within its span; an upright one on something. The rule is the
/// core's (`power::shaft::may_set`); this reads the blocks and the ground.
pub fn may_place_shaft(
    save: &WorldSave,
    fine: &PlanetFine,
    material: Material,
    cell: u32,
    layer: u16,
) -> Result<(), power::Refused> {
    let Some(new) = Piece::of_block(material, cell, layer) else {
        return Ok(());
    };
    if !new.kind.is_link() {
        return Ok(());
    }
    power::shaft::may_set(
        &power::shaft::pieces_of(&save.edits),
        &new,
        &settings().shaft,
        pbd_core::roads::ring,
        |c, l| holds_up(save, Some(fine), c, l),
    )
}

/// The wooden shaft block to set in `cell` for a player looking along
/// `look` (design 15.3): the axis nearest the view, or upright when
/// looking steeply up or down. In a pentagon, where no level shaft lies,
/// the nearest axis is still named and the placing refuses it.
pub fn shaft_for_view(cell: u32, look: Vec3) -> Material {
    let Some(up) = pbd_core::cell_key::key_direction(cell).and_then(|d| d.try_normalize()) else {
        return Material::WoodenShaft0;
    };
    if look.dot(up).abs() > 0.8 {
        return Material::WoodenShaftUp;
    }
    let flat = (look - up * look.dot(up)).normalize_or_zero();
    let ring = pbd_core::roads::ring(cell);
    let best = ring
        .iter()
        .enumerate()
        .filter_map(|(k, &n)| {
            let to = pbd_core::cell_key::key_direction(n)?.try_normalize()? - up;
            let to = (to - up * to.dot(up)).try_normalize()?;
            Some((k, to.dot(flat).abs()))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(k, _)| k);
    Material::wooden_shaft((best % 3) as u8)
}

/// The facing a windmill set in `cell` by a player looking along `look`
/// takes (design 15.1): the way the player looks, snapped to a twelfth, so
/// a player aims it by looking into the wind.
pub fn facing_for_view(cell: u32, look: Vec3) -> Option<u8> {
    let (up, side0) = mill_frame(cell)?;
    Some(power::facing_toward(&settings().windmill, up, side0, look))
}

/// Turn the windmill at `(cell, layer)` a step left (`-1`) or right, or to
/// `to` when given (design 15.1): the `power-mill` line stored on the
/// durable path under `author`, by the core's rule. Whether it was taken.
pub fn turn_windmill(
    save: &mut WorldSave,
    author: &Author,
    (cell, layer): (u32, u16),
    step: i8,
    to: Option<u8>,
    now_s: f64,
) -> Result<u8, power::Refused> {
    let s = &settings().windmill;
    let id = pbd_core::station::record_id(cell, layer);
    let was = power::mill_record(&save.records, id);
    let material = material_at(save, cell, layer).unwrap_or(Material::Air);
    // A windmill never turned takes its first facing from the wind it
    // stands in, as its self-facing sails did: nearest side 0 otherwise.
    let from = was.facing.unwrap_or(0);
    let facing = to.unwrap_or_else(|| power::facing_stepped(s, from, step));
    let record = power::set_facing(s, material, cell, layer, facing, now_s, was)?;
    if save.store(author, vec![record]).is_none() {
        return Err(power::Refused::NoMill);
    }
    save.note_record_kinds(&[(power::MILL_KIND, power::MILL_SCHEMA)]);
    Ok(facing)
}

/// A windmill just set at `(cell, layer)` faces `facing` (design 15.1):
/// its first facing, with no turn to wait out. Through the host on a
/// joined game.
pub fn face_new_windmill(save: &mut WorldSave, (cell, layer): (u32, u16), facing: u8) {
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::Facing {
            cell,
            layer,
            facing,
        });
        return;
    }
    let record = pbd_core::records::Record::of(
        power::MILL_KIND,
        pbd_core::station::record_id(cell, layer),
        power::MILL_SCHEMA,
        &power::MillRecord {
            facing: Some(facing % settings().windmill.facing_steps.max(1)),
            ..power::MillRecord::default()
        },
    );
    if save.store(&Author::Player(0), vec![record]).is_some() {
        save.note_record_kinds(&[(power::MILL_KIND, power::MILL_SCHEMA)]);
    }
}

/// Set the clutch of the water mill at `(cell, layer)` (design 15.4), the
/// same way.
pub fn set_clutch(
    save: &mut WorldSave,
    author: &Author,
    (cell, layer): (u32, u16),
    clutch: power::Clutch,
) -> Result<(), power::Refused> {
    let id = pbd_core::station::record_id(cell, layer);
    let was = power::mill_record(&save.records, id);
    let material = material_at(save, cell, layer).unwrap_or(Material::Air);
    let record = power::set_clutch(material, cell, layer, clutch, was)?;
    if save.store(author, vec![record]).is_none() {
        return Err(power::Refused::NoMill);
    }
    save.note_record_kinds(&[(power::MILL_KIND, power::MILL_SCHEMA)]);
    Ok(())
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
        let shut = power::set_sluice(
            Material::WaterMill,
            mill,
            151,
            false,
            power::MillRecord::default(),
        )
        .unwrap();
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

    /// `early-power`, "Fittings": a grinder with a motor fitted joins the
    /// line as an appliance, runs on its clock at twice the hand's speed and
    /// counts `drive grinder` once; a grinder beside a windmill is on its
    /// floor and counts too; an unfitted mixer runs on world time.
    #[test]
    fn a_fitted_grinder_and_a_floor_grinder_are_driven() {
        let mill = pbd_core::roads::nearest_key(Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
        let pole = pbd_core::roads::neighbours(mill)[0];
        let grinder = *pbd_core::roads::neighbours(pole)
            .iter()
            .find(|c| **c != mill && !pbd_core::roads::neighbours(mill).contains(c))
            .unwrap();
        let far = pbd_core::roads::nearest_key(Vec3::new(-0.5, 0.2, 0.84).normalize()).unwrap();
        let floor = pbd_core::roads::neighbours(far)[0];
        let mixer = pbd_core::roads::neighbours(far)[3];
        let mut save = WorldSave::memory_only();
        for (cell, material) in [
            (mill, Material::WaterMill),
            (pole, Material::PowerPole),
            (grinder, Material::Grinder),
            (far, Material::Windmill),
            (floor, Material::Grinder),
            (mixer, Material::Mixer),
        ] {
            save.edits.set(Edit {
                cell,
                layer: 151,
                material,
            });
        }
        let g = pbd_core::station::record_id(grinder, 151);
        let f = pbd_core::station::record_id(floor, 151);
        let m = pbd_core::station::record_id(mixer, 151);
        assert_eq!(driven(&save, g, Material::Grinder), None, "by hand");
        let w = pbd_core::station::record_id(far, 151);
        let speed = f64::from(settings().windmill.grinder_speed);
        assert_eq!(
            driven(&save, f, Material::Grinder),
            Some(Driven::Floor(w, speed))
        );
        assert_eq!(
            driven(&save, m, Material::Mixer),
            None,
            "a mixer is no grinder"
        );
        let (mut save, mut now) = ticked(save, &[100.0]);
        let fit = power::fit(
            &save.records,
            Material::Grinder,
            grinder,
            151,
            power::Fitting::Motor,
            false,
        )
        .unwrap();
        save.records.put(fit);
        assert!(now.refresh(&save), "a fitting rebuilds the nodes");
        assert!(
            now.nodes
                .iter()
                .any(|n| n.id == g && n.kind == NodeKind::Appliance)
        );
        assert!(networks_hold(
            &now,
            g,
            pbd_core::station::record_id(pole, 151)
        ));
        assert_eq!(driven(&save, g, Material::Grinder), Some(Driven::Own(2.0)));
        let got = driven_stations(&save, &now.nodes);
        assert_eq!(got, {
            let mut v = vec![(g, "grinder"), (f, "grinder")];
            v.sort_unstable();
            v
        });
        assert_eq!(station_now(&save, m, 300.0), 300.0, "world time");
    }

    /// A straight walk over the planet's own cells from `start` out its
    /// side 0: each cell with the axis a shaft lying along the walk has.
    fn straight(start: u32, cells: usize) -> Vec<(u32, u8)> {
        use pbd_core::roads::ring;
        let mut path = vec![start, ring(start)[0]];
        while path.len() <= cells {
            let (a, b) = (path[path.len() - 2], path[path.len() - 1]);
            let r = ring(b);
            assert_eq!(r.len(), 6, "the walk crosses no pentagon");
            let back = r.iter().position(|c| *c == a).unwrap();
            path.push(r[(back + 3) % 6]);
        }
        path.windows(2)
            .map(|w| {
                let k = ring(w[0]).iter().position(|c| *c == w[1]).unwrap();
                (w[0], (k % 3) as u8)
            })
            .collect()
    }

    /// `early-power` design 16.4 and task 6.7 (CLAUDE.md, "Saved games
    /// survive every change"): a save from before the gate, with a water
    /// mill's dynamo on a pole line to a lamp and a stove, opens with its
    /// journal and identity byte for byte as they were, derives the same
    /// line, and still runs: the mill makes its kW, the lamp is lit, the
    /// stove's clock goes on. Each piece can be taken up and set again.
    #[test]
    fn an_old_save_with_a_dynamo_line_opens_unchanged_and_still_runs() {
        let root = std::env::temp_dir().join(format!("pbd-electric-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Electric", 32).unwrap();
        let identity_path = root.join(&slot.id).join(crate::saves::IDENTITY);
        let mut identity = crate::saves::format::Identity::legacy(32, 1);
        identity.tools = 1;
        std::fs::write(&identity_path, identity.to_ron()).unwrap();
        // The line: a mill, two poles in reach of each other, a lamp
        // beside the first and a stove beside the second.
        let mill = pbd_core::roads::nearest_key(Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
        let run = straight(mill, 5);
        let (pole_a, pole_b, stove) = (run[1].0, run[3].0, run[4].0);
        let lamp = *pbd_core::roads::neighbours(pole_a)
            .iter()
            .find(|c| **c != mill && !run.iter().any(|(r, _)| r == *c))
            .unwrap();
        let layer = 151u16;
        let id = |c: u32| pbd_core::station::record_id(c, layer);
        // The journal as the build before the gate wrote it: the blocks as
        // edits, the mill's sluice with only its one field, the stove's
        // clock mid-job at the whole share.
        let mut log = String::new();
        for (cell, code) in [
            (mill, 53),
            (pole_a, 54),
            (pole_b, 54),
            (lamp, 55),
            (stove, 56),
        ] {
            log.push_str(&format!("{cell} {layer} {code}\n"));
        }
        log.push_str(
            &pbd_core::records::Record {
                kind: power::MILL_KIND.into(),
                id: id(mill),
                schema: power::MILL_SCHEMA,
                body: "(sluice_open:true)".into(),
            }
            .line(&Author::Player(0)),
        );
        let old_clock = WorkClock {
            last: Some(power::Checkpoint {
                at_s: 50.0,
                done_s: 12.0,
                share: 20,
            }),
        };
        log.push_str(&power::clock_record(id(stove), &old_clock).line(&clock_author(id(stove))));
        let log_path = root.join(&slot.id).join("edits.v1.log");
        std::fs::write(&log_path, &log).unwrap();
        let (log_before, identity_before) = (
            std::fs::read(&log_path).unwrap(),
            std::fs::read(&identity_path).unwrap(),
        );
        let unchanged = |what: &str| {
            assert_eq!(
                std::fs::read(&log_path).unwrap(),
                log_before,
                "the journal {what}"
            );
            assert_eq!(
                std::fs::read(&identity_path).unwrap(),
                identity_before,
                "the identity {what}"
            );
        };
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let mut now = PowerNow::default();
        now.refresh(&save);
        now.refresh_shafts(&save, None, &[]);
        assert_eq!(now.nodes.len(), 5);
        assert_eq!(now.networks.ids().len(), 1, "one line");
        for c in [mill, pole_a, pole_b, lamp, stove] {
            assert_eq!(now.networks.network(id(c)), now.networks.network(id(mill)));
        }
        assert!(now.shaft.of.is_empty(), "no shafts in an old save");
        assert_eq!(
            power::mill_record(&save.records, id(mill)).clutch,
            None,
            "an old mill is on the line"
        );
        // It still runs: the river at the full flow for the last minute.
        let s = settings();
        now.flow.entry(id(mill)).or_default().push(
            99.0,
            2.0 * s.water_mill.full_flow_m_s,
            s.water_mill.flow_mean_s,
        );
        decide(&mut now, &mut save, 100.0, None, None, None, None, None);
        assert_eq!(
            now.supply[&id(mill)],
            s.water_mill.rated_kw,
            "the dynamo's kW"
        );
        assert!(now.shaft_supply.is_empty(), "none of it on a shaft");
        assert_eq!(now.share_of(id(lamp)), 20, "the lamp on the whole share");
        assert_eq!(now.share_of(id(stove)), 20);
        assert_eq!(
            power::lamp_level(
                Material::ElectricLamp.emission(),
                now.share_of(id(lamp)),
                s.full()
            ),
            Material::ElectricLamp.emission(),
            "lit"
        );
        // The stove's clock, as it was left, goes on at the stove's speed.
        assert_eq!(power::work_clock(&save.records, id(stove)), old_clock);
        let worked = station_now(&save, id(stove), 56.0);
        assert!(
            (worked - 22.0).abs() < 1e-6,
            "12 s and 6 s at 1 / 0.6: {worked}"
        );
        save.drain();
        unchanged("after it ran");
        // Shut the sluice and every lamp is dark, as built.
        let shut = power::set_sluice(
            Material::WaterMill,
            mill,
            layer,
            false,
            power::mill_record(&save.records, id(mill)),
        )
        .unwrap();
        save.store(&Author::Player(0), vec![shut]).unwrap();
        decide(&mut now, &mut save, 101.0, None, None, None, None, None);
        assert_eq!(now.share_of(id(lamp)), 0, "dark");
        // Each piece can be taken up and set again.
        for (cell, material) in [
            (lamp, Material::ElectricLamp),
            (pole_b, Material::PowerPole),
            (stove, Material::ElectricStove),
            (mill, Material::WaterMill),
        ] {
            for m in [Material::Air, material] {
                assert!(
                    save.accept(
                        Edit {
                            cell,
                            layer,
                            material: m,
                        },
                        None,
                        &Slots::default(),
                    ),
                    "{material:?} to {m:?}"
                );
            }
        }
        assert!(now.refresh(&save));
        assert_eq!(now.nodes.len(), 5);
        assert_eq!(now.networks.ids().len(), 1);
        save.drain();
        drop(save);
        // And it comes back the same after a restart.
        let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        let mut again = PowerNow::default();
        again.refresh(&reopened);
        assert_eq!(again.nodes, now.nodes);
        assert_eq!(again.networks, now.networks);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `early-power` design 15 and 16.2, `vehicle-yards` 16.3: a windmill's
    /// shaft drops through a gearbox, runs along trestle-borne shafts and
    /// drives the dock's pump. The network is derived from the blocks; an
    /// old windmill (never turned) gives its wind whatever way it blows; a
    /// faced one gives its wind times its facing; the pump house's share is
    /// the network's.
    #[test]
    fn a_windmills_shaft_drives_the_dock_pump() {
        let mill = pbd_core::roads::nearest_key(Vec3::new(-0.42, 0.55, 0.72).normalize()).unwrap();
        let run = straight(mill, 9);
        let layer = 151u16;
        let mut save = WorldSave::memory_only();
        let mut set = |cell: u32, layer: u16, material: Material| {
            save.edits.set(Edit {
                cell,
                layer,
                material,
            })
        };
        // The windmill takes its shaft one layer above its foot.
        set(mill, layer, Material::Windmill);
        set(run[1].0, layer + 1, Material::Gearbox);
        for &(cell, axis) in &run[2..9] {
            set(cell, layer + 1, Material::wooden_shaft(axis));
        }
        // The pump house stands past the run's end: find the cell the last
        // shaft points at.
        let end = {
            let r = pbd_core::roads::ring(run[8].0);
            let back = r.iter().position(|c| *c == run[7].0).unwrap();
            r[(back + 3) % 6]
        };
        let site = 77u64;
        let mut now = PowerNow::default();
        now.refresh(&save);
        assert!(now.refresh_shafts(&save, None, &[(end, layer, site)]));
        let mill_id = pbd_core::station::record_id(mill, layer);
        let pump = Piece::pump_house(end, layer).id;
        let net = now.shaft.network(pump).expect("the pump is on the shafts");
        assert_eq!(now.shaft.network(mill_id), Some(net));
        assert_eq!(now.shaft.ids().len(), 1);
        assert_eq!((now.shaft.shafts[&net], now.shaft.gearboxes[&net]), (7, 1));
        // The pump drains.
        let mut dock = crate::dock::dock_of(&save, site);
        dock.works = pbd_core::building::dock::Works::Drain;
        assert!(crate::dock::store_dock(&mut save, site, &dock));
        let s = settings();
        let blow = |now: &mut PowerNow, at_s: f64, speed: f32, toward: Vec3| {
            // A minute of this wind behind the tick's own sample (which is
            // calm here: no air).
            let up = pbd_core::cell_key::key_direction(mill).unwrap();
            let (north, east) = pbd_core::geo::north_east(up);
            for (mean, v) in [
                (&mut now.wind, speed),
                (&mut now.wind_east, toward.dot(east) * speed),
                (&mut now.wind_north, toward.dot(north) * speed),
            ] {
                let m = mean.entry(mill_id).or_default();
                *m = Mean::default();
                for k in 0..59 {
                    m.push(
                        at_s - 59.0 + f64::from(k),
                        v * 60.0 / 59.0,
                        s.windmill.wind_mean_s,
                    );
                }
            }
        };
        // An old windmill, never turned: a 10 m/s wind from any way.
        let any_way = facing_direction(mill, 3);
        blow(&mut now, 100.0, 10.0, any_way);
        decide(&mut now, &mut save, 100.0, None, None, None, None, None);
        let eff = power::shaft::efficiency(&s.shaft, 7, 1);
        let state = now.shaft_state_of(pump).unwrap();
        assert!(
            (state.made_kw - s.windmill.shaft_kw).abs() < 1e-3,
            "{state:?}"
        );
        assert!((state.sent_kw - s.windmill.shaft_kw * eff).abs() < 1e-3);
        assert_eq!(state.demand_kw, 2.0, "the pump's draw while it drains");
        assert_eq!(now.share_of(pump), 20);
        assert_eq!(now.sails_share(mill_id), 20);
        let mut drives = crate::dock::DockDrives::default();
        drive_pumps(&now, Some(&mut drives));
        assert_eq!(drives.drive(site).share, 1.0);
        assert_eq!(
            shaft_line(&now, pump, false),
            pbd_core::locale::tr_with("power.shaft_share", &[("percent", &100u32)])
        );
        assert_eq!(
            pump_line(&now, site),
            pbd_core::locale::tr_with("power.pump", &[("percent", &100u32)])
        );
        let counted = shaft_driven(&now, &save, &now.nodes);
        assert!(counted.contains(&(pump, "pump")));
        assert!(
            counted.contains(&(net, "shaft")),
            "7 shafts and a gearbox to a mill"
        );
        assert!(!counted.contains(&(mill_id, "facing")), "not turned yet");
        // Turned to face 60 degrees off the wind: half its wind. The wind
        // comes from the way side 0 looks.
        let from = facing_direction(mill, 0);
        assert_eq!(
            turn_windmill(
                &mut save,
                &Author::Player(0),
                (mill, layer),
                0,
                Some(2),
                200.0
            ),
            Ok(2)
        );
        assert_eq!(
            turn_windmill(&mut save, &Author::Player(0), (mill, layer), 1, None, 201.0),
            Err(power::Refused::Turning),
            "its cap is still turning"
        );
        blow(&mut now, 300.0, 10.0, -from);
        decide(&mut now, &mut save, 300.0, None, None, None, None, None);
        let state = now.shaft_state_of(pump).unwrap();
        assert!(
            (state.made_kw - s.windmill.shaft_kw * 0.5).abs() < 0.05,
            "{state:?}"
        );
        // In twentieths, rounded down: 0.5 less a hair of the cells' own
        // geometry may read 9.
        assert!((9..=10).contains(&now.facing[&mill_id]), "facing share 0.5");
        // 1.5 kW less the rubbing, of 2.0 asked.
        let want = power::steps_of(s.windmill.shaft_kw * 0.5 * eff / 2.0, 20);
        assert!((13..=14).contains(&want));
        assert!((i32::from(now.share_of(pump)) - i32::from(want)).abs() <= 1);
        drive_pumps(&now, Some(&mut drives));
        assert!((drives.drive(site).share - s.fraction(now.share_of(pump))).abs() < 1e-6);
        assert!(shaft_driven(&now, &save, &now.nodes).contains(&(mill_id, "facing")));
        // Turned head on: all of it.
        assert_eq!(
            turn_windmill(
                &mut save,
                &Author::Player(0),
                (mill, layer),
                0,
                Some(0),
                400.0
            ),
            Ok(0)
        );
        blow(&mut now, 500.0, 10.0, -from);
        decide(&mut now, &mut save, 500.0, None, None, None, None, None);
        assert!(now.facing[&mill_id] >= 19, "head on");
        assert_eq!(now.share_of(pump), 20);
        // Side on: the sails stand, the shafts are still, the pump is the
        // hand's again.
        blow(&mut now, 600.0, 10.0, facing_direction(mill, 3));
        decide(&mut now, &mut save, 600.0, None, None, None, None, None);
        assert_eq!(now.sails_share(mill_id), 0);
        assert!(!now.shaft_turns(pump));
        assert_eq!(
            shaft_line(&now, pump, false),
            pbd_core::locale::tr("power.shaft_still")
        );
        assert_eq!(pump_line(&now, site), pbd_core::locale::tr("power.by_hand"));
        drive_pumps(&now, Some(&mut drives));
        assert_eq!(drives.drive(site).share, 0.0);
        // A gearbox broken: the run past it is its own network with no
        // source, from the next look.
        save.edits.set(Edit {
            cell: run[1].0,
            layer: layer + 1,
            material: Material::Air,
        });
        now.refresh(&save);
        now.refresh_shafts(&save, None, &[(end, layer, site)]);
        assert_eq!(now.shaft.network(mill_id), None);
        assert!(now.shaft.network(pump).is_some());
    }

    /// `early-power` design 16.2: a saw bench, a grinder and a mixer set
    /// beside a shaft's end are driven by it and by no line; the same
    /// blocks with no shaft are as they were. A water wheel is a source for
    /// shafts only.
    #[test]
    fn stations_beside_a_shaft_are_driven_by_it() {
        let start = pbd_core::roads::nearest_key(Vec3::new(0.12, -0.7, 0.7).normalize()).unwrap();
        let run = straight(start, 5);
        let layer = 151u16;
        let mut save = WorldSave::memory_only();
        let mut set = |cell: u32, material: Material| {
            save.edits.set(Edit {
                cell,
                layer,
                material,
            })
        };
        set(run[0].0, Material::WaterWheel);
        set(run[1].0, Material::wooden_shaft(run[1].1));
        set(run[2].0, Material::Gearbox);
        set(run[3].0, Material::wooden_shaft(run[3].1));
        set(run[4].0, Material::Grinder);
        // A mixer on another side of the gearbox, and a mixer on its own.
        let beside = *pbd_core::roads::ring(run[2].0)
            .iter()
            .find(|c| **c != run[1].0 && **c != run[3].0)
            .unwrap();
        set(beside, Material::Mixer);
        let far = pbd_core::roads::nearest_key(Vec3::new(-0.5, 0.2, 0.84).normalize()).unwrap();
        set(far, Material::Mixer);
        let id = |c: u32| pbd_core::station::record_id(c, layer);
        assert_eq!(
            driven(&save, id(run[4].0), Material::Grinder),
            Some(Driven::Shaft(2.0))
        );
        assert_eq!(
            driven(&save, id(beside), Material::Mixer),
            Some(Driven::Shaft(2.0))
        );
        assert_eq!(driven(&save, id(far), Material::Mixer), None, "by hand");
        assert_eq!(station_now(&save, id(far), 300.0), 300.0, "world time");
        let mut now = PowerNow::default();
        now.refresh(&save);
        now.refresh_shafts(&save, None, &[]);
        assert!(now.nodes.iter().any(|n| n.kind == NodeKind::Wheel));
        assert!(now.networks.of.is_empty(), "the wheel joins no line");
        let net = now
            .shaft
            .network(id(run[0].0))
            .expect("the wheel is on the shafts");
        assert_eq!(now.shaft.network(id(run[4].0)), Some(net));
        assert_eq!(now.shaft.network(id(beside)), Some(net));
        assert_eq!(now.shaft.network(id(far)), None);
        // The river at the full flow for the last minute.
        let s = settings();
        now.flow.entry(id(run[0].0)).or_default().push(
            99.0,
            2.0 * s.water_mill.full_flow_m_s,
            s.water_mill.flow_mean_s,
        );
        decide(&mut now, &mut save, 100.0, None, None, None, None, None);
        assert_eq!(now.shaft_supply[&id(run[0].0)], s.water_mill.rated_kw);
        assert!(now.supply.is_empty(), "no line supply from a wheel");
        assert_eq!(now.share_of(id(run[4].0)), 20, "nothing draws: whole");
        // Their clocks are written once, at the shaft's share.
        assert_eq!(power::work_clock(&save.records, id(run[4].0)).share(), 20);
        assert_eq!(power::work_clock(&save.records, id(beside)).share(), 20);
        assert_eq!(power::work_clock(&save.records, id(far)).last, None);
        let counted = shaft_driven(&now, &save, &now.nodes);
        assert!(counted.contains(&(id(run[4].0), "shaft-grinder")));
        assert!(counted.contains(&(id(beside), "shaft-mixer")));
    }

    /// `early-power` design 15.1 and 15.3: a shaft set takes the axis
    /// nearest the view, or stands upright under a steep look; a windmill
    /// set faces the way the player looks; a level shaft out past its span
    /// is refused "Needs a support".
    #[test]
    fn a_shaft_and_a_windmill_are_set_by_the_view() {
        let cell = pbd_core::roads::nearest_key(Vec3::new(0.2, 0.4, -0.89).normalize()).unwrap();
        let up = pbd_core::cell_key::key_direction(cell).unwrap().normalize();
        let ring = pbd_core::roads::ring(cell);
        for (k, &n) in ring.iter().enumerate() {
            let to = pbd_core::cell_key::key_direction(n).unwrap().normalize() - up;
            assert_eq!(
                shaft_for_view(cell, to),
                Material::wooden_shaft((k % 3) as u8),
                "side {k}"
            );
        }
        assert_eq!(shaft_for_view(cell, up), Material::WoodenShaftUp);
        assert_eq!(shaft_for_view(cell, -up), Material::WoodenShaftUp);
        for f in 0..12u8 {
            assert_eq!(facing_for_view(cell, facing_direction(cell, f)), Some(f));
        }
        // A new windmill's first facing is stored with no turn to wait.
        let mut save = WorldSave::memory_only();
        save.edits.set(Edit {
            cell,
            layer: 151,
            material: Material::Windmill,
        });
        face_new_windmill(&mut save, (cell, 151), 7);
        let record = power::mill_record(&save.records, pbd_core::station::record_id(cell, 151));
        assert_eq!((record.facing, record.turned_s), (Some(7), None));
        assert!(record.sluice_open);
    }

    fn queued(save: &mut WorldSave, id: u64, station: &str, recipe: &str, at_s: f64) {
        let mut state = save
            .records
            .get(STATION_KIND, id)
            .and_then(|r| r.read::<StationState>())
            .unwrap_or_else(|| StationState {
                station: station.into(),
                jobs: Vec::new(),
            });
        state.jobs.push(pbd_core::station::Job {
            recipe: recipe.into(),
            queued_s: at_s,
        });
        let record = pbd_core::records::Record::of(
            STATION_KIND,
            id,
            pbd_core::station::STATION_SCHEMA,
            &state,
        );
        save.store(&Author::Player(0), vec![record]).unwrap();
    }

    /// `steam-and-coal-power` design 4, 5 and 7 (task 3.1, 3.3): a boiler
    /// fired with coal steams while the firing burns; the engine beside it
    /// gives its shaft 8 kW with no wind and no river; a rolling mill at
    /// the shaft's end rolls plate on that share. The fire out, the engine
    /// reads `No steam`, the shaft stands and a new job is not worked.
    #[test]
    fn a_fired_boiler_and_an_engine_roll_plate() {
        let engine =
            pbd_core::roads::nearest_key(Vec3::new(0.52, -0.33, 0.61).normalize()).unwrap();
        let run = straight(engine, 5);
        let layer = 151u16;
        let boiler = *pbd_core::roads::neighbours(engine)
            .iter()
            .find(|c| **c != run[1].0)
            .unwrap();
        // The mill stands past the run's end, where the last shaft points.
        let mill = {
            let r = pbd_core::roads::ring(run[4].0);
            let back = r.iter().position(|c| *c == run[3].0).unwrap();
            r[(back + 3) % 6]
        };
        let mut save = WorldSave::memory_only();
        let mut set = |cell: u32, material: Material| {
            save.edits.set(Edit {
                cell,
                layer,
                material,
            })
        };
        set(engine, Material::SteamEngine);
        set(boiler, Material::SteamBoiler);
        for &(cell, axis) in &run[1..5] {
            set(cell, Material::wooden_shaft(axis));
        }
        set(mill, Material::RollingMill);
        let id = |c: u32| pbd_core::station::record_id(c, layer);
        let recipes = Recipes(pbd_core::station::RecipeFile::default().resolve().unwrap());
        let mut now = PowerNow::default();
        now.refresh(&save);
        now.refresh_shafts(&save, None, &[]);
        let net = now.shaft.network(id(engine)).expect("the engine's shaft");
        assert_eq!(now.shaft.network(id(mill)), Some(net));
        let tick = |now: &mut PowerNow, save: &mut WorldSave, at_s: f64| {
            decide(now, save, at_s, None, None, None, Some(&recipes), None)
        };
        // Cold: no steam, nothing turns.
        tick(&mut now, &mut save, 90.0);
        assert_eq!(now.shaft_supply[&id(engine)], 0.0);
        assert_eq!(
            engine_line(&now, &save, id(engine), false),
            pbd_core::locale::tr("power.no_steam")
        );
        assert!(!now.shaft_turns(id(mill)));
        // Fired with coal, and plate queued at the mill.
        queued(&mut save, id(boiler), "steam-boiler", "fire-coal", 100.0);
        // The mill's queue runs on its own clock.
        let at = station_now(&save, id(mill), 100.0);
        queued(&mut save, id(mill), "rolling-mill", "steel-plate", at);
        tick(&mut now, &mut save, 100.0);
        let steam = pbd_core::steam::SteamSettings::shipped();
        assert_eq!(now.shaft_supply[&id(engine)], steam.engine.rated_kw);
        assert!(now.steaming.contains(&id(boiler)));
        let state = now.shaft_state_of(id(mill)).unwrap();
        assert_eq!(state.demand_kw, 5.0, "the mill's draw while it rolls");
        assert_eq!(now.share_of(id(mill)), 20);
        assert_eq!(
            engine_line(&now, &save, id(engine), false),
            pbd_core::locale::tr_with("power.shaft_share", &[("percent", &100u32)])
        );
        let counted = shaft_driven(&now, &save, &now.nodes);
        assert!(counted.contains(&(id(boiler), "boiler")));
        assert!(counted.contains(&(id(engine), "steam")));
        assert!(counted.contains(&(id(mill), "rolling-mill")));
        // The plate's 6 s pass on the mill's clock.
        tick(&mut now, &mut save, 107.0);
        let mill_state = |save: &WorldSave| {
            save.records
                .get(STATION_KIND, id(mill))
                .and_then(|r| r.read::<StationState>())
                .unwrap()
        };
        assert_eq!(
            mill_state(&save).head_progress(&recipes.0, station_now(&save, id(mill), 107.0)),
            Some(1.0),
            "the plate is rolled"
        );
        // The coal burns 240 s. The fire out: no steam, and a job queued
        // now is not worked however long it waits.
        tick(&mut now, &mut save, 341.0);
        assert_eq!(now.shaft_supply[&id(engine)], 0.0);
        assert!(now.steaming.is_empty());
        let at = station_now(&save, id(mill), 341.0);
        let mut state = mill_state(&save);
        state.jobs.clear();
        let record = pbd_core::records::Record::of(
            STATION_KIND,
            id(mill),
            pbd_core::station::STATION_SCHEMA,
            &state,
        );
        save.store(&Author::Player(0), vec![record]).unwrap();
        queued(&mut save, id(mill), "rolling-mill", "steel-plate", at);
        tick(&mut now, &mut save, 342.0);
        assert_eq!(now.share_of(id(mill)), 0, "asked and nothing made");
        tick(&mut now, &mut save, 343.0);
        let stood = station_now(&save, id(mill), 343.0);
        assert_eq!(
            station_now(&save, id(mill), 900.0),
            stood,
            "its clock stands"
        );
        assert!(
            mill_state(&save)
                .head_progress(&recipes.0, station_now(&save, id(mill), 900.0))
                .unwrap()
                < 1.0
        );
        assert_eq!(
            engine_line(&now, &save, id(engine), false),
            pbd_core::locale::tr("power.no_steam")
        );
    }

    /// `steam-and-coal-power` design 5: two engines beside one steaming
    /// boiler get half its steam each.
    #[test]
    fn two_engines_share_one_boiler() {
        let boiler = pbd_core::roads::nearest_key(Vec3::new(-0.2, 0.7, 0.68).normalize()).unwrap();
        let around = pbd_core::roads::neighbours(boiler);
        let layer = 151u16;
        let mut save = WorldSave::memory_only();
        for (cell, material) in [
            (boiler, Material::SteamBoiler),
            (around[0], Material::SteamEngine),
            (around[3], Material::SteamEngine),
        ] {
            save.edits.set(Edit {
                cell,
                layer,
                material,
            });
        }
        let id = |c: u32| pbd_core::station::record_id(c, layer);
        let pieces = power::shaft::pieces_of(&save.edits);
        let (supply, lit) = steam_supply(&save, &pieces, |_| true);
        assert_eq!(supply[&id(around[0])], 4.0);
        assert_eq!(supply[&id(around[3])], 4.0);
        assert!(lit.contains(&id(boiler)));
        let (supply, lit) = steam_supply(&save, &pieces, |_| false);
        assert_eq!(supply[&id(around[0])], 0.0);
        assert!(lit.is_empty());
    }

    /// `steam-and-coal-power` design 7 (task 3.2; CLAUDE.md, "Saved games
    /// survive every change"): a rolling mill on a water mill's line, as
    /// `advanced-smelting` built it, is on no shaft and still rolls on the
    /// line's share.
    #[test]
    fn a_rolling_mill_on_a_line_still_rolls() {
        let mill = pbd_core::roads::nearest_key(Vec3::new(0.31, 0.62, 0.72).normalize()).unwrap();
        let pole = pbd_core::roads::neighbours(mill)[0];
        let roller = *pbd_core::roads::neighbours(pole)
            .iter()
            .find(|c| **c != mill && !pbd_core::roads::neighbours(mill).contains(c))
            .unwrap();
        let layer = 151u16;
        let mut save = WorldSave::memory_only();
        for (cell, material) in [
            (mill, Material::WaterMill),
            (pole, Material::PowerPole),
            (roller, Material::RollingMill),
        ] {
            save.edits.set(Edit {
                cell,
                layer,
                material,
            });
        }
        let id = |c: u32| pbd_core::station::record_id(c, layer);
        let recipes = Recipes(pbd_core::station::RecipeFile::default().resolve().unwrap());
        let mut now = PowerNow::default();
        now.refresh(&save);
        now.refresh_shafts(&save, None, &[]);
        assert!(now.shaft.of.is_empty(), "no shaft network");
        assert!(networks_hold(&now, id(mill), id(roller)), "one line");
        assert_eq!(
            driven(&save, id(roller), Material::RollingMill),
            Some(Driven::Own(1.0))
        );
        let s = settings();
        now.flow.entry(id(mill)).or_default().push(
            99.0,
            2.0 * s.water_mill.full_flow_m_s,
            s.water_mill.flow_mean_s,
        );
        // Its queue runs on its work clock, which has not started.
        assert_eq!(station_now(&save, id(roller), 100.0), 0.0);
        queued(&mut save, id(roller), "rolling-mill", "steel-plate", 0.0);
        decide(
            &mut now,
            &mut save,
            100.0,
            None,
            None,
            None,
            Some(&recipes),
            None,
        );
        assert_eq!(now.loads[&id(roller)], 5.0, "its draw on the line");
        assert_eq!(now.share_of(id(roller)), 20);
        assert_eq!(
            station_now(&save, id(roller), 106.0),
            6.0,
            "the plate's 6 s"
        );
    }

    fn networks_hold(now: &PowerNow, a: u64, b: u64) -> bool {
        now.networks.network(a).is_some() && now.networks.network(a) == now.networks.network(b)
    }
}
