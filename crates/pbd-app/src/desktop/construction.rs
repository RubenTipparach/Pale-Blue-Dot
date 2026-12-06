//! Construction sites in play (`building-planner` design 5 to 7): a plan set
//! out from build mode's Blueprint slot, its ghost drawn by the pieces still
//! to build, each struck on F with its tool (the mallet for stone, a hammer
//! for wood, `hammers`) from the pack's goods, the
//! scaffolding put up and struck as the storeys rise, the HUD's count and
//! bill, the compass tick on the next piece, and a site's plan changed in
//! the planner, its dropped pieces marked and taken down.
//!
//! Every change goes through the save first (`pbd_app::construction`,
//! `pbd_app::builds`); the rules are the core's.

use super::build_mode::{
    BuildMode, GroundCache, PALETTE, Tool as PaletteTool, aim_at, ground_top, reference,
    span_distance,
};
use super::farm::FarmNote;
use super::menu::{self, Screen};
use super::planner::{PlanName, Planner, open as open_planner, site_display_name};
use super::slots::{Hotbar, ItemIcons, paint_icon};
use bevy::prelude::*;
use pbd_app::builds::{Builds, PATCH_REACH_M, Scaffolds, patch_round};
use pbd_app::construction::{
    PlannerData, SiteShown, Sites, chart_site, give_goods, good_name, set_out, store_site,
    store_site_with_hands, take_goods,
};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetContact, PlanetFine, PlanetRenderFrame, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitText, Localized, Set, UiKit, tr, tr_with};
use pbd_core::building::cut::cut;
use pbd_core::building::plan::{Plan, PlanCells, PlanPiece, adopt, chart_plan};
use pbd_core::building::rules::{can_place, dependant};
use pbd_core::building::scaffold::{Bay, scaffold};
use pbd_core::building::site::{
    BuildingSetting, Refusal, SiteBody, SiteChart, Size, World, check_site, diff, is_built,
    progress, scaffold_bays, scaffold_cost, still_needed,
};
use pbd_core::building::{Cells, Piece, STOREY, Shape, Site};
use pbd_core::inventory::{Item, Stack};
use pbd_core::settlement::pieces::MeshBuf;
use pbd_core::terrain::Material;
use std::collections::{BTreeMap, HashMap};

/// A plan ready to be set out: the planner's, or one chosen in build mode.
#[derive(Clone, Debug, PartialEq)]
pub struct InHand {
    pub plan: Plan,
    /// The player's words, or a preset's or a town's locale key.
    pub name: String,
    pub preset: Option<(String, Size)>,
    /// A town wall or a well, traced rather than charted (design 15, 18).
    pub traced: Option<Traced>,
}

/// A traced preset in build mode's Blueprint slot, by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Traced {
    Wall(String),
    Well(String),
    /// An aqueduct (`early-automation` design 16), wood or stone.
    Aqueduct(pbd_core::automation::aqueduct::Build),
    /// A yard's fixed blueprint (`vehicle-yards` design 8, 10): the
    /// shipyard, set out by the ocean rule.
    Yard(String),
}

/// The wall being staked out in build mode (design 15): its stakes so far,
/// and whether Enter asked for an open wall to be set out.
#[derive(Resource, Default, Debug)]
pub struct WallStakes {
    pub plan: Option<pbd_core::building::wall::WallPlan>,
    pub finish: bool,
    /// A wall site's stake picked up to move (design 16): the site, and the
    /// stake's place in its plan.
    pub moving: Option<(u64, usize)>,
    /// The aqueduct being staked out (`early-automation` design 16.5), and
    /// how many layers over the ground its next stake sets the bed.
    pub aqueduct: Option<pbd_core::automation::aqueduct::AqueductPlan>,
    pub raise: u16,
}

/// A survey stake's survey keys (design 15): Enter sets an open wall out,
/// Backspace pulls the last stake up.
pub fn stake_keys(keys: Res<ButtonInput<KeyCode>>, mut stakes: ResMut<WallStakes>) {
    if keys.just_pressed(KeyCode::Enter) && (stakes.plan.is_some() || stakes.aqueduct.is_some()) {
        stakes.finish = true;
    }
    // An aqueduct's next stake set higher or lower over the ground.
    if keys.just_pressed(KeyCode::BracketRight) {
        stakes.raise = (stakes.raise + 1).min(8);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        stakes.raise = stakes.raise.saturating_sub(1);
    }
    if keys.just_pressed(KeyCode::Backspace)
        && let Some(plan) = stakes.aqueduct.as_mut()
    {
        plan.stakes.pop();
    }
    if keys.just_pressed(KeyCode::Escape) {
        stakes.moving = None;
    }
    if keys.just_pressed(KeyCode::Backspace)
        && let Some(plan) = stakes.plan.as_mut()
    {
        if plan.closed {
            plan.closed = false;
            plan.gate = None;
        } else {
            plan.stakes.pop();
        }
    }
}

/// The plan the planner sent out to be set out (design 5).
#[derive(Resource, Default)]
pub struct PlanInHand(pub Option<InHand>);

/// What build mode's Blueprint slot steps through with the wheel: the plan
/// in hand first, then the presets and the player's own blueprints.
#[derive(Resource, Default)]
pub struct PlanChoices(pub Vec<InHand>, (usize, usize));

/// A change saved in the planner, for [`apply_change`] (design 7).
#[derive(Resource, Default)]
pub struct ChangeAsked(pub Option<(u64, Plan)>);

/// A house outside any site, read as a plan to change (design 7): saved in
/// the planner, it becomes a site.
#[derive(Resource, Default)]
pub struct Adopting(pub Option<SiteBody>);

/// A well's shaft layer struck (design 18): the block there dug out, as a
/// dig is, by `digging::dig_shafts`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigShaft {
    pub cell: u32,
    pub layer: u16,
}

/// The next piece to build, for the compass's tick (design 6).
#[derive(Resource, Default)]
pub struct SiteTick(pub Option<Vec3>, pub Option<(Vec3, bool)>);

/// What F would do to a site's piece now, and how far it has gone.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub site: u64,
    pub piece: Piece,
    pub act: Act,
    /// A staged yard's piece not to be built yet, and why (`vehicle-yards`
    /// design 10): F says so.
    pub held: Option<pbd_core::building::yard::Refused>,
}

/// The strike's work: the piece being struck, its strokes so far, and the
/// rule's clock for this press (`hammers` design 3).
#[derive(Resource, Default, Debug)]
pub struct Striking {
    pub target: Option<Target>,
    pub strokes: u32,
    /// The strokes the target takes with the tool striking it.
    pub need: u32,
    clock: pbd_core::building::hammer::StrikeClock,
}

/// The struck piece fading in (`hammers` design 0): from its first stroke
/// it is drawn as itself through a fixed noise cutaway, as much of it as
/// its strokes landed over its strokes needed, eased up over `fade_s` on
/// each impact and back to its ghost over `revert_s` when it is let go
/// unfinished. From the strike's count in memory; drawn only, never saved.
#[derive(Resource, Default)]
pub struct PieceFade {
    /// The site and the piece fading, and the piece.
    key: Option<(u64, u64)>,
    piece: Option<Piece>,
    from: f32,
    to: f32,
    at: f32,
    over: f32,
    root: Option<Entity>,
    /// When it was placed: drawn whole a moment more, until the plot
    /// draws it.
    placed_at: Option<f32>,
    /// The piece whose ghost is not drawn: the one fading in.
    pub started: Option<u64>,
}

impl PieceFade {
    /// The share shown at `now`.
    pub fn shown(&self, now: f32) -> f32 {
        let t = ((now - self.at) / self.over.max(1e-3)).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        self.from + (self.to - self.from) * eased
    }

    fn fade_to(&mut self, to: f32, over: f32, now: f32) {
        self.from = self.shown(now);
        self.to = to;
        self.at = now;
        self.over = over;
    }

    /// What it should do this frame, given the target `(site, piece)` and
    /// its share struck (strokes over strokes needed), whether the piece
    /// fading now stands, and the two times: the rule's of the fade.
    pub fn follow(
        &mut self,
        target: Option<((u64, u64), &Piece, f32)>,
        placed: bool,
        (fade_s, revert_s): (f32, f32),
        now: f32,
    ) {
        if placed && self.key.is_some() {
            if self.placed_at.is_none() {
                self.from = 1.0;
                self.to = 1.0;
                self.placed_at = Some(now);
            }
            return;
        }
        match target {
            Some((key, _, share)) if self.key == Some(key) => {
                if (share - self.to).abs() > 1e-4 {
                    let over = if share > self.to { fade_s } else { revert_s };
                    self.fade_to(share, over, now);
                }
            }
            Some((key, piece, share)) if share > 0.0 => {
                *self = Self {
                    root: self.root,
                    ..Self::default()
                };
                self.key = Some(key);
                self.piece = Some(piece.clone());
                self.at = now;
                self.fade_to(share, fade_s, now);
            }
            _ => {
                if self.to > 0.0 {
                    self.fade_to(0.0, revert_s, now);
                }
            }
        }
    }

    /// Whether it is drawn now.
    pub fn drawn(&self, now: f32) -> bool {
        match self.placed_at {
            Some(at) => now - at < 0.1,
            None => self.key.is_some() && (self.to > 0.0 || self.shown(now) > 0.002),
        }
    }
}

/// Draw the struck piece fading in (`hammers` design 0), through the
/// field-lit material the plots use: lit as the terrain is.
pub fn fade_struck(world: &mut bevy::ecs::world::World) {
    let now = world.resource::<Time>().elapsed_secs();
    let times = world
        .get_resource::<pbd_app::config::HeldConfig>()
        .map_or((0.15, 0.3), |c| (c.0.hammer.fade_s, c.0.hammer.revert_s));
    let target = world.get_resource::<Striking>().and_then(|s| {
        let t = s.target.as_ref().filter(|t| t.act == Act::Build)?;
        let share = if s.need > 0 {
            s.strokes as f32 / s.need as f32
        } else {
            0.0
        };
        Some(((t.site, t.piece.id()), t.piece.clone(), share))
    });
    let Some(mut fade) = world.remove_resource::<PieceFade>() else {
        return;
    };
    let placed = fade
        .piece
        .as_ref()
        .is_some_and(|p| is_built(&world.resource::<Builds>().pieces, p));
    fade.follow(
        target.as_ref().map(|(k, p, s)| (*k, p, *s)),
        placed,
        times,
        now,
    );
    let shown = fade.shown(now);
    if fade.drawn(now) {
        if fade.root.is_none()
            && let (Some((site, id)), Some(piece)) = (fade.key, fade.piece.clone())
        {
            let found = world
                .resource::<Sites>()
                .by_id
                .get(&site)
                .map(|s| (s.body.chart.origin, s.patch.clone()));
            if let Some((anchor, patch)) = found {
                let cells = Cells::new(&patch);
                // A fixed seed per piece, from its id.
                let seed = (id % 1000) as f32 * 0.618 % 1.0;
                fade.root = pbd_app::builds::spawn_struck(world, &cells, anchor, &piece, seed);
            }
        }
        if let Some(root) = fade.root
            && let Ok(mut e) = world.get_entity_mut(root)
            && let Some(mut a) = e.get_mut::<pbd_app::field_light::Assembling>()
            && (a.shown - shown).abs() > 1e-4
        {
            a.shown = shown;
        }
        fade.started = fade.key.map(|(_, id)| id);
    } else {
        if let Some(root) = fade.root.take()
            && let Ok(e) = world.get_entity_mut(root)
        {
            e.despawn();
        }
        fade = PieceFade::default();
    }
    world.insert_resource(fade);
}

/// The ghost's three meshes: buildable now, waiting on others, and marked
/// for removal (the chalk wash).
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum SiteGhost {
    Ready,
    Waiting,
    Marked,
}

/// The HUD's site lines.
#[derive(Component)]
pub struct SiteHud;
#[derive(Component)]
pub struct SiteHudLines;

/// The infrastructure tree's `site` and `raise` (`infrastructure-missions`
/// 3.2): a site set out, a site finished, raised as the missions' events.
pub fn raise_site_missions(
    save: Option<Res<WorldSave>>,
    sites: Res<Sites>,
    builds: Res<Builds>,
    towns: Option<Res<pbd_app::towns::Towns>>,
    mut watch: Local<pbd_app::construction::SiteWatch>,
    mut seen: Local<Option<(u64, u64, u64)>>,
    mut did: MessageWriter<pbd_app::missions::Did>,
) {
    let Some(save) = save else {
        return;
    };
    let key = (save.serial(), sites.revision, builds.revision);
    // Not before this opening's pieces are read, or a finished site would
    // first be seen unfinished.
    if *seen == Some(key) || builds.serial() != Some(key.0) {
        return;
    }
    *seen = Some(key);
    let anchors: Vec<(u32, Vec3)> = towns
        .as_deref()
        .map(|t| {
            t.held
                .iter()
                .map(|h| (h.site.id, h.site.direction))
                .collect()
        })
        .unwrap_or_default();
    for h in pbd_app::construction::site_happenings(
        &mut watch,
        key.0,
        &sites,
        &builds.pieces,
        &anchors,
        planet_radius(),
    ) {
        info!("SITE mission event {:?} {}", h.kind, h.what);
        did.write(pbd_app::missions::Did(h));
    }
}

/// Keep the sites in step with the save, and the planner's data loaded.
pub fn follow(save: Option<Res<WorldSave>>, mut sites: ResMut<Sites>) {
    if let Some(save) = save {
        sites.follow(&save);
    }
}

/// MEASUREMENT (the PR #176 playtest): the shipyard origin, turn and sea
/// layer `PBD_YARD_FIND` chose, and its footprint cells off the shore's band,
/// for the showcase bot's `Level`.
pub static YARD_LEVEL: std::sync::Mutex<Option<(u32, u8, u16, Vec<u32>)>> =
    std::sync::Mutex::new(None);

/// The yards' dig pieces buildable now: cell, layer and mark (planet-local),
/// read twice a second for the showcase bot's `Basin`.
/// A showcase bot is working a site: the bot-only searches run.
pub static BOT_SITE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A showcase bot is digging a basin: the yard's dig list is read.
pub static BOT_BASIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static YARD_DIGS: std::sync::Mutex<Vec<(u32, u16, Vec3)>> = std::sync::Mutex::new(Vec::new());

/// The plans build mode's Blueprint slot steps through.
pub fn choices(
    data: Res<PlannerData>,
    in_hand: Res<PlanInHand>,
    save: Option<Res<WorldSave>>,
    mut choices: ResMut<PlanChoices>,
    mut mode: ResMut<BuildMode>,
    locks: Option<Res<pbd_app::missions::RecipeLocks>>,
) {
    let mine = save
        .as_deref()
        .map(|s| pbd_core::building::site::blueprints(&s.records))
        .unwrap_or_default();
    let stamp = (usize::from(in_hand.0.is_some()), mine.len());
    let relocked = locks.as_ref().is_some_and(|l| l.is_changed());
    if !in_hand.is_changed() && !relocked && choices.1 == stamp && !choices.0.is_empty() {
        return;
    }
    let mut list: Vec<InHand> = in_hand.0.iter().cloned().collect();
    for preset in &data.presets.presets {
        list.push(InHand {
            plan: preset.plan(Size::Standard),
            name: format!("blueprint.preset.{}", preset.id),
            preset: Some((preset.id.clone(), Size::Standard)),
            traced: None,
        });
    }
    // The town walls and wells (design 17, 18).
    let traced = data
        .presets
        .walls
        .iter()
        // A wall preset its plan recipe still holds shut is not offered
        // (`infrastructure-missions` 3.3).
        .filter(|w| {
            pbd_core::building::plan_recipe_of(&w.id)
                .is_none_or(|code| locks.as_ref().is_none_or(|l| l.locked(code).is_none()))
        })
        .map(|w| Traced::Wall(w.id.clone()))
        .chain(
            data.presets
                .wells
                .iter()
                .map(|w| Traced::Well(w.id.clone())),
        )
        // The aqueducts, wood and stone (`early-automation` design 16).
        .chain([
            Traced::Aqueduct(pbd_core::automation::aqueduct::Build::Wood),
            Traced::Aqueduct(pbd_core::automation::aqueduct::Build::Stone),
        ])
        // The shipyard (`vehicle-yards` design 10), the hangar and the
        // airship hangar (design 13).
        .chain(
            data.presets
                .yards
                .iter()
                .map(|y| Traced::Yard(y.id.clone())),
        );
    for t in traced {
        let id = match &t {
            Traced::Wall(id) | Traced::Well(id) | Traced::Yard(id) => id.clone(),
            Traced::Aqueduct(b) => b.kit().to_string(),
        };
        list.push(InHand {
            plan: Plan::new(pbd_core::building::wall::TOWER_KIT),
            name: format!("blueprint.preset.{id}"),
            preset: None,
            traced: Some(t.clone()),
        });
    }
    for body in mine.into_values() {
        if let Some(plan) = body.plan {
            list.push(InHand {
                plan,
                name: body.name,
                preset: body.preset,
                traced: None,
            });
        }
    }
    *choices = PlanChoices(list, stamp);
    if in_hand.is_changed() && in_hand.0.is_some() {
        // The planner's plan is in hand: build mode opens on it.
        mode.on = true;
        mode.slot = PALETTE
            .iter()
            .position(|t| *t == PaletteTool::Blueprint)
            .unwrap_or(0);
        mode.choice = 0;
        mode.turn = 0;
    }
}

