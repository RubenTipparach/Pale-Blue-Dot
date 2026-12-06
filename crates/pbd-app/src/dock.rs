//! A shipyard's dock in the game (`vehicle-yards` design 11, task 10.2):
//! its record, its water read from the world, the pump house's actions
//! through the durable path, the gate as a wall to the water rule, and the
//! pump draining the basin under the yard's own author. The rules are
//! `pbd_core::building::dock`, one for single player and the server.

use crate::construction::{SiteShown, Sites};
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::building::Piece;
use pbd_core::building::dock::{
    self, Action, DOCK_KIND, DOCK_SCHEMA, Dock, PumpDrive, Refused, State, Water, Works,
};
use pbd_core::building::gantry;
use pbd_core::building::shipyard::{self, Laid, Part, YardPreset};
use pbd_core::building::yard;
use pbd_core::edits::Edit;
use pbd_core::records::{Author, Record};
use pbd_core::terrain::Material;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// A cell's up and its point at `layer`, planet-local.
pub fn cell_foot(cell: u32, layer: u16) -> Option<(Vec3, Vec3)> {
    let up = pbd_core::cell_key::key_direction(cell)?;
    let r = crate::planet::planet_radius() + pbd_core::column::layer_altitude(usize::from(layer));
    Some((up, up * r))
}

/// The point on a rail's polyline `pts` that stands `at` metres along
/// `axis` from `o`: the segment it falls in, by its projection.
fn cross_at(pts: &[Vec3], o: Vec3, axis: Vec3, at: f32) -> Option<Vec3> {
    let s = |p: Vec3| (p - o).dot(axis);
    for w in pts.windows(2) {
        let (a, b) = (s(w[0]), s(w[1]));
        let (lo, hi) = (a.min(b), a.max(b));
        if at >= lo - 1e-4 && at <= hi + 1e-4 {
            let t = if (b - a).abs() > 1e-6 {
                (at - a) / (b - a)
            } else {
                0.0
            };
            return Some(w[0].lerp(w[1], t.clamp(0.0, 1.0)));
        }
    }
    None
}

/// A plan cell's place along the dock, cell radii.
fn plan_x(c: (i32, i32)) -> f32 {
    pbd_core::building::plan::middle(c).0
}

/// Edges no water crosses, by cell key, each across its layers (design 11,
/// "Only the dock's own layers are walled").
pub type Edges = dock::Closed;
/// Cells by key and layer.
pub type CellLayers = Vec<(u32, u16)>;

/// The edges no water crosses now, by cell key: every shut dock gate's
/// (design 11). A tier built reads it ([`closed_edges`]); the dock's
/// systems write it.
static CLOSED: RwLock<Option<Arc<Edges>>> = RwLock::new(None);

/// The closed edges as they stand: what a tier is built with.
pub fn closed_edges() -> Arc<Edges> {
    CLOSED
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_default()
}

fn set_closed(closed: Arc<Edges>) {
    if let Ok(mut c) = CLOSED.write() {
        *c = Some(closed);
    }
}

/// The finished shipyards' coping lamps, `(key, layer)` in order: what a
/// tier lights from dusk to dawn.
static LAMPS: RwLock<Option<Arc<CellLayers>>> = RwLock::new(None);

/// The coping lamps as they stand: what a tier is built with.
pub fn yard_lamps() -> Arc<Vec<(u32, u16)>> {
    LAMPS
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_default()
}

fn set_lamps(lamps: Arc<Vec<(u32, u16)>>) {
    if let Ok(mut c) = LAMPS.write() {
        *c = Some(lamps);
    }
}

/// The dock's record of site `site`: none reads as shut and parked.
pub fn dock_of(save: &WorldSave, site: u64) -> Dock {
    save.records
        .get(DOCK_KIND, site)
        .and_then(|r| r.read::<Dock>())
        .unwrap_or_default()
}

