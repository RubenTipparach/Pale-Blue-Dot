//! The starter missions in the game (`starter-missions` design 7-17): the
//! chain loaded and resolved, the messages every system raises turned into
//! counts, and the player's progress kept as a durable record.
//!
//! The rules are `pbd_core::missions`; this module only feeds them. The HUD
//! line and the Missions tab are `desktop/missions.rs`.

use crate::config::{FaunaConfig, HusbandryConfig, Recipes};
use crate::hotbar::{Gained, Hotbar, How, Planted};
use crate::husbandry::Deed;
use crate::kitchen::Cooked;
use crate::saves::WorldSave;
use bevy::prelude::*;
use pbd_core::inventory::Item;
use pbd_core::missions::{
    Catalog, Chain, Happened, Kind, MISSIONS_ID, MISSIONS_KIND, MISSIONS_SCHEMA, MissionFile, Mode,
    Objective, Offer, Progress, Want, item_code,
};
use pbd_core::records::{Author, Record as StoredRecord};
use pbd_core::terrain::Material;

/// Something the player did that no other message says (design 15): a block
/// dug or placed, the float on water, a fish landed, a cell tilled, a station
/// recipe collected (`recipe:<code>`). Raised on the frame the durable write
/// was accepted.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct Did(pub Happened);

impl Did {
    pub fn new(kind: Kind, what: impl Into<String>, count: u32) -> Self {
        Self(Happened::new(kind, what, count))
    }

    /// A block, by its canonical name.
    pub fn block(kind: Kind, material: Material) -> Self {
        Self::new(kind, item_code(Item::Block(material)), 1)
    }
}

/// A mission closed by something the player did (not one an opening world
/// already holds): what the jingle and anything else that marks the moment
/// listen for (design "The goals on the HUD, and a jingle").
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct MissionDone {
    pub id: String,
}

/// The open world's tree: the chain resolved against this build's tables at
/// startup, holding the missions of the world's mode (`survival-mode` design
/// 18). Every system that reads the starter tree reads this one.
#[derive(Resource, Clone, Debug, Default)]
pub struct MissionChain(pub Chain);

/// Every mission of `missions.ron`, every mode's: what [`MissionChain`] is
/// cut from when a world opens. Absent when a test gives its own chain.
#[derive(Resource, Clone, Debug, Default)]
pub struct AllMissions(pub Chain);

/// A capture instrument's mode for the missions (`--mission-mode
/// survival`), over the world's own: set only by the launch, never stored,
/// so a capture can show Survival's tree on a memory-only world.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ForcedMode(pub Option<Mode>);

/// The mode the open world's missions follow (`survival-mode` design 1 and
/// 18): the world's own, from its identity record, Explorer for every world
/// saved before modes. The one place the missions ask.
pub fn mode_of(save: &WorldSave) -> Mode {
    save.identity.mode().into()
}

/// The player's progress in the open world, and what the HUD says about it.
#[derive(Resource, Clone, Debug, Default)]
pub struct Missions {
    pub progress: Progress,
    /// The mission just finished and the seconds its "Done" line has left.
    pub notice: Option<(String, f32)>,
    /// Which opening of a world has joined the chain (design 4):
    /// [`WorldSave::serial`].
    joined: Option<u64>,
    /// The focus was picked on the tree and is to be stored.
    pub refocused: bool,
    /// The mode of the open world, which [`MissionChain`] was cut for.
    pub mode: Mode,
    /// The path picker to open now, and why (`survival-mode` design 18):
    /// set when the fire is lit or the chosen path runs out, taken by the
    /// Missions screen.
    pub offer: Option<Offer>,
}

impl Missions {
    /// Pick `branch` as the path (the picker's card, or the bot's): Now and
    /// the HUD's line follow it, and the record is stored with the next
    /// count. Whether it was taken.
    pub fn choose_path(&mut self, chain: &Chain, branch: &str) -> bool {
        let mode = self.mode;
        let picked = self.progress.choose_path(chain, mode, branch);
        if picked {
            self.refocused = true;
        }
        picked || self.progress.path.as_deref() == Some(branch)
    }

    /// Whether a path is to be picked (none in Explorer).
    pub fn choosing(&self, chain: &Chain) -> bool {
        self.progress.choosing(chain, self.mode)
    }
}

