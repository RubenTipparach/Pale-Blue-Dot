//! Early automation in the world (`early-automation`): the host's settle,
//! the stores the pieces hold, the network's switches and loads, the
//! irrigated cells and the aqueducts as they stand.
//!
//! The rules are `pbd_core::automation`'s; this only gathers what they read
//! and writes what they decide. The pieces are the blocks an edit placed;
//! their joins and chains are derived from them when the edits change. Each
//! chain settles every `settle_s` world seconds (and when one of its pieces
//! is opened): the stations run their standing orders from their hoppers to
//! their bins, the chutes and belts pour on, and the stores that changed are
//! written in one `store` call under the chain's own author
//! (`@wauto:chain/<id>`). A joined game never settles: it reads the stores
//! the host wrote.
//!
//! Nothing in transit is an entity: the goods on a chute or a belt and the
//! boats in a channel are drawn from [`AutomationNow`] by the desktop's
//! batches.

use crate::planet::{PlanetContact, PlanetFine, planet_radius};
use crate::power::{PowerNow, material_at};
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::automation::aqueduct::{self, Boat, Boats, BoatsBody, Cut, Loading, Unloading};
use pbd_core::automation::{
    self as auto, AutomationSettings, ChainState, Drive, FlowRun, Kind, Layout, Placed, StationAt,
    StationRun, Status,
};
use pbd_core::farming::water::Source;
use pbd_core::inventory::Item;
use pbd_core::missions::infrastructure::events;
use pbd_core::records::{Author, Record};
use pbd_core::station::{STATION_KIND, StationState};
use pbd_core::terrain::Material;
use pbd_core::vehicle::hold::Hold;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// `automation.ron`, read once.
pub fn settings() -> &'static AutomationSettings {
    static SETTINGS: OnceLock<AutomationSettings> = OnceLock::new();
    SETTINGS.get_or_init(crate::config::automation_settings)
}

/// How many slots the store at `(cell, layer)` holds: a hopper's, a bin's,
/// a trap's, a loader's; a chest's twenty for anything else.
pub fn store_size(save: &WorldSave, cell: u32, layer: u16) -> usize {
    material_at(save, cell, layer)
        .and_then(|m| auto::slots_of(settings(), m))
        .unwrap_or(pbd_core::chest::CHEST)
}

/// Whether a block holds goods F opens beside the pack: a chest, or an
/// automation store.
pub fn is_store(material: Material) -> bool {
    material == Material::Chest || auto::slots_of(settings(), material).is_some()
}

fn cell_layer(id: u64) -> (u32, u16) {
    ((id >> 16) as u32, (id & 0xffff) as u16)
}

/// The store a piece holds, as the save has it.
pub fn read_store(save: &WorldSave, id: u64) -> Hold {
    let (cell, layer) = cell_layer(id);
    crate::chests::read(save, cell, layer)
}

/// A piece's derived state, for its panel and the eye on it.
#[derive(Clone, Debug, PartialEq)]
pub struct AqueductNow {
    /// Its site's id.
    pub site: u64,
    pub build: aqueduct::Build,
    pub line: Vec<u32>,
    pub cuts: Vec<Cut>,
    /// Its source's water, if any runs.
    pub source: Option<Source>,
    /// How far the water runs, cells from the head.
    pub wet: u16,
    /// Its loader, the loader's place on the line, its unloader and the
    /// unloader's bin.
    pub loader: Option<(u64, u16)>,
    pub unloader: Option<u64>,
    pub bin: Option<u64>,
    /// The boats in it at the last settle, and when.
    pub boats: Vec<Boat>,
    pub settled_s: f64,
    pub status: Status,
}

/// The automation as it stands: the pieces, their joins and what the last
/// settles said.
#[derive(Resource, Default)]
pub struct AutomationNow {
    seen: Option<(u64, u64, usize)>,
    pub pieces: Vec<Placed>,
    pub stations: Vec<StationAt>,
    pub layout: Layout,
    /// Each chain's last settle, world seconds (in memory: a world opened
    /// settles from its first frame).
    last: BTreeMap<u64, f64>,
    /// Each station's state at its last settle.
    pub status: BTreeMap<u64, Status>,
    /// Each flow (a chute's or a belt run's id): its rate and the moment of
    /// its last settle, for the goods drawn on it.
    pub flowing: BTreeMap<u64, (f32, f64)>,
    carry: BTreeMap<u64, f64>,
    pub aqueducts: BTreeMap<u64, AqueductNow>,
    /// The cells irrigated now, and the water they are given.
    pub irrigated: BTreeMap<u32, Source>,
    /// Cells a running flume or a fed feed hopper serves, for a pen: water
    /// and food.
    pub watered: BTreeSet<u32>,
    pub fed: BTreeSet<u32>,
    /// Powered fence cells (Survival worlds).
    pub fence: BTreeSet<u32>,
    /// Each fence's nearest predator, cells, as the hunt last saw it: what
    /// its draw reads.
    pub fence_alarm: BTreeMap<u64, u16>,
    /// A fish trap's last settle, by id.
    traps: BTreeMap<u64, f64>,
    /// When the served cells were last derived.
    served_s: Option<f64>,
    /// The fed pens' day, for the infrastructure tree's watch.
    pub watch: pbd_core::missions::infrastructure::events::AutoWatch,
    /// The missions' events since [`raise_events`] last raised them
    /// (`infrastructure-missions` 3.6).
    pub happened: Vec<pbd_core::missions::Happened>,
}