/// Write the dock's record as the player's, through the durable path.
pub fn store_dock(save: &mut WorldSave, site: u64, body: &Dock) -> bool {
    if save
        .store(
            &Author::Player(0),
            vec![Record::of(DOCK_KIND, site, DOCK_SCHEMA, body)],
        )
/// The closed edges and coping lamps `save` holds, read from its records
/// alone, as [`follow_gates`] reads them.
pub fn closed_of(save: &WorldSave) -> (Edges, CellLayers) {
    let data = crate::construction::load();
    let mut sites = Sites::default();
    sites.follow(save);
    let mut builds = crate::builds::Builds::default();
    builds.follow_save(save);
    let (closed, _) = gates(save, &sites, &data.presets, &builds.pieces);
    (closed, lamps(&sites, &data.presets, &builds.pieces))
}

/// Put `save`'s closed edges and lamps in place before a planet is built
/// from it (design 22): the build's sea flood and the rule's first ticks
/// then see the dock's walls and shut gate, and a drained basin stays dry
/// across a reload.
pub fn prime(save: &WorldSave) {
    let (closed, lamps) = closed_of(save);
    set_closed(Arc::new(closed));
    set_lamps(Arc::new(lamps));
}

        .is_none()
    {
        return false;
    }
    save.note_record_kinds(&[(DOCK_KIND, DOCK_SCHEMA)]);
    true
}

/// The author of a yard's own changes: its pump.
pub fn yard_author(site: u64) -> Author {
    Author::World {
        process: "yard".into(),
        kind: pbd_core::building::site::SITE_RECORD.into(),
        id: site,
    }
}

/// A shipyard site laid where it stands: its preset and its cells.
pub struct Yard<'a> {
    pub id: u64,
    pub site: &'a SiteShown,
    pub preset: &'a YardPreset,
    pub laid: Laid,
}

impl<'a> Yard<'a> {
    /// The shipyard `id` of `sites`, if it is one and lays.
    pub fn of(
        sites: &'a Sites,
        presets: &'a pbd_core::building::presets::Presets,
        id: u64,
    ) -> Option<Self> {
        let site = sites.by_id.get(&id)?;
        let plan = site.body.shipyard.as_ref()?;
        let preset = presets.yard(&plan.preset)?;
        let cells = shipyard::plan_cells(
            &site.patch,
            preset,
            site.body.chart.origin,
            site.body.chart.turn,
        )?;
        let laid = shipyard::lay(preset, &cells).ok()?;
        Some(Yard {
            id,
            site,
            preset,
            laid,
        })
    }

    pub fn pieces(&self) -> impl Iterator<Item = &Piece> + Clone {
        self.site.charted.iter().map(|(_, p)| p)
    }

    /// Whether every piece of it is built: its gate and pump work.
    pub fn working(&self, built: &BTreeMap<u64, Piece>) -> bool {
        let progress = pbd_core::building::site::progress(
            &self.site.charted,
            self.site.body.marked.len(),
            built,
        );
        let stage = yard::stage(self.pieces(), built);
        yard::working(&self.site.body, &progress, stage).is_some()
    }

    /// Whether its pump house works yet: built, with the gate and the dock
    /// walls (`dock::pump_ready`), not the whole yard.
    pub fn pump_ready(&self, built: &BTreeMap<u64, Piece>) -> Result<(), Refused> {
        pbd_core::building::dock::pump_ready(self.pieces(), built)
    }

    /// The built piece of `part`, if one stands.
    pub fn built(&self, built: &BTreeMap<u64, Piece>, part: Part) -> Option<Piece> {
        self.pieces()
            .find(|p| {
                yard::part_of(p) == Some(part) && pbd_core::building::site::is_built(built, p)
            })
            .cloned()
    }

    /// The layers its walls and gate stand across (design 11).
    pub fn span(&self) -> dock::Span {
        let plan = self.site.body.shipyard.as_ref().expect("a shipyard");
        dock::dock_span(self.preset, plan)
    }

    /// The basin's water cells, `(cell, layer)`.
    pub fn basin(&self) -> Vec<(u32, u16)> {
        let plan = self.site.body.shipyard.as_ref().expect("a shipyard");
        dock::basin_cells(self.preset, plan, &self.laid)
    }

    /// The cells under the basin's floor the pump also lifts (design 23).
    pub fn sump(&self) -> Vec<(u32, u16)> {
        let plan = self.site.body.shipyard.as_ref().expect("a shipyard");
        dock::sump_cells(self.preset, plan, &self.laid)
    }

