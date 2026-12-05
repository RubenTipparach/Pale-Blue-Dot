//! Construction sites in the world (`building-planner` design 5 to 9): the
//! planner's data read from the assets, the player's sites read back from
//! the save and charted onto their cells, and every change to a site or a
//! blueprint written through the save's durable path before anything is
//! drawn. The rules are the core's (`pbd_core::building::{plan, planner,
//! site, costs}`); the desktop draws the ghosts and strikes the pieces.

use crate::builds::{PATCH_REACH_M, patch_round};
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::building::costs::{CostTable, Goods};
use pbd_core::building::plan::{Charted, chart_plan};
use pbd_core::building::planner::Tunables;
use pbd_core::building::presets::Presets;
use pbd_core::building::site::{
    BLUEPRINT_RECORD, BLUEPRINT_SCHEMA, BlueprintBody, SITE_RECORD, SITE_SCHEMA, SiteBody,
    blueprint_record, next_id, site_record, sites,
};
use pbd_core::inventory::Slots;
use pbd_core::records::Author;
use pbd_core::settlement::chart::Patch;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The planner's tunables, cost table and presets
/// (`assets/config/building_planner.ron`, `building_costs.ron`,
/// `blueprints.ron`), checked.
#[derive(Resource, Clone)]
pub struct PlannerData {
    pub tun: Tunables,
    pub costs: CostTable,
    /// The table before cement (`building_costs_v0.ron`), kept for the sites
    /// set out under it (`townsfolk` design 41b): never edited.
    pub costs_v0: CostTable,
    pub presets: Presets,
    /// The wild plants' rule, for what stands in a site's cells.
    pub farm: pbd_core::farming::FarmSettings,
}

impl PlannerData {
    /// The table a site with `bill` pays from (`SiteBody::bill`).
    pub fn costs_for(&self, bill: u32) -> &CostTable {
        if bill < pbd_core::building::site::BILL_CEMENT {
            &self.costs_v0
        } else {
            &self.costs
        }
    }

    /// The table site `id` pays from; today's for one not set out yet.
    pub fn costs_of_site(&self, sites: &Sites, id: u64) -> &CostTable {
        sites
            .by_id
            .get(&id)
            .map_or(&self.costs, |s| self.costs_for(s.body.bill))
    }
}

impl Default for PlannerData {
    fn default() -> Self {
        load()
    }
}

/// Read and check the planner's three files.
pub fn load() -> PlannerData {
    fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
        let path = crate::paths::assets_dir().join("config").join(name);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }
    let tun: Tunables = read("building_planner.ron");
    tun.validate()
        .unwrap_or_else(|e| panic!("building_planner.ron: {e}"));
    let costs: CostTable = read("building_costs.ron");
    costs
        .validate()
        .unwrap_or_else(|e| panic!("building_costs.ron: {e}"));
    let costs_v0: CostTable = read("building_costs_v0.ron");
    costs_v0
        .validate()
        .unwrap_or_else(|e| panic!("building_costs_v0.ron: {e}"));
    PlannerData {
        tun,
        costs,
        costs_v0,
        presets: read("blueprints.ron"),
        farm: crate::config::farm_settings(),
    }
}

/// What the site's strike is doing this frame (`hammers` design 3, 10),
/// written by the strike and read only to draw: the hammer in hand and the
/// struck piece's fade-in. The strike's rule is the core's
/// (`building::hammer::StrikeClock`); this is its state, shown.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SiteStrike {
    /// The mallet or the hammer striking, while F works on a piece.
    pub striker: Option<pbd_core::building::hammer::Striker>,
    /// The shovel or pickaxe F digs a dig piece with, carried and shown in
    /// hand while it strikes (`building-planner`, "One rule").
    pub dig_tool: Option<pbd_core::inventory::Tool>,
    /// Seconds since F was pressed this press.
    pub since_s: f32,
    /// The rule's first stroke and beat, s (`building_planner.ron`).
    pub first_s: f32,
    pub beat_s: f32,
}

/// A site as it stands: its record, and its plan charted onto its cells.
#[derive(Clone)]
pub struct SiteShown {
    pub body: SiteBody,
    pub patch: Arc<Patch>,
    pub charted: Charted,
}

/// The player's sites, read from the save whenever their records change.
#[derive(Resource, Default)]
pub struct Sites {
    pub by_id: BTreeMap<u64, SiteShown>,
    /// The save opening and the site records' size when last read.
    stamp: (u64, usize),
    /// Bumped by every change, for whatever is drawn from the sites.
    pub revision: u64,
}

/// A site's plan charted where it stands: its origin cell's patch, and the
/// pieces. `None` where the cells there no longer chart it (a world whose
/// cells cannot change, so a corrupt record).
pub fn chart_site(body: &SiteBody) -> Option<(Arc<Patch>, Charted)> {
    if body.wall.is_some()
        || body.well.is_some()
        || body.shipyard.is_some()
        || body.hangar.is_some()
    {
        return chart_traced(body);
    }
    let direction = pbd_core::cell_key::key_direction(body.chart.origin)?;
    let patch = Arc::new(patch_round(direction, PATCH_REACH_M));
    let at = patch.keys.iter().position(|&k| k == body.chart.origin)?;
    let charted = chart_plan(
        &patch,
        &body.plan,
        at,
        usize::from(body.chart.turn),
        body.chart.base,
    )
    .ok()?;
    Some((patch, charted))
}

/// The presets and tunables a traced site's pieces are read with: the
/// shipped files, which the planner's data reads too.
fn traced_data() -> &'static (Presets, Tunables) {
    static DATA: std::sync::OnceLock<(Presets, Tunables)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let d = load();
        (d.presets, d.tun)
    })
}

/// The cells a traced site's pieces stand on, and how far round them a
/// patch reaches: the middle of its line and the farthest cell from it.
pub fn traced_reach(body: &SiteBody) -> Option<(Vec3, f32)> {
    // A hangar's footprint round its origin (`vehicle-yards` design 13).
    if let Some(h) = &body.hangar {
        let spec = traced_data().0.yard(&h.preset)?.hangar.as_ref()?;
        let d = pbd_core::cell_key::key_direction(body.chart.origin)?;
        let reach = pbd_core::building::hangar::layout(spec).reach() as f32;
        return Some((d, reach * pbd_core::sites::FINE_SPACING_M + 12.0));
    }
    let cells: Vec<u32> = match (&body.wall, &body.well, &body.shipyard) {
        (Some(w), _, _) => pbd_core::building::wall::trace(w),
        (None, Some(w), _) => vec![w.cell],
        // A shipyard's footprint, and a margin for its mouth and the cells
        // across its walls (`vehicle-yards` design 10).
        (None, None, Some(y)) => {
            let (mid, reach) = reach_over(&y.ground.keys().copied().collect::<Vec<_>>())?;
            return Some((mid, reach + 8.0));
        }
        _ => return None,
    };
    reach_over(&cells)
}