impl AutomationNow {
    /// Read the pieces again and rebuild the joins when the edits moved.
    pub fn refresh(&mut self, save: &WorldSave) -> bool {
        let seen = (
            save.edits.revision(),
            save.serial(),
            save.records
                .of_kind(pbd_core::building::site::SITE_RECORD)
                .count()
                + save
                    .records
                    .of_kind(pbd_core::building::PIECE_RECORD)
                    .count(),
        );
        if self.seen == Some(seen) {
            return false;
        }
        self.seen = Some(seen);
        self.pieces = auto::placed_of(&save.edits);
        self.stations = auto::stations_of(&save.edits);
        self.layout = auto::layout(
            settings(),
            &self.pieces,
            &self.stations,
            &pbd_core::roads::neighbours,
        );
        true
    }

    /// A piece's chain.
    pub fn chain_of(&self, id: u64) -> Option<u64> {
        self.layout.chain_of.get(&id).copied()
    }

    /// Forget a chain's last settle, so it settles at once (a piece of it
    /// opened, design 8).
    pub fn settle_now(&mut self, id: u64) {
        if let Some(chain) = self.chain_of(id) {
            self.last.remove(&chain);
        }
    }

    fn kind_at(&self, id: u64) -> Option<Kind> {
        self.pieces.iter().find(|p| p.id == id).map(|p| p.kind)
    }

    /// The pieces of one kind.
    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Placed> {
        self.pieces.iter().filter(move |p| p.kind == kind)
    }
}

/// Where a cell's layer is, planet-centred (a query, never stored).
fn at_layer(cell: u32, layer: u16, up_m: f32) -> Option<Vec3> {
    let d = pbd_core::cell_key::key_direction(cell)?.normalize();
    Some(d * (planet_radius() + pbd_core::column::layer_altitude(usize::from(layer)) + up_m))
}

/// Water beside `cell` at `layer` or the two over it: `Some(true)` for the
/// sea, `Some(false)` for a river or a lake.
fn water_beside(contact: &PlanetContact, cell: u32, layer: u16) -> Option<bool> {
    let sea_top = pbd_core::column::layer_altitude(crate::planet::column::sea_layer()) + 0.25;
    let mut cells = vec![cell];
    cells.extend(pbd_core::roads::neighbours(cell));
    for c in cells {
        for l in [layer, layer + 1, layer + 2] {
            let Some(point) = at_layer(c, l, 0.5) else {
                continue;
            };
            if let Some(top) = contact.drawn_water(point).flatten() {
                return Some(top <= sea_top);
            }
        }
    }
    None
}

/// The world author an aqueduct's settle is written under.
fn aqueduct_author(site: u64) -> Author {
    Author::World {
        process: "auto".into(),
        kind: "aqueduct".into(),
        id: site,
    }
}

/// The world author the irrigation of a plot is written under.
fn irrigation_author(cell: u32) -> Author {
    Author::World {
        process: "auto".into(),
        kind: pbd_core::farming::PLOT_KIND.into(),
        id: u64::from(cell),
    }
}

/// A store's record.
fn store_record(id: u64, hold: &Hold) -> Record {
    let (cell, layer) = cell_layer(id);
    crate::chests::record(cell, layer, hold)
}

/// A boat's cargo in the save's stack text, and back.
fn boats_record(site: u64, boats: &Boats) -> Record {
    let body = BoatsBody {
        boats: boats
            .boats
            .iter()
            .map(|b| (b.at, crate::saves::format::stack_text(b.cargo)))
            .collect(),
        next_launch_s: boats.next_launch_s,
    };
    Record::of(aqueduct::BOATS_KIND, site, aqueduct::BOATS_SCHEMA, &body)
}

fn boats_of(save: &WorldSave, site: u64) -> Boats {
    let Some(body) = save
        .records
        .get(aqueduct::BOATS_KIND, site)
        .and_then(|r| r.read::<BoatsBody>())
    else {
        return Boats::default();
    };
    Boats {
        boats: body
            .boats
            .iter()
            .map(|(at, text)| Boat {
                at: *at,
                cargo: crate::saves::format::stack_of(text).flatten(),
            })
            .collect(),
        next_launch_s: body.next_launch_s,
    }
}