/// The dawn watch (`survival-mode` design 18, "The first night"): set when
/// the clock passes 20:00 with the world open, and `dawn` raised when it
/// then reaches 06:00. HOOK: a death in Survival (`survival-mode` 4.2)
/// clears `since_dusk`, so a night is only seen through alive.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DawnWatch {
    pub since_dusk: bool,
}

/// How long a finished mission's "Done" line stays up, seconds.
pub const NOTICE_S: f32 = 4.0;

/// The progress a save holds: none for a world before missions, or a new
/// one, which starts the chain.
pub fn progress_of(save: &WorldSave) -> Progress {
    save.records
        .get(MISSIONS_KIND, MISSIONS_ID)
        .and_then(|r| r.read::<Progress>())
        .map(|mut p| {
            p.migrate();
            p
        })
        .unwrap_or_default()
}

/// Read and resolve `missions.ron` against the recipe book and the rosters,
/// logging each pending mission. A chain naming what this build cannot know
/// (and does not await) is refused, as every config is.
pub fn load_chain(recipes: &Recipes, fauna: &FaunaConfig, land: &HusbandryConfig) -> Chain {
    load_tree("missions.ron", "mission", &catalog_of(recipes, fauna, land))
}

/// What this build knows, for resolving a mission file's names: the recipe
/// book and the rosters.
pub fn catalog_of(recipes: &Recipes, fauna: &FaunaConfig, land: &HusbandryConfig) -> Catalog {
    let fish: Vec<String> = fauna
        .0
        .bodies
        .values()
        .flatten()
        .map(|s| s.data_name())
        .collect();
    let animals: Vec<String> = land
        .0
        .land
        .values()
        .flatten()
        .map(|s| s.data_name())
        .collect();
    Catalog::new(
        &recipes.0,
        fish.iter().map(String::as_str),
        animals.iter().map(String::as_str),
    )
}

/// Read and resolve one tree's file, its words under `keys` in the locale
/// file, logging each pending mission.
pub fn load_tree(name: &str, keys: &str, catalog: &Catalog) -> Chain {
    let path = crate::config::config_dir().join(name);
    let file: MissionFile = match std::fs::read_to_string(&path) {
        Ok(text) => ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        Err(_) => {
            warn!("{} not found; no missions", path.display());
            MissionFile::default()
        }
    };
    let chain = file
        .resolve_keyed(catalog, keys)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for (id, missing) in chain.pending() {
        info!("mission {id} is pending: no {missing:?} in this build");
    }
    // What waits for a later phase is shelved, never deleted (`early-power`
    // design 16.4, `phases.ron`).
    let chain = chain.gated(pbd_core::phase::Phases::shipped());
    for m in &chain.shelved {
        info!("mission {} waits for a later phase", m.id);
    }
    chain
}

/// How many of an objective the world already holds (design 10): a tool
/// owned or an item carried for `craft` (a block carried and placed
/// together), and a block the world's edits hold for `place`. Nought for
/// every other kind, which counts only what happens.
pub fn held(
    objective: &Objective,
    slots: &pbd_core::inventory::Slots,
    owned: &[pbd_core::inventory::Tool],
    placed: &[Material],
) -> u32 {
    let want = |item: Item| objective.want.matches(objective.kind, &item_code(item));
    let placed_count = || placed.iter().filter(|m| want(Item::Block(**m))).count() as u32;
    match objective.kind {
        Kind::Craft => {
            if matches!(objective.want, Want::Any) {
                return 0;
            }
            let tools = owned.iter().filter(|t| want(Item::Tool(**t))).count() as u32;
            let carried: u32 = slots
                .iter()
                .flatten()
                .filter(|s| !matches!(s.item, Item::Fish(_)) && want(s.item))
                .map(|s| u32::from(s.count))
                .sum();
            tools + carried + placed_count()
        }
        Kind::Place if !matches!(objective.want, Want::Any) => placed_count(),
        _ => 0,
    }
}

/// This frame's happenings, as the counting read them: what the town jobs
/// (`economy`) count with the same rule, after [`count`].
#[derive(Resource, Clone, Debug, Default)]
pub struct Happenings(pub Vec<Happened>);

