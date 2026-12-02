//! The infrastructure tree in the game (`infrastructure-missions`): its
//! chain loaded and resolved, the frame's happenings counted into it by the
//! starter tree's own function, its coins paid, and its record kept.
//!
//! The rules are `pbd_core::missions` and
//! `pbd_core::missions::infrastructure`; this module only feeds them, as
//! `town_missions` does for the town tree.
//!
//! - **Opening** (design 1): the count that finishes the town tree's
//!   "A job from the board" writes the record. A world opened with that
//!   mission already done and no record gets one on open, carrying the
//!   road missions it did in the town tree (design 5).
//! - **What it counts**: what the town tree counts ([`TownHeard`]).
//! - **Coins**: written to the purse before the record, as the town tree's.

use crate::config::{FaunaConfig, HusbandryConfig, Recipes};
use crate::economy::Economy;
use crate::hotbar::Hotbar;
use crate::missions::{catalog_of, held, load_tree};
use crate::saves::WorldSave;
use crate::town_missions::TownMissions;
use bevy::prelude::*;
use pbd_core::economy::coins::{PURSE_ID, PURSE_KIND, PURSE_SCHEMA};
use pbd_core::missions::infrastructure::{
    INFRA_MISSIONS_ID, INFRA_MISSIONS_KIND, INFRA_MISSIONS_SCHEMA, migrate, opens, paid_key, pay,
};
use pbd_core::missions::town::TownRecord;
use pbd_core::missions::{Chain, Happened, Objective, Progress};
use pbd_core::records::{Author, Record as StoredRecord};
use pbd_core::terrain::Material;

/// The infrastructure tree, resolved against this build's tables.
#[derive(Resource, Clone, Debug, Default)]
pub struct InfraChain(pub Chain);

/// What the town tree counted this frame, for this tree to count too: the
/// starter tree's happenings and what the town raised.
#[derive(Resource, Clone, Debug, Default)]
pub struct TownHeard(pub Vec<Happened>);

/// The infrastructure tree's record in the open world, and what the HUD
/// says.
#[derive(Resource, Clone, Debug, Default)]
pub struct InfraMissions {
    /// `None` until the tree opens.
    pub record: Option<TownRecord>,
    /// The mission just finished, the coins it paid, and the seconds its
    /// line has left.
    pub notice: Option<(String, u64, f32)>,
    joined: Option<u64>,
    /// The focus was picked on the tree and is to be stored.
    pub refocused: bool,
    /// The tree has just opened: the desktop shows its toast and lowers it.
    pub opened_toast: bool,
}

impl InfraMissions {
    pub fn progress(&self) -> Option<&Progress> {
        self.record.as_ref().map(|r| &r.progress)
    }

    pub fn progress_mut(&mut self) -> Option<&mut Progress> {
        self.record.as_mut().map(|r| &mut r.progress)
    }

    pub fn is_open(&self) -> bool {
        self.record.is_some()
    }
}

/// The record a save holds, if the tree has opened in it.
pub fn record_of(save: &WorldSave) -> Option<TownRecord> {
    save.records
        .get(INFRA_MISSIONS_KIND, INFRA_MISSIONS_ID)
        .and_then(|r| r.read::<TownRecord>())
}

/// Read and resolve `infrastructure_missions.ron`.
pub fn load_infra_chain(recipes: &Recipes, fauna: &FaunaConfig, land: &HusbandryConfig) -> Chain {
    load_tree(
        "infrastructure_missions.ron",
        "infra_mission",
        &catalog_of(recipes, fauna, land),
    )
}

/// Everything the counting reads and writes.
#[derive(bevy::ecs::system::SystemParam)]
pub struct InfraCounting<'w> {
    chain: Res<'w, InfraChain>,
    town: Res<'w, TownMissions>,
    infra: ResMut<'w, InfraMissions>,
    eco: Option<ResMut<'w, Economy>>,
    save: Option<ResMut<'w, WorldSave>>,
    heard: Res<'w, TownHeard>,
    sun: Option<Res<'w, crate::sky::Sun>>,
    time: Res<'w, Time>,
    hotbar: Option<Res<'w, Hotbar>>,
    tools: Option<Res<'w, crate::fish::ToolSlot>>,
}