/// The world's building setting.
pub fn setting(save: &WorldSave) -> BuildingSetting {
    save.identity.building()
}

/// What the world holds round a site, for the whole-site check: whether a
/// block is taken by a solid block or a standing plant (design 5).
pub fn blocked(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &pbd_core::farming::FarmSettings,
    cell: u32,
    layer: u16,
    ground: Option<u16>,
) -> bool {
    let block = (cell, usize::from(layer));
    if super::digging::material_of(fine, save, block)
        .is_some_and(|m| m != Material::Air && !m.is_water())
    {
        return true;
    }
    // A plant stands in the blocks over its ground, a storey of them.
    ground.is_some_and(|g| {
        layer >= g && layer < g + STOREY && plant_stands(fine, save, farm, cell, g)
    })
}

/// Whether a plant stands on `cell`'s ground, whose first air layer is
/// `ground`: a tree not felled, a cactus, or a wild plant not picked
/// (`pbd_core::flora::stands_plant`, `farm::wild_at`). What the foliage and
/// the wild plants draw there, so a site is never set out round one.
pub fn plant_stands(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &pbd_core::farming::FarmSettings,
    cell: u32,
    ground: u16,
) -> bool {
    let top = usize::from(ground.saturating_sub(1));
    let open_top = super::digging::material_of(fine, save, (cell, top))
        .is_some_and(|m| m != Material::Air && !m.is_water())
        && super::digging::material_of(fine, save, (cell, top + 1)) == Some(Material::Air);
    if !open_top {
        return false;
    }
    let flora = super::digging::record_of(fine, cell).is_some_and(|record| {
        let r = &fine.set.finest_records()[record];
        pbd_core::flora::stands_plant_in(
            pbd_app::planet::terrain_config().flora.roster(),
            &pbd_app::planet::terrain_config().trees,
            r.spare[0],
            r.metadata[1],
            !super::digging::tree_standing(save, super::farm::axe_logs(None), cell),
        )
    });
    flora
        || super::farm::wild_at(
            fine,
            save,
            &pbd_app::config::FarmConfig(farm.clone()),
            cell,
            top,
            // A plant picked is gone to a site; one grown back blocks it
            // again once the farm sees it (no clock here: the picked side).
            f64::NEG_INFINITY,
        )
        .is_some()
}

/// A plan charted where it stands: the patch, the origin's index, the base
/// layer and the pieces.
pub type ChartedHere = (
    std::sync::Arc<pbd_core::settlement::chart::Patch>,
    usize,
    u16,
    Vec<(PlanPiece, Piece)>,
);

/// Chart `plan` at `cell` with turn `turn` on the ground under it: the
/// patch, the origin's index, the base layer and the charted pieces.
pub fn chart_here(
    fine: &PlanetFine,
    save: &WorldSave,
    cache: &mut GroundCache,
    plan: &Plan,
    cell: u32,
    turn: usize,
) -> Option<ChartedHere> {
    let direction = pbd_core::cell_key::key_direction(cell)?;
    let patch = std::sync::Arc::new(patch_round(direction, PATCH_REACH_M));
    let at = patch.keys.iter().position(|&k| k == cell)?;
    let first = chart_plan(&patch, plan, at, turn, 0).ok()?;
    let ground: Vec<Option<u16>> = first
        .iter()
        .filter_map(|(pp, p)| match (pp, &p.shape) {
            (PlanPiece::Floor { storey: 0, .. }, Shape::Floor { cell, .. }) => Some(*cell),
            _ => None,
        })
        .map(|c| ground_top(fine, save, cache, c))
        .collect();
    let base = ground
        .iter()
        .copied()
        .try_fold(0u16, |m, g| Some(m.max(g?)))?;
    let charted = chart_plan(&patch, plan, at, turn, base).ok()?;
    Some((patch, at, base, charted))
}

/// The whole site checked against the world (design 5).
#[allow(clippy::too_many_arguments)]
pub fn check_here(
    fine: &PlanetFine,
    save: &WorldSave,
    cache: &mut GroundCache,
    patch: &pbd_core::settlement::chart::Patch,
    charted: &[(PlanPiece, Piece)],
    base: u16,
    near: &[Piece],
    data: &PlannerData,
    plan: Option<&Plan>,
) -> Result<(), (Refusal, Vec<usize>)> {
    let cells = Cells::new(patch);
    let mut tops: HashMap<u32, Option<u16>> = HashMap::new();
    for (_, p) in charted {
        for c in p.shape.cells() {
            tops.entry(c)
                .or_insert_with(|| ground_top(fine, save, cache, c));
        }
    }
    let ground = |c: u32| tops.get(&c).copied().flatten();
    let site = Site {
        cells: &cells,
        ground: &ground,
    };
    let taken = |c: u32, l: u16| {
        blocked(
            fine,
            save,
            &data.farm,
            c,
            l,
            tops.get(&c).copied().flatten(),
        )
    };
    let world = World {
        site: &site,
        blocked: &taken,
        pieces: near,
    };
    let charted: Vec<(PlanPiece, Piece)> = charted.to_vec();
    match plan {
        Some(plan) => check_site(&world, &charted, base, &data.tun, plan),
        None => pbd_core::building::site::check_world(&world, &charted, base, &data.tun),
    }
}

/// The ground's first air layer round a site's pieces, for the rules.
fn tops_of(
    fine: &PlanetFine,
    save: &WorldSave,
    cache: &mut GroundCache,
    pieces: impl Iterator<Item = u32>,
) -> HashMap<u32, Option<u16>> {
    let mut tops = HashMap::new();
    for c in pieces {
        tops.entry(c)
            .or_insert_with(|| ground_top(fine, save, cache, c));
    }
    tops
}

/// Whether a site's piece can be struck now: held up by what stands, by
/// build mode's own rules.
fn buildable(site: &Site, standing: &[Piece], piece: &Piece) -> bool {
    !matches!(piece.shape, Shape::Furniture { .. }) && can_place(site, standing, piece).is_ok()
}

/// What the ghosts were last drawn for: the sites' and builds' revisions,
/// the sites near, and the piece fading in (drawn as itself, not a ghost).
type GhostKey = (u64, u64, Vec<u64>, Option<u64>);

/// Draw the ghosts of every site near the player (design 5): the pieces
/// left to build in the ghost's tint, those buildable now stronger than
/// those waiting, and the pieces marked for removal in a chalk wash.
#[allow(clippy::too_many_arguments)]
pub fn draw_ghosts(
    sites: Res<Sites>,
    builds: Res<Builds>,
    data: Res<PlannerData>,
    assets: Res<pbd_app::towns::TownAssets>,
    (fine, save): (Option<Res<PlanetFine>>, Option<Res<WorldSave>>),
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut ghosts: Query<(&SiteGhost, &Mesh3d, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<GroundCache>,
    mut drawn: Local<Option<GhostKey>>,
    fading: Res<PieceFade>,
) {
    let (Some(fine), Some(save)) = (fine, save) else {
        return;
    };
    let Some((eye, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), eye.translation());
    let reach = data.tun.ghost_reach_m;
    let near: Vec<(&u64, &SiteShown)> = sites
        .by_id
        .iter()
        .filter(|(_, s)| {
            pbd_core::cell_key::key_direction(s.body.chart.origin)
                .is_some_and(|d| (d * eye.length()).distance(eye) <= reach + 12.0)
        })
        .collect();
    let ids: Vec<u64> = near.iter().map(|(id, _)| **id).collect();
    let key = (sites.revision, builds.revision, ids.clone(), fading.started);
    if drawn.as_ref() == Some(&key) {
        return;
    }
    *drawn = Some(key);
    let mut bufs: BTreeMap<u8, MeshBuf> = BTreeMap::new();
    let repeat = |_: &str| 2.0;
    for (_, site) in &near {
        let cells = Cells::new(&site.patch);
        let standing: Vec<Piece> = builds.pieces.values().cloned().collect();
        let tops = tops_of(
            &fine,
            &save,
            &mut cache,
            site.charted.iter().flat_map(|(_, p)| p.shape.cells()),
        );
        let ground = |c: u32| tops.get(&c).copied().flatten();
        let rules = Site {
            cells: &cells,
            ground: &ground,
        };
        let mut groups: BTreeMap<u8, Vec<Piece>> = BTreeMap::new();
        // A staged yard's stage, and the top dig piece left in each cell
        // (`vehicle-yards` design 10).
        let staged = (site.body.shipyard.is_some() || site.body.hangar.is_some()).then(|| {
            pbd_core::building::yard::stage(site.charted.iter().map(|(_, p)| p), &builds.pieces)
        });
        let mut dig_top: BTreeMap<u32, u16> = BTreeMap::new();
        for (_, piece) in &site.charted {
            if let Shape::Yard {
                cell, layer, part, ..
            } = piece.shape
                && part.dug()
                && !is_built(&builds.pieces, piece)
            {
                let top = dig_top.entry(cell).or_insert(layer);
                *top = (*top).max(layer);
            }
        }
        for (_, piece) in &site.charted {
            // A piece fading in is drawn as itself, not as its ghost.
            if is_built(&builds.pieces, piece) || fading.started == Some(piece.id()) {
                continue;
            }
            let ready = buildable(&rules, &standing, piece)
                && staged.is_none_or(|now| {
                    pbd_core::building::yard::may_build_in(
                        now,
                        site.charted.iter().map(|(_, p)| p),
                        &builds.pieces,
                        piece,
                    )
                    .is_ok()
                });
            // A dug cell is the ground's own hole: the one to dig next in
            // its cell is shown by a slab on its top, the rest not at all.
            if let Shape::Yard {
                cell, layer, part, ..
            } = piece.shape
                && part.dug()
            {
                if ready && dig_top.get(&cell) == Some(&layer) {
                    groups.entry(0).or_default().push(Piece::new(
                        "stone",
                        Shape::Floor {
                            cell,
                            layer: layer + 1,
                        },
                    ));
                }
                continue;
            }
            groups
                .entry(if ready { 0 } else { 1 })
                .or_default()
                .push(piece.clone());
        }
        for piece in site.body.marked.values() {
            if is_built(&builds.pieces, piece) {
                groups.entry(2).or_default().push(piece.clone());
            }
        }
        let anchor = site.body.chart.origin;
        for (group, pieces) in groups {
            let pieces: Vec<&Piece> = pieces.iter().collect();
            let Some(c) = cut(
                &cells,
                anchor,
                &pieces,
                &assets.kits,
                &repeat,
                planet_radius(),
            ) else {
                continue;
            };
            let buf = bufs.entry(group).or_default();
            for b in c.meshes.into_values() {
                buf.positions.extend(&b.positions);
                buf.normals.extend(&b.normals);
                buf.uvs.extend(&b.uvs);
            }
        }
    }
    info!(
        "SITE ghosts: {} sites near, {:?} vertices by group",
        near.len(),
        bufs.iter()
            .map(|(g, b)| (*g, b.positions.len()))
            .collect::<Vec<_>>()
    );
    for (ghost, mesh, mut v) in &mut ghosts {
        let group = match ghost {
            SiteGhost::Ready => 0,
            SiteGhost::Waiting => 1,
            SiteGhost::Marked => 2,
        };
        match bufs.get_mut(&group).filter(|b| !b.positions.is_empty()) {
            Some(buf) => {
                // A hair out along each face, so a marked piece's wash is
                // seen over the piece.
                for (p, n) in buf.positions.iter_mut().zip(&buf.normals) {
                    for k in 0..3 {
                        p[k] += n[k] * 0.02;
                    }
                }
                if let Some(m) = meshes.get_mut(&mesh.0) {
                    *m = ghost_mesh(buf);
                }
                *v = Visibility::Visible;
            }
            None => *v = Visibility::Hidden,
        }
    }
}

fn ghost_mesh(buf: &MeshBuf) -> Mesh {
    let n = buf.positions.len() as u32;
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, buf.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, buf.normals.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, buf.uvs.clone())
    .with_inserted_indices(bevy::mesh::Indices::U32((0..n).collect()))
}

/// A ghost's colour under `light` (1 by day, `ghost_night` at night): the
/// blueprint tint, or the chalk wash on a piece to take down, dimmed and
/// never more see-through.
pub fn ghost_colour(
    ghost: SiteGhost,
    tun: &pbd_core::building::planner::Tunables,
    light: f32,
) -> Color {
    let [r, g, b] = tun.ghost_tint;
    let (rgb, alpha) = match ghost {
        SiteGhost::Ready => ([r, g, b], tun.ghost_opacity),
        SiteGhost::Waiting => ([r, g, b], tun.ghost_waiting_opacity),
        SiteGhost::Marked => {
            let c = Color::srgb(0.93, 0.92, 0.86).to_linear();
            ([c.red, c.green, c.blue], 0.45)
        }
    };
    Color::linear_rgba(rgb[0] * light, rgb[1] * light, rgb[2] * light, alpha)
}

/// How bright a ghost is at `daylight` (0 night to 1 day, the terrain's own
/// dusk curve, `daylight::Clock::daylight`): full by day, `night` once the
/// sun is down.
pub fn ghost_light(daylight: f32, night: f32) -> f32 {
    night + (1.0 - night) * daylight.clamp(0.0, 1.0)
}

/// How much a buildable ghost's opacity is raised at `t_s` seconds: from 1
/// up to `1 + pulse` and back over `period_s`, so the pieces that may be
/// built now stand out from those waiting ("Where is the next piece").
/// A slow swell of the tint, never an edge.
pub fn ghost_pulse(t_s: f32, pulse: f32, period_s: f32) -> f32 {
    let phase = (t_s / period_s.max(0.01)).fract();
    1.0 + pulse * 0.5 * (1.0 - (phase * std::f32::consts::TAU).cos())
}

