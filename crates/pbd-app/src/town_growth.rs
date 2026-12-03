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
use pbd_core::town_growth::layout;
use pbd_core::town_growth::{
    self as growth, Inputs, LIFE_KIND, PLAN_KIND, SCHEMA, Stage, TownLife, TownPlan, Tunables,
};
use std::collections::{BTreeMap, BTreeSet};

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

/// What `cell` is to this game's player (player 0, the in-process
/// server's) over the save's town plans: the server's own rule
/// (`town-growth` design 13), read here to say why before it refuses.
pub fn land_of(save: &WorldSave, cell: u32) -> pbd_core::town_growth::land::Land {
    let plans: Vec<(u64, TownPlan)> = save
        .records
        .of_kind(PLAN_KIND)
        .filter_map(|r| Some((r.id, r.read::<TownPlan>()?)))
        .collect();
    pbd_core::town_growth::land::land_at(
        plans.iter().map(|(site, plan)| (*site, plan)),
        cell,
        0,
        crate::planet::terrain::terrain_config().radius_m,
    )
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
                id: growth::player_house(*id),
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
    power: Option<Res<crate::power::PowerNow>>,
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
    let lined = power
        .as_deref()
        .map(|p| lined_towns(&save, &towns, p))
        .unwrap_or_default();
    for h in step_towns_lined(&mut save, &towns, sites, pieces, &t.0, today, &lined) {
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
    step_towns_lined(save, towns, sites, pieces, t, today, &BTreeSet::new())
}

/// The first plots of a world town by the growth layout rule (design 10):
/// on its footprint's free cells, never a lane, a building or a cell the
/// player has touched.
pub fn first_plots(save: &WorldSave, held: &Held, seed: u64) -> Vec<growth::Plot> {
    use pbd_core::settlement::record::Top;
    let built: BTreeSet<(i32, i32)> = held
        .town
        .buildings
        .iter()
        .flat_map(|b| b.cells.iter().map(|[c, r]| (*c, *r)))
        .collect();
    let cells: Vec<layout::LayoutCell> = held
        .town
        .cells
        .iter()
        .map(|tc| layout::LayoutCell {
            at: (tc.0, tc.1),
            key: u64::from(tc.2),
            street: tc.4 == Some(Top::Dirt) && !built.contains(&(tc.0, tc.1)),
            built: built.contains(&(tc.0, tc.1)),
            touched: save.yields.has_cell(tc.2),
        })
        .collect();
    let civic = held.town.buildings.iter().any(|b| {
        let n = b.name.to_lowercase();
        n.contains("well") || n.contains("fountain")
    });
    // Every world town has a trader, so it has its market.
    let has = layout::Has {
        market: true,
        civic,
    };
    layout::first_plots(&cells, held.town.anchor, has, seed)
}

/// Towns a live line reaches into, by site: a pole on a network a mill or
/// a windmill feeds, within the town's claim.
pub fn lined_towns(save: &WorldSave, towns: &Towns, now: &crate::power::PowerNow) -> BTreeSet<u32> {
    use pbd_core::power::NodeKind;
    let radius_m = crate::planet::planet_radius();
    let fed: BTreeSet<_> = now
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Mill | NodeKind::Windmill))
        .filter_map(|n| now.networks.network(n.id))
        .collect();
    let mut out = BTreeSet::new();
    for pole in now.nodes.iter().filter(|n| n.kind == NodeKind::Pole) {
        if !now
            .networks
            .network(pole.id)
            .is_some_and(|net| fed.contains(&net))
        {
            continue;
        }
        let Some(at) = pbd_core::cell_key::key_direction(pole.cell) else {
            continue;
        };
        for h in &towns.held {
            let Some(plan) = plan_of(save, h.site.id) else {
                continue;
            };
            if h.site.direction.angle_between(at) * radius_m <= plan.radius as f32 * growth::CELL_M
            {
                out.insert(h.site.id);
            }
        }
    }
    out
}

/// The plan's marked streets not yet paved.
pub fn unpaved_streets(save: &WorldSave, plan: &TownPlan) -> u32 {
    if plan.streets.is_empty() {
        return 0;
    }
    let built = pbd_core::roads::built(&save.records);
    plan.streets
        .iter()
        .filter(|&&c| !u32::try_from(c).is_ok_and(|k| built.contains_key(&k)))
        .count() as u32
}