/// The middle of `cells` and how far round it a patch must reach to hold
/// them all.
pub fn reach_over(cells: &[u32]) -> Option<(Vec3, f32)> {
    let dirs: Vec<Vec3> = cells
        .iter()
        .filter_map(|&c| pbd_core::cell_key::key_direction(c))
        .collect();
    let mid = dirs
        .iter()
        .fold(Vec3::ZERO, |s, d| s + *d)
        .try_normalize()?;
    let far = dirs
        .iter()
        .map(|d| d.angle_between(mid))
        .fold(0.0f32, f32::max);
    Some((mid, far * crate::planet::planet_radius() + 12.0))
}

/// A town wall's or a well's site charted where it stands (design 16,
/// 18): a patch round its line and the core's pieces of it.
/// The patch over `cells`, for a wall changed mid-build: its old line and
/// its new one.
pub fn patch_over(cells: &[u32]) -> Option<Arc<Patch>> {
    let (mid, reach) = reach_over(cells)?;
    Some(Arc::new(patch_round(mid, reach)))
}

fn chart_traced(body: &SiteBody) -> Option<(Arc<Patch>, Charted)> {
    let (mid, reach) = traced_reach(body)?;
    let patch = Arc::new(patch_round(mid, reach));
    let (presets, tun) = traced_data();
    let cells = pbd_core::building::Cells::new(&patch);
    let charted = pbd_core::building::wall::site_pieces(body, presets, tun, &cells)?;
    Some((patch, charted))
}

impl Sites {
    /// Read the sites again when the save's site records have changed.
    pub fn follow(&mut self, save: &WorldSave) {
        let stamp = (
            save.serial(),
            save.records
                .of_kind(SITE_RECORD)
                .map(|r| r.body.len() + 1)
                .sum::<usize>(),
        );
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let mut by_id = BTreeMap::new();
        for (id, body) in sites(&save.records) {
            // A site whose plan is the same as before keeps its chart.
            if let Some(old) = self.by_id.remove(&id)
                && old.body.plan == body.plan
                && old.body.chart == body.chart
                && old.body.wall == body.wall
                && old.body.well == body.well
                && old.body.shipyard == body.shipyard
            {
                by_id.insert(id, SiteShown { body, ..old });
                continue;
            }
            match chart_site(&body) {
                Some((patch, charted)) => {
                    by_id.insert(
                        id,
                        SiteShown {
                            body,
                            patch,
                            charted,
                        },
                    );
                }
                None => warn!("building site {id} does not chart where it stands"),
            }
        }
        self.by_id = by_id;
        self.revision += 1;
    }
}

/// Write a site's record as the player's, the first time noting the kind in
/// the world's identity. `false`, and nothing kept, once the save's writer
/// has failed.
pub fn store_site(save: &mut WorldSave, id: u64, body: &SiteBody) -> bool {
    if save
        .store(&Author::Player(0), vec![site_record(id, body)])
        .is_none()
    {
        return false;
    }
    save.note_record_kinds(&[(SITE_RECORD, SITE_SCHEMA)]);
    true
}

/// Write a site's record with the pack after it, in one line: scaffolding
/// paid for or given back.
pub fn store_site_with_hands(
    save: &mut WorldSave,
    id: u64,
    body: &SiteBody,
    carried: &Slots,
) -> bool {
    save.store_with_hands(site_record(id, body), SITE_SCHEMA, carried)
}

/// Set a site out (design 5): its record written, the next id counted up.
pub fn set_out(save: &mut WorldSave, body: &SiteBody) -> Option<u64> {
    let id = next_id(&save.records, SITE_RECORD);
    store_site(save, id, body).then_some(id)
}

/// Keep a blueprint as the player's own (design 9): `id` to change one, or
/// the next id.
pub fn store_blueprint(save: &mut WorldSave, id: Option<u64>, body: &BlueprintBody) -> Option<u64> {
    let id = id.unwrap_or_else(|| next_id(&save.records, BLUEPRINT_RECORD));
    save.store(&Author::Player(0), vec![blueprint_record(id, body)])?;
    save.note_record_kinds(&[(BLUEPRINT_RECORD, BLUEPRINT_SCHEMA)]);
    Some(id)
}

/// `carried` with `goods` taken out, or the first good it lacks and how many.
/// In debug mode (`debug-mode`) nothing is taken and nothing lacks.
pub fn take_goods(carried: &Slots, goods: &Goods) -> Result<Slots, (String, u32)> {
    take_goods_as(carried, goods, crate::debug_mode::on())
}

/// [`take_goods`], free when `free`.
pub fn take_goods_as(carried: &Slots, goods: &Goods, free: bool) -> Result<Slots, (String, u32)> {
    if free {
        return Ok(carried.clone());
    }
    let mut after = carried.clone();
    for (name, n) in goods {
        let Some(item) = pbd_core::station::item_named(name) else {
            continue;
        };
        if after.count(item) < *n || !after.take_item(item, *n as u16) {
            return Err((name.clone(), *n));
        }
    }
    Ok(after)
}

/// `carried` with `goods` given back, or `None` where the pack has no room.
/// In debug mode nothing comes back, as nothing was taken.
pub fn give_goods(carried: &Slots, goods: &Goods) -> Option<Slots> {
    give_goods_as(carried, goods, crate::debug_mode::on())
}

/// [`give_goods`], nothing given when `free`.
pub fn give_goods_as(carried: &Slots, goods: &Goods, free: bool) -> Option<Slots> {
    if free {
        return Some(carried.clone());
    }
    let mut after = carried.clone();
    for (name, n) in goods {
        let Some(item) = pbd_core::station::item_named(name) else {
            continue;
        };
        if after.give(item, *n as u16) > 0 {
            return None;
        }
    }
    Some(after)
}

/// Each marked cell with the cells before and after it on its line, and the
/// stakes' cells.
pub type SiteMarks = (Vec<(u32, (Option<u32>, Option<u32>))>, Vec<u32>);