/// Dim the ghosts with the sun (design 5): a ghost is a preview the field
/// does not light, so at night it is dimmed rather than left glowing. The
/// ghosts that may be built now swell slowly ([`ghost_pulse`]).
#[allow(clippy::too_many_arguments)]
pub fn dim_ghosts(
    sun: Option<Res<pbd_app::sky::Sun>>,
    data: Res<PlannerData>,
    time: Res<Time>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    ghosts: Query<(&SiteGhost, &MeshMaterial3d<StandardMaterial>, &Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<Option<f32>>,
) {
    let Some(sun) = sun else {
        return;
    };
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let light = ghost_light(sun.clock.daylight(eye), data.tun.ghost_night);
    let relit = shown.is_none_or(|s| (s - light).abs() >= 0.01);
    if relit {
        *shown = Some(light);
        debug!("SITE ghosts lit {light:.2}");
    }
    let swell = ghost_pulse(
        time.elapsed_secs(),
        data.tun.ghost_pulse,
        data.tun.ghost_pulse_s,
    );
    let light = shown.unwrap_or(light);
    for (ghost, material, visible) in &ghosts {
        // The waiting and marked ghosts change only with the light; the
        // ready one swells every frame while it is shown.
        let pulsing = *ghost == SiteGhost::Ready && *visible != Visibility::Hidden;
        if !relit && !pulsing {
            continue;
        }
        if let Some(m) = materials.get_mut(&material.0) {
            let c = ghost_colour(*ghost, &data.tun, light);
            m.base_color = if *ghost == SiteGhost::Ready {
                c.with_alpha((c.alpha() * swell).min(1.0))
            } else {
                c
            };
        }
    }
}

/// The ghost's meshes, made at startup hidden so their pipelines warm with
/// the world's: a tint of the piece's own cut, never an edge drawn round it.
pub fn spawn_ghosts(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    data: Res<PlannerData>,
) {
    for ghost in [SiteGhost::Ready, SiteGhost::Waiting, SiteGhost::Marked] {
        let material = materials.add(StandardMaterial {
            base_color: ghost_colour(ghost, &data.tun, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        let mesh = meshes.add(ghost_mesh(&MeshBuf {
            positions: vec![[0.0; 3]; 3],
            normals: vec![[0.0, 1.0, 0.0]; 3],
            uvs: vec![[0.0; 2]; 3],
        }));
        commands.spawn((
            Name::new("Site ghost"),
            ghost,
            pbd_app::towns::TownRoot,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
            bevy::light::NotShadowReceiver,
        ));
    }
}

/// The piece of a site F would work on: the one nearest the look within
/// the mallet's reach, buildable now, or marked to take down, or a slot
/// whose furniture is carried.
#[allow(clippy::too_many_arguments)]
fn aimed_target(
    sites: &Sites,
    builds: &Builds,
    data: &PlannerData,
    fine: &PlanetFine,
    save: &WorldSave,
    cache: &mut GroundCache,
    carried: &pbd_core::inventory::Slots,
    eye: Vec3,
    look: Vec3,
) -> Option<Target> {
    aimed_or_nearest(
        sites,
        builds,
        data,
        fine,
        save,
        cache,
        carried,
        eye,
        Some(look),
    )
}

/// [`aimed_target`], or with no look the nearest piece F would work on now
/// and no stage holds (the showcase bot's next piece: the PR #176 playtest,
/// where the compass's tick sat on pieces F could not take).
#[allow(clippy::too_many_arguments)]
pub(super) fn aimed_or_nearest(
    sites: &Sites,
    builds: &Builds,
    data: &PlannerData,
    fine: &PlanetFine,
    save: &WorldSave,
    cache: &mut GroundCache,
    carried: &pbd_core::inventory::Slots,
    eye: Vec3,
    look: Option<Vec3>,
) -> Option<Target> {
    let mut best: Option<(f32, Target)> = None;
    let standing: Vec<Piece> = builds.pieces.values().cloned().collect();
    for (id, site) in &sites.by_id {
        let Some(d) = pbd_core::cell_key::key_direction(site.body.chart.origin) else {
            continue;
        };
        if (d * eye.length()).distance(eye) > data.tun.ghost_reach_m {
            continue;
        }
        let cells = Cells::new(&site.patch);
        // Only the ground of pieces F could reach (with a look): reading all
        // of a shipyard's 553 every frame cost 2 ms.
        let reach_m = data.tun.reach_m + 2.0;
        let tops = tops_of(
            fine,
            save,
            cache,
            site.charted
                .iter()
                .filter(|(_, p)| {
                    if look.is_some() {
                        span_distance(p, eye).is_none_or(|d| d <= reach_m)
                    } else {
                        reference(p).is_none_or(|at| at.distance(eye) <= 15.0)
                    }
                })
                .flat_map(|(_, p)| p.shape.cells()),
        );
        let ground = |c: u32| tops.get(&c).copied().flatten();
        let rules = Site {
            cells: &cells,
            ground: &ground,
        };
        let mut consider =
            |piece: &Piece, act: Act, held: Option<pbd_core::building::yard::Refused>| {
                let Some(at) = reference(piece) else {
                    return;
                };
                let dist = at.distance(eye);
                let score = if let Some(look) = look {
                    // Where the view meets the piece's drawn span, and the
                    // reach measured to that point (the playtest: a dock
                    // wall looked at square on its face gave no F).
                    let Some((_, dist, off)) = aim_at(piece, eye, look) else {
                        return;
                    };
                    if dist > data.tun.reach_m + 1.0 {
                        return;
                    }
                    if off > 0.08 {
                        return;
                    }
                    // A piece a stage still holds loses to one F can work
                    // now (the playtest: the dock floor took F from the
                    // basin's last dig pieces under it).
                    off * 10.0 + dist * 0.05 + if held.is_some() { 1.0 } else { 0.0 }
                } else {
                    if held.is_some() || dist > data.tun.ghost_reach_m {
                        return;
                    }
                    // The highest first, then the nearest: a basin dug from
                    // the top down, never a rim left out of reach overhead.
                    dist * 0.2 - at.length()
                };
                if best.as_ref().is_none_or(|(s, _)| score < *s) {
                    best = Some((
                        score,
                        Target {
                            site: *id,
                            piece: piece.clone(),
                            act,
                            held,
                        },
                    ));
                }
            };
        // Marked pieces come down top first.
        if let Some(next) = pbd_core::building::site::next_down(&site.body.marked, &standing)
            && is_built(&builds.pieces, next)
        {
            consider(next, Act::TakeDown, None);
        }
        if !site.body.marked.is_empty() {
            continue;
        }
        // A staged yard's stage, read once (`vehicle-yards` design 10).
        let staged = (site.body.shipyard.is_some() || site.body.hangar.is_some()).then(|| {
            pbd_core::building::yard::stage(site.charted.iter().map(|(_, p)| p), &builds.pieces)
        });
        for (_, piece) in &site.charted {
            if is_built(&builds.pieces, piece) {
                continue;
            }
            // Out of reach: not asked about.
            let reach = if look.is_some() {
                data.tun.reach_m + 1.0
            } else {
                15.0
            };
            let far = if look.is_some() {
                span_distance(piece, eye).is_some_and(|d| d > reach)
            } else {
                reference(piece).is_some_and(|at| at.distance(eye) > reach)
            };
            if far {
                continue;
            }
            match piece.shape {
                Shape::Furniture { kind, .. } => {
                    if carried.count(Item::Good(kind.good())) > 0
                        && can_place(&rules, &standing, piece).is_ok()
                    {
                        consider(piece, Act::Fill, None);
                    }
                }
                _ => {
                    if buildable(&rules, &standing, piece) {
                        // A piece of a later stage is offered, and F says
                        // why it waits.
                        let held = staged.and_then(|now| {
                            pbd_core::building::yard::may_build_in(
                                now,
                                site.charted.iter().map(|(_, p)| p),
                                &builds.pieces,
                                piece,
                            )
                            .err()
                        });
                        // A dig piece is dug, not built (`vehicle-yards`
                        // design 10b): F names it so.
                        let act = match piece.shape {
                            Shape::Yard { part, .. } if part.dug() => Act::Dig,
                            _ => Act::Build,
                        };
                        consider(piece, act, held);
                    }
                }
            }
        }
    }
    best.map(|(_, t)| t)
}

/// How many times a site's piece was refused for a good short, for the
/// showcase bot and the yard kit to read.
pub static SITE_SHORT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The refusal on the piece F aims at, while a showcase bot works a site.
pub static BOT_REFUSED: std::sync::Mutex<Option<pbd_core::building::yard::Refused>> =
    std::sync::Mutex::new(None);
/// The refusal the bot is answering: the next-piece tick takes only the
/// parts it asks for, until none is left.
pub static BOT_WANT: std::sync::Mutex<Option<pbd_core::building::yard::Refused>> =
    std::sync::Mutex::new(None);

/// F on a dig piece (`building-planner`, "One rule"): the tools carried,
/// the dig it drives and the view turned to the block it digs.
type DigParams<'w> = (
    Option<Res<'w, pbd_app::fish::ToolSlot>>,
    Option<ResMut<'w, super::digging::SiteDig>>,
    Option<ResMut<'w, pbd_app::walking::LookTurn>>,
);

/// Which of a site's open dig pieces F digs: the nearest whose reference
/// point is within `reach` of the eye, the higher on a tie (a basin dug
/// from the top down). `None` when none is in reach.
pub(crate) fn nearest_dig(
    eye: Vec3,
    reach: f32,
    at: impl IntoIterator<Item = Vec3>,
) -> Option<usize> {
    at.into_iter()
        .enumerate()
        .map(|(i, at)| (i, at.distance(eye), at.length()))
        .filter(|(_, d, _)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(b.2.total_cmp(&a.2)))
        .map(|(i, _, _)| i)
}

/// The nearest unbuilt piece of a site that `want` asks for and the stage
/// allows now, with whether it is a dig piece.
fn wanted_piece(
    sites: &Sites,
    builds: &Builds,
    eye: Vec3,
    want: pbd_core::building::yard::Refused,
) -> Option<(Vec3, bool)> {
    let mut best: Option<(f32, Vec3, bool)> = None;
    for site in sites.by_id.values() {
        let now =
            pbd_core::building::yard::stage(site.charted.iter().map(|(_, p)| p), &builds.pieces);
        for (_, p) in &site.charted {
            let Shape::Yard { part, .. } = p.shape else {
                continue;
            };
            if !want.wants(part) || is_built(&builds.pieces, p) {
                continue;
            }
            if pbd_core::building::yard::may_build_in(
                now,
                site.charted.iter().map(|(_, p)| p),
                &builds.pieces,
                p,
            )
            .is_err()
            {
                continue;
            }
            let Some(at) = reference(p) else {
                continue;
            };
            let d = at.distance(eye);
            if best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, at, part.dug()));
            }
        }
    }
    best.map(|(_, at, dug)| (at, dug))
}

/// A piece's name as the prompt and the HUD say it.
fn piece_name(piece: &Piece) -> Localized {
    match piece.shape {
        Shape::Furniture { kind, .. } => kind.name(),
        ref shape => tr(&format!(
            "build.piece.{}",
            pbd_app::town_missions::build_name(shape)
        )),
    }
}