/// The share a station's drive gives it now, in steps, and why it stands
/// at none.
fn station_drive(
    power: &PowerNow,
    save: &WorldSave,
    st: &StationAt,
    from_s: f64,
    to_s: f64,
) -> (f64, Option<Status>) {
    let ps = crate::power::settings();
    // A fitted grinder or mixer is the line's, one on a windmill's floor
    // the wind's (`early-power`, "Fittings"); else as its block is.
    let drive = match crate::power::driven(save, st.id, st.material) {
        Some(crate::power::Driven::Floor(w, _)) => {
            let share = power.share_of(w);
            return if share == 0 {
                (0.0, Some(Status::NoWind))
            } else {
                (f64::from(ps.fraction(share)), None)
            };
        }
        Some(crate::power::Driven::Own(_))
            if pbd_core::power::fitted_on(&save.records, st.id, st.material).is_some() =>
        {
            Some(Drive::Electric)
        }
        // A grinder or a mixer a shaft drives runs at its shaft network's
        // share (`early-automation` design 18), read as any powered
        // station's is.
        Some(crate::power::Driven::Shaft(_)) => Some(Drive::Electric),
        _ => auto::drive_of(st.material),
    };
    match drive {
        Some(Drive::Wind) => {
            let share = power.share_of(st.id);
            if share == 0 {
                (0.0, Some(Status::NoWind))
            } else {
                (f64::from(ps.fraction(share)), None)
            }
        }
        Some(Drive::Electric) => {
            let share = power.share_of(st.id);
            if share == 0 {
                (0.0, Some(Status::NoPower))
            } else {
                (f64::from(ps.fraction(share)), None)
            }
        }
        Some(Drive::Hand) => match auto::hand_of(&save.records, st.id) {
            None => (0.0, Some(Status::Idle)),
            Some(hand) => {
                let h = &settings().hired_hand;
                let day = (to_s / f64::from(pbd_core::daylight::DAY_S)) as u64;
                if hand.wages_due(day) {
                    return (0.0, Some(Status::WagesDue));
                }
                let worked = auto::hand_work_s(h, &hand, from_s, to_s);
                let span = (to_s - from_s).max(1e-6);
                (worked / span, None)
            }
        },
        None => (0.0, Some(Status::Idle)),
    }
}

/// Settle every chain that is due, the fish traps and the aqueducts, then
/// the irrigated cells (design 8). The host's; a joined game only reads.
#[allow(clippy::too_many_arguments)]
pub fn settle(
    mut now: ResMut<AutomationNow>,
    mut save: ResMut<WorldSave>,
    power: Res<PowerNow>,
    sun: Option<Res<crate::sky::Sun>>,
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    recipes: Option<Res<crate::config::Recipes>>,
    farm: Option<Res<crate::config::FarmConfig>>,
    fauna: Option<Res<crate::config::FaunaConfig>>,
) {
    let Some(sun) = sun else { return };
    let now_s = sun.clock.seconds;
    let moved = now.refresh(&save);
    if now.pieces.is_empty()
        && !save
            .records
            .of_kind(pbd_core::building::site::SITE_RECORD)
            .any(|_| true)
    {
        // Nothing automated in this world: nothing to read or write.
        return;
    }
    let loaded = |cell: u32| {
        fine.as_deref()
            .is_none_or(|f| f.set.finest_index_of(cell).is_some())
    };
    // The served cells again when the pieces moved, and once a world second
    // (a source starting or stopping, a gate, a share).
    let served = moved || now.served_s.is_none_or(|t| (now_s - t).abs() >= 1.0);
    if served {
        now.served_s = Some(now_s);
        derive_served(&mut now, &save, &power, contact.as_deref());
    }
    if save.joined() {
        return;
    }
    let s = settings();
    let book = recipes.as_deref().map(|r| &r.0);
    let chains: Vec<u64> = now.layout.chains().into_iter().collect();
    for chain in chains {
        let members = now.layout.members(chain);
        // Outside the loaded area a chain waits (design 10).
        if !members.iter().all(|&id| loaded(cell_layer(id).0)) {
            continue;
        }
        let last = now.last.get(&chain).copied();
        if !auto::due(s, last, now_s) {
            continue;
        }
        now.last.insert(chain, now_s);
        let Some(from_s) = last.filter(|&t| t <= now_s) else {
            continue;
        };
        let elapsed = now_s - from_s;
        settle_chain(
            &mut now, &mut save, chain, &members, book, &power, from_s, now_s, elapsed,
        );
    }
    settle_traps(&mut now, &mut save, fauna.as_deref(), now_s, &loaded);
    settle_aqueducts(&mut now, &mut save, contact.as_deref(), now_s, &loaded);
    if served && let Some(farm) = farm.as_deref() {
        let watered = irrigate(&now, &mut save, &farm.0, now_s);
        now.happened.extend(events::auto("watered", watered));
    }
    // A pen kept fed and watered by its pieces, once a world day.
    let day = (now_s / f64::from(pbd_core::daylight::DAY_S)).max(0.0) as u64;
    let pen = now.fed.intersection(&now.watered).next().is_some();
    if let Some(h) = events::fed(&mut now.watch, day, pen) {
        now.happened.push(h);
    }
    if served {
        burn_wood(&now, &mut save);
    }
}