/// Open the tree, count this frame's happenings into it, pay what they
/// finish, and store the record when it moved. After the town tree's
/// count, whose `first-job` opens it.
pub fn count_infra(mut c: InfraCounting) {
    if c.infra.notice.is_some() {
        let dt = c.time.delta_secs();
        let left = c.infra.notice.as_ref().map_or(0.0, |n| n.2) - dt;
        if left <= 0.0 {
            c.infra.notice = None;
        } else if let Some(n) = c.infra.bypass_change_detection().notice.as_mut() {
            n.2 = left;
        }
    }
    let (Some(mut save), Some(mut eco)) = (c.save, c.eco) else {
        return;
    };
    let joining = c.infra.joined != Some(save.serial());
    let town_opens = c.town.progress().is_some_and(opens);
    let opening = !joining && c.infra.record.is_none() && town_opens;
    if c.heard.0.is_empty() && !joining && !opening && !c.infra.refocused {
        return;
    }
    let day = c.sun.as_deref().map_or(0, |s| s.clock.day());
    let infra = &mut *c.infra;
    let chain = &c.chain.0;
    let mut changed = std::mem::take(&mut infra.refocused);
    let mut opened = false;
    if joining {
        infra.record = record_of(&save);
        infra.notice = None;
        infra.joined = Some(save.serial());
    }
    if infra.record.is_none()
        && let Some(town) = c.town.progress().filter(|t| opens(t))
    {
        info!("infrastructure missions: opened");
        infra.record = Some(migrate(town, day));
        opened = true;
        changed = true;
        infra.opened_toast = true;
    }
    let Some(record) = infra.record.as_mut() else {
        return;
    };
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
    let mut done = Vec::new();
    if joining || opened {
        let step = record.progress.settle(chain, &state);
        changed |= step.changed;
        done.extend(step.done);
    }
    for happened in &c.heard.0 {
        let step = record.progress.record(chain, happened, &state);
        changed |= step.changed;
        done.extend(step.done);
    }
    let mut purse = eco.purse.clone();
    let coins = pay(chain, &done, &mut purse);
    for id in &done {
        record.progress.focus_past(chain, id);
        let m = chain.get(id);
        let title = m.map_or(id.as_str(), |m| m.title.as_str());
        info!("infrastructure mission done: {id} ({title})");
        let paid = if purse.paid.contains(&paid_key(id)) && !eco.purse.paid.contains(&paid_key(id))
        {
            m.map_or(0, |m| u64::from(m.coins))
        } else {
            0
        };
        infra.notice = Some((title.to_string(), paid, crate::town_missions::NOTICE_S));
    }
    if !changed {
        return;
    }
    let mut lines = Vec::new();
    let paying = purse != eco.purse;
    if paying {
        lines.push(StoredRecord::of(PURSE_KIND, PURSE_ID, PURSE_SCHEMA, &purse));
    }
    lines.push(StoredRecord::of(
        INFRA_MISSIONS_KIND,
        INFRA_MISSIONS_ID,
        INFRA_MISSIONS_SCHEMA,
        &*record,
    ));
    if save.store(&Author::Player(0), lines).is_some() {
        save.note_record_kinds(&[
            (INFRA_MISSIONS_KIND, INFRA_MISSIONS_SCHEMA),
            (PURSE_KIND, PURSE_SCHEMA),
        ]);
        if paying {
            info!(
                "infrastructure missions paid {coins}: purse {}",
                purse.coins
            );
            eco.purse = purse;
            eco.notice = Some((
                crate::ui_kit::tr_with("missions.coins", &[("count", &coins)]),
                crate::economy::NOTICE_S,
            ));
        }
    } else {
        warn!("infrastructure missions not saved: the save writer has failed");
    }
}

/// Load the tree, unless one is already given (a test's).
fn start(
    mut commands: Commands,
    given: Option<Res<InfraChain>>,
    recipes: Res<Recipes>,
    fauna: Res<FaunaConfig>,
    land: Res<HusbandryConfig>,
) {
    if given.is_none() {
        commands.insert_resource(InfraChain(load_infra_chain(&recipes, &fauna, &land)));
    }
}

pub struct InfraMissionsPlugin;

impl Plugin for InfraMissionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InfraMissions>()
            .init_resource::<TownHeard>()
            .add_systems(PreStartup, start)
            .add_systems(
                PostUpdate,
                count_infra
                    .after(crate::town_missions::count_town)
                    .run_if(crate::world_open),
            );
    }
}

#[cfg(test)]
mod tests;