/// F on a site's piece (design 6; `hammers` design 0 to 5): offer what F
/// would do to the aimed piece, strike it with its tool (the mallet for
/// stone, the best hammer carried for wood) on the rule's beat while F is
/// held, and on the placing stroke take its goods from the pack and place
/// it, take a marked piece down and give its goods back, or set a carried
/// piece of furniture in its slot. Letting go, or the aim leaving the
/// piece, sets its strokes back to nought: nothing is spent until a piece
/// is placed. The strokes and the clock are the core's
/// (`building::hammer`), the server's too.
#[allow(clippy::too_many_arguments)]
pub fn strike(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (fine, mut save): (Option<Res<PlanetFine>>, Option<ResMut<WorldSave>>),
    (sites, mut builds, data): (Res<Sites>, ResMut<Builds>, Res<PlannerData>),
    mut hotbar: ResMut<Hotbar>,
    mut interact: ResMut<Interact>,
    (mut striking, mut shown): (ResMut<Striking>, ResMut<pbd_app::construction::SiteStrike>),
    mut note: ResMut<FarmNote>,
    mut tick: ResMut<SiteTick>,
    (mut did, mut shafts, mut growth): (
        MessageWriter<pbd_app::missions::Did>,
        MessageWriter<DigShaft>,
        GrowthStrike,
    ),
    (mut cache, mut next_at): (Local<GroundCache>, Local<f32>),
    // F on a dig piece digs as the left button does (`vehicle-yards` 10b).
    (tools, mut site_dig, mut look_turn): DigParams,
) {
    use pbd_core::building::hammer::best_striker;
    // Set again below each frame F digs a dig piece; off otherwise.
    if let Some(dig) = site_dig.as_deref_mut() {
        dig.0 = None;
    }
    shown.dig_tool = None;
    if let Some(turn) = look_turn.as_deref_mut() {
        turn.0 = None;
    }
    let tun = &data.tun;
    let idle = |striking: &mut Striking, shown: &mut pbd_app::construction::SiteStrike| {
        striking.strokes = 0;
        striking
            .clock
            .step(false, 0.0, tun.first_stroke_s, tun.stroke_s);
        shown.striker = None;
    };
    let (Some(fine), Some(save)) = (fine, save.as_deref_mut()) else {
        idle(&mut striking, &mut shown);
        return;
    };
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        idle(&mut striking, &mut shown);
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let target = if on_foot {
        aimed_target(
            &sites, &builds, &data, &fine, save, &mut cache, &hotbar.0, eye, look,
        )
    } else {
        None
    };
    // The compass's tick: the aimed piece, or the nearest buildable one.
    // The nearest buildable piece apart from the aim, and whether it is a
    // shipyard's dig (the showcase bot works a site by it).
    // Every half second: it reads every piece's ground (14 fps every frame).
    // Only for a showcase bot working a site (BOT_SITE): at a shipyard it
    // cost a 65 ms frame twice a second (the playtest's 14 fps).
    let due = time.elapsed_secs() >= *next_at;
    if due {
        *next_at = time.elapsed_secs() + 0.5;
    }
    // The yards' dig pieces buildable now, for the showcase bot's `Basin`
    // (`vehicle-yards`, "Plan: the bot's basin dig").
    if due && BOT_BASIN.load(std::sync::atomic::Ordering::Relaxed) {
        let mut digs = Vec::new();
        for site in sites.by_id.values() {
            if site.body.shipyard.is_none() {
                continue;
            }
            let now = pbd_core::building::yard::stage(
                site.charted.iter().map(|(_, p)| p),
                &builds.pieces,
            );
            for (_, p) in &site.charted {
                if let Shape::Yard {
                    cell, layer, part, ..
                } = p.shape
                    && part.dug()
                    && !is_built(&builds.pieces, p)
                    && pbd_core::building::yard::may_build_in(
                        now,
                        site.charted.iter().map(|(_, p)| p),
                        &builds.pieces,
                        p,
                    )
                    .is_ok()
                    && let Some(at) = reference(p)
                {
                    digs.push((cell, layer, at));
                }
            }
        }
        if let Ok(mut d) = YARD_DIGS.lock() {
            *d = digs;
        }
    }
    // The refusal F shows now, for the bot to read (owner: "your bot should
    // read this text").
    if BOT_SITE.load(std::sync::atomic::Ordering::Relaxed)
        && let Ok(mut r) = BOT_REFUSED.lock()
    {
        *r = target.as_ref().and_then(|t| t.held);
    }
    // The aimed piece, F's act on it and its refusal, for a `Build` plan's
    // watch (`bot-pathfinding` design 4.0b).
    super::bot_build::saw_target(
        target
            .as_ref()
            .map(|t| (t.piece.id(), t.act.row().verb, t.held.map(|h| h.key()))),
    );
    let want = BOT_WANT.lock().ok().and_then(|w| *w);
    // A `Build(goal)` bot works its plan's own next piece, never the
    // nearest one (`bot-pathfinding` design 4.0).
    tick.1 = if let Some(planned) = super::bot_build::plan_next() {
        Some(planned)
    } else if !due || !BOT_SITE.load(std::sync::atomic::Ordering::Relaxed) {
        tick.1
    } else if let (true, Some(want)) = (on_foot, want) {
        // What the refusal asks for first, anywhere on the site, nearest.
        let found = wanted_piece(&sites, &builds, eye, want);
        if found.is_none()
            && let Ok(mut w) = BOT_WANT.lock()
        {
            *w = None;
        }
        found
    } else if on_foot {
        aimed_or_nearest(
            &sites, &builds, &data, &fine, save, &mut cache, &hotbar.0, eye, None,
        )
        .and_then(|t| {
            let dug = matches!(t.piece.shape, Shape::Yard { part, .. } if part.dug());
            reference(&t.piece).map(|at| (at, dug))
        })
    } else {
        None
    };
    // An aimed piece the stages hold is not the next piece: the tick goes
    // to the nearest one that may be built (the owner's "NEXT PIECE 0 M"
    // on a refused piece, 2026-12-04).
    tick.0 = target
        .as_ref()
        .filter(|t| t.held.is_none())
        .and_then(|t| reference(&t.piece))
        .or(tick.1.map(|(at, _)| at))
        .or_else(|| next_piece_near(&sites, &builds, eye, tun.ghost_reach_m).map(|(at, _)| at));
    if target.as_ref().map(|t| (t.site, t.piece.id(), t.act))
        != striking
            .target
            .as_ref()
            .map(|t| (t.site, t.piece.id(), t.act))
    {
        striking.target = target.clone();
        striking.strokes = 0;
    }
    let Some(target) = target else {
        idle(&mut striking, &mut shown);
        return;
    };
    // While the site has dig pieces left, F on any of its cells digs
    // (owner, 2026-12-04: "if there's blocks to dig out, pressing F on any
    // cell will dig out stuff"): the aimed dig piece, else the nearest one
    // in reach the stages allow. A build piece whose stage is open is built
    // instead (`building-planner`, "One rule").
    let aimed_dig = matches!(target.piece.shape, Shape::Yard { part, .. } if part.dug());
    let builds_now = !aimed_dig && target.held.is_none();
    let dig: Option<Piece> = if aimed_dig && target.held.is_none() {
        Some(target.piece.clone())
    } else if builds_now || target.act == Act::Fill {
        None
    } else {
        sites.by_id.get(&target.site).and_then(|site| {
            let open: Vec<(Piece, Vec3)> = site
                .charted
                .iter()
                .map(|(_, p)| p)
                .filter(|p| matches!(p.shape, Shape::Yard { part, .. } if part.dug()))
                .filter(|p| !is_built(&builds.pieces, p))
                .filter(|p| {
                    pbd_app::construction::yard_refusal(&sites, target.site, &builds.pieces, p)
                        .is_none()
                })
                .filter_map(|p| reference(p).map(|at| (p.clone(), at)))
                .collect();
            nearest_dig(eye, tun.reach_m, open.iter().map(|(_, at)| *at)).map(|i| open[i].0.clone())
        })
    };
    match &dig {
        Some(piece) => interact.offer(Offer::new(Act::Dig, piece_name(piece))),
        None => interact.offer(Offer::new(target.act, piece_name(&target.piece))),
    }
    if !keys.pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Site) {
        idle(&mut striking, &mut shown);
        return;
    }
    let now = time.elapsed_secs();
    let planned = setting(save) == BuildingSetting::Planned;
    // A staged yard's piece that waits on an earlier stage: said on the
    // press (`vehicle-yards` design 10).
    if dig.is_none()
        && let Some(why) = target.held
    {
        idle(&mut striking, &mut shown);
        if keys.just_pressed(KeyCode::KeyF) {
            if aimed_dig {
                note.say(now, tr("shipyard.nothing_to_dig"));
            } else {
                note.say(now, why.text());
            }
        }
        return;
    }
    // A shipyard's dig piece is dug by holding F with the tool its block
    // takes, the shovel for earth and the pickaxe for stone, rock and ore
    // (owner, 2026-12-04: "F should just use those tools if equipped").
    // The dig itself is the left button's own (`digging::dig_and_place`,
    // driven by `SiteDig`): its strokes, drops and durable save, and the
    // piece recorded dug when the cell clears. One whose cell is already
    // open (a cave, an earlier dig) is marked done with F.
    if let Some(dig) = dig
        && let Shape::Yard { cell, layer, .. } = dig.shape
    {
        idle(&mut striking, &mut shown);
        let block = super::digging::material_of(&fine, save, (cell, usize::from(layer)));
        let open = block.is_some_and(|m| m == Material::Air || m.is_water() || m.is_lamp());
        if open {
            if keys.just_pressed(KeyCode::KeyF)
                && builds.place_with_hands(save, dig.clone(), &hotbar.0)
            {
                info!(
                    "SHIPYARD {} open cell {cell} layer {layer} marked dug",
                    target.site
                );
            }
            return;
        }
        let Some(m) = block else {
            return;
        };
        let want = pbd_core::inventory::Tool::for_material(m);
        // The best unbroken one carried anywhere, held or not: the tool
        // slot's tier, or stone for a tool item in the slots (owner,
        // 2026-12-04: "any tool in inventory").
        let tier = tools
            .as_deref()
            .and_then(|t| t.0.tier(want))
            .or_else(|| {
                (hotbar.0.count(pbd_core::inventory::Item::Tool(want)) > 0)
                    .then_some(pbd_core::inventory::Tier::Stone)
            })
            .filter(|tier| {
                !(save.mode().is_survival()
                    && pbd_app::survival::WearBook::of(save).broken(want, *tier))
            });
        if let Some(tier) = tier {
            if let Some(dig) = site_dig.as_deref_mut() {
                dig.0 = Some(super::digging::SiteDigAt {
                    tool: want,
                    tier,
                    block: (cell, usize::from(layer)),
                });
            }
            shown.dig_tool = Some(want);
            // The view turns to the block it digs, and holds there while F
            // is held (owner, 2026-12-04: "the camera should move to the
            // block that is being dug").
            if let (Some(turn), Some(at)) = (look_turn.as_deref_mut(), reference(&dig)) {
                turn.0 = Some((at - eye, tun.dig_look_turn_s));
            }
        } else if keys.just_pressed(KeyCode::KeyF) {
            note.say(
                now,
                match want {
                    pbd_core::inventory::Tool::Pickaxe => tr("shipyard.needs_pickaxe"),
                    _ => tr("shipyard.needs_shovel"),
                },
            );
        }
        return;
    }
    // Furniture is set in its slot by hand, on the press.
    if target.act == Act::Fill {
        idle(&mut striking, &mut shown);
        if keys.just_pressed(KeyCode::KeyF) {
            fill(save, &mut builds, &mut hotbar, &target);
        }
        return;
    }
    // Building and taking down need the piece's tool, not broken: the
    // mallet for stone, the best hammer carried for wood.
    let tool = data
        .costs
        .tool_of(&target.piece)
        .ok()
        .flatten()
        .unwrap_or(pbd_core::building::hammer::SiteTool::Hammer);
    let Some(striker) = best_striker(tool, &hotbar.0, |g| {
        pbd_app::survival::striker_broken(save, g)
    }) else {
        if keys.just_pressed(KeyCode::KeyF) {
            note.say(
                now,
                match tool {
                    pbd_core::building::hammer::SiteTool::Mallet => tr("site.needs_mallet"),
                    pbd_core::building::hammer::SiteTool::Hammer => tr("site.needs_hammer"),
                },
            );
        }
        idle(&mut striking, &mut shown);
        return;
    };
    let need = tun.strokes_for(&target.piece, striker);
    striking.need = need;
    let landed = striking
        .clock
        .step(true, time.delta_secs(), tun.first_stroke_s, tun.stroke_s);
    *shown = pbd_app::construction::SiteStrike {
        striker: Some(striker),
        since_s: striking.clock.since_s().unwrap_or(0.0),
        first_s: tun.first_stroke_s,
        beat_s: tun.stroke_s,
        dig_tool: None,
    };
    if landed == 0 {
        return;
    }
    striking.strokes = (striking.strokes + landed).min(need);
    if striking.strokes < need {
        note.say_for(
            now,
            tr_with("site.stroke", &[("n", &striking.strokes), ("of", &need)]),
            tun.stroke_s + 0.2,
        );
        return;
    }
    // The placing stroke: the goods and the wear are spent here, and only
    // here.
    striking.strokes = 0;
    let piece = target.piece.clone();
    let owner = (target.act == Act::Build)
        .then(|| pbd_app::town_growth::sites::owner_of(save, target.site))
        .flatten();
    let done = match target.act {
        // A growth node's site (`town-growth` design 14.5): paid by the
        // node's bill, the town stash first and the pack after.
        Act::Build if owner.is_some() => {
            let (town, node) = owner.clone().expect("checked");
            let (struck, total) =
                pbd_app::town_growth::sites::site_progress(&sites, &builds, target.site)
                    .unwrap_or((0, 1));
            match growth.strike(save, &mut hotbar.0, town, &node, struck + 1, total) {
                Ok(built) => {
                    if let Some(words) = built {
                        note.say(now, words);
                    }
                }
                Err(words) => {
                    note.say(now, words);
                    return;
                }
            }
            let after = hotbar.0.clone();
            let placed = builds.place_with_hands(save, piece.clone(), &after);
            if placed {
                info!(
                    "SITE {} built {:?} for {node} in town {town}",
                    target.site,
                    piece.shape.class()
                );
            }
            placed
        }
        Act::Build => {
            let goods = if planned {
                data.costs_of_site(&sites, target.site)
                    .cost_of(&piece, tun.cost_scale)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            // From the site's supply crate where it has one ("A supply
            // crate per site"), else from the pack (a site from before crates).
            let supply = pbd_app::construction::supply_of(save, target.site);
            let mut crate_after = None;
            let after = match supply {
                Some(s) => match pbd_app::construction::take_from_hold(
                    &pbd_app::chests::read(save, s.cell, s.layer),
                    &goods,
                ) {
                    Ok(hold) => {
                        crate_after = Some((s, hold));
                        Ok(hotbar.0.clone())
                    }
                    // A crate holds 20 stacks and a shipyard's bill is more:
                    // what the crate lacks comes from the pack (an owner
                    // question with screenshots; "A supply crate per site").
                    Err(_) => {
                        let hold = pbd_app::chests::read(save, s.cell, s.layer);
                        let (from_crate, from_pack) =
                            pbd_app::construction::split_goods(&hold, &goods);
                        match (
                            pbd_app::construction::take_from_hold(&hold, &from_crate),
                            take_goods(&hotbar.0, &from_pack),
                        ) {
                            (Ok(h), Ok(pack)) => {
                                crate_after = Some((s, h));
                                Ok(pack)
                            }
                            (_, Err(e)) | (Err(e), _) => Err(e),
                        }
                    }
                },
                None => take_goods(&hotbar.0, &goods),
            };
            let after = match after {
                Ok(after) => after,
                Err((good, count)) => {
                    SITE_SHORT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    note.say(
                        now,
                        tr_with(
                            "site.needs",
                            &[("count", &count), ("good", &good_name(&good))],
                        ),
                    );
                    return;
                }
            };
            let placed = builds.place_with_hands(save, piece.clone(), &after);
            if placed {
                if let Some((s, hold)) = &crate_after {
                    pbd_app::chests::store(save, s.cell, s.layer, hold, &after);
                }
                hotbar.0 = after;
                info!(
                    "SITE {} built {:?} with the {}",
                    target.site,
                    piece.shape.class(),
                    striker.code()
                );
                super::showcase::think::built(&piece.shape.class());
                // A well's shaft is dug as it is struck.
                if let Shape::Well {
                    cell,
                    layer,
                    part: pbd_core::building::well::Part::Shaft,
                } = piece.shape
                {
                    shafts.write(DigShaft { cell, layer });
                }
                for name in pbd_app::town_missions::built_names(&piece.shape, Some(tool)) {
                    did.write(pbd_app::missions::Did::new(
                        pbd_core::missions::Kind::Build,
                        name,
                        1,
                    ));
                }
            }
            placed
        }
        Act::TakeDown => {
            let standing: Vec<Piece> = builds.pieces.values().cloned().collect();
            if let Some(d) = dependant(&standing, &piece) {
                let thing = piece_name(d);
                note.say(now, tr_with("build.needed_by", &[("thing", &thing)]));
                return;
            }
            let back = if planned {
                pbd_core::building::costs::refund(
                    &data
                        .costs_of_site(&sites, target.site)
                        .cost_of(&piece, tun.cost_scale)
                        .unwrap_or_default(),
                    tun.refund_share,
                )
            } else {
                Vec::new()
            };
            let Some(after) = give_goods(&hotbar.0, &back) else {
                note.say(now, tr("furniture.full"));
                return;
            };
            let removed = builds.remove_with_hands(save, piece.id(), &after);
            if removed {
                hotbar.0 = after;
                if let Some(site) = sites.by_id.get(&target.site) {
                    let mut body = site.body.clone();
                    body.marked.remove(&piece.id());
                    store_site(save, target.site, &body);
                }
                info!("SITE {} took down {:?}", target.site, piece.shape.class());
            }
            removed
        }
        _ => false,
    };
    // One use of the tool for the piece, in Survival (`hammers` design 5).
    if done
        && pbd_app::survival::spend_striker_wear(save, striker)
            == pbd_core::survival::wear::Spend::Broke
    {
        note.say(
            now,
            tr_with("survival.broke", &[("tool", &striker.good().name())]),
        );
    }
}

/// Set a carried piece of furniture in its slot (design 6).
fn fill(save: &mut WorldSave, builds: &mut Builds, hotbar: &mut Hotbar, target: &Target) {
    let Shape::Furniture { kind, .. } = target.piece.shape else {
        return;
    };
    let mut after = hotbar.0.clone();
    if after.take_item(Item::Good(kind.good()), 1)
        && builds.place_with_hands(save, target.piece.clone(), &after)
    {
        hotbar.0 = after;
        info!("SITE {} set a {} in its slot", target.site, kind.code());
    }
}