#[allow(clippy::too_many_arguments)]
fn settle_chain(
    now: &mut AutomationNow,
    save: &mut WorldSave,
    chain: u64,
    members: &[u64],
    book: Option<&pbd_core::station::RecipeBook>,
    power: &PowerNow,
    from_s: f64,
    now_s: f64,
    elapsed: f64,
) {
    let s = settings();
    let member: BTreeSet<u64> = members.iter().copied().collect();
    let mut stores: BTreeMap<u64, Hold> = BTreeMap::new();
    for &id in members {
        if now.kind_at(id).is_some_and(|k| {
            matches!(
                k,
                Kind::Hopper | Kind::Bin | Kind::FeedHopper | Kind::Loader | Kind::Unloader
            )
        }) {
            stores.insert(id, read_store(save, id));
        }
    }
    let mut stations = Vec::new();
    let mut carries_before = BTreeMap::new();
    for st in now.stations.clone() {
        if !member.contains(&st.id) {
            continue;
        }
        let (Some(&hopper), Some(&bin)) = (
            now.layout.hopper_of.get(&st.id),
            now.layout.bin_of.get(&st.id),
        ) else {
            continue;
        };
        let recipe = auto::order_of(&save.records, st.id)
            .and_then(|code| book.and_then(|b| b.get(&code)).cloned());
        let (mut rate, stopped) = station_drive(power, save, &st, from_s, now_s);
        // A job queued by hand goes first (design 6): the order waits.
        let busy = book.is_some_and(|b| {
            save.records
                .get(STATION_KIND, st.id)
                .and_then(|r| r.read::<StationState>())
                .is_some_and(|q| q.working(b, crate::power::station_now(save, st.id, now_s)))
        });
        if busy {
            rate = 0.0;
        }
        let speed = crate::power::driven(save, st.id, st.material).map_or(1.0, |d| d.speed());
        let carry = auto::work_of(&save.records, st.id).carry_s;
        carries_before.insert(st.id, carry);
        stations.push(StationRun {
            id: st.id,
            hopper,
            bin,
            recipe,
            rate: rate * speed,
            carry_s: carry,
            stopped,
        });
    }
    let mut flows = Vec::new();
    for l in now.layout.chutes.iter().filter(|l| member.contains(&l.via)) {
        flows.push(FlowRun {
            link: l.clone(),
            items_per_s: s.chute.items_per_s,
            carry: now.carry.get(&l.via).copied().unwrap_or(0.0),
        });
    }
    for run in &now.layout.belts {
        let Some(link) = run.link.as_ref().filter(|l| member.contains(&l.via)) else {
            continue;
        };
        let share = run.drive.map_or(0, |d| power.share_of(d));
        flows.push(FlowRun {
            link: link.clone(),
            items_per_s: s.belt.items_per_s * crate::power::settings().fraction(share),
            carry: now.carry.get(&link.via).copied().unwrap_or(0.0),
        });
    }
    if stations.is_empty() && flows.is_empty() {
        return;
    }
    let mut state = ChainState {
        stores,
        stations,
        flows,
    };
    let done = auto::settle(&mut state, elapsed);
    // What the stations made on their own and the belts carried
    // (`infrastructure-missions` 3.5, 3.6).
    for st in &state.stations {
        if let (Some(recipe), Some((_, jobs))) = (&st.recipe, done.stations.get(&st.id)) {
            now.happened
                .extend(events::station_made(recipe, *jobs, true));
        }
    }
    let belted: u32 = now
        .layout
        .belts
        .iter()
        .filter_map(|r| r.link.as_ref())
        .filter_map(|l| done.moved.get(&l.via))
        .sum();
    now.happened.extend(events::auto("belt", belted));
    let mut records = Vec::new();
    for id in &done.changed {
        if let Some(hold) = state.stores.get(id) {
            records.push(store_record(*id, hold));
        }
    }
    for st in &state.stations {
        if carries_before.get(&st.id) != Some(&st.carry_s) {
            records.push(auto::work_record(
                st.id,
                &auto::OrderWork {
                    carry_s: st.carry_s,
                },
            ));
        }
        if let Some((status, _)) = done.stations.get(&st.id) {
            now.status.insert(st.id, *status);
        }
    }
    for f in &state.flows {
        now.carry.insert(f.link.via, f.carry);
        let moving = done.moved.get(&f.link.via).copied().unwrap_or(0) > 0;
        now.flowing.insert(
            f.link.via,
            (if moving { f.items_per_s } else { 0.0 }, now_s),
        );
    }
    if records.is_empty() {
        return;
    }
    let wrote_work = records.iter().any(|r| r.kind == auto::WORK_KIND);
    if save.store(&auto::chain_author(chain), records).is_none() {
        warn!("automation: the save did not take chain {chain}'s settle");
        return;
    }
    let mut kinds = vec![(pbd_core::chest::CHEST_KIND, pbd_core::chest::CHEST_SCHEMA)];
    if wrote_work {
        kinds.push((auto::WORK_KIND, auto::WORK_SCHEMA));
    }
    save.note_record_kinds(&kinds);
}

/// The small common fish a trap in moving water catches: those that bite,
/// live in a river and are no longer than a hand span.
fn small_fish(fauna: &crate::config::FaunaConfig) -> Vec<u16> {
    fauna
        .0
        .roster(pbd_core::fauna::HOME_BODY)
        .iter()
        .enumerate()
        .filter(|(_, sp)| {
            sp.can_bite()
                && sp.water.contains(&pbd_core::fauna::WaterClass::River)
                && sp.length_m <= 0.35
        })
        .map(|(i, _)| i as u16)
        .collect()
}

fn settle_traps(
    now: &mut AutomationNow,
    save: &mut WorldSave,
    fauna: Option<&crate::config::FaunaConfig>,
    now_s: f64,
    loaded: &impl Fn(u32) -> bool,
) {
    let s = settings();
    let Some(fauna) = fauna else { return };
    let traps: Vec<Placed> = now.of_kind(Kind::FishTrap).copied().collect();
    if traps.is_empty() {
        return;
    }
    let small = small_fish(fauna);
    for t in traps {
        if !loaded(t.cell) {
            continue;
        }
        let last = now.traps.get(&t.id).copied();
        if !auto::due(s, last, now_s) {
            continue;
        }
        now.traps.insert(t.id, now_s);
        let Some(from_s) = last.filter(|&x| x <= now_s) else {
            continue;
        };
        let mut hold = read_store(save, t.id);
        let room: u32 = hold.slots.iter().filter(|x| x.is_none()).count() as u32 * 16;
        let catch = auto::trap_catch(&s.fish_trap, t.cell, from_s, now_s, &small, room);
        if catch.is_empty() {
            continue;
        }
        let before = hold.clone();
        for fish in catch {
            auto::give(&mut hold, Item::Fish(fish), 1);
        }
        if hold != before {
            let author = Author::World {
                process: "auto".into(),
                kind: "trap".into(),
                id: t.id,
            };
            if save
                .store(&author, vec![store_record(t.id, &hold)])
                .is_some()
            {
                save.note_record_kinds(&[(
                    pbd_core::chest::CHEST_KIND,
                    pbd_core::chest::CHEST_SCHEMA,
                )]);
            }
        }
    }
}

