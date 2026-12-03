//! Each growth node's building on its plot (`town-growth` design 14.5): an
//! Assemble job taken sets out a building-planner construction site of the
//! node's preset on a plot the town plan gives it, and the player strikes it
//! piece by piece with the hammer or the mallet. A struck piece of a growth
//! site is paid by the node's bill, the town stash first and the pack after
//! ([`pbd_core::town_growth::tree::Growth::place_upto`]), and the last piece
//! finishes the node.
//!
//! A node built before sites (the board's PLACE row) gets its site set out
//! and every piece of it placed, so its building stands on its plot.

use super::tree::{line, stored, tree};
use crate::builds::{Builds, ground_layer};
use crate::construction::{Sites, chart_site, set_out};
use crate::saves::WorldSave;
use crate::towns::Towns;
use bevy::prelude::*;
use pbd_core::building::plan::Plan;
use pbd_core::building::site::{BILL_CEMENT, SiteBody, SiteChart, Size};
use pbd_core::building::{Piece, Shape};
use pbd_core::records::Author;
use pbd_core::town_growth::tree::{GrowthSite, Node, Service, TREE_KIND, TREE_SCHEMA};
use pbd_core::town_growth::{PlotKind, TownPlan};
use std::collections::{BTreeMap, BTreeSet};

/// The plot kind a node's building wants first.
pub fn plot_kind(service: Service) -> PlotKind {
    match service {
        Service::Home => PlotKind::House,
        Service::Water | Service::Bell | Service::School | Service::Wall => PlotKind::Civic,
        Service::Shelf | Service::Boats | Service::Inn | Service::Bread => PlotKind::Market,
        _ => PlotKind::Workshop,
    }
}

/// The plot cell a node's site goes on: the first cell of a growth-layout
/// plot (`by: None`) not yet used by another node, its own kind first,
/// then any kind but fields and pastures.
pub fn choose_plot(plan: &TownPlan, used: &BTreeSet<u32>, service: Service) -> Option<u32> {
    let free = |kind: Option<PlotKind>| {
        plan.plots
            .iter()
            .filter(|p| p.by.is_none())
            .filter(|p| match kind {
                Some(k) => p.kind == k,
                None => !matches!(p.kind, PlotKind::Field | PlotKind::Pasture),
            })
            .filter_map(|p| p.cells.first().map(|&c| c as u32))
            .find(|c| !used.contains(c))
    };
    free(Some(plot_kind(service))).or_else(|| free(None))
}

/// The site a node's preset sets out on `cell` at ground layer `base`.
pub fn site_body(
    node: &Node,
    presets: &pbd_core::building::presets::Presets,
    cell: u32,
    base: u16,
) -> Option<SiteBody> {
    let chart = SiteChart {
        origin: cell,
        turn: 0,
        base,
    };
    let mut body = SiteBody {
        name: format!("town_growth.node.{}", node.id),
        preset: None,
        plan: Plan::new(pbd_core::building::well::WELL_KIT),
        chart,
        marked: BTreeMap::new(),
        scaffold: Default::default(),
        cleared: false,
        wall: None,
        bill: BILL_CEMENT,
        well: None,
        aqueduct: None,
        yard: None,
        shipyard: None,
        hangar: None,
    };
    if let Some(w) = presets.wells.iter().find(|w| w.id == node.preset) {
        body.well = Some(pbd_core::building::well::WellPlan {
            preset: w.id.clone(),
            cell,
            ground: base,
        });
        return Some(body);
    }
    let preset = presets.presets.iter().find(|p| p.id == node.preset)?;
    body.plan = preset.plan(Size::Small);
    body.preset = Some((preset.id.clone(), Size::Small));
    Some(body)
}

/// The pieces of a site that count towards its node: all but furniture,
/// which is set by hand.
pub fn counted(charted: &[(pbd_core::building::plan::PlanPiece, Piece)]) -> Vec<&Piece> {
    charted
        .iter()
        .map(|(_, p)| p)
        .filter(|p| !matches!(p.shape, Shape::Furniture { .. }))
        .collect()
}