/// The lime lines and survey stakes of every unfinished site (design 5):
/// each cell along a ground storey's outside, marked from the cell before
/// it round the room to the cell after, in the paving marks' bits
/// (`townsfolk` 39a); and the cells the stakes stand in. A finished site
/// has neither.
pub fn site_marks(records: &pbd_core::records::Records) -> SiteMarks {
    use pbd_core::building::plan::PlanCells;
    use pbd_core::building::site::{outline, progress, stake_spots};
    type Marks = SiteMarks;
    // Asked every frame by the stakes: worked out again only when a site
    // or a piece record changes.
    static LAST: std::sync::Mutex<Option<(u64, Marks)>> = std::sync::Mutex::new(None);
    let mut text = String::new();
    for r in records.of_kind(SITE_RECORD) {
        text.push_str(&r.body);
    }
    text.push_str(
        &records
            .of_kind(pbd_core::building::PIECE_RECORD)
            .count()
            .to_string(),
    );
    let stamp = pbd_core::river_cache::fnv(text.as_bytes());
    if let Some((at, marks)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *at == stamp
    {
        return marks.clone();
    }
    let pieces = pbd_core::building::from_records(records);
    let mut marks = Vec::new();
    let mut stakes = Vec::new();
    for body in sites(records).into_values() {
        let Some((patch, charted)) = chart_site(&body) else {
            continue;
        };
        if progress(&charted, body.marked.len(), &pieces).finished {
            continue;
        }
        // A wall's lime runs along its line, cell to cell, its stakes at its
        // turns; a well's is its one cell.
        if let Some(w) = &body.wall {
            let line = pbd_core::building::wall::trace(w);
            let n = line.len();
            for (i, &key) in line.iter().enumerate() {
                let before = (i > 0 || w.closed).then(|| line[(i + n - 1) % n]);
                let after = (i + 1 < n || w.closed).then(|| line[(i + 1) % n]);
                marks.push((key, (before, after)));
            }
            stakes.extend(w.stakes.iter().copied());
            continue;
        }
        if let Some(w) = &body.well {
            marks.push((w.cell, (None, None)));
            continue;
        }
        // A shipyard's lime round its basin: the coping cells its dock
        // walls stand against (`vehicle-yards` design 10).
        if body.shipyard.is_some() {
            let mut ring = std::collections::BTreeSet::new();
            for (_, p) in &charted {
                if let pbd_core::building::Shape::Yard {
                    across,
                    part: pbd_core::building::shipyard::Part::DockWall,
                    ..
                } = p.shape
                {
                    ring.insert(across);
                }
            }
            marks.extend(ring.into_iter().map(|c| (c, (None, None))));
            continue;
        }
        let Some(at) = patch.keys.iter().position(|&k| k == body.chart.origin) else {
            continue;
        };
        let cells = PlanCells::new(&patch, at, usize::from(body.chart.turn), 6);
        let ring: Vec<u32> = outline(&body.plan)
            .into_iter()
            .filter_map(|h| cells.key(h).ok())
            .collect();
        let n = ring.len();
        for (i, &key) in ring.iter().enumerate() {
            let (before, after) = if n < 2 {
                (None, None)
            } else {
                (Some(ring[(i + n - 1) % n]), Some(ring[(i + 1) % n]))
            };
            marks.push((key, (before, after)));
        }
        stakes.extend(
            stake_spots(&body.plan)
                .into_iter()
                .filter_map(|(h, d)| cells.across(h, d).ok()),
        );
    }
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((stamp, (marks.clone(), stakes.clone())));
    (marks, stakes)
}

/// The first air layer over the sea: what a shipyard's depths are counted
/// from (`vehicle-yards` design 7, 10).
pub fn sea_layer() -> u16 {
    let sea = crate::planet::terrain_config().sea_level_m;
    pbd_core::column::layer_at(sea - 1e-3).map_or(0, |l| l as u16 + 1)
}

/// The class of the water over a cell, by the generated ground under the
/// sea (`fauna::water_class`): what a shipyard's mouth must be.
pub fn water_class_at(cell: u32) -> Option<pbd_core::fauna::WaterClass> {
    let d = pbd_core::cell_key::key_direction(cell)?;
    let cfg = crate::planet::terrain_config();
    let depth = cfg.sea_level_m - pbd_core::column::surface_m(cfg, d);
    pbd_core::fauna::water_class(cfg, d, depth, &pbd_core::fauna::WaterLimits::default())
}

/// A shipyard set out at `cell`, turned `turn` sixths (`vehicle-yards`
/// design 7, 8): its blueprint laid there, every footprint cell's ground
/// read by `ground`, and the ocean rule on the mouth's water by `water`.
/// The site's record body and the mouth's cells, or the first rule it
/// fails, as its locale key; `None` for the reason where it cannot be read
/// at all (a footprint cell the tier has not reached). The aerial view's
/// ghost and its Place, and their test, share it; the planner's own checks
/// follow it there.
#[allow(clippy::type_complexity)]
pub fn yard_set_out(
    preset: &pbd_core::building::shipyard::YardPreset,
    cell: u32,
    turn: u8,
    sea: u16,
    mut ground: impl FnMut(u32) -> Option<u16>,
    water: impl Fn(u32) -> Option<pbd_core::fauna::WaterClass>,
) -> Result<(SiteBody, Vec<u32>), Option<String>> {
    use pbd_core::building::shipyard;
    if preset.hangar.is_some() {
        return hangar_set_out(preset, cell, turn, &mut ground, &water)
            .map(|body| (body, Vec::new()));
    }
    let direction = pbd_core::cell_key::key_direction(cell).ok_or(None)?;
    let patch = patch_round(direction, PATCH_REACH_M);
    let turn = turn % 6;
    let laid = shipyard::plan_cells(&patch, preset, cell, turn)
        .and_then(|pc| shipyard::lay(preset, &pc).ok())
        .ok_or(Some(pbd_core::building::site::Refusal::Chart.key()))?;
    let footprint = laid.footprint();
    let ground: BTreeMap<u32, u16> = footprint
        .iter()
        .filter_map(|&c| Some((c, ground(c)?)))
        .collect();
    if ground.len() < footprint.len() {
        return Err(None);
    }
    let plan = shipyard::ShipyardPlan {
        preset: preset.id.clone(),
        sea,
        ground,
    };
    let spec = pbd_core::vehicle::hex_ship::ShipConfig::shipped()
        .map(|c| c.yard)
        .unwrap_or(pbd_core::vehicle::hex_ship::site::YardSpec {
            sea_reach_cells: 1,
            shore_layers: 2,
        });
    let mouth = laid.mouth();
    pbd_core::vehicle::hex_ship::site::yard_site(
        &spec,
        i32::from(sea),
        plan.ground.values().map(|&g| i32::from(g)),
        mouth.iter().map(|&c| (1u16, water(c))),
    )
    .map_err(|why| Some(why.key().to_string()))?;
    Ok((shipyard::site_body(preset, plan, cell, turn), mouth))
}

/// A hangar set out at `cell`, turned `turn` sixths (`vehicle-yards`
/// design 13): on dry land with every cell's ground within its
/// `level_layers` of the doors' cell's, the planner's checks following in
/// the aerial view. The site's body, or the rule it fails as its locale
/// key; `None` where a cell's ground cannot be read yet.
pub fn hangar_set_out(
    preset: &pbd_core::building::shipyard::YardPreset,
    cell: u32,
    turn: u8,
    ground: &mut dyn FnMut(u32) -> Option<u16>,
    water: &dyn Fn(u32) -> Option<pbd_core::fauna::WaterClass>,
) -> Result<SiteBody, Option<String>> {
    use pbd_core::building::hangar;
    let spec = preset.hangar.as_ref().ok_or(None)?;
    let direction = pbd_core::cell_key::key_direction(cell).ok_or(None)?;
    let layout = hangar::layout(spec);
    let reach = layout.reach() as f32 * pbd_core::sites::FINE_SPACING_M + 12.0;
    let patch = patch_round(direction, reach);
    let turn = turn % 6;
    let laid = hangar::plan_cells(&patch, spec, cell, turn)
        .and_then(|pc| hangar::lay(spec, &pc).ok())
        .ok_or(Some(pbd_core::building::site::Refusal::Chart.key()))?;
    let mut read: BTreeMap<(i32, i32), (u16, bool)> = BTreeMap::new();
    for c in layout.footprint() {
        let key = laid.key(c);
        let g = ground(key).ok_or(None)?;
        read.insert(c, (g, water(key).is_some()));
    }
    let floor = hangar::site(spec, &|c| read.get(&c).copied())
        .map_err(|why| Some(why.key().to_string()))?;
    let plan = hangar::HangarPlan {
        preset: preset.id.clone(),
        floor,
    };
    Ok(hangar::site_body(preset, plan, cell, turn))
}

/// Every hangar's walls, roof and props as they stand (`vehicle-yards`
/// design 13), cut in its bay's frame (`hangar::structure`): drawn and
/// stood on with the plots by `builds::sync`.
pub fn hangar_cuts(
    sites: &Sites,
    presets: &Presets,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    repeat: &dyn Fn(&str) -> f32,
) -> Vec<pbd_core::building::hangar::HangarCut> {
    use pbd_core::building::hangar;
    let mut out = Vec::new();
    for site in sites.by_id.values() {
        let Some(plan) = site.body.hangar.as_ref() else {
            continue;
        };
        let Some(spec) = presets.yard(&plan.preset).and_then(|p| p.hangar.as_ref()) else {
            continue;
        };
        let Some(laid) = hangar::plan_cells(
            &site.patch,
            spec,
            site.body.chart.origin,
            site.body.chart.turn,
        )
        .and_then(|pc| hangar::lay(spec, &pc).ok()) else {
            continue;
        };
        let radius = crate::planet::planet_radius()
            + pbd_core::column::layer_altitude(usize::from(plan.floor));
        let cells = pbd_core::building::Cells::new(&site.patch);
        let direction = |k: u32| cells.cell(k).map(|c| c.direction);
        let Some(bay) = hangar::BayFrame::of(spec, &laid, &direction, radius) else {
            continue;
        };
        let corners = |k: u32| cells.cell(k).map(|c| c.corners.clone());
        let standing = |p: &pbd_core::building::Piece| pbd_core::building::site::is_built(built, p);
        let cut = hangar::structure(spec, plan, &laid, &bay, &corners, &standing, repeat);
        if !cut.meshes.is_empty() || !cut.props.is_empty() {
            out.push(cut);
        }
    }
    out
}

/// The shipyard dig piece at `cell`'s `layer`, and its site, where one is
/// set out there and not dug yet (`vehicle-yards` design 10).
pub fn yard_dig_at(
    sites: &Sites,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    cell: u32,
    layer: u16,
) -> Option<(u64, pbd_core::building::Piece)> {
    use pbd_core::building::Shape;
    sites
        .by_id
        .iter()
        .filter(|(_, s)| s.body.shipyard.is_some())
        .find_map(|(id, s)| {
            s.charted
                .iter()
                .map(|(_, p)| p)
                .find(|p| {
                    matches!(p.shape, Shape::Yard { cell: c, layer: l, part, .. }
                        if c == cell && l == layer && part.dug())
                        && !pbd_core::building::site::is_built(built, p)
                })
                .map(|p| (*id, p.clone()))
        })
}

/// Why a staged yard's piece of site `site` may not be built now, if it may
/// not: the core's stage rule (`yard::may_build`), the server's too.
pub fn yard_refusal(
    sites: &Sites,
    site: u64,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    piece: &pbd_core::building::Piece,
) -> Option<pbd_core::building::yard::Refused> {
    let s = sites.by_id.get(&site)?;
    pbd_core::building::yard::may_build(s.charted.iter().map(|(_, p)| p), built, piece).err()
}

/// What a yard's works (the pump house, the gantry, the office, a hangar's
/// bench) say on F while site `site` is unfinished: how many pieces are
/// left, so the player knows there is more to build ("Where is the next
/// piece"; the compass's tick shows where).
pub fn unfinished_note(
    sites: &Sites,
    site: u64,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
) -> pbd_core::locale::Localized {
    use pbd_core::building::yard::{YardKind, unfinished_text};
    let Some(s) = sites.by_id.get(&site) else {
        return pbd_core::locale::tr("dock.refused.unfinished");
    };
    let progress = pbd_core::building::site::progress(&s.charted, s.body.marked.len(), built);
    let kind = s.body.yard.unwrap_or(if s.body.hangar.is_some() {
        YardKind::Hangar
    } else {
        YardKind::Shipyard
    });
    unfinished_text(kind, progress.total.saturating_sub(progress.built))
}

/// Whether a dig at `cell`'s `layer` is refused by a shipyard's stages: the
/// seaward bank before the gate, say. `None` where no dig piece is there,
/// or it may be dug.
pub fn yard_dig_refused(
    sites: &Sites,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
    cell: u32,
    layer: u16,
) -> Option<pbd_core::building::yard::Refused> {
    let (site, piece) = yard_dig_at(sites, built, cell, layer)?;
    yard_refusal(sites, site, built, &piece)
}

/// A shipyard's dig piece dug (`vehicle-yards` design 10): once the dig's
/// own edit has gone through the save, the piece's record is written with
/// the pack as it stands after it. `false` where no dig piece is there or
/// the save refused it.
pub fn record_yard_dig(
    save: &mut WorldSave,
    builds: &mut crate::builds::Builds,
    sites: &Sites,
    cell: u32,
    layer: u16,
    carried: &Slots,
) -> bool {
    let Some((site, piece)) = yard_dig_at(sites, &builds.pieces, cell, layer) else {
        return false;
    };
    let placed = builds.place_with_hands(save, piece, carried);
    if placed {
        info!("SHIPYARD {site} dug cell {cell} layer {layer}");
    }
    placed
}

/// A staged yard's panel line: its stage and that stage's count, "Clear the
/// dig site 12/382" (`vehicle-yards` design 10). `None` for a site with no
/// stages.
pub fn yard_stage_line(
    site: &SiteShown,
    built: &BTreeMap<u64, pbd_core::building::Piece>,
) -> Option<pbd_core::locale::Localized> {
    use pbd_core::building::yard::{Stage, stage, stage_count};
    if site.body.shipyard.is_none() && site.body.hangar.is_none() {
        return None;
    }
    let pieces = || site.charted.iter().map(|(_, p)| p);
    let now = stage(pieces(), built);
    if now == Stage::Done {
        return Some(if site.body.hangar.is_some() {
            pbd_core::locale::tr("hangar.stage.done")
        } else {
            pbd_core::locale::tr(now.key())
        });
    }
    let (b, t) = stage_count(pieces(), built, now);
    Some(pbd_core::locale::tr_with(
        now.key(),
        &[("built", &b), ("total", &t)],
    ))
}

/// A good's name for a line the player reads: its item's name.
pub fn good_name(name: &str) -> pbd_core::locale::Localized {
    match pbd_core::station::item_named(name) {
        Some(item) => item.name(),
        None => pbd_core::locale::Localized::verbatim(name),
    }
}

/// What the sites have raised for the missions (`infrastructure-missions`
/// 3.2): each site's id with whether it was finished when last seen, and
/// the save opening it was seen in.
#[derive(Default)]
pub struct SiteWatch {
    serial: Option<u64>,
    seen: BTreeMap<u64, bool>,
}

/// How far from a town's anchor a finished site counts as built in that
/// town, for the structure it asked for (`infrastructure-missions` design
/// 11): its claim, metres along the ground. Recommendation taken.
pub const CLAIM_M: f32 = 150.0;

/// The `site` and `raise` happenings since the last look: a site that
/// appeared (`site <preset>`) and one that became finished (`raise
/// <preset>`, a wall by its cells, and `raise <town>:<preset>` for each
/// town whose claim holds it, `towns` being each town's site and anchor
/// direction). The first look in an opening counts nothing, so sites set
/// out or finished before it are never counted again.
pub fn site_happenings(
    watch: &mut SiteWatch,
    serial: u64,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    towns: &[(u32, Vec3)],
    radius_m: f32,
) -> Vec<pbd_core::missions::Happened> {
    use pbd_core::missions::infrastructure::{events, raised, site_name};
    use pbd_core::missions::{Happened, Kind};
    let first = watch.serial != Some(serial);
    if first {
        watch.serial = Some(serial);
        watch.seen.clear();
    }
    let mut out = Vec::new();
    let raise = |out: &mut Vec<Happened>, body: &SiteBody| {
        let (what, n) = raised(body);
        if let Some(at) = pbd_core::cell_key::key_direction(body.chart.origin) {
            for (site, d) in towns {
                if d.angle_between(at) * radius_m <= CLAIM_M {
                    out.push(Happened::new(
                        Kind::Raise,
                        pbd_core::economy::jobs::scoped(*site, &what),
                        1,
                    ));
                }
            }
        }
        out.push(Happened::new(Kind::Raise, what, n));
        // A town wall's gate and a walled town (3.3), an aqueduct's cells
        // (3.6): `infrastructure::events`' rules.
        if let Some(plan) = &body.wall {
            let ring: Vec<Vec3> = plan
                .stakes
                .iter()
                .filter_map(|&c| pbd_core::cell_key::key_direction(c))
                .collect();
            let anchors: Vec<Vec3> = towns.iter().map(|t| t.1).collect();
            out.extend(events::wall_raised(plan, &ring, &anchors));
        }
        if let Some(plan) = &body.aqueduct {
            let cells = plan.ground.len().max(plan.stakes.len()) as u32;
            out.extend(events::auto("aqueduct", cells));
        }
    };
    for (id, s) in &sites.by_id {
        if s.body.cleared {
            continue;
        }
        let done =
            pbd_core::building::site::progress(&s.charted, s.body.marked.len(), pieces).finished;
        match watch.seen.insert(*id, done) {
            None if !first => {
                out.push(Happened::new(Kind::Site, site_name(&s.body), 1));
                if done {
                    raise(&mut out, &s.body);
                }
            }
            Some(false) if done => raise(&mut out, &s.body),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::building::site::{BuildingSetting, SiteChart, Size, blueprints};
    use std::collections::BTreeSet;

    /// Task 2.6 and 2.7: a site and a blueprint come back from the disk, an
    /// old world's records read as they did, and a world with no building
    /// setting is Free.
    #[test]
    fn a_site_survives_a_restart_and_an_old_save_opens_unchanged() {
        let root = std::env::temp_dir().join(format!("pbd-sites-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Planned", 31).unwrap();
        // An old world: an identity with no building setting, and a log.
        let identity_path = root.join(&slot.id).join(crate::saves::IDENTITY);
        let mut identity = crate::saves::format::Identity::legacy(31, 1);
        identity.tools = 1;
        std::fs::write(&identity_path, identity.to_ron()).unwrap();
        std::fs::write(root.join(&slot.id).join("edits.v1.log"), "77 200 0\n").unwrap();
        let data = load();
        let plan = data.presets.get("cottage").unwrap().plan(Size::Standard);
        let body = SiteBody {
            name: "blueprint.preset.cottage".into(),
            preset: Some(("cottage".into(), Size::Standard)),
            plan: plan.clone(),
            chart: SiteChart {
                origin: 5,
                turn: 1,
                base: 150,
            },
            marked: BTreeMap::new(),
            scaffold: BTreeSet::from([1]),
            cleared: false,
            wall: None,
            bill: pbd_core::building::site::BILL_CEMENT,
            well: None,
            aqueduct: None,
            yard: None,
            shipyard: None,
            hangar: None,
        };
        let records_before;
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.identity.building(), BuildingSetting::Free);
            records_before = save.records.len();
            assert_eq!(set_out(&mut save, &body), Some(1));
            let mine = BlueprintBody {
                name: "My cottage".into(),
                preset: Some(("cottage".into(), Size::Standard)),
                plan: Some(plan.clone()),
            };
            assert_eq!(store_blueprint(&mut save, None, &mine), Some(1));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        assert_eq!(sites(&reopened.records).get(&1), Some(&body));
        assert_eq!(blueprints(&reopened.records)[&1].name, "My cottage");
        assert_eq!(reopened.records.len(), records_before + 2);
        assert_eq!(
            reopened.edits.for_cell(77),
            &[(200, pbd_core::terrain::Material::Air)]
        );
        assert_eq!(
            reopened.identity.records.get(SITE_RECORD),
            Some(&SITE_SCHEMA)
        );
        assert_eq!(
            reopened.identity.building(),
            BuildingSetting::Free,
            "an old world stays Free"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `building-planner` design 19 (task 5.4): a save written before town
    /// walls, its house site on disk as that build wrote it, opens with the
    /// site as it was and no wall plan; a wall and a well set out in it come
    /// back after a restart, charted where they stand, the wall's lime along
    /// its line, and the old site unchanged beside them.
    #[test]
    fn an_old_save_opens_unchanged_and_keeps_a_wall_and_a_well() {
        use pbd_core::building::wall::{self, WallPlan};
        let root = std::env::temp_dir().join(format!("pbd-walls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Walled", 32).unwrap();
        let identity_path = root.join(&slot.id).join(crate::saves::IDENTITY);
        let mut identity = crate::saves::format::Identity::legacy(32, 1);
        identity.tools = 1;
        std::fs::write(&identity_path, identity.to_ron()).unwrap();
        // The old build's site record, byte for byte: no `wall`, no `well`.
        let old_body = r#"(name:"blueprint.preset.hut",preset:Some(("hut",Standard)),plan:(kit:"straw",roof:Cone,storeys:[[(0,0)]],edges:{},stairs:[],lanterns:[],slots:[]),chart:(origin:5,turn:0,base:150),marked:{},scaffold:[],cleared:false)"#;
        let line = pbd_core::records::Record {
            kind: SITE_RECORD.into(),
            id: 1,
            schema: SITE_SCHEMA,
            body: old_body.into(),
        }
        .line(&Author::Player(0));
        std::fs::write(
            root.join(&slot.id).join("edits.v1.log"),
            format!("77 200 0\n{line}"),
        )
        .unwrap();
        let d = Vec3::new(0.31, 0.62, 0.72).normalize();
        let east = d.any_orthonormal_vector();
        let north = d.cross(east);
        let key = |e: f32, n: f32| {
            pbd_core::roads::nearest_key(
                (d + (east * e + north * n) / crate::planet::planet_radius()).normalize(),
            )
            .unwrap()
        };
        let mut plan = WallPlan::new("palisade");
        for (e, n) in [(14.0, 0.0), (0.0, 14.0), (-14.0, 0.0), (0.0, -14.0)] {
            plan.drive(key(e, n));
        }
        plan.drive(plan.stakes[0]);
        let line_cells = wall::trace(&plan);
        plan.gate = Some(line_cells[2]);
        let plan = wall::with_ground(&plan, &line_cells, &|_| Some(150));
        let wall_body = wall::site_body(plan.clone(), "blueprint.preset.palisade");
        let mut well_body = wall::site_body(WallPlan::default(), "blueprint.preset.well");
        well_body.wall = None;
        well_body.well = Some(pbd_core::building::well::WellPlan {
            preset: "well".into(),
            cell: key(0.0, 0.0),
            ground: 150,
        });
        let old;
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            old = sites(&save.records)[&1].clone();
            assert_eq!((old.wall.as_ref(), old.well.as_ref()), (None, None));
            assert_eq!(old.preset, Some(("hut".into(), Size::Standard)));
            assert_eq!(set_out(&mut save, &wall_body), Some(2));
            assert_eq!(set_out(&mut save, &well_body), Some(3));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        let back = sites(&reopened.records);
        assert_eq!(back[&1], old, "the old site unchanged");
        assert_eq!(
            reopened.records.get(SITE_RECORD, 1).unwrap().body,
            old_body,
            "its record as the old build wrote it"
        );
        assert_eq!(back[&2], wall_body);
        assert_eq!(back[&3], well_body);
        let (_, charted) = chart_site(&back[&2]).expect("the wall charts");
        let walled: BTreeSet<u32> = charted.iter().flat_map(|(_, p)| p.shape.cells()).collect();
        assert_eq!(walled, line_cells.iter().copied().collect());
        let (_, well) = chart_site(&back[&3]).expect("the well charts");
        assert_eq!(well.len(), 7);
        let (marks, stakes) = site_marks(&reopened.records);
        for c in &line_cells {
            assert!(marks.iter().any(|(k, _)| k == c), "lime on {c}");
        }
        for s in &plan.stakes {
            assert!(stakes.contains(s));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `vehicle-yards` 9.3 to 9.5: a shipyard set out on the planet's
    /// cells. Its first dig piece is dug as any cell is (the core's edit
    /// rule, the cell's dirt floating out for the pack) through the durable
    /// edit path, its record written after it, and the panel's count moves;
    /// the seaward bank and the gate are held back with their reasons until
    /// the dig is done; the gate is then built from the pack's goods, the
    /// staging held back until the yard is finished; and all of it comes
    /// back after a restart.
    #[test]
    fn a_shipyards_dig_piece_is_dug_counted_and_kept() {
        use pbd_core::building::shipyard::{self, Part, ShipyardPlan};
        use pbd_core::building::yard::{Refused, Stage, stage, stage_count};
        use pbd_core::building::{Piece, Shape};
        use pbd_core::inventory::Item;
        use pbd_core::terrain::Material;
        let root = std::env::temp_dir().join(format!("pbd-shipyard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let slot = crate::saves::create(&root, "Shipyard", 33).unwrap();
        let data = load();
        let preset = data.presets.yard("shipyard").unwrap().clone();
        let d = Vec3::new(0.31, 0.62, 0.72).normalize();
        let origin = pbd_core::roads::nearest_key(d).unwrap();
        let patch = patch_round(
            pbd_core::cell_key::key_direction(origin).unwrap(),
            PATCH_REACH_M,
        );
        let laid = shipyard::lay(
            &preset,
            &shipyard::plan_cells(&patch, &preset, origin, 0).unwrap(),
        )
        .unwrap();
        let sea = 200;
        let plan = ShipyardPlan {
            preset: "shipyard".into(),
            sea,
            ground: laid.footprint().into_iter().map(|c| (c, sea + 1)).collect(),
        };
        let body = shipyard::site_body(&preset, plan, origin, 0);
        let mut save = WorldSave::open(root.clone(), slot.clone());
        let id = set_out(&mut save, &body).unwrap();
        let mut sites = Sites::default();
        sites.follow(&save);
        let mut builds = crate::builds::Builds::default();
        builds.follow_save(&save);
        let charted: Vec<Piece> = sites.by_id[&id]
            .charted
            .iter()
            .map(|(_, p)| p.clone())
            .collect();
        let of = |part: Part| {
            charted
                .iter()
                .filter(move |p| matches!(p.shape, Shape::Yard { part: q, .. } if q == part))
        };
        assert_eq!(of(Part::Dig).count(), 360);
        assert_eq!(stage(&charted, &builds.pieces), Stage::Clear);
        let line = |sites: &Sites, builds: &crate::builds::Builds| {
            yard_stage_line(&sites.by_id[&id], &builds.pieces)
                .unwrap()
                .to_string()
        };
        assert_eq!(line(&sites, &builds), "Clear the dig site 0/360");
        // The first dig piece: the top layer, landward.
        let first = of(Part::Dig).next().unwrap().clone();
        let Shape::Yard { cell, layer, .. } = first.shape else {
            unreachable!()
        };
        assert_eq!(layer, sea, "the top layer first");
        assert_eq!(yard_dig_refused(&sites, &builds.pieces, cell, layer), None);
        // The seaward bank is not dug before the dig site is cleared.
        let Shape::Yard {
            cell: bank_cell,
            layer: bank_layer,
            ..
        } = of(Part::SeaCut).next().unwrap().shape
        else {
            unreachable!()
        };
        assert_eq!(
            yard_dig_refused(&sites, &builds.pieces, bank_cell, bank_layer),
            Some(Refused::Clearing)
        );
        // Dug as any cell: the core's rule on the pack, the save's edit.
        let carried = Slots::default();
        let taken = pbd_core::accept::edit(
            pbd_core::accept::Ask {
                cell,
                layer: usize::from(layer),
                material: Material::Air,
                was: Material::Dirt,
                lamp_in_column: false,
                hands: pbd_core::accept::Hands::Take,
            },
            &carried,
            || Item::Block(Material::Dirt),
        )
        .unwrap();
        assert_eq!(taken.floats, Some(Item::Block(Material::Dirt)), "its goods");
        assert!(save.accept(
            pbd_core::edits::Edit {
                cell,
                layer,
                material: Material::Air,
            },
            None,
            &taken.slots
        ));
        assert!(record_yard_dig(
            &mut save,
            &mut builds,
            &sites,
            cell,
            layer,
            &taken.slots
        ));
        assert_eq!(
            stage_count(&charted, &builds.pieces, Stage::Clear),
            (1, 360)
        );
        assert_eq!(line(&sites, &builds), "Clear the dig site 1/360");
        assert!(
            !record_yard_dig(&mut save, &mut builds, &sites, cell, layer, &taken.slots),
            "dug once"
        );
        // The gate waits on the clearing, the staging on the yard.
        let gate = of(Part::Gate).next().unwrap().clone();
        assert_eq!(
            yard_refusal(&sites, id, &builds.pieces, &gate),
            Some(Refused::Clearing)
        );
        assert_eq!(
            Refused::Clearing.text().to_string(),
            "Finish clearing first"
        );
        let rest: Vec<Piece> = of(Part::Dig).skip(1).cloned().collect();
        assert!(builds.place(&mut save, rest));
        assert_eq!(stage(&charted, &builds.pieces), Stage::Structure);
        assert_eq!(
            yard_dig_refused(&sites, &builds.pieces, bank_cell, bank_layer),
            Some(Refused::Gate),
            "the bank waits on the gate"
        );
        let bay = of(Part::Scaffold).next().unwrap().clone();
        assert_eq!(
            yard_refusal(&sites, id, &builds.pieces, &bay),
            Some(Refused::Yard)
        );
        assert_eq!(Refused::Yard.text().to_string(), "Finish the yard first");
        // The gate built from the pack's goods.
        assert_eq!(yard_refusal(&sites, id, &builds.pieces, &gate), None);
        let cost = data.costs.cost_of(&gate, data.tun.cost_scale).unwrap();
        assert!(!cost.is_empty());
        let mut pack = Slots::default();
        for (good, n) in &cost {
            pack.give(pbd_core::station::item_named(good).unwrap(), *n as u16);
        }
        let short = take_goods(&Slots::default(), &cost);
        assert!(short.is_err(), "an empty pack builds nothing");
        let after = take_goods(&pack, &cost).unwrap();
        assert!(builds.place_with_hands(&mut save, gate.clone(), &after));
        assert_eq!(after, Slots::default(), "the goods spent");
        assert_eq!(
            yard_dig_refused(&sites, &builds.pieces, bank_cell, bank_layer),
            None,
            "the bank opens behind the gate"
        );
        assert!(line(&sites, &builds).starts_with("Build the yard 1/"));
        save.drain();
        drop(save);
        // A restart: the dug cell, the dig pieces and the gate come back.
        let reopened = WorldSave::open(root.clone(), crate::saves::list(&root)[0].clone());
        let mut sites = Sites::default();
        sites.follow(&reopened);
        let mut builds = crate::builds::Builds::default();
        builds.follow_save(&reopened);
        assert_eq!(sites.by_id[&id].body, body);
        assert_eq!(
            reopened.edits.for_cell(cell),
            &[(layer, Material::Air)],
            "the dug cell"
        );
        assert!(pbd_core::building::site::is_built(&builds.pieces, &first));
        assert!(pbd_core::building::site::is_built(&builds.pieces, &gate));
        assert_eq!(stage(&charted, &builds.pieces), Stage::Structure);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `vehicle-yards` task 10.4: the aerial view's set-out (the ghost and
    /// Place share it): a shipyard on a coast at the sea's height is set
    /// out and kept; the same ground on a lake's shore (fresh water, not
    /// the ocean), or high over the sea, is refused with its reason, and
    /// nothing is set out. The camera's tether is `build_view`'s test.
    #[test]
    fn a_shipyard_is_set_out_on_a_coast_and_refused_on_a_lake() {
        use pbd_core::fauna::WaterClass;
        let data = load();
        let preset = data.presets.yard("shipyard").unwrap().clone();
        assert_eq!(
            (
                preset.aerial_height_m,
                preset.aerial_reach_m,
                preset.aerial_pitch_deg
            ),
            (30.0, 50.0, 55.0)
        );
        let d = Vec3::new(0.12, -0.7, 0.7).normalize();
        let cell = pbd_core::roads::nearest_key(d).unwrap();
        let sea = 200;
        let coast = yard_set_out(
            &preset,
            cell,
            1,
            sea,
            |_| Some(sea + 1),
            |_| Some(WaterClass::Shallows),
        );
        let (body, mouth) = coast.expect("a coast takes it");
        assert!(!mouth.is_empty());
        assert_eq!(
            body.yard,
            Some(pbd_core::building::yard::YardKind::Shipyard)
        );
        let lake = yard_set_out(
            &preset,
            cell,
            1,
            sea,
            |_| Some(sea + 1),
            |_| Some(WaterClass::River),
        );
        assert_eq!(lake.err(), Some(Some("shipyard.needs_ocean".to_string())));
        let dry = yard_set_out(&preset, cell, 1, sea, |_| Some(sea + 1), |_| None);
        assert_eq!(dry.err(), Some(Some("shipyard.needs_ocean".to_string())));
        let cliff = yard_set_out(
            &preset,
            cell,
            1,
            sea,
            |_| Some(sea + 6),
            |_| Some(WaterClass::Deep),
        );
        assert_eq!(cliff.err(), Some(Some("shipyard.too_high".to_string())));
        let unread = yard_set_out(&preset, cell, 1, sea, |_| None, |_| None);
        assert_eq!(unread.err(), Some(None), "ground not read yet: no answer");
        // Placed: the site's record, and it charts where it was set out.
        let mut save = WorldSave::memory_only();
        let id = set_out(&mut save, &body).unwrap();
        let mut sites = Sites::default();
        sites.follow(&save);
        assert_eq!(sites.by_id[&id].body, body);
        assert!(!sites.by_id[&id].charted.is_empty());
    }

    /// A world this build makes is planned.
    #[test]
    fn a_new_world_is_planned() {
        assert_eq!(
            crate::saves::format::Identity::new(1).building(),
            BuildingSetting::Planned
        );
    }

    #[test]
    fn goods_come_out_of_the_pack_and_back() {
        let mut carried = Slots::default();
        carried.give(
            pbd_core::inventory::Item::Good(pbd_core::goods::Good::PLANKS),
            5,
        );
        let need: Goods = vec![("planks".into(), 4)];
        let after = take_goods(&carried, &need).unwrap();
        assert_eq!(
            after.count(pbd_core::inventory::Item::Good(
                pbd_core::goods::Good::PLANKS
            )),
            1
        );
        assert_eq!(
            take_goods(&after, &need).unwrap_err(),
            ("planks".to_string(), 4)
        );
        let back = give_goods(&after, &need).unwrap();
        assert_eq!(back, carried);
    }

    /// Debug mode (`debug-mode`): an empty pack or crate pays any bill and
    /// stays as it was, so nothing fake is written to the save, and taking
    /// a scaffold down gives nothing back.
    #[test]
    fn debug_mode_pays_every_bill_and_takes_nothing() {
        let empty = Slots::default();
        let need: Goods = vec![("planks".into(), 40), ("stone".into(), 12)];
        assert!(take_goods_as(&empty, &need, false).is_err());
        assert_eq!(take_goods_as(&empty, &need, true).unwrap(), empty);
        assert_eq!(give_goods_as(&empty, &need, true).unwrap(), empty);
        let hold = pbd_core::vehicle::hold::Hold::sized(4);
        assert!(take_from_hold_as(&hold, &need, false).is_err());
        assert_eq!(take_from_hold_as(&hold, &need, true).unwrap(), hold);
    }
}

/// A block just placed at `cell`, `layer`, marked as scaffolding of every
/// unfinished site whose footprint is within reach (`building-planner`,
/// "Blocks as scaffolding"). A station, a chest or a lamp is never
/// scaffolding: only the ground's own blocks are. Whether it was marked.
pub fn mark_scaffold(
    save: &mut WorldSave,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
    cell: u32,
    layer: u16,
    material: pbd_core::terrain::Material,
    carried: &Slots,
) -> bool {
    use pbd_core::building::block_scaffold::{self as bs, Mark};
    if pbd_core::station::station_of(material).is_some()
        || material.is_lamp()
        || material == pbd_core::terrain::Material::Chest
    {
        return false;
    }
    let Some(at) = pbd_core::cell_key::key_direction(cell) else {
        return false;
    };
    let radius = crate::planet::planet_radius();
    for (id, site) in &sites.by_id {
        if site.body.cleared
            || pbd_core::building::site::progress(&site.charted, site.body.marked.len(), pieces)
                .finished
        {
            continue;
        }
        let footprint: Vec<Vec3> = site
            .charted
            .iter()
            .flat_map(|(_, p)| p.shape.cells())
            .filter_map(pbd_core::cell_key::key_direction)
            .collect();
        if !bs::near(at, &footprint, radius, 2.833) {
            continue;
        }
        let mark = Mark {
            site: *id,
            cell,
            layer,
            material: pbd_core::terrain::material_code(material),
            standing: true,
        };
        let record =
            pbd_core::records::Record::of(bs::KIND, bs::id(cell, layer), bs::SCHEMA, &mark);
        if save.store_with_hands(record, bs::SCHEMA, carried) {
            info!("SCAFFOLD site {id} cell {cell} layer {layer}");
            return true;
        }
        return false;
    }
    false
}

/// The scaffold marks still standing of every finished site: what crumbles
/// now (`building-planner`, "Blocks as scaffolding").
pub fn scaffold_to_crumble(
    save: &WorldSave,
    sites: &Sites,
    pieces: &BTreeMap<u64, pbd_core::building::Piece>,
) -> Vec<pbd_core::building::block_scaffold::Mark> {
    use pbd_core::building::block_scaffold as bs;
    let mut out = Vec::new();
    let mut by_site: BTreeMap<u64, bool> = BTreeMap::new();
    for mark in save
        .records
        .of_kind(bs::KIND)
        .filter_map(|r| r.read::<bs::Mark>())
        .filter(|m| m.standing)
    {
        let done = *by_site.entry(mark.site).or_insert_with(|| {
            sites.by_id.get(&mark.site).is_none_or(|s| {
                s.body.cleared
                    || pbd_core::building::site::progress(&s.charted, s.body.marked.len(), pieces)
                        .finished
            })
        });
        if done {
            out.push(mark);
        }
    }
    out
}

/// A crumbled mark written as gone.
pub fn scaffold_gone(
    save: &mut WorldSave,
    mark: pbd_core::building::block_scaffold::Mark,
    carried: &Slots,
) -> bool {
    use pbd_core::building::block_scaffold as bs;
    let gone = bs::Mark {
        standing: false,
        ..mark
    };
    save.store_with_hands(
        pbd_core::records::Record::of(bs::KIND, bs::id(mark.cell, mark.layer), bs::SCHEMA, &gone),
        bs::SCHEMA,
        carried,
    )
}

/// How many of `item` a hold has (a site's supply crate: `building-planner`,
/// "A supply crate per site").
pub fn hold_count(hold: &pbd_core::vehicle::hold::Hold, item: pbd_core::inventory::Item) -> u32 {
    hold.slots
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| u32::from(s.count))
        .sum()
}

/// `hold` with `goods` taken out, or the first good it lacks and how many.
/// In debug mode nothing is taken and nothing lacks.
pub fn take_from_hold(
    hold: &pbd_core::vehicle::hold::Hold,
    goods: &Goods,
) -> Result<pbd_core::vehicle::hold::Hold, (String, u32)> {
    take_from_hold_as(hold, goods, crate::debug_mode::on())
}

/// [`take_from_hold`], free when `free`.
pub fn take_from_hold_as(
    hold: &pbd_core::vehicle::hold::Hold,
    goods: &Goods,
    free: bool,
) -> Result<pbd_core::vehicle::hold::Hold, (String, u32)> {
    if free {
        return Ok(hold.clone());
    }
    let mut after = hold.clone();
    for (name, n) in goods {
        let Some(item) = pbd_core::station::item_named(name) else {
            continue;
        };
        if hold_count(&after, item) < *n {
            return Err((name.clone(), *n));
        }
        let mut left = *n;
        for slot in after.slots.iter_mut() {
            if left == 0 {
                break;
            }
            if let Some(stack) = slot
                && stack.item == item
            {
                let take = u32::from(stack.count).min(left);
                stack.count -= take as u16;
                left -= take;
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }
    Ok(after)
}

/// The record kind of a site's supply crate (`building-planner`, "A supply
/// crate per site"): where its chest stands, keyed by the site's id. A
/// record of its own, so a site body set out before crates reads unchanged.
pub const SUPPLY_KIND: &str = "site-supply";
pub const SUPPLY_SCHEMA: u32 = 1;

/// Where a site's supply crate stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Supply {
    pub cell: u32,
    pub layer: u16,
}

/// Site `id`'s supply crate, if it has one.
pub fn supply_of(save: &WorldSave, id: u64) -> Option<Supply> {
    save.records
        .get(SUPPLY_KIND, id)
        .and_then(|r| r.read::<Supply>())
}

/// Write site `id`'s supply crate.
pub fn store_supply(save: &mut WorldSave, id: u64, supply: Supply, carried: &Slots) -> bool {
    save.store_with_hands(
        pbd_core::records::Record::of(SUPPLY_KIND, id, SUPPLY_SCHEMA, &supply),
        SUPPLY_SCHEMA,
        carried,
    )
}

#[cfg(test)]
mod supply_tests {
    use super::*;
    use pbd_core::inventory::{Item, Stack};
    use pbd_core::vehicle::hold::Hold;

    /// A site's pieces are paid from its crate: the goods come out of the
    /// hold across stacks, and a short hold is refused with the good it
    /// lacks.
    #[test]
    fn a_crate_pays_for_a_piece_and_a_short_crate_is_refused() {
        let planks = pbd_core::station::item_named("planks").unwrap();
        let mut hold = Hold::sized(4);
        hold.slots[0] = Some(Stack::new(planks, 3));
        hold.slots[2] = Some(Stack::new(planks, 4));
        assert_eq!(hold_count(&hold, planks), 7);
        let after = take_from_hold(&hold, &vec![("planks".to_string(), 5)]).unwrap();
        assert_eq!(hold_count(&after, planks), 2);
        let short = take_from_hold(&hold, &vec![("planks".to_string(), 9)]);
        assert_eq!(short.unwrap_err(), ("planks".to_string(), 9));
        let _ = Item::Good;
    }
}

/// `goods` split between what `hold` can pay and the rest.
pub fn split_goods(hold: &pbd_core::vehicle::hold::Hold, goods: &Goods) -> (Goods, Goods) {
    let mut from_crate = Vec::new();
    let mut rest = Vec::new();
    for (name, n) in goods {
        let have = pbd_core::station::item_named(name).map_or(0, |i| hold_count(hold, i));
        let take = have.min(*n);
        if take > 0 {
            from_crate.push((name.clone(), take));
        }
        if *n > take {
            rest.push((name.clone(), *n - take));
        }
    }
    (from_crate, rest)
}