/// The aqueducts as they stand (design 16): each site with an aqueduct
/// plan, its line and cuts, how far its water runs and from what, its
/// loader and unloader.
fn derive_aqueducts(
    now: &AutomationNow,
    save: &WorldSave,
    contact: Option<&PlanetContact>,
) -> BTreeMap<u64, AqueductNow> {
    let s = settings();
    let standing = pbd_core::building::from_records(&save.records);
    let mut out = BTreeMap::new();
    for (site, body) in pbd_core::building::site::sites(&save.records) {
        let Some(plan) = body.aqueduct else {
            continue;
        };
        let line = aqueduct::trace(&plan);
        let Ok(cuts) =
            aqueduct::check(&plan, &s.aqueduct, &line, &|c| plan.ground.get(&c).copied())
        else {
            continue;
        };
        let pieces = aqueduct::pieces(plan.build, &cuts);
        let run_standing: Vec<bool> = cuts
            .iter()
            .map(|c| {
                pieces
                    .iter()
                    .filter(|p| matches!(p.shape, pbd_core::building::Shape::Aqueduct { cell, part: aqueduct::Part::Run, .. } if cell == c.cell))
                    .all(|p| standing.get(&p.id()).is_some_and(|q| q == p))
            })
            .collect();
        let beside = |kind: Kind, i: usize| -> Option<&Placed> {
            let c = cuts.get(i)?;
            let mut around = pbd_core::roads::neighbours(c.cell);
            around.push(c.cell);
            now.of_kind(kind)
                .filter(|p| around.contains(&p.cell) && p.layer.abs_diff(c.bed) <= 1)
                .min_by_key(|p| p.id)
        };
        let gates: Vec<bool> = (0..cuts.len())
            .map(|i| beside(Kind::Gate, i).is_some_and(|g| !auto::switch_on(&save.records, g.id)))
            .collect();
        let head = &cuts[0];
        let noria = now.of_kind(Kind::Noria).any(|n| {
            (n.cell == head.cell || pbd_core::roads::neighbours(head.cell).contains(&n.cell))
                && contact.is_some_and(|c| crate::power::flow_at(c, n.cell, n.layer).is_some())
        });
        let well = standing.values().any(|p| {
            matches!(p.shape, pbd_core::building::Shape::Well { cell, part: pbd_core::building::well::Part::Windlass, .. }
                if cell == head.cell || pbd_core::roads::neighbours(head.cell).contains(&cell))
        });
        let water = contact.and_then(|c| water_beside(c, head.cell, head.bed));
        let source = aqueduct::source_of(noria, well, water);
        let wet = aqueduct::wet_to(source, &run_standing, &gates) as u16;
        let loader =
            (0..cuts.len()).find_map(|i| beside(Kind::Loader, i).map(|p| (p.id, i as u16)));
        let unloader = beside(Kind::Unloader, cuts.len() - 1).map(|p| p.id);
        let bin = unloader.and_then(|u| now.layout.unloader_bin.get(&u).copied());
        let old = now.aqueducts.get(&site);
        out.insert(
            site,
            AqueductNow {
                site,
                build: plan.build,
                line,
                cuts,
                source,
                wet,
                loader,
                unloader,
                bin,
                boats: old
                    .map(|o| o.boats.clone())
                    .unwrap_or_else(|| boats_of(save, site).boats),
                settled_s: old.map_or(0.0, |o| o.settled_s),
                status: match source {
                    None => Status::NoWater,
                    Some(Source::Salt) => Status::SaltWater,
                    Some(Source::Fresh) if gates.iter().any(|g| *g) => Status::GateShut,
                    Some(Source::Fresh) => Status::Running,
                },
            },
        );
    }
    out
}