    /// The basin's water, each cell read by `material`: dry only with the
    /// holes under its floor dry too (design 23).
    pub fn water(&self, material: &impl Fn(u32, u16) -> Option<Material>) -> Water {
        let basin = Water::of(
            self.basin()
                .into_iter()
                .map(|(c, l)| material(c, l).unwrap_or(Material::Stone)),
        );
        let sump = self
            .sump()
            .into_iter()
            .filter(|&(c, l)| material(c, l).is_some_and(Material::is_water))
            .count();
        dock::with_sump(basin, sump)
    }

    /// Its coping lamps, `(key, layer)`: on the coping's layer.
    pub fn lamps(&self) -> Vec<(u32, u16)> {
        let plan = self.site.body.shipyard.as_ref().expect("a shipyard");
        let top = self.preset.top(plan.sea);
        self.laid
            .layout
            .lamps(self.preset.lamp_every_cells)
            .into_iter()
            .map(|c| (self.laid.key(c), top))
            .collect()
    }

    /// A plan cell's up and its point at `layer`, planet-local.
    pub fn foot(&self, c: (i32, i32), layer: u16) -> Option<(Vec3, Vec3)> {
        cell_foot(*self.laid.keys.get(&c)?, layer)
    }

    /// The point on a row of plan cells at `x` along the dock (plan, cell
    /// radii), between the two cells either side of it, planet-local.
    fn row_at(&self, row: &[(i32, i32)], x: f32, layer: u16) -> Option<Vec3> {
        let mut pts: Vec<(f32, Vec3)> = row
            .iter()
            .filter_map(|&c| Some((plan_x(c), self.foot(c, layer)?.1)))
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (*pts.first()?, *pts.last()?);
        if pts.len() == 1 || x <= first.0 {
            return Some(first.1);
        }
        if x >= last.0 {
            return Some(last.1);
        }
        let k = pts.windows(2).position(|w| x <= w[1].0)?;
        let (a, b) = (pts[k], pts[k + 1]);
        let t = (x - a.0) / (b.0 - a.0).max(1e-6);
        Some(a.1.lerp(b.1, t))
    }

    /// The gantry's two feet at `place`, planet-local: on the far rail row
    /// and the near one at the same place along the dock, so the crane runs
    /// square across it (`vehicle-yards` design 11; the rows start a cell
    /// apart, the office taking one).
    ///
    /// The gantry is one rigid frame: both feet come from the one place
    /// along the dock's axis ([`Self::dock_axis`]), each where its rail
    /// crosses the line square to the axis there, never from its own rail's
    /// cells. The plan's `x` does not place rows six apart level on the
    /// ground, so pairing by it left the feet 2.65 m out of step.
    pub fn gantry_feet(&self, place: gantry::Place) -> Option<(Vec3, Vec3)> {
        let (far, near) = self.rail_points()?;
        let (o, axis) = self.dock_axis()?;
        let s = |p: &Vec3| (*p - o).dot(axis);
        let span = |p: &[Vec3]| {
            let v: Vec<f32> = p.iter().map(s).collect();
            (
                v.iter().copied().fold(f32::MAX, f32::min),
                v.iter().copied().fold(f32::MIN, f32::max),
            )
        };
        let ((f0, f1), (n0, n1)) = (span(&far), span(&near));
        let (lo, hi) = (f0.max(n0), f1.min(n1));
        let travel = gantry::Travel::of(&self.laid.layout, self.preset);
        let t = if travel.along_m > 0.0 {
            (place.along_m / travel.along_m).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let at = lo + t * (hi - lo).max(0.0);
        Some((cross_at(&far, o, axis, at)?, cross_at(&near, o, axis, at)?))
    }

    /// Each rail row's points along it on the coping, landward first,
    /// planet-local: `(far, near)`.
    fn rail_points(&self) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
        let plan = self.site.body.shipyard.as_ref()?;
        let top = self.preset.top(plan.sea);
        let layout = &self.laid.layout;
        let far_r = layout.far_row();
        let rails = layout.rails();
        let pts = |row: &Vec<(i32, i32)>| -> Vec<Vec3> {
            row.iter()
                .filter_map(|&c| Some(self.foot(c, top)?.1))
                .collect()
        };
        let far = rails
            .iter()
            .find(|r| r.first().is_some_and(|c| c.1 == far_r))?;
        let near = rails
            .iter()
            .find(|r| r.first().is_some_and(|c| c.1 != far_r))?;
        let (far, near) = (pts(far), pts(near));
        (far.len() >= 2 && near.len() >= 2).then_some((far, near))
    }