/// The nearest piece that may be built now, for the compass ("Where is the
/// next piece", `building-planner` design): of every site with a piece
/// within `reach_m`, its nearest unbuilt piece the stage order allows
/// (`yard::nearest_open`, one rule for houses, walls, wells and yards),
/// however far across the site it is. A big yard's last pieces can be
/// past the reach while the player stands at its finished end.
fn next_piece_near(
    sites: &Sites,
    builds: &Builds,
    eye: Vec3,
    reach_m: f32,
) -> Option<(Vec3, bool)> {
    let place = |p: &Piece| {
        (!matches!(p.shape, Shape::Furniture { .. }))
            .then(|| reference(p))
            .flatten()
    };
    sites
        .by_id
        .values()
        .filter(|s| {
            s.charted
                .iter()
                .any(|(_, p)| place(p).is_some_and(|at| at.distance(eye) <= reach_m))
        })
        .filter_map(|s| {
            pbd_core::building::yard::nearest_open(
                s.charted.iter().map(|(_, p)| p),
                &builds.pieces,
                |p| place(p).map(|at| at.distance(eye)),
            )
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .and_then(|(p, _)| {
            let dug = matches!(p.shape, Shape::Yard { part, .. } if part.dug());
            reference(p).map(|at| (at, dug))
        })
}

/// Put up and strike each site's scaffolding (design 6): round a storey
/// above the ground once the walls under it are built and until its own
/// are, paid for in a planned world and given back when it comes down; and
/// cut what stands for the walker and the draw.
#[allow(clippy::too_many_arguments)]
pub fn scaffolding(
    mut save: Option<ResMut<WorldSave>>,
    sites: Res<Sites>,
    mut builds: ResMut<Builds>,
    data: Res<PlannerData>,
    mut hotbar: ResMut<Hotbar>,
    mut scaffolds: ResMut<Scaffolds>,
    mut note: ResMut<FarmNote>,
    time: Res<Time>,
    mut cut_for: Local<Option<(u64, u64)>>,
    mut told: Local<std::collections::BTreeSet<(u64, u8)>>,
) {
    let Some(save) = save.as_deref_mut() else {
        return;
    };
    let planned = setting(save) == BuildingSetting::Planned;
    for (id, site) in &sites.by_id {
        for s in 1..site.body.plan.storeys.len() as u8 {
            let want = pbd_core::building::site::wants_scaffold(
                &site.charted,
                s,
                &builds.pieces,
                &data.tun,
            );
            if want == site.body.scaffold.contains(&s) {
                continue;
            }
            let cost = scaffold_cost(scaffold_bays(&site.body.plan, s).len(), &data.tun);
            let mut body = site.body.clone();
            let after = if !planned {
                Some(hotbar.0.clone())
            } else if want {
                take_goods(&hotbar.0, &cost).ok()
            } else {
                give_goods(&hotbar.0, &cost)
            };
            let Some(after) = after else {
                if told.insert((*id, s)) {
                    info!("SITE {id} scaffolding round storey {s} wanted, short of {cost:?}");
                }
                // Not enough to put it up: said once a while, tried again.
                if want && (time.elapsed_secs() % 6.0) < time.delta_secs() {
                    note.say(time.elapsed_secs(), tr("site.scaffold_needs"));
                }
                continue;
            };
            if want {
                body.scaffold.insert(s);
            } else {
                body.scaffold.remove(&s);
            }
            if store_site_with_hands(save, *id, &body, &after) {
                hotbar.0 = after;
                info!(
                    "SITE {id} scaffolding {} round storey {s}",
                    if want { "up" } else { "down" }
                );
            } else if told.insert((*id, s)) {
                warn!("SITE {id} scaffolding round storey {s}: the save refused it");
            }
        }
    }
    // A shipyard's staging stands as its bays are built (`vehicle-yards`
    // design 10): cut again when one is.
    let yard_bay = |p: &Piece| {
        matches!(
            p.shape,
            Shape::Yard {
                part: pbd_core::building::shipyard::Part::Scaffold,
                ..
            }
        ) && is_built(&builds.pieces, p)
    };
    let bays_built = sites
        .by_id
        .values()
        .filter(|s| s.body.shipyard.is_some())
        .flat_map(|s| s.charted.iter().map(|(_, p)| p))
        .filter(|p| yard_bay(p))
        .count() as u64;
    let key = (sites.revision, bays_built);
    if *cut_for == Some(key) {
        return;
    }
    *cut_for = Some(key);
    let mut stands = Vec::new();
    for site in sites.by_id.values() {
        if let Some(plan) = &site.body.shipyard {
            stands.extend(yard_staging(site, plan, &data, &yard_bay));
            continue;
        }
        let cells = Cells::new(&site.patch);
        let Some(at) = site
            .patch
            .keys
            .iter()
            .position(|&k| k == site.body.chart.origin)
        else {
            continue;
        };
        let pc = PlanCells::new(&site.patch, at, usize::from(site.body.chart.turn), 6);
        for &s in &site.body.scaffold {
            let bays: Vec<Bay> = scaffold_bays(&site.body.plan, s)
                .into_iter()
                .filter_map(|(h, d)| {
                    Some(Bay {
                        inside: pc.key(h).ok()?,
                        outside: pc.across(h, d).ok()?,
                    })
                })
                .collect();
            let floor = site.body.chart.base + u16::from(s) * STOREY;
            if let Some(stand) = scaffold(
                &cells,
                site.body.chart.origin,
                &bays,
                site.body.chart.base,
                floor,
                planet_radius(),
            ) {
                stands.push(stand);
            }
        }
    }
    if !(stands.is_empty() && scaffolds.0.is_empty()) {
        scaffolds.0 = stands;
        builds.revision += 1;
    }
}

/// A shipyard's staging (`vehicle-yards` design 10): for each scaffold bay
/// built, the planner's scaffold on its edges to the long copings, a board
/// walk every `walk_layers` from the floor, its poles on the floor.
fn yard_staging(
    site: &SiteShown,
    plan: &pbd_core::building::shipyard::ShipyardPlan,
    data: &PlannerData,
    built: &dyn Fn(&Piece) -> bool,
) -> Vec<(
    pbd_core::settlement::pieces::Meshes,
    pbd_core::settlement::pieces::BuildingSolids,
)> {
    use pbd_core::building::shipyard;
    let Some(preset) = data.presets.yard(&plan.preset) else {
        return Vec::new();
    };
    let origin = site.body.chart.origin;
    let Some(laid) = shipyard::plan_cells(&site.patch, preset, origin, site.body.chart.turn)
        .and_then(|pc| shipyard::lay(preset, &pc).ok())
    else {
        return Vec::new();
    };
    let cells = Cells::new(&site.patch);
    let built_bays: Vec<&Piece> = site
        .charted
        .iter()
        .map(|(_, p)| p)
        .filter(|p| built(p))
        .collect();
    let bays: Vec<Bay> = built_bays
        .iter()
        .flat_map(|p| laid.bays(p.shape.cells()[0]))
        .collect();
    if bays.is_empty() {
        return Vec::new();
    }
    let floor = preset.floor(plan.sea);
    // The upright ladder from the floor to the coping, off the bay the one
    // rule picks (the bot's route model reads the same), and each walk's
    // stair ladder off another bay, so none stands in another
    // (`vehicle-yards` design 10, "The staging's ladder").
    let upright = pbd_core::building::scaffold::staging_ladder_bay(built_bays.iter().copied())
        .and_then(|(cell, _)| laid.bays(cell).into_iter().next());
    let others: Vec<usize> = (0..bays.len())
        .filter(|&n| Some(bays[n]) != upright)
        .collect();
    let mut out: Vec<_> = preset
        .walks(plan.sea)
        .into_iter()
        .enumerate()
        .filter_map(|(k, walk)| {
            pbd_core::building::scaffold::scaffold_laddered(
                &cells,
                origin,
                &bays,
                floor,
                walk,
                planet_radius(),
                others.get(k).copied(),
            )
        })
        .collect();
    if let Some(bay) = upright {
        out.extend(pbd_core::building::scaffold::staging_ladder(
            &cells,
            origin,
            bay,
            floor,
            preset.top(plan.sea),
            planet_radius(),
            0.0,
        ));
    }
    out
}

/// Apply a change saved in the planner (design 7): the new plan charted
/// where the site stands, checked whole against the world with the site's
/// own pieces as its own, then the site written with what to take down.
#[allow(clippy::too_many_arguments)]
pub fn apply_change(
    mut change: ResMut<ChangeAsked>,
    mut adopting: ResMut<Adopting>,
    (fine, mut save): (Option<Res<PlanetFine>>, Option<ResMut<WorldSave>>),
    sites: Res<Sites>,
    mut builds: ResMut<Builds>,
    data: Res<PlannerData>,
    mut hotbar: ResMut<Hotbar>,
    mut screen: ResMut<Screen>,
    mut planner: ResMut<Planner>,
    mut note: ResMut<FarmNote>,
    time: Res<Time>,
    mut cache: Local<GroundCache>,
) {
    let Some((id, plan)) = change.0.take() else {
        return;
    };
    let (Some(fine), Some(save)) = (fine, save.as_deref_mut()) else {
        return;
    };
    let now = time.elapsed_secs();
    // The site as it was, or the house being adopted.
    let old = if id == 0 {
        adopting.0.clone()
    } else {
        sites.by_id.get(&id).map(|s| s.body.clone())
    };
    let Some(old) = old else {
        return;
    };
    let Some((patch, old_charted)) = chart_site(&old) else {
        return;
    };
    let mut new_body = old.clone();
    new_body.plan = plan;
    let Some((_, new_charted)) = chart_site(&new_body) else {
        planner.hint = Some("site.refused.pentagon".into());
        planner.revision += 1;
        return;
    };
    let near = builds.near(
        pbd_core::cell_key::key_direction(old.chart.origin).unwrap_or(Vec3::Y),
        PATCH_REACH_M,
    );
    if let Err((why, _)) = check_here(
        &fine,
        save,
        &mut cache,
        &patch,
        &new_charted,
        old.chart.base,
        &near,
        &data,
        Some(&new_body.plan),
    ) {
        // Its own pieces dropped by the change are not in the way.
        let mine: Vec<u64> = old_charted.iter().map(|(_, p)| p.id()).collect();
        let others: Vec<Piece> = near
            .iter()
            .filter(|p| !mine.contains(&p.id()))
            .cloned()
            .collect();
        if check_here(
            &fine,
            save,
            &mut cache,
            &patch,
            &new_charted,
            old.chart.base,
            &others,
            &data,
            Some(&new_body.plan),
        )
        .is_err()
        {
            planner.hint = Some(why.key());
            planner.revision += 1;
            note.say(now, tr(&why.key()));
            return;
        }
    }
    let old_pieces: Vec<Piece> = old_charted.iter().map(|(_, p)| p.clone()).collect();
    let new_pieces: Vec<Piece> = new_charted.iter().map(|(_, p)| p.clone()).collect();
    let d = diff(
        &old_pieces,
        &new_pieces,
        &builds.pieces,
        data.costs_for(new_body.bill),
        &data.tun,
    );
    for p in &d.marked {
        new_body.marked.insert(p.id(), p.clone());
    }
    // A marked piece the new plan wants back as it stands is kept.
    new_body
        .marked
        .retain(|pid, p| !new_pieces.iter().any(|n| n.id() == *pid && n == p));
    let planned = setting(save) == BuildingSetting::Planned;
    if data.tun.removal == pbd_core::building::planner::Removal::Return {
        // Down at once, top first, the goods to the pack.
        let mut order: Vec<Piece> = new_body.marked.values().cloned().collect();
        order.sort_by_key(|p| std::cmp::Reverse(p.shape.layer()));
        for p in order {
            let back = if planned {
                pbd_core::building::costs::refund(
                    &data
                        .costs_for(new_body.bill)
                        .cost_of(&p, data.tun.cost_scale)
                        .unwrap_or_default(),
                    data.tun.refund_share,
                )
            } else {
                Vec::new()
            };
            if let Some(after) = give_goods(&hotbar.0, &back)
                && builds.remove_with_hands(save, p.id(), &after)
            {
                hotbar.0 = after;
                new_body.marked.remove(&p.id());
            }
        }
    }
    let written = if id == 0 {
        set_out(save, &new_body).is_some()
    } else {
        store_site(save, id, &new_body)
    };
    if written {
        info!(
            "SITE {id} changed: {} new, {} dropped, {} to take down",
            d.new.len(),
            d.gone.len(),
            d.marked.len()
        );
        adopting.0 = None;
        planner.editing = None;
        *screen = Screen::Playing;
    }
}

/// What saving `plan` over site `id` (0: the house being adopted) would do
/// (design 7, task 3.6): the core's diff of the site's pieces against the
/// plan charted where the site stands, for the planner to list before Save
/// change. `None` where the site or its chart is gone.
pub fn change_of(
    id: u64,
    plan: &Plan,
    sites: &Sites,
    adopting: &Adopting,
    builds: &Builds,
    data: &PlannerData,
) -> Option<pbd_core::building::site::Diff> {
    let (old, patch, old_charted) = if id == 0 {
        let old = adopting.0.clone()?;
        let (patch, charted) = chart_site(&old)?;
        (old, patch, charted)
    } else {
        let s = sites.by_id.get(&id)?;
        (s.body.clone(), s.patch.clone(), s.charted.clone())
    };
    let at = patch.keys.iter().position(|&k| k == old.chart.origin)?;
    let new_charted = chart_plan(
        &patch,
        plan,
        at,
        usize::from(old.chart.turn),
        old.chart.base,
    )
    .ok()?;
    let old_pieces: Vec<Piece> = old_charted.iter().map(|(_, p)| p.clone()).collect();
    let new_pieces: Vec<Piece> = new_charted.iter().map(|(_, p)| p.clone()).collect();
    Some(diff(
        &old_pieces,
        &new_pieces,
        &builds.pieces,
        data.costs_for(old.bill),
        &data.tun,
    ))
}

/// O in build mode (design 3 and 7): aimed at a site, its plan in the
/// planner to change; aimed at a house outside any site, the house read as
/// a plan; anywhere else the planner as it was left.
#[allow(clippy::too_many_arguments)]
pub fn open_from_build_mode(
    mut mode: ResMut<BuildMode>,
    mut screen: ResMut<Screen>,
    mut planner: ResMut<Planner>,
    sites: Res<Sites>,
    builds: Res<Builds>,
    contact: Option<Res<PlanetContact>>,
    mut adopting: ResMut<Adopting>,
    (fine, save): (Option<Res<PlanetFine>>, Option<Res<WorldSave>>),
    data: Res<PlannerData>,
    mut cache: Local<GroundCache>,
) {
    if !std::mem::take(&mut mode.plan_asked) {
        return;
    }
    let cell = mode
        .aim
        .zip(contact.as_deref())
        .and_then(|(p, c)| c.finest_key(p.normalize_or(Vec3::Y)));
    // A site with a piece in the aimed cell.
    let site = cell.and_then(|cell| {
        sites.by_id.iter().find(|(_, s)| {
            s.charted
                .iter()
                .any(|(_, p)| p.shape.cells().contains(&cell))
        })
    });
    if let Some((id, s)) = site {
        planner.editing = Some(*id);
        let name = if s.body.name.starts_with("blueprint.") || s.body.name.starts_with("planner.") {
            PlanName::Key(s.body.name.clone())
        } else {
            PlanName::Mine(s.body.name.clone())
        };
        open_planner(
            &mut planner,
            &mut screen,
            Some((s.body.plan.clone(), name, s.body.preset.clone())),
        );
        info!("PLANNER opened on site {id}");
        return;
    }
    // A house outside any site: adopted.
    let house = cell.and_then(|cell| {
        builds
            .pieces
            .values()
            .find(|p| p.shape.cells().contains(&cell))
            .cloned()
    });
    if let (Some(piece), Some(fine), Some(save)) = (house, fine.as_deref(), save.as_deref()) {
        let origin = piece.shape.cells().into_iter().min().unwrap_or(0);
        let direction = pbd_core::cell_key::key_direction(origin).unwrap_or(Vec3::Y);
        let near = builds.near(direction, pbd_core::building::PLOT_M);
        let base = near.iter().map(|p| p.shape.layer()).min().unwrap_or(0);
        let patch = patch_round(direction, PATCH_REACH_M);
        if let Some(at) = patch.keys.iter().position(|&k| k == origin) {
            let plan = adopt(&patch, at, base, &near);
            let _ = ground_top(fine, save, &mut cache, origin);
            if !plan.is_empty() {
                adopting.0 = Some(SiteBody {
                    name: "planner.adopted".into(),
                    preset: None,
                    plan: plan.clone(),
                    chart: SiteChart {
                        origin,
                        turn: 0,
                        base,
                    },
                    marked: BTreeMap::new(),
                    scaffold: Default::default(),
                    cleared: false,
                    wall: None,
                    bill: pbd_core::building::site::BILL_CEMENT,
                    well: None,
                    aqueduct: None,
                    yard: None,
                    shipyard: None,
                    hangar: None,
                });
                planner.editing = Some(0);
                open_planner(
                    &mut planner,
                    &mut screen,
                    Some((plan, PlanName::Key("planner.adopted".into()), None)),
                );
                info!("PLANNER adopted the house at cell {origin}");
                return;
            }
        }
    }
    let first = planner.plan.is_empty().then(|| {
        let preset = &data.presets.presets[1.min(data.presets.presets.len() - 1)];
        (
            preset.plan(Size::Standard),
            PlanName::Key(format!("blueprint.preset.{}", preset.id)),
            Some((preset.id.clone(), Size::Standard)),
        )
    });
    open_planner(&mut planner, &mut screen, first);
}

/// The HUD's site panel (design 6): the nearest site's name, the count
/// left and the goods still needed against the pack, each by its icon.
pub fn spawn_hud(mut commands: Commands, kit: Res<UiKit>) {
    commands
        .spawn((
            kit.nine(Set::Stone, "frame"),
            Node {
                position_type: PositionType::Absolute,
                top: px(130),
                right: px(8),
                padding: kit.panel_padding(Set::Stone),
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                min_width: px(120),
                display: Display::None,
                ..default()
            },
            SiteHud,
            menu::InPlayHud,
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                },
                SiteHudLines,
            ));
        });
}