/// Everything the counting reads and writes, in one parameter.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Counting<'w, 's> {
    chain: ResMut<'w, MissionChain>,
    all: Option<Res<'w, AllMissions>>,
    forced: Option<Res<'w, ForcedMode>>,
    missions: ResMut<'w, Missions>,
    save: Option<ResMut<'w, WorldSave>>,
    hotbar: Option<Res<'w, Hotbar>>,
    tools: Option<Res<'w, crate::fish::ToolSlot>>,
    land: Res<'w, HusbandryConfig>,
    body: Option<Res<'w, crate::fish::Body>>,
    time: Res<'w, Time>,
    gained: MessageReader<'w, 's, Gained>,
    planted: MessageReader<'w, 's, Planted>,
    deeds: MessageReader<'w, 's, Deed>,
    finished: MessageWriter<'w, MissionDone>,
    cooked: MessageReader<'w, 's, Cooked>,
    did: MessageReader<'w, 's, Did>,
    heard: ResMut<'w, Happenings>,
    eco: Option<ResMut<'w, crate::economy::Economy>>,
    intro: Option<Res<'w, IntroDone>>,
    at_sleep: Option<Res<'w, AtSleep>>,
}

/// A test start past the intro (`--intro-done`, `survival-mode` design,
/// "Run 8"): on joining a world whose record has not got it, "Make a fire"
/// is marked done, and with it every mission above it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct IntroDone;

/// A test start at the night's sleep (`--at-sleep`, `intro-cutscene` 23s):
/// on joining a world, "Make a fire" is marked done and nothing after it,
/// so the trunk stands at A night's sleep and the first bedroll sleep
/// plays the intro cutscene.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct AtSleep;

/// The mission the intro ends on.
pub const INTRO_LAST: &str = "fire";

/// Mark the intro done in `progress` when it is not: whether it changed.
pub fn mark_intro(progress: &mut Progress) -> bool {
    // And the night's sleep after it, which opens the paths.
    let slept = progress
        .done
        .insert(pbd_core::missions::PATHS_FROM.to_string());
    progress.done.insert(INTRO_LAST.to_string()) | slept
}

/// What the messages of this frame mean to the chain.
fn happenings(c: &mut Counting) -> Vec<Happened> {
    let body = c
        .body
        .as_ref()
        .map_or(pbd_core::fauna::HOME_BODY.to_string(), |b| b.0.clone());
    let animal = |species: u16| {
        c.land
            .0
            .roster(&body)
            .get(species as usize)
            .map_or("animal".to_string(), |s| s.data_name())
    };
    let mut out = Vec::new();
    for gained in c.gained.read() {
        let what = item_code(gained.item);
        let n = u32::from(gained.count);
        let kinds: &[Kind] = match gained.how {
            How::Found => &[Kind::Find, Kind::Gather],
            How::Picked => &[Kind::Find],
            How::Gathered => &[Kind::Gather],
            How::Harvested => &[Kind::Harvest],
            How::Collected => &[Kind::Collect],
            How::Made if what.ends_with("-ingot") => &[Kind::Craft, Kind::Smelt],
            How::Made => &[Kind::Craft],
        };
        out.extend(kinds.iter().map(|k| Happened::new(*k, what.clone(), n)));
    }
    for planted in c.planted.read() {
        out.push(Happened::new(
            Kind::Plant,
            planted.crop.row().seed.code(),
            1,
        ));
    }
    let deeds: Vec<Deed> = c.deeds.read().copied().collect();
    for deed in deeds {
        out.push(match deed {
            Deed::Tamed { species } => Happened::new(Kind::Tame, animal(species), 1),
            Deed::Penned { species } => Happened::new(Kind::Pen, animal(species), 1),
            Deed::PenBuilt { .. } => Happened::new(Kind::BuildPen, "pen", 1),
        });
    }
    for cooked in c.cooked.read() {
        out.push(Happened::new(
            Kind::Cook,
            cooked.recipe.clone(),
            u32::from(cooked.count),
        ));
    }
    out.extend(c.did.read().map(|d| d.0.clone()));
    out
}