/// The cells the running flumes and aqueduct outlets water, the pens they
/// and the feed hoppers serve, and the powered fences (derived, never
/// saved).
fn derive_served(
    now: &mut AutomationNow,
    save: &WorldSave,
    power: &PowerNow,
    contact: Option<&PlanetContact>,
) {
    let s = settings();
    now.aqueducts = derive_aqueducts(now, save, contact);
    let mut irrigated: BTreeMap<u32, Source> = BTreeMap::new();
    let mut watered = BTreeSet::new();
    let tilled = |c: u32| {
        save.records
            .get(pbd_core::farming::PLOT_KIND, u64::from(c))
            .is_some()
    };
    for n in now.of_kind(Kind::Noria) {
        let turning = contact.is_some_and(|c| crate::power::flow_at(c, n.cell, n.layer).is_some());
        if !turning {
            continue;
        }
        let flume = auto::flume_of(&s.noria, n, &now.pieces, &pbd_core::roads::neighbours);
        let Some(end) = flume.last() else {
            continue;
        };
        watered.insert(end.cell);
        watered.extend(pbd_core::roads::neighbours(end.cell));
        for c in auto::watered_cells(
            end.cell,
            s.noria.water_radius_cells,
            s.noria.max_cells,
            &tilled,
            &pbd_core::roads::neighbours,
        ) {
            irrigated.insert(c, Source::Fresh);
        }
    }
    for a in now.aqueducts.values() {
        if usize::from(a.wet) < a.cuts.len() || a.source != Some(Source::Fresh) {
            continue;
        }
        let Some(end) = a.cuts.last() else {
            continue;
        };
        watered.insert(end.cell);
        watered.extend(pbd_core::roads::neighbours(end.cell));
        for c in auto::watered_cells(
            end.cell,
            s.aqueduct.outlet_radius_cells,
            s.aqueduct.outlet_max_cells,
            &tilled,
            &pbd_core::roads::neighbours,
        ) {
            irrigated.insert(c, Source::Fresh);
        }
    }
    let mut fed = BTreeSet::new();
    for f in now.of_kind(Kind::FeedHopper) {
        if !read_store(save, f.id).is_empty() {
            fed.insert(f.cell);
            fed.extend(pbd_core::roads::neighbours(f.cell));
        }
    }
    let survival = save.mode() == pbd_core::survival::WorldMode::Survival;
    let fence: BTreeSet<u32> = now
        .of_kind(Kind::Fence)
        .filter(|f| survival && power.share_of(f.id) > 0)
        .map(|f| f.cell)
        .collect();
    now.irrigated = irrigated;
    now.watered = watered;
    now.fed = fed;
    now.fence = fence;
}

fn settle_aqueducts(
    now: &mut AutomationNow,
    save: &mut WorldSave,
    _contact: Option<&PlanetContact>,
    now_s: f64,
    loaded: &impl Fn(u32) -> bool,
) {
    let s = settings();
    let sites: Vec<u64> = now.aqueducts.keys().copied().collect();
    for site in sites {
        let a = now.aqueducts[&site].clone();
        if !a.cuts.iter().all(|c| loaded(c.cell)) {
            continue;
        }
        if a.loader.is_none() && a.boats.is_empty() {
            continue;
        }
        let key = site | (1 << 63);
        let last = now.last.get(&key).copied();
        if !auto::due(s, last, now_s) {
            continue;
        }
        now.last.insert(key, now_s);
        let Some(from_s) = last.filter(|&t| t <= now_s) else {
            continue;
        };
        let mut boats = Boats {
            boats: a.boats.clone(),
            next_launch_s: boats_of(save, site).next_launch_s,
        };
        let before = boats.clone();
        let mut loader_store = a.loader.map(|(id, _)| read_store(save, id));
        let mut dock = a.unloader.map(|id| read_store(save, id));
        let mut bin = a.bin.map(|id| read_store(save, id));
        let (l0, d0, b0) = (loader_store.clone(), dock.clone(), bin.clone());
        let goods = |h: &Option<Hold>| -> u32 {
            h.as_ref().map_or(0, |h| {
                h.slots.iter().flatten().map(|s| u32::from(s.count)).sum()
            })
        };
        let landed_before = goods(&bin) + goods(&dock);
        let len = a.cuts.len() as u16;
        let loading = match (loader_store.as_mut(), a.loader) {
            (Some(store), Some((_, at))) => Some(Loading { store, at }),
            _ => None,
        };
        // Cargo goes to the bin under the unloader, or its own slots.
        let unloading = match (dock.as_mut(), bin.as_mut()) {
            (Some(dock), Some(bin)) => Some(Unloading { bin, boats: dock }),
            _ => None,
        };
        aqueduct::settle_boats(
            &s.aqueduct,
            &mut boats,
            loading,
            unloading,
            len,
            a.wet,
            from_s,
            now_s,
        );
        // The goods the boats landed (`infrastructure-missions` 3.6).
        let landed = (goods(&bin) + goods(&dock)).saturating_sub(landed_before);
        now.happened.extend(events::auto("boat", landed));
        let mut records = Vec::new();
        if boats != before {
            records.push(boats_record(site, &boats));
        }
        for (id, after, was) in [
            (a.loader.map(|l| l.0), &loader_store, &l0),
            (a.unloader, &dock, &d0),
            (a.bin, &bin, &b0),
        ] {
            if let (Some(id), Some(h)) = (id, after.as_ref())
                && after != was
            {
                records.push(store_record(id, h));
            }
        }
        if let Some(entry) = now.aqueducts.get_mut(&site) {
            entry.boats = boats.boats.clone();
            entry.settled_s = now_s;
        }
        if records.is_empty() {
            continue;
        }
        if save.store(&aqueduct_author(site), records).is_some() {
            save.note_record_kinds(&[
                (aqueduct::BOATS_KIND, aqueduct::BOATS_SCHEMA),
                (pbd_core::chest::CHEST_KIND, pbd_core::chest::CHEST_SCHEMA),
            ]);
        }
    }
}