    /// The dock's axis, planet-local: a point on it and its direction from
    /// the landward end to the seaward, the two rails' run averaged and
    /// laid flat on the ground at the yard's middle.
    pub fn dock_axis(&self) -> Option<(Vec3, Vec3)> {
        let (far, near) = self.rail_points()?;
        let run = |p: &[Vec3]| (p[p.len() - 1] - p[0]).normalize_or_zero();
        let o = (far[0] + near[0]) * 0.5;
        let up = o.normalize();
        let d = run(&far) + run(&near);
        let axis = (d - up * d.dot(up)).normalize_or_zero();
        (axis != Vec3::ZERO).then_some((o, axis))
    }

    /// Its coping lamps as drawn: each lamp cell, where the lamp stands
    /// (`LAMP_OFF_RAIL_M` out from the rail, away from the basin) and its
    /// up, planet-local.
    pub fn lamp_spots(&self) -> Vec<(u32, Vec3, Vec3)> {
        let Some(plan) = self.site.body.shipyard.as_ref() else {
            return Vec::new();
        };
        let top = self.preset.top(plan.sea);
        let layout = &self.laid.layout;
        let rows: BTreeSet<i32> = layout.basin.iter().map(|c| c.1).collect();
        let (Some(&r0), Some(&r1)) = (rows.first(), rows.last()) else {
            return Vec::new();
        };
        let mid: Vec<(i32, i32)> = layout
            .basin
            .iter()
            .copied()
            .filter(|c| c.1 == (r0 + r1) / 2)
            .collect();
        layout
            .lamps(self.preset.lamp_every_cells)
            .into_iter()
            .filter_map(|c| {
                let (up, rail) = self.foot(c, top)?;
                let centre = self.row_at(&mid, plan_x(c), top)?;
                let out = rail - centre;
                let out = (out - up * out.dot(up)).normalize_or_zero();
                Some((self.laid.key(c), rail + out * shipyard::LAMP_OFF_RAIL_M, up))
            })
            .collect()
    }

    /// The gate's and the mouth's cells from the floor to the sea: where the
    /// rule is started when the gate lets water through.
    pub fn gate_cells(&self) -> Vec<(u32, u16)> {
        let plan = self.site.body.shipyard.as_ref().expect("a shipyard");
        let floor = self.preset.floor(plan.sea);
        let mut keys: BTreeSet<u32> = BTreeSet::new();
        for (a, b) in self.laid.gate_edges() {
            keys.insert(a);
            keys.insert(b);
        }
        keys.into_iter()
            .flat_map(|k| (floor..=plan.sea).map(move |l| (k, l)))
            .collect()
    }
}

/// The dock's state now.
pub fn state_of(
    yard: &Yard,
    save: &WorldSave,
    material: &impl Fn(u32, u16) -> Option<Material>,
) -> State {
    dock::state(dock_of(save, yard.id).works, yard.water(material))
}

/// The pump house panel's action on shipyard `site`: the core's rule, and
/// on its yes the dock's record written as the player's. The works after,
/// or why not.
pub fn act(
    save: &mut WorldSave,
    yard: &Yard,
    built: &BTreeMap<u64, Piece>,
    action: Action,
    material: &impl Fn(u32, u16) -> Option<Material>,
) -> Result<Works, Refused> {
    yard.pump_ready(built)?;
    // A half-built ship is no ship: the dock is not flooded round it
    // (design 18; recommendation taken, ask only with screenshots).
    if action == Action::Flood && crate::ships::building_in(save, yard.id) {
        return Err(Refused::ShipUnbuilt);
    }
    let mut body = dock_of(save, yard.id);
    let works = dock::act(true, body.works, yard.water(material), action)?;
    body.works = works;
    if !store_dock(save, yard.id, &body) {
        return Err(Refused::Unfinished);
    }
    info!("DOCK {} {action:?}: {works:?}", yard.id);
    Ok(works)
}