/// Count this frame's happenings, join a newly opened world to the chain,
/// and store the record when it moved. After every system that raises one.
pub fn count(mut c: Counting) {
    let dt = c.time.delta_secs();
    if let Some((_, left)) = c.missions.notice.as_mut() {
        *left -= dt;
        if *left <= 0.0 {
            c.missions.notice = None;
        }
    }
    let mut happened = happenings(&mut c);
    if !(happened.is_empty() && c.heard.0.is_empty()) {
        c.heard.0.clone_from(&happened);
    }
    // What the town raised, which the taken jobs have counted already: the
    // trees count it, the jobs never see it twice.
    if let Some(eco) = c.eco.as_deref() {
        happened.extend(eco.raised.iter().cloned());
    }
    let Some(mut save) = c.save else {
        return;
    };
    let joining = c.missions.joined != Some(save.serial());
    if happened.is_empty() && !joining && !c.missions.refocused {
        return;
    }
    let slots = c.hotbar.as_deref().map(|h| h.0.clone()).unwrap_or_default();
    let owned = c.tools.as_deref().map(|t| t.0.tools()).unwrap_or_default();
    let placed: Vec<Material> = save
        .edits
        .all()
        .into_iter()
        .map(|e| e.material)
        .filter(|m| *m != Material::Air)
        .collect();
    let state = |o: &Objective| held(o, &slots, &owned, &placed);
    // A world opening: its tree is its mode's (`survival-mode` design 18).
    if joining {
        let mode = c
            .forced
            .as_deref()
            .and_then(|f| f.0)
            .unwrap_or_else(|| mode_of(&save));
        if let Some(all) = c.all.as_deref()
            && (mode != c.missions.mode || c.chain.0.missions.is_empty())
        {
            c.chain.0 = all.0.for_mode(mode);
        }
        c.missions.mode = mode;
        c.missions.offer = None;
    }
    let chain = &c.chain.0;
    let missions = &mut *c.missions;
    let mut done = Vec::new();
    let mut changed = std::mem::take(&mut missions.refocused);
    // A world just opened (every load replaces the save): read its record
    // and join the chain, closing what the world already holds.
    if joining {
        missions.progress = progress_of(&save);
        missions.notice = None;
        missions.joined = Some(save.serial());
        // `--intro-done` stands for a world past its intro: its cutscene is
        // played too, so the next sleep is a sleep, not the cutscene.
        if c.intro.is_some() && !save.intro_played() {
            save.mark_intro_played();
        }
        if c.intro.is_some() && mark_intro(&mut missions.progress) {
            info!("INTRO_DONE the intro marked done");
            done.push(INTRO_LAST.to_string());
            changed = true;
        }
        if c.at_sleep.is_some() && missions.progress.done.insert(INTRO_LAST.to_string()) {
            info!("AT_SLEEP the trunk marked done to Make a fire");
            done.push(INTRO_LAST.to_string());
            changed = true;
        }
        let step = missions.progress.settle(chain, &state);
        for id in &step.done {
            info!("mission {id} is met by what the world holds");
        }
        changed |= step.changed;
    }
    for happening in &happened {
        let step = missions.progress.record(chain, happening, &state);
        changed |= step.changed;
        done.extend(step.done);
    }
    for id in &done {
        missions.progress.focus_past(chain, id);
        let title = chain.get(id).map_or(id.as_str(), |m| m.title.as_str());
        info!("mission done: {id} ({title})");
        c.finished.write(MissionDone { id: id.clone() });
        missions.notice = Some((title.to_string(), NOTICE_S));
    }
    // The fire lit, or the chosen path run out: the path picker opens.
    if let Some(offer) = missions.progress.offer_after(chain, missions.mode, &done) {
        info!("the path picker is offered: {offer:?}");
        missions.offer = Some(offer);
    }
    // A mission's coins (Survival's paths; the starter trunk pays none),
    // each once, its purse line beside the record.
    let mut purse = c.eco.as_deref().map(|e| e.purse.clone());
    let mut coins = 0;
    if let Some(purse) = purse.as_mut() {
        for id in &done {
            let Some(m) = chain.get(id).filter(|m| m.coins > 0) else {
                continue;
            };
            if purse
                .pay_once(
                    pbd_core::economy::coins::Reason::Mission,
                    &format!("{MISSIONS_KIND}:{id}"),
                    u64::from(m.coins),
                )
                .is_some()
            {
                coins += u64::from(m.coins);
            }
        }
    }
    if changed || coins > 0 {
        let mut lines = Vec::new();
        if coins > 0
            && let Some(purse) = purse.as_ref()
        {
            use pbd_core::economy::coins::{PURSE_ID, PURSE_KIND, PURSE_SCHEMA};
            lines.push(StoredRecord::of(PURSE_KIND, PURSE_ID, PURSE_SCHEMA, purse));
        }
        lines.push(StoredRecord::of(
            MISSIONS_KIND,
            MISSIONS_ID,
            MISSIONS_SCHEMA,
            &missions.progress,
        ));
        if save.store(&Author::Player(0), lines).is_some() {
            save.note_record_kinds(&[(MISSIONS_KIND, MISSIONS_SCHEMA)]);
            if coins > 0
                && let (Some(purse), Some(eco)) = (purse, c.eco.as_deref_mut())
            {
                use pbd_core::economy::coins::{PURSE_KIND, PURSE_SCHEMA};
                save.note_record_kinds(&[(PURSE_KIND, PURSE_SCHEMA)]);
                info!("missions paid {coins}: purse {}", purse.coins);
                eco.purse = purse;
                eco.notice = Some((
                    crate::ui_kit::tr_with("missions.coins", &[("count", &coins)]),
                    crate::economy::NOTICE_S,
                ));
            }
        } else {
            warn!("missions not saved: the save writer has failed");
        }
    }
}

