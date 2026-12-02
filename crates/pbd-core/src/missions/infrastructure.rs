//! The infrastructure tree (`infrastructure-missions`): a third chain, read
//! from `assets/config/infrastructure_missions.ron`, counted by the same
//! [`Progress::record`] into its own player record,
//! `infrastructure_missions`.
//!
//! - **It opens with the town tree's "A job from the board"** (design 1):
//!   the count that finishes `first-job` writes the record. Until then
//!   there is no record and no tab.
//! - **The roads moved here** (design 3): the town tree's `grinder`,
//!   `crush`, `mixer`, `gravel`, `mark`, `pave` and `join` are this tree's
//!   now, under the same ids. A world that did them in the town tree keeps
//!   them ([`migrate`], design 5), and their coins are paid under the town
//!   tree's key, so none is paid twice ([`paid_key`]).

use super::town::{TOWN_MISSIONS_KIND, TownRecord};
use super::{Chain, Progress};
use crate::building::site::SiteBody;
use crate::economy::coins::{Purse, Reason};

/// The record kind, its schema and its one id (the player's).
pub const INFRA_MISSIONS_KIND: &str = "infrastructure_missions";
pub const INFRA_MISSIONS_SCHEMA: u32 = 1;
pub const INFRA_MISSIONS_ID: u64 = 0;

/// The town tree's mission whose being done opens this tree.
pub const OPENED_BY: &str = "first-job";

/// The missions that moved from the town tree, under the same ids.
pub const MOVED: [&str; 7] = [
    "grinder", "crush", "mixer", "gravel", "mark", "pave", "join",
];

/// Whether the town tree's progress opens this tree.
pub fn opens(town: &Progress) -> bool {
    town.is_done(OPENED_BY)
}

/// The record a world gets when the tree opens on `day`: the moved missions
/// carried from the town record as they were there (done, or open with
/// their counts, names seen and the focus), the town record untouched.
pub fn migrate(town: &Progress, day: u64) -> TownRecord {
    let mut progress = Progress::default();
    for id in MOVED {
        if town.done.contains(id) {
            progress.done.insert(id.to_string());
        }
        if let Some(c) = town.counts.get(id) {
            progress.counts.insert(id.to_string(), c.clone());
        }
        if let Some(seen) = town.seen.get(id) {
            progress.seen.insert(id.to_string(), seen.clone());
        }
    }
    if let Some(f) = town.focus.as_deref().filter(|f| MOVED.contains(f)) {
        progress.focus = Some(f.to_string());
    }
    TownRecord {
        opened: day,
        progress,
    }
}

/// The key a mission's coins are paid under in the purse: a moved
/// mission's the town tree's, so a road paid before the move is never paid
/// again.
pub fn paid_key(id: &str) -> String {
    if MOVED.contains(&id) {
        format!("{TOWN_MISSIONS_KIND}:{id}")
    } else {
        format!("{INFRA_MISSIONS_KIND}:{id}")
    }
}

/// Pay `done`'s coins into `purse`, each mission once: the coins paid.
pub fn pay(chain: &Chain, done: &[String], purse: &mut Purse) -> u64 {
    let mut paid = 0;
    for id in done {
        let Some(m) = chain.get(id).filter(|m| m.coins > 0) else {
            continue;
        };
        if purse
            .pay_once(Reason::Mission, &paid_key(id), u64::from(m.coins))
            .is_some()
        {
            paid += u64::from(m.coins);
        }
    }
    paid
}

/// What a site's set-out counts for `site` (design 7): its preset's id, or
/// `custom` for the player's own plan.
pub fn site_name(body: &SiteBody) -> String {
    if let Some(w) = &body.wall {
        return w.preset.clone();
    }
    if let Some(w) = &body.well {
        return w.preset.clone();
    }
    if body.aqueduct.is_some() {
        return "aqueduct".into();
    }
    body.preset
        .as_ref()
        .map_or_else(|| "custom".into(), |(p, _)| p.clone())
}

/// What a finished site counts for `raise` (design 7): its name, once; a
/// town wall's by its line cells.
pub fn raised(body: &SiteBody) -> (String, u32) {
    let count = body
        .wall
        .as_ref()
        .map_or(1, |w| (w.ground.len() as u32).max(1));
    (site_name(body), count)
}

pub mod events;

#[cfg(test)]
mod tests;