/// A stroke of the hand pump at shipyard `site` (design 17): the core's
/// rule on the dock, and on its yes the dock's record set draining (the
/// sluices shut) as the player's, through the durable path. Why not
/// otherwise: the pump not ready, the gate open, the basin dry.
pub fn hand_stroke(
    save: &mut WorldSave,
    yard: &Yard,
    built: &BTreeMap<u64, Piece>,
    material: &impl Fn(u32, u16) -> Option<Material>,
) -> Result<(), Refused> {
    yard.pump_ready(built)?;
    let mut body = dock_of(save, yard.id);
    let works = dock::hand_stroke(true, body.works, yard.water(material))?;
    if body.works != works {
        body.works = works;
        if !store_dock(save, yard.id, &body) {
            return Err(Refused::Unfinished);
        }
        info!("DOCK {} hand pump: {works:?}", yard.id);
    }
    Ok(())
}

/// How many basin layers hold water: the pump's readout.
pub fn wet_layers(yard: &Yard, material: &impl Fn(u32, u16) -> Option<Material>) -> usize {
    dock::wet_layers(
        yard.basin()
            .into_iter()
            .filter(|&(c, l)| material(c, l).is_some_and(Material::is_water)),
    )
}

/// The pump's next `n` cells taken out of a draining dock: edits to air,
/// journaled under the yard's author. The edits taken, empty if none or
/// the save refused them.
pub fn pump(
    save: &mut WorldSave,
    yard: &Yard,
    n: usize,
    material: &impl Fn(u32, u16) -> Option<Material>,
) -> Vec<Edit> {
    if n == 0 {
        return Vec::new();
    }
    let wet = yard
        .basin()
        .into_iter()
        .chain(yard.sump())
        .filter(|&(c, l)| material(c, l).is_some_and(Material::is_water));
    let edits: Vec<Edit> = dock::pump(wet, n)
        .into_iter()
        .map(|(cell, layer)| Edit {
            cell,
            layer,
            material: Material::Air,
        })
        .collect();
    if edits.is_empty() || !save.accept_water_by(&yard_author(yard.id), &edits) {
        return Vec::new();
    }
    edits
}