/// A player's plan edit at a town (design 3), checked by the one rule and
/// written as the player.
pub fn edit_plan(
    save: &mut WorldSave,
    held: &Held,
    edit: &layout::PlanEdit,
    t: &Tunables,
) -> Result<(), layout::EditRefused> {
    let site = held.site.id;
    let plan = plan_of(save, site).ok_or(layout::EditRefused::OutsideClaim)?;
    let grid = TownGrid::of(save, held);
    let new = layout::edit_plan(&plan, edit, 0, &grid, t)?;
    let record = Record::of(PLAN_KIND, u64::from(site), SCHEMA, &new);
    if save.store(&Author::Player(0), vec![record]).is_some() {
        save.note_record_kinds(&[(PLAN_KIND, SCHEMA)]);
    }
    Ok(())
}

/// The finest cells round one town as the plot check reads them: the
/// plan's centre (its site id) at the town's own direction, and the
/// town's lanes and the paved roads as its streets.
pub struct TownGrid {
    pub site: u64,
    pub at: Vec3,
    /// The footprint's lanes and the world's paved road cells.
    pub streets: BTreeSet<u64>,
}

impl TownGrid {
    pub fn of(save: &WorldSave, held: &Held) -> TownGrid {
        use pbd_core::settlement::record::Top;
        let built: BTreeSet<(i32, i32)> = held
            .town
            .buildings
            .iter()
            .flat_map(|b| b.cells.iter().map(|[c, r]| (*c, *r)))
            .collect();
        let mut streets: BTreeSet<u64> = held
            .town
            .cells
            .iter()
            .filter(|tc| tc.4 == Some(Top::Dirt) && !built.contains(&(tc.0, tc.1)))
            .map(|tc| u64::from(tc.2))
            .collect();
        streets.extend(
            pbd_core::roads::built(&save.records)
                .keys()
                .map(|&k| u64::from(k)),
        );
        TownGrid {
            site: u64::from(held.site.id),
            at: held.site.direction,
            streets,
        }
    }

    fn direction(&self, k: u64) -> Option<Vec3> {
        if k == self.site {
            return Some(self.at);
        }
        u32::try_from(k)
            .ok()
            .and_then(pbd_core::cell_key::key_direction)
    }
}

impl growth::Grid for TownGrid {
    fn distance(&self, a: u64, b: u64) -> u32 {
        match (self.direction(a), self.direction(b)) {
            (Some(a), Some(b)) => (a.angle_between(b) * crate::planet::planet_radius()
                / growth::CELL_M)
                .round() as u32,
            _ => u32::MAX,
        }
    }
    fn adjacent(&self, a: u64, b: u64) -> bool {
        CellGrid.adjacent(a, b)
    }
    fn fronts_street(&self, cell: u64) -> bool {
        self.streets.contains(&cell)
            || u32::try_from(cell).is_ok_and(|c| {
                pbd_core::roads::neighbours(c)
                    .into_iter()
                    .any(|n| self.streets.contains(&u64::from(n)))
            })
    }
}

/// One cell of a town's claim as the plan screen draws it: its key and
/// where it lies, in cells east and north of the town's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanCell {
    pub key: u64,
    pub at: Vec2,
}

/// The cells of a claim of `radius` round `held` (design 3): the town's
/// anchor cell and every cell the plot check counts inside the claim, laid
/// flat on the ground's tangent plane.
pub fn claim_cells(held: &Held, radius: u32) -> Vec<PlanCell> {
    let anchor = held
        .town
        .cells
        .iter()
        .find(|tc| (tc.0, tc.1) == held.town.anchor)
        .map(|tc| tc.2)
        .or_else(|| pbd_core::roads::nearest_key(held.site.direction));
    let Some(anchor) = anchor else {
        return Vec::new();
    };
    let up = held.site.direction.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(up).try_normalize().unwrap_or(Vec3::X);
    let north = up.cross(east);
    let grid = TownGrid {
        site: u64::from(held.site.id),
        at: up,
        streets: BTreeSet::new(),
    };
    let per_cell = crate::planet::planet_radius() / growth::CELL_M;
    let mut seen = BTreeSet::from([anchor]);
    let mut ring = vec![anchor];
    let mut out = Vec::new();
    for _ in 0..=radius + 1 {
        let mut next = Vec::new();
        for &k in &ring {
            if growth::Grid::distance(&grid, grid.site, u64::from(k)) <= radius
                && let Some(d) = pbd_core::cell_key::key_direction(k)
            {
                out.push(PlanCell {
                    key: u64::from(k),
                    at: Vec2::new(d.dot(east), d.dot(north)) * per_cell,
                });
            }
            for n in pbd_core::roads::neighbours(k) {
                if seen.insert(n) {
                    next.push(n);
                }
            }
        }
        ring = next;
    }
    out.sort_by_key(|c| c.key);
    out
}