/// The recipes the mission tree still holds shut (`starter-missions` T.1),
/// by code, with the title of the mission that opens each: derived each
/// frame from the chain, the world's progress and what the world holds,
/// never stored.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct RecipeLocks(pub std::collections::BTreeMap<String, String>);

impl RecipeLocks {
    /// The title of the mission that opens `code`, while it is locked.
    pub fn locked(&self, code: &str) -> Option<&str> {
        self.0.get(code).map(String::as_str)
    }
}

/// Recompute the locks: one rule, `Chain::recipe_open`, for every station.
/// A recipe whose output the world already holds (a tool owned at its tier
/// or better, an item carried, a block placed) stays open, so a world from
/// before the tree loses nothing (T.3).
#[allow(clippy::too_many_arguments)]
pub fn refresh_locks(
    chain: Res<MissionChain>,
    missions: Res<Missions>,
    recipes: Res<Recipes>,
    save: Option<Res<WorldSave>>,
    hotbar: Option<Res<Hotbar>>,
    tools: Option<Res<crate::fish::ToolSlot>>,
    mut locks: ResMut<RecipeLocks>,
    town: (
        Option<Res<crate::town_missions::TownChain>>,
        Option<Res<crate::town_missions::TownMissions>>,
    ),
    infra: (
        Option<Res<crate::infra_missions::InfraChain>>,
        Option<Res<crate::infra_missions::InfraMissions>>,
    ),
) {
    let chain = &chain.0;
    let none = Progress::default();
    let town_chain = town.0.as_deref().map(|t| &t.0);
    let town_progress = town
        .1
        .as_deref()
        .and_then(|t| t.progress())
        .unwrap_or(&none);
    let mut trees = vec![(chain, &missions.progress)];
    if let Some(t) = town_chain {
        trees.push((t, town_progress));
    }
    // The infrastructure tree (`infrastructure-missions` design 4): the
    // third tree the one rule asks.
    let infra_progress = infra
        .1
        .as_deref()
        .and_then(|t| t.progress())
        .unwrap_or(&none);
    if let Some(t) = infra.0.as_deref() {
        trees.push((&t.0, infra_progress));
    }
    if trees
        .iter()
        .all(|(c, _)| c.later.is_empty() && c.missions.iter().all(|m| m.unlocks.is_empty()))
    {
        if !locks.0.is_empty() {
            locks.0.clear();
        }
        return;
    }
    let placed: Vec<Material> = save
        .as_deref()
        .map(|s| s.edits.all().into_iter().map(|e| e.material).collect())
        .unwrap_or_default();
    let holds = |recipe: &pbd_core::station::Recipe| {
        let tool_held = recipe.tools.iter().any(|&(tool, tier)| {
            tools
                .as_deref()
                .and_then(|t| t.0.tier(tool))
                .is_some_and(|have| have >= tier)
        });
        let item_held = recipe.outputs.iter().any(|&(item, _)| {
            hotbar.as_deref().is_some_and(|h| h.0.count(item) > 0)
                || matches!(item, Item::Block(m) if placed.contains(&m))
        });
        tool_held || item_held
    };
    let mut now = std::collections::BTreeMap::new();
    for recipe in &recipes.0.recipes {
        let makes: Vec<String> = recipe
            .outputs
            .iter()
            .map(|(item, _)| item_code(*item))
            // A tool's name has no tier: only the stone one is the tool a
            // mission's `tool:<name>` meant.
            .chain(
                recipe
                    .tools
                    .iter()
                    .filter(|(_, tier)| *tier == pbd_core::inventory::Tier::Stone)
                    .map(|(t, _)| item_code(Item::Tool(*t))),
            )
            .collect();
        if !pbd_core::missions::recipe_open_in(&trees, &recipe.code, &makes, holds(recipe)) {
            // A recipe held for a later phase (`early-power` design 16.4)
            // may have no mission on any tree: it is locked all the same.
            let later = trees.iter().any(|(c, _)| c.later.contains(&recipe.code));
            match trees.iter().find_map(|(c, _)| c.unlocked_by(&recipe.code)) {
                Some(m) => {
                    now.insert(recipe.code.clone(), m.title.clone());
                }
                None if later => {
                    now.insert(
                        recipe.code.clone(),
                        pbd_core::locale::tr("craft.later").into(),
                    );
                }
                None => {}
            }
        }
    }
    // The planner's plan recipes (`infrastructure-missions` 3.3): held
    // where the world already has a site of one of its presets.
    let sited: std::collections::BTreeSet<String> = save
        .as_deref()
        .map(|s| {
            pbd_core::building::site::sites(&s.records)
                .values()
                .map(pbd_core::missions::infrastructure::site_name)
                .collect()
        })
        .unwrap_or_default();
    // A town tree mission open or done holds its plan recipe (the well's,
    // `building::PLAN_RECIPE_TOWN_MISSIONS`).
    let town_reached = |id: &str| {
        town_chain.is_some_and(|c| {
            c.get(id).is_some_and(|m| {
                matches!(
                    pbd_core::missions::standing_in(&town_progress.done, c, m),
                    pbd_core::missions::Standing::Open | pbd_core::missions::Standing::Done
                )
            })
        })
    };
    for (code, _) in pbd_core::building::PLAN_RECIPES {
        let holds =
            pbd_core::building::plan_recipe_held(code, &|p| sited.contains(p), &town_reached);
        if !pbd_core::missions::recipe_open_in(&trees, code, &[], holds)
            && let Some(m) = trees.iter().find_map(|(c, _)| c.unlocked_by(code))
        {
            now.insert((*code).to_string(), m.title.clone());
        }
    }
    if locks.0 != now {
        locks.0 = now;
    }
}

/// Load the chain, unless one is already given (a test's).
fn start(
    mut commands: Commands,
    given: Option<Res<MissionChain>>,
    recipes: Res<Recipes>,
    fauna: Res<FaunaConfig>,
    land: Res<HusbandryConfig>,
) {
    if given.is_none() {
        let all = load_chain(&recipes, &fauna, &land);
        commands.insert_resource(MissionChain(all.for_mode(Mode::Explorer)));
        commands.insert_resource(AllMissions(all));
    }
}

/// The systems that raise what the missions count, so the counting can run
/// after them.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MissionsSet;

pub struct MissionsPlugin;

impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Did>()
            .add_message::<MissionDone>()
            .add_message::<Gained>()
            .add_message::<Planted>()
            .add_message::<Deed>()
            .add_message::<Cooked>()
            .init_resource::<Missions>()
            .init_resource::<Happenings>()
            .init_resource::<RecipeLocks>()
            .init_resource::<DawnWatch>()
            .add_systems(PreStartup, start)
            .add_systems(
                PostUpdate,
                (count, refresh_locks)
                    .chain()
                    .in_set(MissionsSet)
                    .run_if(crate::world_open),
            );
    }
}

#[cfg(test)]
mod tests;