/// A wooden aqueduct in a wildfire's path burns (design 16.2): every
/// standing piece of it in a burning cell is taken down, and its run stops
/// at the gap ([`aqueduct::wet_to`]). A stone one does not burn.
fn burn_wood(now: &AutomationNow, save: &mut WorldSave) {
    let s = settings();
    let live = pbd_core::fire::blaze::live(&save.records);
    if live.is_empty() {
        return;
    }
    let standing = pbd_core::building::from_records(&save.records);
    for a in now.aqueducts.values() {
        if !s.aqueduct.build(a.build).burns {
            continue;
        }
        let burning: BTreeSet<u32> = a
            .cuts
            .iter()
            .map(|c| c.cell)
            .filter(|c| live.iter().any(|(_, b)| b.burning_at(*c).is_some()))
            .collect();
        if burning.is_empty() {
            continue;
        }
        let gone: Vec<Record> = standing
            .values()
            .filter(|p| p.kit == a.build.kit())
            .filter(|p| matches!(p.shape, pbd_core::building::Shape::Aqueduct { cell, .. } if burning.contains(&cell)))
            .map(pbd_core::building::removed)
            .collect();
        if !gone.is_empty() && save.store(&aqueduct_author(a.site), gone).is_some() {
            info!("AUTO aqueduct {} burnt at {} cells", a.site, burning.len());
        }
    }
}

/// A plot's soil, as the farm reads it: its cell's climate and the world's
/// crop water time.
fn soil_of(save: &WorldSave, cell: u32, layer: u16) -> pbd_core::farming::Soil {
    let climate = pbd_core::cell_key::key_direction(cell).and_then(|d| {
        let height = pbd_core::column::layer_altitude(usize::from(layer)) + 1.0;
        let biome =
            pbd_core::planet_gen::biome_at(crate::planet::terrain_config(), d.normalize(), height);
        pbd_core::farming::Climate::of(biome)
    });
    pbd_core::farming::Soil {
        climate,
        since_s: save.crop_water_since(),
    }
}

/// Hand the irrigated cells to `crop-water`'s rule (`Plot::irrigated_by`):
/// each plot that starts or stops being irrigated is written once, under
/// the automation's author.
fn irrigate(
    now: &AutomationNow,
    save: &mut WorldSave,
    farm: &pbd_core::farming::FarmSettings,
    now_s: f64,
) -> u32 {
    use pbd_core::farming::{PLOT_KIND, PLOT_SCHEMA, Plot};
    let changed: Vec<(u32, bool, Plot)> = save
        .records
        .of_kind(PLOT_KIND)
        .filter_map(|r| Some((r.id as u32, r.read::<Plot>()?)))
        .filter_map(|(cell, plot)| {
            let soil = soil_of(save, cell, plot.layer);
            let here = now.irrigated.get(&cell).copied();
            plot.irrigated_by(farm, soil, here, now_s)
                .map(|p| (cell, !plot.irrigated && p.irrigated, p))
        })
        .collect();
    let mut watered = 0;
    for (cell, first, plot) in changed {
        let record = Record::of(PLOT_KIND, u64::from(cell), PLOT_SCHEMA, &plot);
        if save.store(&irrigation_author(cell), vec![record]).is_none() {
            break;
        }
        watered += u32::from(first);
    }
    watered
}

/// What an automation block draws from the line now, kW (the load hook
/// `early-power` left): the saw bench while it works, a belt's drive while
/// goods are on its belt, a fence while a predator is near (none known to
/// the line: the fence's draw is the hunt's, design 3).
pub fn draw_kw(
    now: &AutomationNow,
    save: &WorldSave,
    material: Material,
    id: u64,
    hand_busy: bool,
) -> Option<f32> {
    let s = settings();
    match material {
        Material::SawBench => Some(
            if hand_busy || now.status.get(&id) == Some(&Status::Running) {
                s.saw_bench.draw_kw
            } else {
                0.0
            },
        ),
        Material::BeltDrive => {
            let run = now.layout.belts.iter().find(|r| r.drive == Some(id))?;
            // Goods wait in its bin: it carries (and draws) while they do.
            let carrying = run
                .link
                .as_ref()
                .is_some_and(|l| !read_store(save, l.from).is_empty());
            Some(auto::belt_draw_kw(&s.belt, run.cells.len(), carrying))
        }
        Material::ElectricFence => Some(auto::fence_draw_kw(
            &s.fence,
            save.mode() == pbd_core::survival::WorldMode::Survival,
            1,
            now.fence_alarm.get(&id).copied(),
        )),
        _ => None,
    }
}

/// The switches open now (design A7): each lever set off, and each daylight
/// switch by day, with the dusk hysteresis (`was` holds each one's state
/// before).
pub fn open_switches(
    save: &WorldSave,
    nodes: &[pbd_core::power::Node],
    clock: pbd_core::daylight::Clock,
    was: &mut BTreeMap<u64, bool>,
) -> BTreeSet<u64> {
    let mut open = BTreeSet::new();
    for n in nodes
        .iter()
        .filter(|n| n.kind == pbd_core::power::NodeKind::Switch)
    {
        let (cell, layer) = cell_layer(n.id);
        match material_at(save, cell, layer) {
            Some(Material::Lever) => {
                if !auto::switch_on(&save.records, n.id) {
                    open.insert(n.id);
                }
            }
            Some(Material::DaylightSwitch) => {
                let up = pbd_core::cell_key::key_direction(cell).unwrap_or(Vec3::Y);
                let before = was.get(&n.id).copied().unwrap_or(false);
                let on = auto::daylight_on(clock, up, before);
                was.insert(n.id, on);
                if !on {
                    open.insert(n.id);
                }
            }
            _ => {}
        }
    }
    was.retain(|id, _| nodes.iter().any(|n| n.id == *id));
    open
}