/// The claim's cell under a point, in the same cells east and north: the
/// nearest within half a cell.
pub fn cell_near(cells: &[PlanCell], p: Vec2) -> Option<u64> {
    cells
        .iter()
        .map(|c| (c.at.distance_squared(p), c.key))
        .filter(|(d, _)| *d <= 0.36)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, k)| k)
}

/// The plan screen's brushes (M15's Plan tab).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush {
    Plot(growth::PlotKind),
    Street,
    Erase,
}

impl Brush {
    pub const ALL: [Brush; 8] = [
        Brush::Plot(growth::PlotKind::House),
        Brush::Plot(growth::PlotKind::Field),
        Brush::Plot(growth::PlotKind::Pasture),
        Brush::Plot(growth::PlotKind::Market),
        Brush::Plot(growth::PlotKind::Workshop),
        Brush::Plot(growth::PlotKind::Civic),
        Brush::Street,
        Brush::Erase,
    ];

    pub fn name(self) -> pbd_core::locale::Localized {
        use growth::PlotKind as P;
        use pbd_core::locale::tr;
        match self {
            Brush::Plot(P::House) => tr("town_plan.brush.house"),
            Brush::Plot(P::Field) => tr("town_plan.brush.field"),
            Brush::Plot(P::Pasture) => tr("town_plan.brush.pasture"),
            Brush::Plot(P::Market) => tr("town_plan.brush.market"),
            Brush::Plot(P::Workshop) => tr("town_plan.brush.workshop"),
            Brush::Plot(P::Civic) => tr("town_plan.brush.civic"),
            Brush::Street => tr("town_plan.brush.street"),
            Brush::Erase => tr("town_plan.brush.erase"),
        }
    }
}

/// Why a plan edit was refused, as the plan screen says it.
pub fn refused_line(why: layout::EditRefused) -> pbd_core::locale::Localized {
    use growth::PlotRefused as P;
    use layout::EditRefused as E;
    use pbd_core::locale::tr;
    match why {
        E::Plot(P::Empty) | E::Unchanged => pbd_core::locale::Localized::empty(),
        E::Plot(P::TooBig) => tr("town_plan.refused.too_big"),
        E::Plot(P::OutsideClaim) | E::OutsideClaim => tr("town_plan.refused.outside"),
        E::Plot(P::NotContiguous) => tr("town_plan.refused.apart"),
        E::Plot(P::NoStreet) => tr("town_plan.refused.no_street"),
        E::Plot(P::Overlap) => tr("town_plan.refused.overlap"),
        E::NotYours => tr("town_plan.refused.not_yours"),
    }
}

/// A town's needs today (design 6), as the plan screen's bars show them.
pub fn needs_now(
    save: &WorldSave,
    held: &Held,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    t: &Tunables,
) -> Option<growth::Needs> {
    let site = held.site.id;
    let (life, plan) = (life_of(save, site)?, plan_of(save, site)?);
    let sold = sold_of(save).get(&site).copied().unwrap_or(0.0);
    let inputs = inputs_for(
        held,
        &life,
        &plan,
        sites,
        pieces,
        sold,
        t,
        crate::planet::planet_radius(),
    );
    Some(growth::needs(&life, &inputs, t))
}

/// How each of a world town's buildings is drawn as its life leaves it
/// (design 9, task 4.4): a weathered template house in the weathered
/// textures, and dark once it has stood empty `dark_days`. A town with no
/// record is drawn as laid.
pub fn looks(save: &WorldSave, held: &Held) -> pbd_core::settlement::record::Looks {
    let Some(life) = life_of(save, held.site.id) else {
        return Default::default();
    };
    let t = tunables();
    let names: Vec<String> = held
        .town
        .buildings
        .iter()
        .map(|b| b.name.to_lowercase())
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    house_looks(&life, &growth::template_houses(&refs, t), t)
}