/// Fill the HUD's site panel while the player is near an unfinished site.
#[allow(clippy::too_many_arguments)]
pub fn paint_hud(
    mut commands: Commands,
    sites: Res<Sites>,
    builds: Res<Builds>,
    data: Res<PlannerData>,
    hotbar: Res<Hotbar>,
    icons: Res<ItemIcons>,
    images: Res<Assets<Image>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut hud: Query<&mut Node, With<SiteHud>>,
    lines: Query<(Entity, Option<&Children>), With<SiteHudLines>>,
    save: Option<Res<WorldSave>>,
    #[allow(clippy::type_complexity)] mut shown: Local<
        Option<(
            u64,
            u64,
            u64,
            pbd_core::inventory::Slots,
            Option<Vec<Option<pbd_core::inventory::Stack>>>,
        )>,
    >,
) {
    let Some((eye, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), eye.translation());
    let nearest = sites
        .by_id
        .iter()
        .filter_map(|(id, s)| {
            let d = pbd_core::cell_key::key_direction(s.body.chart.origin)?;
            let dist = (d * eye.length()).distance(eye);
            (dist <= data.tun.ghost_reach_m).then_some((dist, *id, s))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    // The site's supply crate, whose stock the panel counts.
    let supply = nearest.and_then(|n| {
        let save = save.as_deref()?;
        let s = pbd_app::construction::supply_of(save, n.1)?;
        Some(pbd_app::chests::read(save, s.cell, s.layer))
    });
    let key = (
        nearest.map_or(0, |n| n.1),
        builds.revision,
        sites.revision,
        hotbar.0.clone(),
        supply.as_ref().map(|h| h.slots.clone()),
    );
    if shown.as_ref() == Some(&key) {
        return;
    }
    *shown = Some(key);
    let Ok(mut node) = hud.single_mut() else {
        return;
    };
    let Some((_, _, site)) = nearest else {
        node.display = Display::None;
        return;
    };
    let p = progress(&site.charted, site.body.marked.len(), &builds.pieces);
    if p.finished {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let Ok((lines, children)) = lines.single() else {
        return;
    };
    if let Some(children) = children {
        for c in children.iter() {
            commands.entity(c).despawn();
        }
    }
    let need = still_needed(
        &site.charted,
        &builds.pieces,
        data.costs_for(site.body.bill),
        &data.tun,
    )
    .unwrap_or_default();
    // A staged yard names its stage and that stage's count (`vehicle-yards`
    // design 10).
    let stage_line = pbd_app::construction::yard_stage_line(site, &builds.pieces);
    commands.entity(lines).with_children(|col| {
        col.spawn(
            KitText::new(site_display_name(&site.body.name), ui_kit::TITLE).shadow(ui_kit::INK),
        );
        if let Some(line) = stage_line {
            col.spawn(KitText::new(line, ui_kit::TEXT).shadow(ui_kit::INK));
        }
        col.spawn(
            KitText::new(
                tr_with(
                    "site.left",
                    &[("left", &(p.total - p.built)), ("total", &p.total)],
                ),
                ui_kit::TEXT,
            )
            .shadow(ui_kit::INK),
        );
        if !site.body.marked.is_empty() {
            col.spawn(
                KitText::new(
                    tr_with("site.to_take_down", &[("count", &site.body.marked.len())]),
                    ui_kit::TEXT,
                )
                .shadow(ui_kit::INK),
            );
        }
        for (good, n) in &need {
            let item = pbd_core::station::item_named(good);
            // The crate's stock where the site has one.
            let have = match (item, supply.as_ref()) {
                (Some(i), Some(h)) => pbd_app::construction::hold_count(h, i) + hotbar.0.count(i),
                (Some(i), None) => hotbar.0.count(i),
                _ => 0,
            };
            col.spawn(Node {
                column_gap: px(3),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                let mut icon = ImageNode::default();
                if let Some(item) = item {
                    paint_icon(&mut &mut icon, Some(Stack::new(item, 1)), &icons, &images);
                }
                row.spawn((
                    icon,
                    Node {
                        width: px(16),
                        height: px(16),
                        ..default()
                    },
                ));
                let colour = if have < *n {
                    Color::srgb(1.0, 0.45, 0.36)
                } else {
                    ui_kit::TEXT
                };
                row.spawn(
                    KitText::new(
                        tr_with("site.have", &[("have", &have), ("count", n)]),
                        colour,
                    )
                    .shadow(ui_kit::INK),
                );
            });
        }
    });
}

/// What striking a growth node's site reads and writes besides the site:
/// the purse and the town (`town-growth` design 14.5).
#[derive(bevy::ecs::system::SystemParam)]
pub struct GrowthStrike<'w> {
    eco: Option<ResMut<'w, pbd_app::economy::Economy>>,
    cfg: Option<Res<'w, pbd_app::economy::EconomyConfig>>,
    sun: Option<Res<'w, pbd_app::sky::Sun>>,
    towns: Option<Res<'w, pbd_app::towns::Towns>>,
}

impl GrowthStrike<'_> {
    /// Pay the node's pieces up to the world site's `struck` of `total`;
    /// the words for the node built, or why it is refused.
    fn strike(
        &mut self,
        save: &mut WorldSave,
        slots: &mut pbd_core::inventory::Slots,
        town: u32,
        node: &str,
        struck: u32,
        total: u32,
    ) -> Result<Option<Localized>, Localized> {
        use pbd_app::town_growth::tree::{Ask, Done, node_name, tree};
        let (Some(eco), Some(cfg), Some(sun)) = (
            self.eco.as_deref_mut(),
            self.cfg.as_deref(),
            self.sun.as_deref(),
        ) else {
            return Err(tr("town_growth.refused.locked"));
        };
        let kind = self
            .towns
            .as_deref()
            .and_then(|t| t.held.iter().find(|h| h.site.id == town))
            .map_or(pbd_core::sites::SiteKind::Village, |h| h.site.kind);
        let Some(n) = tree().node(node) else {
            return Err(tr("town_growth.refused.locked"));
        };
        let upto = pbd_core::town_growth::tree::pieces_for(n, struck, total);
        let info = pbd_app::economy::TownInfo {
            site: town,
            kind,
            name: String::new(),
            neighbours: Vec::new(),
            roads_to: Vec::new(),
        };
        let mut shop = pbd_app::economy::Shop {
            save,
            slots,
            eco,
            cfg,
            fish_ids: &[],
            now_s: sun.clock.seconds,
        };
        match shop.growth(&info, &Ask::Strike(node.to_string(), upto)) {
            Ok(Done::Ok) => Ok(None),
            Ok(Done::Built(r)) => Ok(Some(tr_with(
                "town_growth.said.built",
                &[("name", &node_name(&r.node)), ("coins", &r.coins)],
            ))),
            Err(why) => Err(why.words()),
        }
    }
}

/// Set out the plan in the Blueprint slot where build mode aims (design 5):
/// charted on the ground there, checked whole, then the site's record
/// written; nothing is taken. Called by build mode's click.
#[allow(clippy::too_many_arguments)]
pub fn set_out_here(
    save: &mut WorldSave,
    hand: &InHand,
    chart: SiteChart,
    in_hand: &mut PlanInHand,
) -> Option<u64> {
    let body = SiteBody {
        name: hand.name.clone(),
        preset: hand.preset.clone(),
        plan: hand.plan.clone(),
        chart,
        marked: BTreeMap::new(),
        scaffold: Default::default(),
        cleared: false,
        wall: None,
        bill: pbd_core::building::site::BILL_CEMENT,
        well: None,
        aqueduct: None,
        yard: None,
        shipyard: None,
        hangar: None,
    };
    let id = set_out(save, &body)?;
    if in_hand.0.as_ref() == Some(hand) {
        in_hand.0 = None;
    }
    info!(
        "SITE {id} set out at cell {} turn {}",
        chart.origin, chart.turn
    );
    Some(id)
}

/// F at a finished well with an empty bucket in hand (design 18): the
/// bucket filled with fresh water, the well never used up; a joined game
/// asks the host with `Request::DrawWater`. The rule is the core's
/// (`building::well::draw`), the server's too.
#[allow(clippy::too_many_arguments)]
pub fn draw_well_water(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut save: Option<ResMut<WorldSave>>,
    (builds, data): (Res<Builds>, Res<PlannerData>),
    mut hotbar: ResMut<Hotbar>,
    mut interact: ResMut<Interact>,
    mut note: ResMut<FarmNote>,
    time: Res<Time>,
    mut did: MessageWriter<pbd_app::missions::Did>,
) {
    use pbd_core::building::well::{self, Part};
    let Some(save) = save.as_deref_mut() else {
        return;
    };
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    if !on_foot
        || hotbar.0.held().map(|s| s.item) != Some(Item::Good(pbd_core::goods::Good::BUCKET))
    {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    // The finished well the eye is on, within reach.
    let reach = data.tun.reach_m + 1.0;
    let aimed = builds
        .pieces
        .values()
        .filter_map(|p| match p.shape {
            Shape::Well {
                cell,
                layer,
                part: Part::Windlass,
            } => {
                let d = pbd_core::cell_key::key_direction(cell)?;
                let at = d
                    * (planet_radius()
                        + pbd_core::column::layer_altitude(usize::from(layer))
                        + 0.6);
                let to = at - eye;
                (to.length() <= reach && to.normalize_or_zero().dot(look) > 0.8).then_some((
                    to.length(),
                    cell,
                    layer,
                ))
            }
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, cell, layer)) = aimed else {
        return;
    };
    interact.offer(Offer::new(Act::DrawWater, tr("blueprint.preset.well")));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Site) {
        return;
    }
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::DrawWater { cell, layer });
        return;
    }
    let now = time.elapsed_secs();
    match well::draw(well::finished(&builds.pieces, cell, layer), &hotbar.0) {
        Ok(after) => {
            use pbd_core::farming::water::{BUCKET_KIND, BUCKET_SCHEMA, BucketSips};
            let record = pbd_core::records::Record::of(
                BUCKET_KIND,
                0,
                BUCKET_SCHEMA,
                &BucketSips::default(),
            );
            if save.store_with_hands(record, BUCKET_SCHEMA, &after) {
                hotbar.0 = after;
                info!("WELL drew water at cell {cell}");
                // `hammers` design 13: the stone path's Draw water.
                did.write(pbd_app::missions::Did::new(
                    pbd_core::missions::Kind::Draw,
                    "water",
                    1,
                ));
            }
        }
        Err(_) => note.say(now, tr("well.no_water")),
    }
}

/// What build mode shows and does with a traced preset in the Blueprint
/// slot (design 15, 18): the ghost's pieces, and the reason it is refused.
pub struct TracedShown {
    pub pieces: Vec<Piece>,
    pub reason: Option<String>,
}

/// A shipyard's site body where the ocean rule refuses it, so the ghost
/// still shows where it would stand: its ground read as there.
fn refused_body(
    preset: &pbd_core::building::shipyard::YardPreset,
    cell: u32,
    turn: u8,
    sea: u16,
    fine: &PlanetFine,
    save: &mut WorldSave,
    cache: &mut GroundCache,
) -> Option<SiteBody> {
    use pbd_core::building::shipyard;
    let direction = pbd_core::cell_key::key_direction(cell)?;
    let patch = patch_round(direction, PATCH_REACH_M);
    let laid = shipyard::lay(preset, &shipyard::plan_cells(&patch, preset, cell, turn)?).ok()?;
    let ground = laid
        .footprint()
        .into_iter()
        .map(|c| Some((c, ground_top(fine, save, cache, c)?)))
        .collect::<Option<BTreeMap<u32, u16>>>()?;
    let plan = shipyard::ShipyardPlan {
        preset: preset.id.clone(),
        sea,
        ground,
    };
    Some(shipyard::site_body(preset, plan, cell, turn))
}

