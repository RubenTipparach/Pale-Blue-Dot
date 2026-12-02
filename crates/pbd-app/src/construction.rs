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
    if body.wall.is_some() || body.well.is_some() {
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
    let cells: Vec<u32> = match (&body.wall, &body.well) {
        (Some(w), _) => pbd_core::building::wall::trace(w),
        (None, Some(w)) => vec![w.cell],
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
pub fn take_goods(carried: &Slots, goods: &Goods) -> Result<Slots, (String, u32)> {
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
pub fn give_goods(carried: &Slots, goods: &Goods) -> Option<Slots> {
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
}