/// [`looks`] of `life` over its template `houses`.
pub fn house_looks(
    life: &TownLife,
    houses: &[growth::House],
    t: &Tunables,
) -> pbd_core::settlement::record::Looks {
    use pbd_core::settlement::record::Look;
    let lived: BTreeSet<u64> = life.households.iter().map(|h| h.house).collect();
    houses
        .iter()
        .filter_map(|h| {
            let weathered = life.weathered.contains(&h.id);
            let empty_days = life.empty_days.get(&h.id).copied().unwrap_or(0);
            let dark = weathered || (!lived.contains(&h.id) && empty_days >= t.dark_days);
            let at = usize::try_from(h.id).ok()?;
            (weathered || dark).then_some((at, Look { weathered, dark }))
        })
        .collect()
}

/// The boundary stones round a town's claim (design 1, task 4.4): the
/// baked stone at [`growth::BOUNDARY_STONES`] points evenly round the
/// claim's edge, on the natural ground, facing the town; none in the sea.
/// Planet-centred, as a town's own faces are.
pub fn boundary_stones(
    save: &WorldSave,
    held: &Held,
    config: &pbd_core::planet_gen::TerrainConfig,
) -> Vec<pbd_core::building::cut::Prop> {
    let Some(plan) = plan_of(save, held.site.id) else {
        return Vec::new();
    };
    let up = held.site.direction.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(up).try_normalize().unwrap_or(Vec3::X);
    let north = up.cross(east);
    let arc = (plan.radius as f32 + 0.5) * growth::CELL_M / config.radius_m;
    let turn = (pbd_core::economy::jobs::mix(u64::from(held.site.id)) % 360) as f32;
    (0..growth::BOUNDARY_STONES)
        .filter_map(|k| {
            let a = (turn + k as f32 * 360.0 / growth::BOUNDARY_STONES as f32).to_radians();
            let out = east * a.cos() + north * a.sin();
            let d = (up * arc.cos() + out * arc.sin()).normalize();
            let ground = pbd_core::planet_gen::surface_altitude(config, d).floor();
            if ground < config.sea_level_m {
                return None;
            }
            Some(pbd_core::building::cut::Prop {
                model: growth::BOUNDARY_STONE,
                at: d * (config.radius_m + ground),
                up: d,
                front: (up - d * up.dot(d)).normalize_or(east),
                tall_m: None,
            })
        })
        .collect()
}

/// The town nearest `direction`, by site: the map opens its plan.
pub fn nearest_town(towns: &Towns, direction: Vec3) -> Option<u32> {
    towns
        .held
        .iter()
        .min_by(|a, b| {
            a.site
                .direction
                .angle_between(direction)
                .total_cmp(&b.site.direction.angle_between(direction))
        })
        .map(|h| h.site.id)
}

/// The planet's finest cells as the plot check reads them. A plan's centre
/// is its town's site id, not a cell, so a distance from it is none.
pub struct CellGrid;

impl growth::Grid for CellGrid {
    fn distance(&self, a: u64, b: u64) -> u32 {
        let d = |k: u64| {
            u32::try_from(k)
                .ok()
                .and_then(pbd_core::cell_key::key_direction)
        };
        match (d(a), d(b)) {
            (Some(a), Some(b)) => (a.angle_between(b) * crate::planet::planet_radius()
                / growth::CELL_M)
                .round() as u32,
            _ => 0,
        }
    }
    fn adjacent(&self, a: u64, b: u64) -> bool {
        match (u32::try_from(a), u32::try_from(b)) {
            (Ok(a), Ok(b)) => pbd_core::roads::neighbours(a).contains(&b),
            _ => false,
        }
    }
    fn fronts_street(&self, _cell: u64) -> bool {
        false
    }
}