/// A town wall or a well in build mode's Blueprint slot, aimed at `cell`
/// (design 15, 18). A wall: a click drives a stake there (on the first, it
/// closes the ring), a click on a closed ring's line sets its gate, and a
/// closed ring with a gate, or an open wall on Enter, is checked and set
/// out; a right click pulls every stake up. A well: its pieces on the
/// ground here, refused with "No water here" where there is none, set out
/// on a click. The rules are the core's (`building::wall`, `well`).
#[allow(clippy::too_many_arguments)]
pub fn traced_here(
    fine: &PlanetFine,
    save: &mut WorldSave,
    cache: &mut GroundCache,
    data: &PlannerData,
    near: &[Piece],
    stakes: &mut WallStakes,
    (sites, standing): (&Sites, &BTreeMap<u64, Piece>),
    hand: &InHand,
    cell: u32,
    (place, take, turn): (bool, bool, usize),
) -> (TracedShown, Option<u64>) {
    use pbd_core::building::wall::{self, Driven, WallPlan};
    let none = |reason: Option<String>| TracedShown {
        pieces: Vec::new(),
        reason,
    };
    let Some(traced) = hand.traced.as_ref() else {
        return (none(None), None);
    };
    match traced {
        // The shipyard's fixed blueprint, its origin here and turned by the
        // wheel, by the ocean rule (`vehicle-yards` design 7, 10).
        Traced::Yard(id) => {
            let Some(preset) = data.presets.yard(id) else {
                return (none(None), None);
            };
            let sea = pbd_app::construction::sea_layer();
            // MEASUREMENT (the PR #176 playtest, `vehicle-yards`): with
            // `PBD_YARD_FIND` set, the first aim of a yard in hand searches
            // the finest cells within 250 m for an origin and a turn this
            // yard is set out at, and logs each found, so a playtest can
            // start where the rule takes one.
            static FOUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if std::env::var_os("PBD_YARD_FIND").is_some()
                && !FOUND.swap(true, std::sync::atomic::Ordering::Relaxed)
                && let Some(here) = pbd_core::cell_key::key_direction(cell)
            {
                let patch = pbd_app::builds::patch_round(here, 200.0);
                let mut found = 0;
                let mut tried = 0;
                let mut why_not = std::collections::BTreeMap::new();
                for &origin in &patch.keys {
                    // Only an origin on the shore's own band: a yard's every
                    // cell stands within it, so no other origin can pass.
                    let low = ground_top(fine, save, cache, origin)
                        .is_some_and(|g| g >= sea && g <= sea + 2);
                    // One in four, to keep the search to seconds.
                    if !low || origin % 4 != 0 {
                        continue;
                    }
                    tried += 1;
                    for t in [0u8, 2, 4] {
                        let r = pbd_app::construction::yard_set_out(
                            preset,
                            origin,
                            t,
                            sea,
                            |c| ground_top(fine, save, cache, c),
                            pbd_app::construction::water_class_at,
                        );
                        if let Err(why) = &r {
                            *why_not.entry(format!("{why:?}")).or_insert(0u32) += 1;
                        }
                        if r.is_ok()
                            && let Some(d) = pbd_core::cell_key::key_direction(origin)
                        {
                            found += 1;
                            info!(
                                "YARD_FIND {id} cell {origin} turn {t}: {}",
                                pbd_app::place::Place::of(d * planet_radius()).line()
                            );
                        }
                    }
                    if found >= 12 {
                        break;
                    }
                }
                info!(
                    "YARD_FIND {id}: {found} found, {tried} shore origins tried of {} cells; refused {why_not:?}",
                    patch.keys.len()
                );
                // None as the land lies: the origin and turn whose mouth
                // opens on the ocean and whose footprint needs the fewest
                // layers dug or filled to sit within the shore's band, and
                // those cells, for the bot's `Level` (a player levels the
                // ground first, as here).
                if found == 0 {
                    let spec = pbd_core::vehicle::hex_ship::ShipConfig::shipped()
                        .map(|c| c.yard)
                        .ok();
                    let mut best: Option<(u32, u32, u8, Vec<(u32, u16)>)> = None;
                    for &origin in &patch.keys {
                        let low = ground_top(fine, save, cache, origin)
                            .is_some_and(|g| g + 1 >= sea && g <= sea + 3);
                        if !low || origin % 2 != 0 {
                            continue;
                        }
                        let Some(d) = pbd_core::cell_key::key_direction(origin) else {
                            continue;
                        };
                        let local = pbd_app::builds::patch_round(d, pbd_app::builds::PATCH_REACH_M);
                        for t in 0..6u8 {
                            let Some(laid) =
                                pbd_core::building::shipyard::plan_cells(&local, preset, origin, t)
                                    .and_then(|pc| {
                                        pbd_core::building::shipyard::lay(preset, &pc).ok()
                                    })
                            else {
                                continue;
                            };
                            let ocean = spec.as_ref().is_some_and(|spec| {
                                pbd_core::vehicle::hex_ship::site::yard_site(
                                    spec,
                                    i32::from(sea),
                                    [i32::from(sea)],
                                    laid.mouth()
                                        .iter()
                                        .map(|&c| (1u16, pbd_app::construction::water_class_at(c))),
                                )
                                .is_ok()
                            });
                            if !ocean {
                                continue;
                            }
                            let mut cost = 0u32;
                            let mut fixes = Vec::new();
                            let mut readable = true;
                            for &c in laid.footprint().iter() {
                                let Some(g) = ground_top(fine, save, cache, c) else {
                                    readable = false;
                                    break;
                                };
                                let off = if g < sea {
                                    u32::from(sea - g) * 2
                                } else {
                                    u32::from(g.saturating_sub(sea + 2))
                                };
                                if off > 0 {
                                    cost += off;
                                    fixes.push((c, g));
                                }
                            }
                            if readable && best.as_ref().is_none_or(|b| cost < b.0) {
                                best = Some((cost, origin, t, fixes));
                            }
                        }
                    }
                    if let Some((cost, origin, t, fixes)) = best
                        && let Some(d) = pbd_core::cell_key::key_direction(origin)
                    {
                        info!(
                            "YARD_LEVEL {id} cell {origin} turn {t}: cost {cost}, {} cells to level, sea layer {sea}: {}",
                            fixes.len(),
                            pbd_app::place::Place::of(d * planet_radius()).line()
                        );
                        if let Ok(mut level) = YARD_LEVEL.lock() {
                            *level =
                                Some((origin, t, sea, fixes.into_iter().map(|(c, _)| c).collect()));
                        }
                    }
                }
            }
            // MEASUREMENT, the same playtest: a plan asked for (the bot's
            // `Level("replan")` empties it) is made for the cell aimed at
            // now: the turn whose mouth opens on the ocean and whose
            // footprint needs the fewest layers levelled, and those cells.
            if std::env::var_os("PBD_YARD_FIND").is_some()
                && YARD_LEVEL.lock().is_ok_and(|l| l.is_none())
                && let Some(d) = pbd_core::cell_key::key_direction(cell)
            {
                let spec = pbd_core::vehicle::hex_ship::ShipConfig::shipped()
                    .map(|c| c.yard)
                    .ok();
                let local = pbd_app::builds::patch_round(d, pbd_app::builds::PATCH_REACH_M);
                let mut best: Option<(u32, u8, Vec<u32>)> = None;
                for t in 0..6u8 {
                    let Some(laid) =
                        pbd_core::building::shipyard::plan_cells(&local, preset, cell, t)
                            .and_then(|pc| pbd_core::building::shipyard::lay(preset, &pc).ok())
                    else {
                        continue;
                    };
                    let ocean = spec.as_ref().is_some_and(|spec| {
                        pbd_core::vehicle::hex_ship::site::yard_site(
                            spec,
                            i32::from(sea),
                            [i32::from(sea)],
                            laid.mouth()
                                .iter()
                                .map(|&c| (1u16, pbd_app::construction::water_class_at(c))),
                        )
                        .is_ok()
                    });
                    if !ocean {
                        continue;
                    }
                    let mut cost = 0u32;
                    let mut fixes = Vec::new();
                    for &c in laid.footprint().iter() {
                        let g = ground_top(fine, save, cache, c).unwrap_or(0);
                        let off = if g < sea {
                            u32::from(sea - g) * 2
                        } else {
                            u32::from(g.saturating_sub(sea + 2))
                        };
                        if off > 0 {
                            cost += off;
                            fixes.push(c);
                        }
                    }
                    if best.as_ref().is_none_or(|b| cost < b.0) {
                        best = Some((cost, t, fixes));
                    }
                }
                match best {
                    Some((cost, t, fixes)) => {
                        info!(
                            "YARD_LEVEL {id} aimed cell {cell} turn {t} (in hand {}): cost {cost}, {} cells",
                            turn % 6,
                            fixes.len()
                        );
                        if let Ok(mut level) = YARD_LEVEL.lock() {
                            *level = Some((cell, t, sea, fixes));
                        }
                    }
                    None => {
                        info!("YARD_LEVEL {id} aimed cell {cell}: no turn opens on the ocean");
                        if let Ok(mut level) = YARD_LEVEL.lock() {
                            *level = Some((cell, 0, sea, Vec::new()));
                        }
                    }
                }
            }
            let set_out_here = pbd_app::construction::yard_set_out(
                preset,
                cell,
                (turn % 6) as u8,
                sea,
                |c| ground_top(fine, save, cache, c),
                pbd_app::construction::water_class_at,
            );
            let (body, ocean) = match set_out_here {
                Ok((body, _)) => (body, Ok(())),
                Err(None) => return (none(None), None),
                Err(Some(why)) if why == Refusal::Chart.key() => {
                    return (none(Some(why)), None);
                }
                // A hangar refused on its ground: the reason, no ghost.
                Err(Some(why)) if preset.hangar.is_some() => {
                    return (none(Some(why)), None);
                }
                // Refused by the ocean rule: the ghost still shows where.
                Err(Some(why)) => {
                    let Some(preset_body) =
                        refused_body(preset, cell, (turn % 6) as u8, sea, fine, save, cache)
                    else {
                        return (none(Some(why)), None);
                    };
                    (preset_body, Err(why))
                }
            };
            let Some((patch, charted)) = chart_site(&body) else {
                return (none(Some(Refusal::Chart.key())), None);
            };
            let pieces: Vec<Piece> = charted.iter().map(|(_, p)| p.clone()).collect();
            let reason = match ocean {
                Err(why) => Some(why),
                Ok(()) => check_here(
                    fine,
                    save,
                    cache,
                    &patch,
                    &charted,
                    body.chart.base,
                    near,
                    data,
                    None,
                )
                .err()
                .map(|(why, _)| why.key()),
            };
            let set = if place && reason.is_none() {
                set_out(save, &body)
            } else {
                None
            };
            if let Some(id) = set {
                info!(
                    "YARD {} site {id} set out at cell {cell}, turn {turn}",
                    preset.id
                );
            }
            (TracedShown { pieces, reason }, set)
        }
        Traced::Aqueduct(build) => {
            use pbd_core::automation::aqueduct::{self as aq, AqueductPlan, Stake};
            if take {
                stakes.aqueduct = None;
                stakes.finish = false;
                return (none(None), None);
            }
            if stakes.aqueduct.as_ref().is_some_and(|p| p.build != *build) {
                stakes.aqueduct = None;
            }
            let plan = stakes
                .aqueduct
                .clone()
                .unwrap_or_else(|| AqueductPlan::new(*build));
            let Some(g) = ground_top(fine, save, cache, cell) else {
                return (none(None), None);
            };
            let mut next = plan.clone();
            let _ = next.drive(Stake {
                cell,
                layer: g + stakes.raise,
            });
            let finish = std::mem::take(&mut stakes.finish);
            if place {
                stakes.aqueduct = Some(next.clone());
            }
            // Shown: the stakes with this one; set out on Enter.
            let (shown, setting) = if finish {
                (plan.clone(), plan.stakes.len() >= 2)
            } else {
                (next, false)
            };
            let line = aq::trace(&shown);
            let tops: BTreeMap<u32, Option<u16>> = line
                .iter()
                .map(|&c| (c, ground_top(fine, save, cache, c)))
                .collect();
            let mut filled = shown.clone();
            filled.ground = line
                .iter()
                .filter_map(|&c| tops.get(&c).copied().flatten().map(|g| (c, g)))
                .collect();
            let checked = aq::check(
                &filled,
                &pbd_core::automation::AutomationSettings::get().aqueduct,
                &line,
                &|c| filled.ground.get(&c).copied(),
            );
            let origin = line.first().copied().unwrap_or(cell);
            let body = SiteBody {
                name: hand.name.clone(),
                preset: None,
                plan: hand.plan.clone(),
                chart: SiteChart {
                    origin,
                    turn: 0,
                    base: filled.ground.get(&origin).copied().unwrap_or(g),
                },
                marked: BTreeMap::new(),
                scaffold: Default::default(),
                cleared: false,
                bill: pbd_core::building::site::BILL_CEMENT,
                wall: None,
                well: None,
                aqueduct: Some(filled),
                yard: None,
                shipyard: None,
                hangar: None,
            };
            let reason = match &checked {
                Err((why, _)) => Some(why.key().to_string()),
                Ok(_) => None,
            };
            let Some((patch, charted)) = chart_site(&body) else {
                return (none(reason), None);
            };
            let pieces: Vec<Piece> = charted.iter().map(|(_, p)| p.clone()).collect();
            let reason = reason.or_else(|| {
                check_here(
                    fine,
                    save,
                    cache,
                    &patch,
                    &charted,
                    body.chart.base,
                    near,
                    data,
                    None,
                )
                .err()
                .map(|(why, _)| why.key())
            });
            let set = if setting && reason.is_none() {
                let set = set_out(save, &body);
                if set.is_some() {
                    stakes.aqueduct = None;
                }
                set
            } else {
                None
            };
            (TracedShown { pieces, reason }, set)
        }
        Traced::Well(id) => {
            let Some(g) = ground_top(fine, save, cache, cell) else {
                return (none(None), None);
            };
            let top =
                super::digging::material_of(fine, save, (cell, usize::from(g.saturating_sub(1))))
                    .unwrap_or(Material::Stone);
            let desert = super::farm::biome_at_cell(fine, cell, usize::from(g))
                == Some(pbd_core::planet_gen::Biome::Desert);
            let body = SiteBody {
                name: hand.name.clone(),
                preset: None,
                plan: hand.plan.clone(),
                chart: SiteChart {
                    origin: cell,
                    turn: 0,
                    base: g,
                },
                marked: BTreeMap::new(),
                scaffold: Default::default(),
                cleared: false,
                wall: None,
                bill: pbd_core::building::site::BILL_CEMENT,
                well: Some(pbd_core::building::well::WellPlan {
                    preset: id.clone(),
                    cell,
                    ground: g,
                }),
                aqueduct: None,
                yard: None,
                shipyard: None,
                hangar: None,
            };
            let Some((patch, charted)) = chart_site(&body) else {
                return (none(None), None);
            };
            let pieces: Vec<Piece> = charted.iter().map(|(_, p)| p.clone()).collect();
            // On the home world there is water under any soil; a dry body's
            // wells wait for its worlds.
            let water =
                pbd_core::building::well::water_here(pbd_core::building::well::WellGround {
                    top,
                    desert,
                    dry_body: false,
                });
            let reason = match water {
                Err(no) => Some(no.key().to_string()),
                Ok(()) => check_here(fine, save, cache, &patch, &charted, g, near, data, None)
                    .err()
                    .map(|(why, _)| why.key()),
            };
            let set = if place && reason.is_none() {
                set_out(save, &body)
            } else {
                None
            };
            (TracedShown { pieces, reason }, set)
        }
        Traced::Wall(id) => {
            if take {
                stakes.plan = None;
                stakes.finish = false;
                stakes.moving = None;
                return (none(None), None);
            }
            // A wall site's stake picked up and set down here: the wall
            // changed mid-build, by the core's diff (design 16).
            if let Some((site, i)) = stakes.moving {
                let Some(old) = sites.by_id.get(&site).map(|s| s.body.clone()) else {
                    stakes.moving = None;
                    return (none(None), None);
                };
                let Some(mut moved) = old.wall.clone() else {
                    stakes.moving = None;
                    return (none(None), None);
                };
                if !moved.move_stake(i, cell) {
                    return (none(None), None);
                }
                let old_line = old.wall.as_ref().map(wall::trace).unwrap_or_default();
                let new_line = wall::trace(&moved);
                let all: Vec<u32> = old_line.iter().chain(&new_line).copied().collect();
                let Some(patch) = pbd_app::construction::patch_over(&all) else {
                    return (none(None), None);
                };
                let cells = Cells::new(&patch);
                let tops: BTreeMap<u32, Option<u16>> = new_line
                    .iter()
                    .map(|&c| (c, ground_top(fine, save, cache, c)))
                    .collect();
                let changed = wall::change(
                    &old,
                    &moved,
                    &data.presets,
                    &data.tun,
                    &cells,
                    &|c| tops.get(&c).copied().flatten(),
                    standing,
                    data.costs_for(old.bill),
                );
                return match changed {
                    Err((why, _)) => (none(Some(why.key().to_string())), None),
                    Ok((body, d)) => {
                        let mut pieces = d.new.clone();
                        pieces.extend(d.unchanged.iter().cloned());
                        if place && store_site(save, site, &body) {
                            stakes.moving = None;
                            info!(
                                "SITE {site} wall changed: {} new, {} to take down",
                                d.new.len(),
                                d.marked.len()
                            );
                        }
                        (
                            TracedShown {
                                pieces,
                                reason: None,
                            },
                            None,
                        )
                    }
                };
            }
            // A click on a stake of a wall already set out picks it up.
            if place && stakes.plan.is_none() {
                let picked = sites.by_id.iter().find_map(|(&id, s)| {
                    let w = s.body.wall.as_ref()?;
                    let i = w.stakes.iter().position(|&k| k == cell)?;
                    Some((id, i))
                });
                if picked.is_some() {
                    stakes.moving = picked;
                    return (none(None), None);
                }
            }
            if stakes.plan.as_ref().is_some_and(|p| p.preset != *id) {
                stakes.plan = None;
            }
            let plan = stakes.plan.clone().unwrap_or_else(|| WallPlan::new(id));
            // What a click here makes: a stake, the ring closed, or its gate
            // on the closed line.
            let mut next = plan.clone();
            if plan.closed {
                if wall::trace(&plan).contains(&cell) {
                    next.gate = Some(cell);
                }
            } else if next.drive(cell) == Driven::Refused {
                next = plan.clone();
            }
            let finish = std::mem::take(&mut stakes.finish);
            if place {
                stakes.plan = Some(next.clone());
            }
            // Shown: the stakes with this one; set out: a closed ring once
            // its gate is set, an open wall on Enter.
            let (shown, setting) = if place || !finish {
                (next.clone(), place && next.closed && next.gate.is_some())
            } else {
                (plan.clone(), !plan.closed && plan.stakes.len() >= 2)
            };
            let line = wall::trace(&shown);
            let tops: BTreeMap<u32, Option<u16>> = line
                .iter()
                .map(|&c| (c, ground_top(fine, save, cache, c)))
                .collect();
            let filled = wall::with_ground(&shown, &line, &|c| tops.get(&c).copied().flatten());
            let body = wall::site_body(filled, &hand.name);
            let Some((patch, charted)) = chart_site(&body) else {
                return (none(None), None);
            };
            let pieces: Vec<Piece> = charted.iter().map(|(_, p)| p.clone()).collect();
            let cells = Cells::new(&patch);
            let known = |c: u32| tops.get(&c).copied().flatten();
            let reason = match wall::check(&shown, &data.tun, &line, &known, &|c| cells.pentagon(c))
            {
                Err((why, _)) => Some(why.key().to_string()),
                Ok(()) => check_here(
                    fine,
                    save,
                    cache,
                    &patch,
                    &charted,
                    body.chart.base,
                    near,
                    data,
                    None,
                )
                .err()
                .map(|(why, _)| why.key()),
            };
            let set = if setting && reason.is_none() {
                let set = set_out(save, &body);
                if set.is_some() {
                    stakes.plan = None;
                }
                set
            } else {
                None
            };
            (TracedShown { pieces, reason }, set)
        }
    }
}

/// The construction systems.
pub fn plugin(app: &mut App) {
    app.init_resource::<PlannerData>()
        .init_resource::<Sites>()
        .init_resource::<PlanInHand>()
        .init_resource::<PlanChoices>()
        .init_resource::<ChangeAsked>()
        .init_resource::<Adopting>()
        .init_resource::<SiteTick>()
        .init_resource::<Striking>()
        .init_resource::<pbd_app::construction::SiteStrike>()
        .init_resource::<PieceFade>()
        .init_resource::<Scaffolds>()
        .init_resource::<WallStakes>()
        .add_message::<DigShaft>()
        .add_systems(
            Update,
            (crumble_scaffold, place_supply_crates).run_if(resource_exists::<PlanetFine>),
        )
        .init_resource::<Planner>()
        .init_resource::<super::planner::TownPlans>()
        .add_systems(Startup, spawn_ghosts)
        .add_systems(
            PostStartup,
            (super::planner::spawn, spawn_hud).after(super::slots::load_icons),
        )
        .add_systems(
            Update,
            (
                follow,
                choices,
                super::planner::load_town_plans,
                open_from_build_mode,
                super::planner::use_table
                    .in_set(pbd_app::interact::InteractSet::Offer)
                    .run_if(resource_exists::<PlanetFine>),
                super::planner::press,
                super::planner::input,
                super::planner::refresh,
                super::planner::dress_icons,
                super::planner::paint,
                super::planner::forget,
                apply_change.run_if(resource_exists::<PlanetFine>),
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                strike
                    .in_set(pbd_app::interact::InteractSet::Offer)
                    .before(pbd_app::held::HoldSet)
                    .run_if(resource_exists::<PlanetFine>),
                scaffolding,
                fade_struck,
                draw_ghosts
                    .run_if(resource_exists::<pbd_app::towns::TownAssets>)
                    .before(pbd_app::builds::sync),
                dim_ghosts,
                paint_hud,
                stake_keys,
                draw_well_water.run_if(resource_exists::<PlanetFine>),
                raise_site_missions,
            )
                .chain()
                .after(follow),
        )
        // `PBD_PLAN_SHOT`, a capture instrument (task 3.7).
        .add_systems(
            Update,
            scripted
                .run_if(resource_exists::<super::CaptureState>.and(resource_exists::<PlanetFine>))
                .before(follow),
        );
}