/// The town and node a construction site was set out for, if a growth
/// node's.
pub fn owner_of(save: &WorldSave, site: u64) -> Option<(u32, String)> {
    save.records.of_kind(TREE_KIND).find_map(|r| {
        let g: pbd_core::town_growth::tree::Growth = r.read()?;
        g.sites
            .iter()
            .find(|(_, s)| s.site == site)
            .map(|(node, _)| (r.id as u32, node.clone()))
    })
}

/// How many of a growth site's counted pieces stand, and how many it has.
pub fn site_progress(sites: &Sites, builds: &Builds, site: u64) -> Option<(u32, u32)> {
    let shown = sites.by_id.get(&site)?;
    let pieces = counted(&shown.charted);
    let standing = pieces
        .iter()
        .filter(|p| builds.pieces.contains_key(&p.id()))
        .count();
    Some((standing as u32, pieces.len() as u32))
}

/// Set out the site of every node in hand or built that has none yet, in
/// every town the world holds a growth record for. A built node's site is
/// set out with all its pieces placed (a node built before sites keeps its
/// building, now standing on its plot). Returns the sites set out.
pub fn set_out_sites(
    save: &mut WorldSave,
    towns: &Towns,
    builds: &mut Builds,
    presets: &pbd_core::building::presets::Presets,
    ground: impl Fn(u32) -> Option<u16>,
) -> Vec<u64> {
    let cfg = tree();
    let mut out = Vec::new();
    for held in &towns.held {
        let site = held.site.id;
        if save.records.get(TREE_KIND, u64::from(site)).is_none() {
            continue;
        }
        let Some(plan) = super::plan_of(save, site) else {
            continue;
        };
        let mut g = stored(save, site);
        let want: Vec<String> = cfg
            .nodes
            .iter()
            .filter(|n| g.now.as_deref() == Some(n.id.as_str()) || g.built.contains(&n.id))
            .filter(|n| !g.sites.contains_key(&n.id))
            .map(|n| n.id.clone())
            .collect();
        if want.is_empty() {
            continue;
        }
        let mut used: BTreeSet<u32> = g.sites.values().map(|s| s.cell).collect();
        let mut changed = false;
        for id in want {
            let Some(node) = cfg.node(&id) else { continue };
            let Some(cell) = choose_plot(&plan, &used, node.service) else {
                warn!("GROWTH town {site} has no plot left for {id}");
                continue;
            };
            let Some(base) = ground(cell) else { continue };
            let Some(body) = site_body(node, presets, cell, base) else {
                warn!("GROWTH no preset {} for {id}", node.preset);
                continue;
            };
            let Some(new) = set_out(save, &body) else {
                continue;
            };
            if g.built.contains(&id)
                && let Some((_, charted)) = chart_site(&body)
            {
                let pieces: Vec<Piece> = counted(&charted).into_iter().cloned().collect();
                builds.place(save, pieces);
            }
            info!("GROWTH town {site} set out {id} as site {new} at cell {cell}");
            used.insert(cell);
            g.sites.insert(id, GrowthSite { site: new, cell });
            out.push(new);
            changed = true;
        }
        if changed
            && save
                .store(&Author::Player(0), vec![line(site, &g)])
                .is_some()
        {
            save.note_record_kinds(&[(TREE_KIND, TREE_SCHEMA)]);
        }
    }
    out
}

/// The system: growth sites set out as soon as a node is taken (or a node
/// built before sites is met).
pub fn set_out_growth_sites(
    save: Option<ResMut<WorldSave>>,
    towns: Option<Res<Towns>>,
    builds: Option<ResMut<Builds>>,
    data: Option<Res<crate::construction::PlannerData>>,
    mut last: Local<Option<(u64, usize)>>,
) {
    let (Some(mut save), Some(towns), Some(mut builds), Some(data)) = (save, towns, builds, data)
    else {
        return;
    };
    // Only when a growth record or the towns changed.
    let stamp = (
        save.records
            .of_kind(TREE_KIND)
            .map(|r| r.body.len() as u64)
            .sum::<u64>(),
        towns.held.len(),
    );
    if *last == Some(stamp) {
        return;
    }
    *last = Some(stamp);
    set_out_sites(&mut save, &towns, &mut builds, &data.presets, ground_layer);
}