/// [`step_towns`] with the towns a live line reaches ([`lined_towns`]).
pub fn step_towns_lined(
    save: &mut WorldSave,
    towns: &Towns,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    t: &Tunables,
    today: u64,
    lined: &BTreeSet<u32>,
) -> Vec<pbd_core::missions::Happened> {
    let radius_m = crate::planet::planet_radius();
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
            plots: first_plots(save, h, seed),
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
            growth::serve_at(Some(site), &mut life, &served);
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
            let mut inputs = inputs;
            inputs.unpaved_streets = unpaved_streets(save, &plan);
            inputs.lined = lined.contains(&site);
            let seed = pbd_core::economy::jobs::mix(save.seed() ^ u64::from(site));
            let stepped = growth::step(day, &life, &inputs, t, seed);
            // The claim's growth is its own proposal: a plan the player has
            // edited refuses it, and the day's life is still taken.
            let mut grown = None;
            let records = vec![Record::of(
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
                    grown = Some(Record::of(PLAN_KIND, u64::from(site), SCHEMA, &plan));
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
            if let Some(record) = grown
                && let Err(why) = save.propose(
                    &author(site),
                    Proposal {
                        edits: Vec::new(),
                        records: vec![record],
                    },
                )
            {
                info!("town claim at {site} kept as the player left it: {why:?}");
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

pub mod sites;
pub mod tree;

#[cfg(test)]
mod tests;

/// The towns whose plan marked `cell` as a street (design 3), of `towns`
/// (site, direction): a paved one counts for their street missions.
pub fn streets_paved(save: &WorldSave, towns: &[(u32, Vec3)], cell: u32) -> Vec<u32> {
    towns
        .iter()
        .filter(|(site, _)| {
            plan_of(save, *site).is_some_and(|p| p.streets.contains(&u64::from(cell)))
        })
        .map(|(site, _)| *site)
        .collect()
}

/// Raise `line <site>:line` when a live line first reaches a town's claim
/// this opening (design 5, the power want's mission). The towns already
/// lined when the world opens raise nothing: their line was there before
/// any mission could be taken for it.
pub fn raise_town_lines(
    save: Option<Res<WorldSave>>,
    towns: Option<Res<Towns>>,
    power: Option<Res<crate::power::PowerNow>>,
    mut did: MessageWriter<Did>,
    mut seen: Local<Option<(u64, BTreeSet<u32>)>>,
) {
    let (Some(save), Some(towns), Some(power)) = (save, towns, power) else {
        return;
    };
    if !power.is_changed() && seen.is_some() {
        return;
    }
    let now = lined_towns(&save, &towns, &power);
    for site in lines_new(&mut seen, save.serial(), &now) {
        did.write(Did::new(
            Kind::Line,
            pbd_core::economy::jobs::scoped(site, "line"),
            1,
        ));
    }
}

/// The towns newly lined since the last look in this opening (`serial`):
/// none on the first look.
pub fn lines_new(
    seen: &mut Option<(u64, BTreeSet<u32>)>,
    serial: u64,
    now: &BTreeSet<u32>,
) -> Vec<u32> {
    let fresh = match seen.as_ref() {
        Some((s, before)) if *s == serial => now.difference(before).copied().collect(),
        _ => Vec::new(),
    };
    *seen = Some((serial, now.clone()));
    fresh
}

/// A town's stage and people, as its board shows them.
pub fn standing_line(save: &WorldSave, site: u32) -> Option<pbd_core::locale::Localized> {
    let life = life_of(save, site)?;
    // The population counts the growth tree's houses, and the stage
    // follows it; a stage is never lost (design 7, 14.2).
    let people = tree::population(save, site);
    let t = tunables();
    let stage = life
        .stage
        .max(growth::tree::stage_of(people, t.village_at, t.town_at));
    let stage = match stage {
        Stage::Hamlet => pbd_core::locale::tr("town_growth.stage.hamlet"),
        Stage::Village => pbd_core::locale::tr("town_growth.stage.village"),
        Stage::Town => pbd_core::locale::tr("town_growth.stage.town"),
    };
    Some(pbd_core::locale::tr_with(
        "town_growth.standing",
        &[("stage", &stage), ("count", &people)],
    ))
}

/// The households of `site` living in houses the player built, as
/// townsfolk standing at those houses (design 4 and 13): a house's site
/// origin cell, on its base layer.
pub fn residents(
    save: &WorldSave,
    sites: &Sites,
    site: u32,
    scene: &str,
) -> Vec<pbd_core::townsfolk::Person> {
    let Some(life) = life_of(save, site) else {
        return Vec::new();
    };
    growth::in_player_houses(&life)
        .into_iter()
        .filter_map(|(house, h)| {
            let s = sites.by_id.get(&house)?;
            let at = pbd_core::cell_key::key_direction(s.body.chart.origin)?;
            let altitude = pbd_core::column::layer_altitude(usize::from(s.body.chart.base));
            Some((at, altitude, h.seed))
        })
        .enumerate()
        .map(|(n, (at, altitude, seed))| {
            pbd_core::townsfolk::resident(
                site,
                n as u32,
                seed,
                at,
                altitude,
                scene,
                crate::planet::generator_version(),
            )
        })
        .collect()
}