/// `PBD_PLAN_SHOT`: a capture instrument (`building-planner` task 3.7),
/// never read in play. A comma list, done once at its frame (`at:<frame>`,
/// default 40), each step through the same paths as play:
/// - `give`: goods, a mallet, a hammer and lanterns into the pack (logged);
/// - `table`: a drafting table set down `ahead` metres along the look;
/// - `planner:<preset>`, `size:<0-2>`, `storey:<n>`, `iso`, `tool:<n>`,
///   `hover:<q>:<r>:<side>`, `upstairs`: the planner open on a preset (a
///   storey added with no stair for `upstairs`, to show a check);
/// - `site:<preset>`, `turn:<n>`, `ahead:<m>`: that preset set out ahead,
///   checked whole as build mode's click is (else the nearest cell within
///   two rings that is clear, so the shot shows a site);
/// - `build:<n>`: a frame later, the first `n` buildable pieces of the site
///   struck, each with its goods from the pack, as the mallet would;
/// - `change`: then the site's plan with its last ground cell taken out,
///   saved as the planner's Save change is;
/// - `edit`: instead, that changed plan open in the planner over the site,
///   not saved, so its change list shows;
/// - `view`, `dist:<m>`, `tilt:<degrees>`, `yaw:<degrees>`: architecture
///   mode's camera over the site.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn scripted(
    state: Res<super::CaptureState>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (mut fine, mut contact, mut save, mut drops): (
        ResMut<PlanetFine>,
        ResMut<PlanetContact>,
        ResMut<WorldSave>,
        ResMut<pbd_app::drops::Drops>,
    ),
    (mut hotbar, mut builds, data, mut sites): (
        ResMut<Hotbar>,
        ResMut<Builds>,
        Res<PlannerData>,
        ResMut<Sites>,
    ),
    (mut planner, mut screen, mut change, mut view, mut mode): (
        ResMut<Planner>,
        ResMut<Screen>,
        ResMut<ChangeAsked>,
        ResMut<pbd_app::build_view::BuildView>,
        ResMut<BuildMode>,
    ),
    mut cache: Local<GroundCache>,
    mut done: Local<u8>,
) {
    let Ok(plan) = std::env::var("PBD_PLAN_SHOT") else {
        return;
    };
    let value = |key: &str| {
        plan.split(',')
            .find_map(|step| step.strip_prefix(&format!("{key}:")))
            .map(str::to_string)
    };
    let has = |key: &str| plan.split(',').any(|s| s.split(':').next() == Some(key));
    let num = |key: &str, or: f32| value(key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(or);
    let at = num("at", 40.0) as u32;
    if *done >= 2 || state.frame < at + u32::from(*done) * 4 {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let up = eye.normalize_or(Vec3::Y);
    let look = transform.forward().as_vec3();
    let level = (look - up * look.dot(up)).normalize_or(up.any_orthonormal_vector());
    let ahead = num("ahead", 12.0);
    let target = eye + level * ahead;
    let found = contact
        .finest_cell(target.normalize())
        .and_then(|r| fine.set.finest_records().get(r).map(|c| c.key()))
        .or_else(|| contact.finest_key(target.normalize()));
    // The fine set is not round the eye yet: asked again next frame. The
    // planner alone needs no cell.
    let needs_cell = ["table", "site", "view", "build", "change"]
        .iter()
        .any(|k| has(k));
    let cell = match found {
        Some(c) => c,
        None if needs_cell => return,
        None => 0,
    };
    let size = Size::ALL[(num("size", 1.0) as usize).min(2)];
    if *done == 0 {
        *done = 1;
        if has("give") {
            use pbd_core::goods::Good;
            for (good, n) in [
                (Good::PLANKS, 99),
                (Good::PLANKS, 99),
                (Good::PLANKS, 99),
                (Good::LOOSE_STONE, 99),
                (Good::LOOSE_STONE, 99),
                (Good::FIBRE, 60),
                (Good::LOG, 30),
                (Good::ROPE, 30),
                (Good::MALLET, 1),
                (Good::STONE_HAMMER, 1),
            ] {
                hotbar.0.give(Item::Good(good), n);
            }
            hotbar.0.give(Item::Block(Material::LanternPost), 6);
            info!("PBD_PLAN_SHOT: goods, a mallet, a hammer and lanterns put in the pack");
        }
        if has("table")
            && let Some(g) = ground_top(&fine, &save, &mut cache, cell)
        {
            super::digging::apply_edit(
                &mut super::digging::Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut save,
                    slots: &mut hotbar,
                    drops: &mut drops,
                    now_s: 0.0,
                },
                pbd_core::accept::Hands::Empty,
                cell,
                usize::from(g),
                Material::DraftingTable,
            );
            info!("PBD_PLAN_SHOT: a drafting table at cell {cell} layer {g}");
        }
        if let Some(id) = value("planner")
            && let Some(preset) = data.presets.get(&id).cloned()
        {
            let mut p = preset.plan(size);
            if has("upstairs") {
                p.add_storey();
                p.storeys[1].insert((3, 0));
            }
            planner.size = size;
            open_planner(
                &mut planner,
                &mut screen,
                Some((
                    p,
                    PlanName::Key(format!("blueprint.preset.{id}")),
                    Some((id, size)),
                )),
            );
            planner.iso = has("iso");
            planner.storey = (num("storey", 0.0) as u8).min(planner.plan.storeys.len() as u8 - 1);
            planner.tool = (num("tool", 0.0) as usize).min(super::planner::TOOLS.len() - 1);
            if let Some(h) = value("hover") {
                let n: Vec<i32> = h.split(':').filter_map(|v| v.parse().ok()).collect();
                if let [q, r, side] = n[..] {
                    planner.hover = Some(pbd_core::building::plan::Aim {
                        cell: (q, r),
                        side: side as u8,
                        at_edge: true,
                    });
                }
            }
            info!("PBD_PLAN_SHOT: the planner open");
        }
        if let Some(id) = value("site")
            && let Some(preset) = data.presets.get(&id).cloned()
        {
            let hand = InHand {
                plan: preset.plan(size),
                name: format!("blueprint.preset.{id}"),
                preset: Some((id.clone(), size)),
                traced: None,
            };
            let turn = num("turn", 0.0) as usize % 6;
            // The cell ahead first, then its neighbours out to two rings,
            // until one is clear: a capture shows a site, never a refusal.
            let mut tries = vec![cell];
            if let Some(d) = pbd_core::cell_key::key_direction(cell) {
                let patch = patch_round(d, PATCH_REACH_M);
                let cells = Cells::new(&patch);
                for _ in 0..2 {
                    let ring: Vec<u32> = tries
                        .iter()
                        .flat_map(|&k| cells.neighbours(k).into_iter().flatten())
                        .collect();
                    for k in ring {
                        if !tries.contains(&k) {
                            tries.push(k);
                        }
                    }
                }
            }
            let mut set = false;
            for origin in tries {
                let Some((patch, _, base, charted)) =
                    chart_here(&fine, &save, &mut cache, &hand.plan, origin, turn)
                else {
                    continue;
                };
                for (_, p) in &charted {
                    if let Shape::Floor { cell: c, layer } = p.shape
                        && layer == base
                    {
                        let g = ground_top(&fine, &save, &mut cache, c);
                        let plant = g.is_some_and(|g| plant_stands(&fine, &save, &data.farm, c, g));
                        info!(
                            "PBD_PLAN_SHOT: floor cell {c} ground {g:?} base {base} plant {plant}"
                        );
                    }
                }
                let near = builds.near(target, PATCH_REACH_M);
                match check_here(
                    &fine,
                    &save,
                    &mut cache,
                    &patch,
                    &charted,
                    base,
                    &near,
                    &data,
                    Some(&hand.plan),
                ) {
                    Ok(()) => {
                        let chart = SiteChart {
                            origin,
                            turn: turn as u8,
                            base,
                        };
                        let mut none = PlanInHand::default();
                        set_out_here(&mut save, &hand, chart, &mut none);
                        set = true;
                        break;
                    }
                    Err((why, hit)) => warn!(
                        "PBD_PLAN_SHOT: refused at {origin}: {} on {} pieces",
                        why.key(),
                        hit.len()
                    ),
                }
            }
            if !set {
                warn!("PBD_PLAN_SHOT: no cell near clear for the site");
            }
        }
        if has("view") {
            let layer = ground_top(&fine, &save, &mut cache, cell).unwrap_or(0);
            let r = planet_radius() + pbd_core::column::layer_altitude(usize::from(layer));
            mode.on = true;
            mode.quiet = true;
            view.enter(
                (target.normalize() * r).as_dvec3(),
                layer,
                level.as_dvec3(),
                eye.as_dvec3(),
                target.as_dvec3(),
            );
            if let Some(d) = value("dist").and_then(|v| v.parse().ok()) {
                view.distance = d;
            }
            if let Some(t) = value("tilt").and_then(|v| v.parse::<f32>().ok()) {
                view.tilt = t.to_radians();
            }
            if let Some(y) = value("yaw").and_then(|v| v.parse::<f32>().ok()) {
                view.orbit(y.to_radians(), 0.0);
            }
        }
        return;
    }
    // Frames later, once the site is read back: build and change it.
    *done = 2;
    sites.follow(&save);
    let Some((&id, site)) = sites.by_id.iter().next_back() else {
        return;
    };
    let site = site.clone();
    let n = num("build", 0.0) as usize;
    let cells = Cells::new(&site.patch);
    let mut built = 0;
    // Lowest first, one piece at a time, as a player goes up: the ground
    // storey finished before the one over it.
    let mut order: Vec<&Piece> = site.charted.iter().map(|(_, p)| p).collect();
    order.sort_by_key(|p| p.shape.layer());
    'passes: while built < n {
        for &piece in &order {
            if is_built(&builds.pieces, piece) || matches!(piece.shape, Shape::Furniture { .. }) {
                continue;
            }
            let standing: Vec<Piece> = builds.pieces.values().cloned().collect();
            let tops = tops_of(&fine, &save, &mut cache, piece.shape.cells().into_iter());
            let ground = |c: u32| tops.get(&c).copied().flatten();
            let rules = Site {
                cells: &cells,
                ground: &ground,
            };
            if !buildable(&rules, &standing, piece) {
                continue;
            }
            let goods = data
                .costs_for(site.body.bill)
                .cost_of(piece, data.tun.cost_scale)
                .unwrap_or_default();
            let Ok(after) = take_goods(&hotbar.0, &goods) else {
                warn!("PBD_PLAN_SHOT: the pack ran short");
                break 'passes;
            };
            if builds.place_with_hands(&mut save, piece.clone(), &after) {
                hotbar.0 = after;
                built += 1;
                continue 'passes;
            }
        }
        break;
    }
    info!("PBD_PLAN_SHOT: struck {built} pieces of site {id}");
    for storey in 0..site.body.plan.storeys.len() as u8 {
        let walls: Vec<&Piece> = site
            .charted
            .iter()
            .filter(|(pp, p)| pp.storey() == storey && matches!(p.shape, Shape::Wall { .. }))
            .map(|(_, p)| p)
            .collect();
        let up = walls.iter().filter(|p| is_built(&builds.pieces, p)).count();
        info!(
            "PBD_PLAN_SHOT: storey {storey} walls {up} of {} built, scaffolding wanted {}",
            walls.len(),
            pbd_core::building::site::wants_scaffold(
                &site.charted,
                storey,
                &builds.pieces,
                &data.tun
            )
        );
    }
    if has("change") || has("edit") {
        let mut p = site.body.plan.clone();
        if let Some(&last) = p.storeys[0].iter().next_back() {
            for s in &mut p.storeys {
                s.remove(&last);
            }
            p.prune();
        }
        if has("edit") {
            // The planner open on the site with the change drawn, not yet
            // saved: its change list over Save change (task 3.6).
            planner.editing = Some(id);
            open_planner(
                &mut planner,
                &mut screen,
                Some((
                    site.body.plan.clone(),
                    PlanName::Key(site.body.name.clone()),
                    site.body.preset.clone(),
                )),
            );
            planner.plan = p;
            planner.revision += 1;
            info!("PBD_PLAN_SHOT: the site's plan open, changed");
        } else {
            change.0 = Some((id, p));
            info!("PBD_PLAN_SHOT: the site's plan changed");
        }
    }
}

#[cfg(test)]
mod strike_tests;

/// A finished site's scaffold blocks crumble (`building-planner`, "Blocks as
/// scaffolding"): each still standing is taken out through the one edit
/// path a dig takes, its block to the pack or dropped at the feet where the
/// pack is full, and its mark written gone. Read once a second.
#[allow(clippy::too_many_arguments)]
fn crumble_scaffold(
    time: Res<Time>,
    mut fine: ResMut<PlanetFine>,
    mut contact: ResMut<pbd_app::planet::PlanetContact>,
    mut save: ResMut<WorldSave>,
    mut slots: ResMut<super::slots::Hotbar>,
    mut drops: ResMut<pbd_app::drops::Drops>,
    sun: Res<pbd_app::sky::Sun>,
    (sites, builds): (Res<Sites>, Res<Builds>),
    mut sfx: Option<ResMut<pbd_app::audio::Sfx>>,
    mut next: Local<f32>,
) {
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + 1.0;
    let marks = pbd_app::construction::scaffold_to_crumble(&save, &sites, &builds.pieces);
    for mark in marks {
        let layer = usize::from(mark.layer);
        let here = super::digging::material_of(&fine, &save, (mark.cell, layer));
        let standing = here.is_some_and(|m| pbd_core::terrain::material_code(m) == mark.material);
        if standing {
            let taken = super::digging::apply_edit(
                &mut super::digging::Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut save,
                    slots: &mut slots,
                    drops: &mut drops,
                    now_s: sun.clock.seconds,
                },
                super::digging::Hands::Take,
                mark.cell,
                layer,
                pbd_core::terrain::Material::Air,
            );
            if taken.is_none() {
                // The tier has not reached it: tried again later.
                continue;
            }
            if let (Some(sfx), Some(d)) = (
                sfx.as_deref_mut(),
                pbd_core::cell_key::key_direction(mark.cell),
            ) {
                let at = d
                    * (pbd_app::planet::planet_radius()
                        + pbd_core::column::layer_altitude(layer)
                        + 0.5);
                sfx.play("dig_dirt", pbd_app::audio::Where::At(at));
            }
            info!(
                "SCAFFOLD crumbled site {} cell {} layer {}",
                mark.site, mark.cell, mark.layer
            );
        }
        pbd_app::construction::scaffold_gone(&mut save, mark, &slots.0);
    }
}

/// Every unfinished site gets its supply crate (`building-planner`, "A
/// supply crate per site"): a chest set down at the site's edge, the
/// nearest cell of its patch outside the footprint to its origin, on that
/// cell's ground. A site set out before crates gets one the first time it is
/// seen. Read once a second.
#[allow(clippy::too_many_arguments)]
fn place_supply_crates(
    time: Res<Time>,
    mut fine: ResMut<PlanetFine>,
    mut contact: ResMut<pbd_app::planet::PlanetContact>,
    mut save: ResMut<WorldSave>,
    mut slots: ResMut<super::slots::Hotbar>,
    mut drops: ResMut<pbd_app::drops::Drops>,
    sun: Res<pbd_app::sky::Sun>,
    (sites, builds): (Res<Sites>, Res<Builds>),
    mut cache: Local<GroundCache>,
    mut next: Local<f32>,
) {
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + 1.0;
    for (id, site) in &sites.by_id {
        if site.body.cleared
            || pbd_app::construction::supply_of(&save, *id).is_some()
            || pbd_core::building::site::progress(
                &site.charted,
                site.body.marked.len(),
                &builds.pieces,
            )
            .finished
        {
            continue;
        }
        let Some(origin) = pbd_core::cell_key::key_direction(site.body.chart.origin) else {
            continue;
        };
        let footprint: std::collections::BTreeSet<u32> = site
            .charted
            .iter()
            .flat_map(|(_, p)| p.shape.cells())
            .collect();
        let mut best: Option<(f32, u32)> = None;
        for &k in &site.patch.keys {
            if footprint.contains(&k) {
                continue;
            }
            let Some(d) = pbd_core::cell_key::key_direction(k) else {
                continue;
            };
            let a = d.angle_between(origin);
            if best.is_none_or(|b| a < b.0) {
                best = Some((a, k));
            }
        }
        let Some((_, cell)) = best else {
            continue;
        };
        let Some(top) = ground_top(&fine, &save, &mut cache, cell) else {
            continue;
        };
        let placed = super::digging::apply_edit(
            &mut super::digging::Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut save,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            super::digging::Hands::Empty,
            cell,
            usize::from(top),
            Material::Chest,
        );
        if placed.is_some() {
            let supply = pbd_app::construction::Supply { cell, layer: top };
            pbd_app::construction::store_supply(&mut save, *id, supply, &slots.0);
            info!("SITE {id} supply crate at cell {cell} layer {top}");
        }
    }
}