/// Whether a piece may be placed at `(cell, layer)` (design 2, 16, 17):
/// a noria or a fish trap on moving water, a chute with a bin and a hopper
/// it can pour between, a belt within its length and rise, a fence in a
/// Survival world only. The refusal's words, or none.
pub fn may_place(
    save: &WorldSave,
    contact: Option<&PlanetContact>,
    material: Material,
    cell: u32,
    layer: u16,
) -> Result<(), pbd_core::locale::Localized> {
    let s = settings();
    let Some(kind) = auto::kind_of(material) else {
        return Ok(());
    };
    match kind {
        Kind::Noria | Kind::FishTrap => {
            let flow = contact.and_then(|c| crate::power::flow_at(c, cell, layer));
            pbd_core::power::water_mill_site(&crate::power::settings().water_mill, flow)
                .map_err(|r| r.text())
        }
        Kind::Fence => {
            auto::may_place_fence(save.mode() == pbd_core::survival::WorldMode::Survival)
                .map_err(|r| r.text())
        }
        Kind::Chute | Kind::Belt => {
            let mut pieces = auto::placed_of(&save.edits);
            let new = Placed::new(cell, layer, kind);
            pieces.push(new);
            pieces.sort();
            let l = auto::layout(s, &pieces, &[], &pbd_core::roads::neighbours);
            if kind == Kind::Chute {
                if l.chutes.iter().any(|c| c.via == new.id) {
                    return Ok(());
                }
                let has_bin = pieces.iter().any(|p| {
                    p.kind == Kind::Bin
                        && (p.cell == cell || pbd_core::roads::neighbours(cell).contains(&p.cell))
                });
                return Err(if has_bin {
                    auto::Refused::NotDownhill.text()
                } else {
                    auto::Refused::NoBin.text()
                });
            }
            let Some(run) = l.belts.iter().find(|r| r.cells.contains(&new.id)) else {
                return Ok(());
            };
            let layers: Vec<u16> = run.cells.iter().map(|id| cell_layer(*id).1).collect();
            auto::belt_fits(&s.belt, &layers).map_err(|r| r.text())
        }
        _ => Ok(()),
    }
}

/// What the eye on a piece reads: its state's words.
pub fn look_line(
    now: &AutomationNow,
    save: &WorldSave,
    piece: &Placed,
) -> pbd_core::locale::Localized {
    let status = match piece.kind {
        Kind::Lever | Kind::Gate => {
            if auto::switch_on(&save.records, piece.id) {
                Status::Running
            } else if piece.kind == Kind::Gate {
                Status::GateShut
            } else {
                Status::NoPower
            }
        }
        Kind::FishTrap => {
            let hold = read_store(save, piece.id);
            if hold.slots.iter().all(Option::is_some) {
                Status::TrapFull
            } else {
                Status::Running
            }
        }
        Kind::Noria | Kind::Flume => {
            if now.watered.is_empty() {
                Status::NoWater
            } else {
                Status::Watered
            }
        }
        Kind::Belt | Kind::BeltDrive => {
            let run = now
                .layout
                .belts
                .iter()
                .find(|r| r.cells.contains(&piece.id) || r.drive == Some(piece.id));
            match run.and_then(|r| r.link.as_ref()) {
                Some(l) if now.flowing.get(&l.via).is_some_and(|f| f.0 > 0.0) => Status::Running,
                Some(_) => Status::NoPower,
                None => Status::Idle,
            }
        }
        Kind::Loader | Kind::Unloader => now
            .aqueducts
            .values()
            .find(|a| a.loader.map(|l| l.0) == Some(piece.id) || a.unloader == Some(piece.id))
            .map_or(Status::Idle, |a| {
                if a.status == Status::Running
                    && a.loader.map(|l| l.0) == Some(piece.id)
                    && auto::count(&read_store(save, piece.id), aqueduct::boat_item()) == 0
                {
                    Status::NoBoats
                } else {
                    a.status
                }
            }),
        _ => Status::Running,
    };
    status.text()
}

/// Raise the power's and the automation's mission events as the missions'
/// [`crate::missions::Did`] (`infrastructure-missions` 3.5, 3.6): the host's
/// tick and settle decided them.
pub fn raise_events(
    power: Option<ResMut<PowerNow>>,
    mut now: ResMut<AutomationNow>,
    did: Option<ResMut<Messages<crate::missions::Did>>>,
) {
    let mut got = std::mem::take(&mut now.happened);
    if let Some(mut power) = power {
        got.append(&mut power.happened);
    }
    let Some(mut did) = did else { return };
    for h in got {
        info!("INFRA mission event {:?} {} {}", h.kind, h.what, h.count);
        did.write(crate::missions::Did(h));
    }
}

/// The automation's systems, in the order they read each other: after the
/// power tick, before what is drawn.
pub fn plugin(app: &mut App) {
    app.init_resource::<AutomationNow>().add_systems(
        Update,
        (settle, raise_events)
            .chain()
            .run_if(resource_exists::<WorldSave>)
            .after(crate::power::tick),
    );
}

#[cfg(test)]
mod tests;