/// Every finished shipyard's coping lamps, `(key, layer)` in order: one
/// every `lamp_every_cells` rail cells, at the coping's layer.
pub fn lamps(
    sites: &Sites,
    presets: &pbd_core::building::presets::Presets,
    built: &BTreeMap<u64, Piece>,
) -> Vec<(u32, u16)> {
    let mut out = Vec::new();
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(sites, presets, id) else {
            continue;
        };
        if !yard.working(built) {
            continue;
        }
        out.extend(yard.lamps());
    }
    // A hangar's lamps, each once built (`vehicle-yards` design 13), on its
    // floor's layer.
    for site in sites.by_id.values() {
        let Some(plan) = site.body.hangar.as_ref() else {
            continue;
        };
        for (_, p) in &site.charted {
            if let pbd_core::building::Shape::Yard {
                cell,
                part: Part::HangarLamp,
                ..
            } = p.shape
                && pbd_core::building::site::is_built(built, p)
            {
                out.push((cell, plan.floor));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The edges of a yard's built dock walls (`DockWall` pieces, each on the
/// edge between a basin cell and a coping cell), each across the wall's own
/// layers: the barriers no water crosses. A wall not yet built, or taken
/// down, is no barrier.
pub fn wall_barriers(yard: &Yard, built: &BTreeMap<u64, Piece>) -> Vec<((u32, u32), dock::Span)> {
    let span = yard.span();
    yard.pieces()
        .filter(|p| pbd_core::building::site::is_built(built, p))
        .filter_map(|p| match p.shape {
            pbd_core::building::Shape::Yard {
                cell,
                across,
                part: Part::DockWall,
                ..
            } => Some((dock::edge(cell, across), span)),
            _ => None,
        })
        .collect()
}

/// Every shut dock gate's edges, and the cells to queue where a gate lets
/// the sea through.
pub fn gates(
    save: &WorldSave,
    sites: &Sites,
    presets: &pbd_core::building::presets::Presets,
    built: &BTreeMap<u64, Piece>,
) -> (Edges, CellLayers) {
    let mut closed = Edges::new();
    let mut open = Vec::new();
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(sites, presets, id) else {
            continue;
        };
        let works = dock_of(save, id).works;
        let gate = yard.built(built, Part::Gate).is_some();
        // The gate, and each built dock wall, hold water across their edge
        // over the dock's own layers, whatever the gate does (design 11): a
        // coping cell of sand that slumps, or a corner the sea reaches,
        // never lets the sea round the shut gate into a drained basin. Under
        // the floor and over the coping the edge is open ground.
        let barriers = dock::closed_edges(&yard.laid, gate, works, yard.span())
            .into_iter()
            .chain(wall_barriers(&yard, built));
        for (e, span) in barriers {
            dock::close(&mut closed, e, span);
        }
        if gate && works.passes() {
            open.extend(yard.gate_cells());
        }
    }
    (closed, open)
}

/// The materials of a yard's cells: from the tier where it holds them,
/// else from the save's edits. Found once, so a whole basin is read in one
/// pass over the tier.
pub struct Reader<'a> {
    fine: &'a crate::planet::PlanetFine,
    save: &'a WorldSave,
    records: std::collections::HashMap<u32, usize>,
}

impl<'a> Reader<'a> {
    pub fn new(
        fine: &'a crate::planet::PlanetFine,
        save: &'a WorldSave,
        cells: impl IntoIterator<Item = u32>,
    ) -> Self {
        let want: std::collections::HashSet<u32> = cells.into_iter().collect();
        let records = fine
            .set
            .finest_records()
            .iter()
            .enumerate()
            .filter(|(_, c)| want.contains(&c.key()))
            .map(|(i, c)| (c.key(), i))
            .collect();
        Reader {
            fine,
            save,
            records,
        }
    }

    /// A cell's material. One the tier has joined to the sea through what
    /// is not solid (a tunnel under a wall, below the dock's span) reads as
    /// water, even pumped dry this tick: the sea refills it, so a dock
    /// joined to the sea never reads dry (design 23).
    pub fn material(&self, cell: u32, layer: u16) -> Option<Material> {
        if let Some(&record) = self.records.get(&cell)
            && let Some(column) = self.fine.set.columns.column(record)
        {
            let m = column.material(usize::from(layer));
            let tier = &self.fine.set.columns;
            if !m.is_water()
                && tier
                    .slots
                    .get(record)
                    .is_some_and(|&slot| tier.sea_joined_at(slot, usize::from(layer)))
            {
                return Some(Material::Water);
            }
            return Some(m);
        }
        self.save
            .edits
            .for_cell(cell)
            .iter()
            .find(|&&(l, _)| l == layer)
            .map(|&(_, m)| m)
    }
}

/// What the gates last were, so a tier is told only on a change.
#[derive(Resource, Default)]
pub struct DockGates {
    stamp: Option<(u64, usize, u64, usize)>,
    closed: Arc<Edges>,
    /// Each flooding or draining dock's part of a cell carried to the next
    /// frame.
    carry: BTreeMap<u64, f32>,
}

/// Keep the closed edges in step with the docks' records and gate pieces,
/// and tell the tier when they change: a gate let open has the sea's cells
/// queued for the rule.
pub fn follow_gates(
    save: Option<Res<WorldSave>>,
    sites: Res<Sites>,
    data: Res<crate::construction::PlannerData>,
    builds: Res<crate::builds::Builds>,
    fine: Option<ResMut<crate::planet::PlanetFine>>,
    mut gates: ResMut<DockGates>,
) {
    let (Some(save), Some(mut fine)) = (save, fine) else {
        return;
    };
    let docks = save
        .records
        .of_kind(DOCK_KIND)
        .map(|r| r.body.len() + 1)
        .sum::<usize>();
    let stamp = (save.serial(), docks, sites.revision, builds.pieces.len());
    if gates.stamp == Some(stamp) {
        return;
    }
    gates.stamp = Some(stamp);
    let (closed, open) = self::gates(&save, &sites, &data.presets, &builds.pieces);
    let closed = Arc::new(closed);
    let lamps = Arc::new(self::lamps(&sites, &data.presets, &builds.pieces));
    let water = &fine.set.columns.water;
    let gates_same = closed == gates.closed && open.is_empty() && water.closed == closed;
    let lamps_same = water.yard_lamps == lamps;
    set_closed(closed.clone());
    set_lamps(lamps.clone());
    gates.closed = closed.clone();
    if gates_same && lamps_same {
        return;
    }
    let mut set = (*fine.set).clone();
    if !gates_same {
        set.gate_changed(closed, &open);
    }
    if !lamps_same {
        set.yard_lamps_changed(lamps);
    }
    fine.set = Arc::new(set);
    fine.version += 1;
}

/// What works each dock's pump this frame (design 16), by site: the docks
/// with a hand at their pump, and each dock's share of a mechanical source.
/// The desktop writes the hands; nothing writes a share yet: the mills'
/// wooden shafts and gearboxes (`early-power`) will, through
/// [`DockDrives::set_share`].
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct DockDrives {
    pub hands: BTreeSet<u64>,
    /// Hand strokes landed and not yet pumped, by site (design 17): the
    /// desktop adds them on the beat, [`run_pumps`] spends them.
    pub strokes: BTreeMap<u64, u32>,
    pub shares: BTreeMap<u64, f32>,
}

impl DockDrives {
    /// The drive of shipyard `site`'s pump.
    pub fn drive(&self, site: u64) -> PumpDrive {
        PumpDrive {
            hand: self.hands.contains(&site),
            strokes: self.strokes.get(&site).copied().unwrap_or(0),
            share: self.shares.get(&site).copied().unwrap_or(0.0),
        }
    }

    /// A mechanical source's share, 0 to 1, reaching `site`'s pump house.
    pub fn set_share(&mut self, site: u64, share: f32) {
        if share > 0.0 && share.is_finite() {
            self.shares.insert(site, share.min(1.0));
        } else {
            self.shares.remove(&site);
        }
    }
}

/// Every shipyard's built pump house: its cell, the layer it stands on and
/// its site. What a shaft network reaches to drive the pump (`early-power`
/// design 15.4).
pub fn pump_houses(
    sites: &Sites,
    presets: &pbd_core::building::presets::Presets,
    built: &BTreeMap<u64, Piece>,
) -> Vec<(u32, u16, u64)> {
    let mut out = Vec::new();
    for (&id, site) in &sites.by_id {
        if site.body.shipyard.is_none() {
            continue;
        }
        let Some(yard) = Yard::of(sites, presets, id) else {
            continue;
        };
        if let Some(Piece {
            shape: pbd_core::building::Shape::Yard { cell, layer, .. },
            ..
        }) = yard.built(built, Part::PumpHouse)
        {
            out.push((cell, layer, id));
        }
    }
    out
}

/// A dock's water over `dt` seconds (design 16, 17): a flooding dock's
/// sluices let in `fill_cells_per_s` cells, the floor first; a draining
/// dock's pump takes cells at `pump_rate` for its share and a stroke's
/// cells for each hand stroke landed, the top first, and none with nothing
/// working it. Each cell journaled under the yard's author. The
/// edits made, empty if none or the save refused them.
#[allow(clippy::too_many_arguments)]
pub fn work_water(
    save: &mut WorldSave,
    yard: &Yard,
    works: Works,
    drive: PumpDrive,
    dt: f32,
    carry: &mut f32,
    material: &impl Fn(u32, u16) -> Option<Material>,
) -> Vec<Edit> {
    let basin = yard.basin();
    let (taken, to) = match works {
        Works::Flood => {
            let n = dock::pumped(yard.preset.fill_cells_per_s, dt, carry);
            let dry = basin
                .into_iter()
                .filter(|&(c, l)| material(c, l).is_some_and(|m| !m.is_water()));
            (dock::fill(dry, n), Material::Water)
        }
        Works::Drain => {
            let rates = yard.preset.pump_rates();
            let rate = dock::pump_rate(rates, drive);
            let per = dock::stroke_cells(yard.laid.basin().len(), rates.hand_strokes_per_layer);
            let n = dock::pumped(rate, dt, carry) + dock::stroked(drive.strokes, per, carry);
            // The holes under the floor too, the floor's cells first
            // (design 23).
            let wet = basin
                .into_iter()
                .chain(yard.sump())
                .filter(|&(c, l)| material(c, l).is_some_and(Material::is_water));
            (dock::pump(wet, n), Material::Air)
        }
        Works::Shut | Works::Open => {
            *carry = 0.0;
            return Vec::new();
        }
    };
    let edits: Vec<Edit> = taken
        .into_iter()
        .map(|(cell, layer)| Edit {
            cell,
            layer,
            material: to,
        })
        .collect();
    if edits.is_empty() || !save.accept_water_by(&yard_author(yard.id), &edits) {
        return Vec::new();
    }
    edits
}

/// Each working dock's water: the sluices of a flooding one and the pump
/// of a draining one (design 16), each cell written to the tier without
/// queueing the rule.
#[allow(clippy::too_many_arguments)]
pub fn run_pumps(
    time: Res<Time>,
    save: Option<ResMut<WorldSave>>,
    sites: Res<Sites>,
    data: Res<crate::construction::PlannerData>,
    builds: Res<crate::builds::Builds>,
    mut drives: ResMut<DockDrives>,
    fine: Option<ResMut<crate::planet::PlanetFine>>,
    contact: Option<ResMut<crate::planet::PlanetContact>>,
    mut gates: ResMut<DockGates>,
) {
    // Strokes are spent this frame, pumped or not: a stroke never banks.
    let stroked = std::mem::take(&mut drives.strokes);
    let (Some(mut save), Some(mut fine), Some(mut contact)) = (save, fine, contact) else {
        return;
    };
    let busy: Vec<(u64, Works)> = save
        .records
        .of_kind(DOCK_KIND)
        .filter_map(|r| Some((r.id, r.read::<Dock>()?.works)))
        .filter(|(_, w)| matches!(w, Works::Flood | Works::Drain))
        .collect();
    gates
        .carry
        .retain(|id, _| busy.iter().any(|(b, _)| b == id));
    if busy.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let mut all = Vec::new();
    for (id, works) in busy {
        let Some(yard) = Yard::of(&sites, &data.presets, id) else {
            continue;
        };
        let ready = yard.pump_ready(&builds.pieces);
        if std::env::var_os("PBD_DOCK_WATER").is_some() {
            // Measurement instrument (design 23): the basin's and the
            // sump's wet cells by layer, as the tier holds them.
            let mut cells = yard.basin();
            cells.extend(yard.sump());
            let reader = Reader::new(&fine, &save, cells.iter().map(|&(c, _)| c));
            let mut by: BTreeMap<u16, usize> = BTreeMap::new();
            for &(c, l) in &cells {
                if reader.material(c, l).is_some_and(Material::is_water) {
                    *by.entry(l).or_default() += 1;
                }
            }
            info!("DOCK_WATER {id} {works:?} ready {ready:?} wet by layer {by:?}");
        }
        if ready.is_err() {
            continue;
        }
        let mut basin = yard.basin();
        basin.extend(yard.sump());
        let reader = Reader::new(&fine, &save, basin.iter().map(|&(c, _)| c));
        let materials: BTreeMap<(u32, u16), Material> = basin
            .iter()
            .filter_map(|&(c, l)| Some(((c, l), reader.material(c, l)?)))
            .collect();
        let read = |c: u32, l: u16| materials.get(&(c, l)).copied();
        let carry = gates.carry.entry(id).or_insert(0.0);
        let mut drive = drives.drive(id);
        drive.strokes = stroked.get(&id).copied().unwrap_or(0);
        let edits = work_water(&mut save, &yard, works, drive, dt, carry, &read);
        all.extend(edits);
    }
    if all.is_empty() {
        return;
    }
    let mut set = (*fine.set).clone();
    let mut written = 0;
    for edit in all {
        if set.apply_pumped(edit) == crate::planet::Applied::Written {
            written += 1;
        }
    }
    if written == 0 {
        return;
    }
    set.finish_edits_later();
    let set = Arc::new(set);
    contact.set_fine(&set);
    fine.set = set;
    fine.version += 1;
}

/// The dock's systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<DockGates>()
        .init_resource::<DockDrives>()
        .add_systems(
            Update,
            (follow_gates, run_pumps)
                .chain()
                .run_if(resource_exists::<crate::planet::PlanetFine>)
                .run_if(resource_exists::<crate::construction::PlannerData>)
                .run_if(resource_exists::<Sites>)
                .run_if(resource_exists::<crate::builds::Builds>),
        );
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reload_tests;
