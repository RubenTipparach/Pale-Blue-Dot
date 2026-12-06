//! Digging a block out and putting one back.
//!
//! The rules are the core's: [`pbd_core::aim::march`] finds what the eye ray
//! meets, [`pbd_core::edits::Edits`] is what the player changed, and
//! [`pbd_core::column::generate_edited`] is how a column carries it. What is
//! here is the three things the core cannot know - which cell a world point is
//! in, how to put the changed column back on the GPU, and where the save goes.
//!
//! The order of a frame's work is the one the rules demand: accept the edit,
//! write it durably, THEN show it. A block that vanished on screen and never
//! reached the disk is the failure `CLAUDE.md` names.

use bevy::prelude::*;
use pbd_app::drops::Drops;
use pbd_app::held::stroke::Meets;
use pbd_app::planet::Applied;
use pbd_app::planet::NearField;
use pbd_app::planet::surface_height;
use pbd_app::planet::{PlanetContact, PlanetFine, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_core::aim::{self, Sample};
use pbd_core::column;
use pbd_core::dig::{Digger, Refusal, Step};
use pbd_core::edits::Edit;
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Tool};
use pbd_core::locale::{tr, tr_with};
use pbd_core::terrain::Material;
use std::sync::Arc;

/// What the player's ray met, kept for the HUD and for the click that follows.
#[derive(Resource, Default)]
pub struct Aim {
    pub target: Option<aim::Target>,
}

/// A block, as the digging rule names it: its cell's stable ID and its layer.
pub type Block = (u32, usize);

/// The layer a tree being worked is named by in a [`Block`]: no layer, so
/// the cracks leave it alone (`tool-crafting` decision 3).
pub const TREE_LAYER: usize = usize::MAX;

/// What the player is told when a block will not break, if anything. A
/// worn-out tool goes to the pack (design 11, run 10), so "by hand" is only
/// ever said with nothing in hand.
fn refusal_line(why: Refusal) -> Option<pbd_core::locale::Localized> {
    match why {
        Refusal::NotByHand => Some(tr("digging.by_hand")),
        Refusal::TierTooLow(tier) => {
            Some(tr_with("digging.needs_pickaxe", &[("tier", &tier.name())]))
        }
        Refusal::NotADiggingTool | Refusal::NotABlock => None,
    }
}

/// The block being broken and how far along it is (`pbd_core::dig`), kept
/// between frames because breaking is a hold. The crack overlay reads
/// `progress`.
#[derive(Resource, Default)]
pub struct Mining {
    breaking: pbd_core::dig::Breaking<Block>,
    /// The last break time looked up: for which block, tool and fine set
    /// version. A lookup finds the record and may build its column, so it is
    /// done once per target rather than every frame of a hold.
    lookup: Option<(Block, Digger, u64, Result<f32, Refusal>)>,
    /// What the held button's stroke met last frame (`held-swing` decision
    /// 11): a block or tree that breaks, the air, or a refusal. Drawn only.
    meets: Meets,
    /// The tree the stroke is on, its cell key, kept through the pause
    /// after a log: each impact shakes it (`tree-punch-shake`). Drawn only.
    tree_worked: Option<u32>,
}

impl Mining {
    /// The block being broken and its progress, 0 to 1.
    pub fn progress(&self) -> Option<(Block, f32)> {
        self.breaking.progress()
    }

    /// How long `block` takes for `digger`, or why it does not break,
    /// remembered until either changes.
    fn secs(
        &mut self,
        block: Block,
        digger: Digger,
        fine: &PlanetFine,
        save: &WorldSave,
        dig: &pbd_core::dig::DigSettings,
    ) -> Result<f32, Refusal> {
        if let Some((b, d, v, secs)) = self.lookup
            && b == block
            && d == digger
            && v == fine.version
        {
            return secs;
        }
        let secs = material_of(fine, save, block)
            .ok_or(Refusal::NotABlock)
            .and_then(|material| dig.secs_by(material, digger));
        self.lookup = Some((block, digger, fine.version, secs));
        secs
    }
}

/// What a block is made of: its column's answer, or the column the edit path
/// would adopt for it off the tier's edge.
pub(super) fn material_of(
    fine: &PlanetFine,
    save: &WorldSave,
    (cell, layer): Block,
) -> Option<Material> {
    let record = record_of(fine, cell)?;
    match fine.set.columns.column(record) {
        Some(column) => Some(column.material(layer)),
        None => fine
            .set
            .adoptable(record, &save.edits)
            .map(|column| column.material(layer)),
    }
}

/// Whether ground dug at `block` is by the water, for bait (`dig-fixes` 2):
/// the core's one rule ([`pbd_core::gather::GatherSettings::by_water`]) over
/// the fine set's neighbour table and its columns. A record past the tier's
/// edge answers from the column the edit path would adopt for it, which
/// carries the river and the sea as the tier's do.
pub(super) fn by_water(
    fine: &PlanetFine,
    save: &WorldSave,
    gather: &pbd_core::gather::GatherSettings,
    (cell, layer): Block,
) -> bool {
    let Some(record) = record_of(fine, cell) else {
        return false;
    };
    let neighbours = &fine.set.finest_neighbors;
    let mut rim: Vec<(usize, Option<pbd_core::column::Column>)> = Vec::new();
    gather.by_water(
        record,
        layer,
        |r| {
            neighbours
                .get(r)
                .into_iter()
                .flatten()
                .filter(|&&n| n != u32::MAX)
                .map(|&n| n as usize)
                .collect::<Vec<_>>()
        },
        |r, l| {
            if let Some(column) = fine.set.columns.column(r) {
                return Some(column.material(l));
            }
            let at = match rim.iter().position(|(k, _)| *k == r) {
                Some(at) => at,
                None => {
                    rim.push((r, fine.set.adoptable(r, &save.edits)));
                    rim.len() - 1
                }
            };
            rim[at].1.as_ref().map(|column| column.material(l))
        },
    )
}

/// Whether a tree has been felled: the axe has taken all its logs.
pub(super) fn tree_felled(taken: u16, axe_logs: u16) -> bool {
    taken >= axe_logs
}

/// Whether the tree of `cell` (one that grows a tree) still stands: its
/// `tree` record has given fewer than `axe_logs`. What the rooted ground
/// and the ray's tree test both read (`dig-fixes` 1).
pub(super) fn tree_standing(save: &WorldSave, axe_logs: u16, cell: u32) -> bool {
    use pbd_core::gather::{TREE_KIND, TreeTaken};
    let taken = save
        .records
        .get(TREE_KIND, u64::from(cell))
        .and_then(|r| r.read::<TreeTaken>())
        .map_or(0, |t| t.logs);
    !tree_felled(taken, axe_logs)
}

/// Whether `block` is the ground a standing tree grows from: its cell grows a
/// tree the axe has not felled, and the block is the one the tree is rooted
/// in, the cell's generated top (the layer under its surface height), still
/// solid. That one block is not dug or tilled until the tree is cut down
/// (`tool-crafting` decision 3a); the rest of the column is ground like any
/// other (`tool-crafting`, "A standing tree holds only its own block").
pub(super) fn under_standing_tree(
    fine: &PlanetFine,
    save: &WorldSave,
    axe_logs: u16,
    (cell, layer): Block,
) -> bool {
    let Some(record) = record_of(fine, cell) else {
        return false;
    };
    let r = &fine.set.finest_records()[record];
    if !pbd_core::flora::grows_tree(
        &pbd_app::planet::terrain_config().trees,
        r.spare[0],
        r.metadata[1],
    ) {
        return false;
    }
    if !tree_standing(save, axe_logs, cell) {
        return false;
    }
    pbd_core::column::layer_at(r.direction_height[3] - 0.5) == Some(layer)
        && material_of(fine, save, (cell, layer))
            .is_some_and(|m| m != Material::Air && !m.is_water())
}

/// Which cell and layer a world point is in, and whether it is solid.
///
/// The walk is `PlanetContact`'s, which steps cell to cell across whichever
/// edge the ray falls outside of, so a march's samples cost a step from the
/// last rather than a search.
///
/// A finest record with no column answers from its own cap: solid below it.
/// That is the ground the heightfield draws there and exactly what the tier
/// would generate for it as rim, so the ray stops on the cap the player sees
/// and the edit adopts the column (`apply_edit`) instead of the click passing
/// into the hill as if it were sky.
pub(super) fn sample_at(fine: &PlanetFine, contact: &PlanetContact, point: Vec3) -> Option<Sample> {
    let direction = point.try_normalize()?;
    // Only while the contact and `PlanetFine` hold the same set: for the frame
    // between a set landing in one and the other, the index is the wrong set's.
    if !contact.serves(&fine.set) {
        return None;
    }
    let record = contact.finest_cell(direction)?;
    let altitude = point.length() - planet_radius();
    let layer = column::layer_at(altitude)?;
    let cell = fine.set.finest_records().get(record)?;
    let solid = match fine.set.columns.column(record) {
        Some(column) => column.solid(layer),
        None => column::layer_altitude(layer) + 0.5 < cell.direction_height[3],
    };
    Some(Sample {
        cell: cell.key(),
        layer,
        solid,
    })
}

/// What the eye ray meets at a sample: a light (a torch, a campfire, a
/// lantern) is walked through but stops the eye, so it is what is aimed at
/// and what the held button breaks (`cooking` design S9; owner, 2026-12-05:
/// "I also can't break firepit like I can with torch"). Nothing else changes:
/// the walker still passes through it (`Column::solid`).
pub(super) fn met_by_eye(mut sample: Sample, material: Option<Material>) -> Sample {
    if material.is_some_and(Material::is_lamp) {
        sample.solid = true;
    }
    sample
}

/// Why a point along the eye ray could not be sampled although it is inside
/// the ground: the finest level is not resident there at all. The march reads
/// air where the sampler answers nothing, so without this a click into a hill
/// the fine set has not reached looks exactly like a click at the sky. A
/// record with no column is not in this list: the sampler answers it from the
/// cap and the edit adopts the column.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unsampled {
    /// The point is under the heightfield surface but no finest record covers
    /// its direction: outside the resident fine set.
    OffTheFineSet { depth_m: f32 },
}

/// What kept `sample_at` from answering at `point`, if the point is inside
/// the ground and so should have had an answer.
fn why_unsampled(contact: &PlanetContact, point: Vec3) -> Option<Unsampled> {
    let direction = point.try_normalize()?;
    let depth_m = surface_height(direction) - (point.length() - planet_radius());
    if depth_m <= 0.0 {
        return None;
    }
    contact
        .finest_cell(direction)
        .is_none()
        .then_some(Unsampled::OffTheFineSet { depth_m })
}

/// The record index of a cell by its key. The march answers in keys because
/// that is what an edit is saved by; applying one needs the slot.
pub(super) fn record_of(fine: &PlanetFine, cell: u32) -> Option<usize> {
    fine.set.finest_index_of(cell)
}

/// What the player's hands do as part of an edit: a core rule's input
/// (`pbd_core::accept`), so a server settles them the same way.
pub use pbd_core::accept::Hands;

/// What a dug block yields: the core rule ([`pbd_core::accept::yield_of`])
/// over this world's terrain and edits.
pub(super) fn yield_of(save: &WorldSave, was: Material, cell: u32, layer: usize) -> Item {
    pbd_core::accept::yield_of(
        pbd_app::planet::terrain_config(),
        &save.edits,
        was,
        cell,
        layer,
    )
}

/// Everything one edit touches, which is what says these travel together: the
/// geometry, what the walker stands on, the save, the hands, and the world a
/// dug block floats in (`inventory-grid` decision 4).
/// A shorter argument list is the symptom; the reason is that an edit is a
/// transaction over exactly these.
pub struct Edited<'a> {
    pub fine: &'a mut PlanetFine,
    pub contact: &'a mut PlanetContact,
    pub save: &'a mut WorldSave,
    pub slots: &'a mut super::slots::Hotbar,
    pub drops: &'a mut Drops,
    /// The world's time, s: when a drop is made.
    pub now_s: f64,
}

/// A well's shaft layer struck with the mallet (`building-planner` design
/// 18): the block there dug out through the one edit path a dig takes, the
/// soil to the pack as a dig's is.
#[allow(clippy::too_many_arguments)]
pub fn dig_shafts(
    mut shafts: MessageReader<super::construction::DigShaft>,
    mut fine: ResMut<PlanetFine>,
    mut contact: ResMut<PlanetContact>,
    mut save: ResMut<WorldSave>,
    mut slots: ResMut<super::slots::Hotbar>,
    mut drops: ResMut<Drops>,
    sun: Res<pbd_app::sky::Sun>,
) {
    for shaft in shafts.read() {
        let taken = apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut save,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            Hands::Take,
            shaft.cell,
            usize::from(shaft.layer),
            Material::Air,
        );
        info!(
            "WELL dug cell {} layer {}: {taken:?}",
            shaft.cell, shaft.layer
        );
    }
}

/// Accept a dig or a place, and put the world back together.
///
/// Returns the material taken, if any. Everything it touches is what the
/// design named: the column, its own record, its neighbours' records (their
/// flanks are clipped against this column's air), the contact the walker
/// stands on, and the hotbar - which moves only if the save took the record,
/// so the world, the player and the disk agree or none of them moves.
pub fn apply_edit(
    world: &mut Edited,
    hands: Hands,
    cell: u32,
    layer: usize,
    material: Material,
) -> Option<Material> {
    let Edited {
        fine,
        contact,
        save,
        slots,
        drops,
        now_s,
    } = world;
    // Run 11's measurement: where an edit's time goes before the copy.
    let entered = std::time::Instant::now();
    if !pbd_core::accept::in_world(layer) {
        info!("edit refused: layer {layer} is bedrock or above the world");
        return None;
    }
    // The world is fully editable on foot, so an edit that finds no column
    // under a cell the march already resolved is a streaming failure and is
    // logged as one. The march only answers cells it sampled through a column,
    // so either of these is the set having changed under the click.
    let Some(record) = record_of(fine, cell) else {
        error!(
            "edit BLOCKED: cell {cell} is not in the resident fine set (version {}, {} columns)",
            fine.version,
            fine.set.columns.columns.len()
        );
        return None;
    };
    // A record past the tier's edge is given its column NOW rather than when
    // the next rebuild reaches it: generated solid with the save's edits, as
    // the rim is, and adopted below once the save has taken the edit.
    let adopting = match fine.set.columns.column(record) {
        Some(_) => None,
        None => fine.set.adoptable(record, &save.edits),
    };
    let Some(was) = adopting
        .as_ref()
        .or_else(|| fine.set.columns.column(record))
        .map(|column| column.material(layer))
    else {
        error!(
            "edit BLOCKED: cell {cell} has no column and none could be made (version {}, {} columns)",
            fine.version,
            fine.set.columns.columns.len()
        );
        return None;
    };
    // The decision is the core's (`pbd_core::accept::edit`), made on a COPY
    // of the hands: what the log records is the hotbar after the edit, and
    // what the player keeps is that same hotbar only if the record was taken.
    let lamp_in_column = adopting
        .as_ref()
        .or_else(|| fine.set.columns.column(record))
        .is_some_and(pbd_app::planet::column::has_lamp);
    let ask = pbd_core::accept::Ask {
        cell,
        layer,
        material,
        was,
        lamp_in_column,
        hands,
    };
    let taken = match pbd_core::accept::edit(ask, &slots.0, || yield_of(save, was, cell, layer)) {
        Ok(taken) => taken,
        Err(refused) => {
            use pbd_core::accept::Refused;
            match refused {
                Refused::OutOfWorld => {
                    info!("edit refused: layer {layer} is bedrock or above the world")
                }
                Refused::Unchanged => {
                    info!("edit refused: cell {cell} layer {layer} is already {material:?}")
                }
                Refused::LampTaken => info!("edit refused: cell {cell} already carries a lamp"),
                Refused::EmptySlot if hands == Hands::Spend => {
                    info!("edit refused: nothing in the selected slot to place")
                }
                Refused::EmptySlot => info!("edit refused: nothing in the selected slot to use"),
            }
            return None;
        }
    };
    // Adopting takes a slot, so a full tier refuses here, BEFORE the save:
    // an edit that saved and could not be shown is the worse failure. A
    // client's render tier, not the world, so not the core's to decide.
    if adopting.is_some()
        && fine.set.columns.columns.len() >= pbd_app::planet::column::COLUMN_CAPACITY as usize
    {
        error!("edit BLOCKED: cell {cell} needs a column and the tier is full");
        return None;
    }
    // A game that joined another's world sends what the player tried, and
    // shows it when the server's change comes back (`multiplayer` design 20,
    // first cut: no prediction yet, so a refusal has nothing to undo).
    if save.joined() {
        use pbd_core::net::protocol::Request;
        let layer16 = layer as u16;
        let request = match hands {
            Hands::Spend => Request::Place {
                cell,
                layer: layer16,
                slot: slots.0.selected() as u8,
            },
            Hands::Take | Hands::TakeFinds(_) if material == Material::Air => Request::Dig {
                cell,
                layer: layer16,
            },
            other => {
                info!("not sent to the host yet: {other:?} at cell {cell} layer {layer}");
                return None;
            }
        };
        if save.send_request(request) {
            info!("sent to the host: {request:?}");
        }
        return None;
    }
    // A chest broken (`storage-chests` design 4): what it holds floats out
    // at its cell, each stack on a line of its own, and its record is
    // written empty, before the dig's line drops the chest itself. First,
    // so the chest's own drop takes the next id after the spilled ones.
    // A hopper, a bin or a trap (`early-automation`) spills as a chest does.
    if pbd_app::automation::is_store(was) && material != was {
        let centre = fine
            .set
            .finest_records()
            .get(record)
            .map(|cell| Vec3::from_slice(&cell.direction_height[..3]))
            .and_then(Vec3::try_normalize)
            .map(|direction| {
                direction.as_dvec3().normalize()
                    * (f64::from(planet_radius()) + f64::from(column::layer_altitude(layer)) + 0.5)
            });
        let Some(centre) = centre else {
            error!("edit BLOCKED: chest at cell {cell} has no direction to spill at");
            return None;
        };
        match pbd_app::chests::spill(save, cell, layer as u16, centre, *now_s, &slots.0) {
            Some(spilled) => {
                if !spilled.is_empty() {
                    info!(
                        "CHEST_SPILL {} stacks from cell {cell} layer {layer}",
                        spilled.len()
                    );
                }
                drops.live.extend(spilled);
            }
            None => {
                error!("edit BLOCKED: the save did not accept the chest's spill at cell {cell}");
                return None;
            }
        }
    }
    let mut moved = taken.slots;
    let taken_floats = taken.floats;
    // What floats out does so at the cell's centre, and the magnet brings it
    // in (`inventory-grid` decision 4).
    let dropped = taken_floats.and_then(|item| {
        let direction = fine
            .set
            .finest_records()
            .get(record)
            .map(|cell| Vec3::from_slice(&cell.direction_height[..3]))
            .and_then(Vec3::try_normalize)?;
        // A till's seed comes up out of the soil, over the cell.
        let lift = if matches!(hands, Hands::Till(_)) {
            1.3
        } else {
            0.5
        };
        // The body's frame in f64 (`world-frames` 10.4).
        let centre = direction.as_dvec3().normalize()
            * (f64::from(planet_radius()) + f64::from(column::layer_altitude(layer)) + lift);
        Some(Drops::make(save, item, centre, *now_s))
    });
    // Whether what this replaces is something a player put there: its
    // removal is logged by author (the owner, 2026-11-16: "if an object a
    // user placed despawns, i need logs").
    let was_placed = !matches!(was, Material::Air)
        && !was.is_water()
        && save
            .edits
            .for_cell(cell)
            .iter()
            .any(|&(l, m)| usize::from(l) == layer && m == was);
    let edit = Edit {
        cell,
        layer: layer as u16,
        material,
    };
    // The server decides (`multiplayer` 4.2, design 18): in single player it
    // is in process and the save is its store, so this answers now and
    // journals the line the save always wrote. What it decides is what
    // happens; where it differs from the prediction above, its answer wins
    // and the difference is logged, for a playtest to find.
    let before_decide = entered.elapsed();
    let (sequenced, falls) = match save.decide_edit(edit, hands, &slots.0, dropped.as_ref()) {
        Ok(decided) => {
            if decided.slots != moved || decided.floats != taken_floats {
                warn!(
                    "SERVER_DISAGREES cell {cell} layer {layer} {material:?}: the server's hands \
                     differ from the prediction; the server's are kept"
                );
                moved = decided.slots;
            }
            (decided.sequenced, decided.falls)
        }
        Err(pbd_core::net::protocol::Refusal::NotSaved) => {
            // The durable path refused it, so the world must not change
            // either: an edit that shows and does not save is the worse of
            // the two.
            error!("edit BLOCKED: the save did not accept cell {cell} layer {layer} {material:?}");
            return None;
        }
        Err(refusal) => {
            warn!(
                "SERVER_DISAGREES cell {cell} layer {layer} {material:?}: refused as {refusal:?}"
            );
            return None;
        }
    };
    if was_placed {
        info!("REMOVED {was:?} at cell {cell} layer {layer} by the player, now {material:?}");
    }
    let decided = entered.elapsed();
    slots.0 = moved;
    drops.live.extend(dropped);
    let started = std::time::Instant::now();
    let mut set = (*fine.set).clone();
    let cloned = started.elapsed();
    // APPLY (`edit-pipeline` 5): the same call a world process's or a
    // server's edit takes, which does not know where the edit came from.
    // The column, its record and its neighbours', the water and the surface
    // (`FineSet::write_layer`, the one path a landing's replay takes too),
    // adopting the cell first if it was past the tier's edge (checked to fit
    // before the save took it). The surface matters as much as the runs:
    // repacking the runs and leaving the record's cap alone is the bug the
    // owner reported as broken geometry, "a meadow over the hole and a wall
    // across it".
    let applied = set.apply(sequenced.edit, &save.edits);
    if applied != Applied::Written {
        warn!("edit at cell {cell} layer {layer} applied as {applied:?}");
    }
    // The sand it let fall (`falling-sand`), through the same APPLY, before
    // the one relight below: it snaps to where it lands.
    for &fall in &falls {
        set.apply(fall, &save.edits);
    }
    if adopting.is_some() {
        info!("adopted cell {cell} into the tier ahead of the streaming");
    }
    debug!(
        "edit {} of region {:#x} applied: {applied:?}",
        sequenced.seq, sequenced.region
    );
    // The whole tier, at the measured six milliseconds. A block changes what
    // light reaches every cell it can be seen from, which is not a region this
    // code can name: a dug shaft lets daylight forty metres down, and a torch
    // lights round a corner. The reference runs a bounded incremental pass
    // because a full one costs it a second; ours costs six milliseconds, so it
    // buys the exactness instead. Then the sea's sheet over the tier, its
    // shade from the light just baked.
    let repacked = started.elapsed();
    // The relight goes to the async pool (`river-hitches` design 7: 52 to 64
    // ms of the main thread at the spawn), unless the edit adopted a column,
    // which changes the tier's shape: that one is relit here, at once.
    if adopting.is_some() {
        set.finish_edits();
    } else {
        set.finish_edits_later();
    }
    let relit = started.elapsed();
    let set = Arc::new(set);
    contact.set_fine(&set);
    let contacted = started.elapsed();
    // Behind `PBD_EDIT_COST`: it is one line per block edit, which is a wall
    // of text while a player holds the button, and it is exactly what you
    // want the moment an edit feels slow.
    if edit_cost_logged() {
        info!(
            "edit cost: ask {:.2} ms, decide {:.2} ms, clone {:.2} ms, repack+reconcile \
             {:.2} ms, relight {:.2} ms, contact {:.2} ms, total {:.2} ms",
            before_decide.as_secs_f64() * 1000.,
            (decided - before_decide).as_secs_f64() * 1000.,
            cloned.as_secs_f64() * 1000.,
            (repacked - cloned).as_secs_f64() * 1000.,
            (relit - repacked).as_secs_f64() * 1000.,
            (contacted - relit).as_secs_f64() * 1000.,
            entered.elapsed().as_secs_f64() * 1000.,
        );
    }
    fine.set = set;
    fine.version += 1;
    Some(was)
}

/// The tree being worked shakes on each impact of the stroke in hand, the
/// fist's or a tool's, one shake per impact (`tree-punch-shake`, "On the
/// stroke's impact"; `held-swing` decision 10): what is seen to land and
/// what moves agree. Drawn only: the impacts read the dig's beat, and no
/// rule reads the shake.
pub fn shake_on_impact(
    mut impacts: MessageReader<pbd_app::held::StrokeImpact>,
    mining: Res<Mining>,
    fine: Option<Res<PlanetFine>>,
    time: Res<Time>,
    shake: Option<ResMut<pbd_app::tree_shake::TreeShake>>,
    // The bark dust and leaves let go on each impact (`tree_fx`).
    (tools, fx): (
        Option<Res<pbd_app::fish::ToolSlot>>,
        Option<ResMut<pbd_app::tree_fx::TreeFxQueue>>,
    ),
) {
    let landed = impacts.read().filter(|i| i.meets == Meets::Breaks).count();
    let (Some(tree), Some(fine), Some(mut shake)) = (mining.tree_worked, fine, shake) else {
        return;
    };
    if landed == 0 {
        return;
    }
    if let Some(id) = pbd_app::tree_shake::tree_id(&fine, tree) {
        let now = time.elapsed_secs();
        shake.hit(tree, id, now);
        if let Some(mut fx) = fx {
            let by_axe = tools
                .as_deref()
                .is_some_and(|t| matches!(t.digging(), Some((Tool::Axe, _))));
            fx.0.push(pbd_app::tree_fx::TreeFxEvent::Hit { cell: tree, by_axe });
        }
        debug!("TREE_SHAKE hit tree {id} at cell {tree}, {now:.3} s");
    }
}

/// The in-process server carves its columns with the tier's own worms
/// (`multiplayer` design 18), so the cell it decides on is the cell the
/// player sees. Without touching the save's change ticks: nothing about the
/// world changed.
pub fn server_worms(
    columns: Option<Res<pbd_app::config::ColumnSettings>>,
    mut save: ResMut<WorldSave>,
) {
    if let Some(columns) = columns {
        save.bypass_change_detection().set_worms(columns.worms());
    }
}

/// A worm region being gathered off the frame for the in-process server:
/// its centre, the field it was gathered with, and the task.
type WormRegionTask = bevy::tasks::Task<(Vec3, pbd_core::worms::WormField, pbd_core::worms::Worms)>;

/// Keep the in-process server's worm region round the walker, gathered on
/// the async pool (survival run 11: the server gathered the worms for each
/// dug column on the frame, 7-8 ms of a dig's 15). When the walker leaves
/// the region's middle, the next is gathered round it and handed over when
/// it lands; until then a column is carved by its own gather, as before.
pub fn warm_server_worms(
    mut save: ResMut<WorldSave>,
    walkers: Query<&avian3d::prelude::Position, With<pbd_app::walking::Walker>>,
    space: pbd_app::SimSpace,
    mut pending: Local<Option<WormRegionTask>>,
) {
    use bevy::tasks::{AsyncComputeTaskPool, block_on, futures_lite::future};
    if let Some(task) = pending.as_mut() {
        if let Some((centre, field, worms)) = block_on(future::poll_once(task)) {
            *pending = None;
            if save
                .bypass_change_detection()
                .set_worm_region(centre, &field, worms)
            {
                debug!("server worm region gathered round {centre}");
            }
        }
        return;
    }
    let Ok(position) = walkers.single() else {
        return;
    };
    let direction = space
        .origin()
        .to_world(position.0)
        .pos
        .normalize_or_zero()
        .as_vec3();
    if direction == Vec3::ZERO || save.worm_region_near(direction) {
        return;
    }
    let field = save.worm_field();
    *pending = Some(AsyncComputeTaskPool::get().spawn(async move {
        let worms = pbd_core::worms::gather(
            &field,
            pbd_app::planet::terrain_config(),
            direction,
            pbd_server::WORM_REGION_M,
        );
        (direction, field, worms)
    }));
}

/// Whether the edit's cost lines are logged (`PBD_EDIT_COST=1`, a
/// measurement instrument: `debug!` is compiled out of the fast build).
fn edit_cost_logged() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PBD_EDIT_COST").is_some())
}

/// The eye ray, the click, and the two verbs.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn dig_and_place(
    (cameras, frame, _shake, planner_lift): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
        // The worked tree's shake (`tree-punch-shake`); drawn only.
        Option<ResMut<pbd_app::tree_shake::TreeShake>>,
        // The road planner's lifted view (`townsfolk` design 42n).
        Option<Res<pbd_app::roads::planner::PlannerLift>>,
    ),
    buttons: Res<ButtonInput<MouseButton>>,
    mut fine: ResMut<PlanetFine>,
    mut contact: ResMut<PlanetContact>,
    mut edits: ResMut<WorldSave>,
    mut slots: ResMut<super::slots::Hotbar>,
    mut aimed: ResMut<Aim>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    near: Res<NearField>,
    tools: Res<pbd_app::fish::ToolSlot>,
    fishery: Option<Res<pbd_app::fish::Fishery>>,
    (mut mining, dig, time, swinging, mut drops, sun, mut ground): (
        ResMut<Mining>,
        Res<pbd_app::config::DigConfig>,
        Res<Time>,
        Option<ResMut<pbd_app::held::Swinging>>,
        ResMut<Drops>,
        Res<pbd_app::sky::Sun>,
        // Absent in a still capture, which has no husbandry.
        Option<ResMut<pbd_app::husbandry::AimedGround>>,
    ),
    (mut note, farm, mut gained, mut planted, gather, effects, mut did, mut lift): (
        ResMut<super::farm::FarmNote>,
        Res<pbd_app::config::FarmConfig>,
        MessageWriter<pbd_app::hotbar::Gained>,
        MessageWriter<pbd_app::hotbar::Planted>,
        Res<pbd_app::config::GatherConfig>,
        Option<Res<pbd_app::kitchen::MealEffects>>,
        MessageWriter<pbd_app::missions::Did>,
        Option<ResMut<pbd_app::walking::Lift>>,
    ),
    // The fell's dust and leaves (`tree_fx`); and whether the tool in hand
    // is broken, which digs as bare hands (`survival-mode` design 11).
    (mut tree_fx, broken, claim, fire, (saplings, regrow)): (
        Option<ResMut<pbd_app::tree_fx::TreeFxQueue>>,
        Option<Res<pbd_app::survival::HeldBroken>>,
        // A click that is a strike's (`survival-mode` combat C1).
        Option<Res<pbd_app::combat::CombatClaim>>,
        // A burnt tree's snag, chopped for charcoal (`wildfire` design 8).
        (
            Option<Res<pbd_app::wildfire::FireNow>>,
            Option<Res<pbd_app::wildfire::FireRules>>,
        ),
        // What a felled tree drops, and how a sapling grows (`tree-saplings`);
        // how planted plants grow (`regrow-everything`).
        (
            Option<Res<pbd_app::config::SaplingConfig>>,
            Option<Res<pbd_app::config::RegrowConfig>>,
        ),
    ),
    // A shipyard's dig pieces (`vehicle-yards` design 10).
    (yard_sites, mut yard_builds, ship_claim, rail_claim): (
        Option<Res<pbd_app::construction::Sites>>,
        Option<ResMut<pbd_app::builds::Builds>>,
        // The ray is on a laid ship (`vehicle-yards` design 14): its own.
        Option<Res<super::ship_breaking::ShipClaim>>,
        // The ray is on a rail car, or on track with track in hand
        // (`land-transport` design 16 and 19): the railway's.
        Option<Res<pbd_app::rail::RailClaim>>,
    ),
) {
    let broken = broken.is_some_and(|b| b.0);
    let regrow_settings = regrow.as_deref().map_or_else(Default::default, |r| r.0);
    if let Some(ground) = ground.as_mut() {
        ground.0 = None;
    }
    let dt = time.delta_secs();
    let between = dig.0.between_s;
    // A click that is a strike's digs nothing, and the strike draws its
    // own stroke (`survival-mode` combat C1).
    if claim.is_some_and(|c| c.0)
        || ship_claim.is_some_and(|c| c.0)
        || rail_claim.is_some_and(|c| c.0)
    {
        aimed.target = None;
        mining.breaking.step(dt, false, None, between);
        return;
    }
    // Which hand works the ground (`dual-wield` design 1 and 2): the left
    // button a tool picked on the hotbar, the right button the tool slot's
    // tool.
    let hands = tools.hands(Some(&*slots));
    let hand = hands.working(
        buttons.pressed(MouseButton::Left),
        buttons.pressed(MouseButton::Right),
    );
    let button = match hand {
        pbd_core::inventory::Hand::Left => MouseButton::Left,
        pbd_core::inventory::Hand::Right => MouseButton::Right,
    };
    // The walker has the pointer, and a digger is in hand (bare hands or a
    // digging tool; the rod casts).
    let captured = walking
        .as_deref()
        .is_some_and(|readout| readout.active && readout.captured);
    let a_digger = hands.bare(hand) || broken || hands.digging(hand, &tools.0).is_some();
    // The tool in hand strokes on the dig's beat (`held-swing` decision 5):
    // last frame's answer, a frame behind, which nobody can see. While a
    // block breaks, its time and how far in; in the pause after it, on
    // past the break. Held on anything else, it swings on a free beat with
    // what the click meets (decision 11).
    if let Some(mut swinging) = swinging {
        use pbd_app::held::stroke::DigBeat;
        let was = swinging.0;
        let beat = match mining.breaking.timing() {
            Some((break_s, elapsed_s)) => DigBeat {
                working: true,
                meets: Meets::Breaks,
                break_s,
                between_s: between,
                local_s: elapsed_s,
            },
            None if was.working
                && was.meets == Meets::Breaks
                && mining.breaking.pause_left() > 0.0 =>
            {
                DigBeat {
                    local_s: was.break_s + (between - mining.breaking.pause_left()).max(0.0),
                    ..was
                }
            }
            None if captured
                && a_digger
                && buttons.pressed(button)
                && mining.meets != Meets::Breaks =>
            {
                DigBeat {
                    working: true,
                    meets: mining.meets,
                    ..DigBeat::default()
                }
            }
            None => DigBeat::default(),
        };
        if was != beat {
            swinging.0 = beat;
        }
    }
    // The tree the stroke is on is kept through the pause after a log, so
    // the impact on the break shakes it.
    if mining.breaking.pause_left() <= 0.0 {
        mining.tree_worked = None;
    }
    mining.meets = Meets::Air;
    let Some((transform, _)) = cameras.iter().find(|(_, camera)| camera.is_active) else {
        mining.breaking.step(dt, false, None, between);
        return;
    };
    // Only on foot, and only while the walker has the pointer. A ship's guns
    // are not a shovel, and a click that is really "give me the mouse back"
    // is not a dig: Bevy's UI does not consume the raw button, so without the
    // capture test a click on a menu row swings the shovel through the button
    // at whatever is behind it.
    if !captured {
        aimed.target = None;
        mining.breaking.step(dt, false, None, between);
        return;
    }
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let look = transform.forward().as_vec3();
    // The march reads "nothing" as air. Remember the first point it read that
    // way INSIDE the ground, because a click that lands there is a click the
    // world should have answered.
    let mut unsampled = None;
    let mut solid_m: Option<f32> = None;
    // From the road planner's lifted eye the ray reaches the ground the
    // view shows, and only aims: nothing is dug from up there.
    let lifted = planner_lift.as_deref().is_some_and(|l| l.lifted());
    let reach = if lifted {
        pbd_app::roads::planner::LIFTED_REACH_M
    } else {
        aim::REACH_M
    };
    let target = aim::march_to(eye, look, reach, |point| {
        let sample = sample_at(&fine, &contact, point)
            .map(|s| met_by_eye(s, material_of(&fine, &edits, (s.cell, s.layer))));
        if sample.is_none() && unsampled.is_none() {
            unsampled = why_unsampled(&contact, point);
        }
        if solid_m.is_none() && sample.is_some_and(|s| s.solid) {
            solid_m = Some(point.distance(eye));
        }
        sample
    });
    // An empty bucket over open water with no ground in reach (a bank above
    // the sea, run 5): the ray stops at the water, as the bucket's own march
    // below does, so the click has a target and the bucket fills.
    // An empty watering can fills at water as the bucket does (`crop-water`
    // design 12).
    let empty_bucket = pbd_core::farming::water::Vessel::in_item(slots.held().map(|s| s.item))
        .is_some_and(|(_, fill)| fill == pbd_core::farming::water::Fill::Empty);
    let target = match target {
        None if empty_bucket => aim::march_to(eye, look, reach, |point| {
            sample_at(&fine, &contact, point).map(|mut s| {
                if material_of(&fine, &edits, (s.cell, s.layer)) == Some(Material::Water) {
                    s.solid = true;
                }
                s
            })
        }),
        found => found,
    };
    aimed.target = target;
    if lifted {
        if let Some(ground) = ground.as_mut() {
            ground.0 = target.map(|t| eye + look * t.distance);
        }
        aimed.target = None;
        mining.breaking.step(dt, false, None, between);
        return;
    }
    // What breaks: bare hands dig soft ground (`tool-crafting` decision 1),
    // a tool at its tier; the rod nothing.
    let digger = if hands.bare(hand) || broken {
        Some(Digger::Hands)
    } else {
        hands
            .digging(hand, &tools.0)
            .map(|(tool, tier)| Digger::Tool(tool, tier))
    };
    // A tree's trunk nearer than the ground is worked for a log (decision 3).
    if buttons.pressed(button)
        && digger.is_some()
        && let Some(tree) = tree_or_snag_on_ray(
            &fine,
            eye,
            look,
            solid_m.unwrap_or(aim::REACH_M),
            |cell| {
                planted_tree_stands(
                    &edits,
                    regrow_settings,
                    sun.clock.seconds,
                    gather.0.axe_logs,
                    cell,
                ) || tree_standing(&edits, gather.0.axe_logs, cell)
            },
            |cell| is_snag(fire.0.as_deref(), cell),
            |cell| {
                planted_tree_stands(
                    &edits,
                    regrow_settings,
                    sun.clock.seconds,
                    gather.0.axe_logs,
                    cell,
                )
            },
        )
    {
        let by_axe = matches!(digger, Some(Digger::Tool(Tool::Axe, _)));
        let wood = dig.0.wood.axe;
        let secs = match digger {
            Some(Digger::Tool(Tool::Axe, tier)) => {
                wood / dig.0.tier_speeds[usize::from(tier.digit())]
            }
            _ => wood / dig.0.hand_log_speed,
        };
        let step = mining
            .breaking
            .step(dt, true, Some(((tree, TREE_LAYER), secs)), between);
        // The stroke's impacts shake it (`shake_on_impact`).
        mining.meets = Meets::Breaks;
        mining.tree_worked = Some(tree);
        if let Step::Broken(_) = step
            && is_snag(fire.0.as_deref(), tree)
            && let Some(rules) = fire.1.as_deref()
        {
            if let Some((good, count)) = pbd_app::wildfire::take_snag(
                &rules.0,
                &mut edits,
                &mut slots.0,
                tree,
                sun.clock.seconds,
                gather.0.axe_logs,
            ) {
                gained.write(pbd_app::hotbar::Gained {
                    item: Item::Good(good),
                    count,
                    how: pbd_app::hotbar::How::Found,
                });
                did.write(pbd_app::missions::Did::new(
                    pbd_core::missions::Kind::Fell,
                    "tree",
                    1,
                ));
                if let Some(fx) = tree_fx.as_deref_mut() {
                    fx.0.push(pbd_app::tree_fx::TreeFxEvent::Felled { cell: tree });
                }
            } else {
                note.say(time.elapsed_secs(), tr("farm.no_room"));
            }
        } else if let Step::Broken(_) = step
            && planted_tree_stands(
                &edits,
                regrow_settings,
                sun.clock.seconds,
                gather.0.axe_logs,
                tree,
            )
        {
            take_planted_log(
                &mut edits,
                &mut slots,
                &gather,
                tree,
                by_axe,
                &mut note,
                time.elapsed_secs(),
                (&mut gained, &mut did),
                tree_fx.as_deref_mut(),
                saplings.as_deref(),
            );
        } else if let Step::Broken(_) = step {
            let species = species_of(&fine, tree);
            take_log(
                &mut edits,
                &mut slots,
                &gather,
                tree,
                by_axe,
                &mut note,
                time.elapsed_secs(),
                &mut gained,
                &mut did,
                tree_fx.as_deref_mut(),
                saplings.as_deref(),
                species.map(|s| (s, regrow_settings)),
            );
        }
        return;
    }
    // Where the ray met the ground, for a fence piece's edge
    // (`animal-husbandry` S12).
    if let Some(ground) = ground.as_mut() {
        ground.0 = target.map(|t| eye + look * t.distance);
    }
    let clicked =
        buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right);
    let Some(target) = target else {
        mining.breaking.step(dt, false, None, between);
        if clicked && let Some(why) = unsampled {
            error!(
                "edit BLOCKED: the eye ray entered ground the world cannot answer for: {why:?}; \
                 {}",
                near.line()
            );
        }
        return;
    };

    // The working hand's button is its tool's, and breaking is a HOLD: the
    // block goes when the button has been down on it for its break time
    // (`pbd_core::dig`). A rod casts rather than digs, and the fishing system
    // has that button; bare hands break nothing (`inventory-grid` decision
    // 8); every other tool digs, the right one fastest.
    let block = (target.dig.cell, target.dig.layer);
    let rooted = under_standing_tree(&fine, &edits, gather.0.axe_logs, block);
    if rooted && buttons.just_pressed(button) && digger.is_some() {
        note.say(time.elapsed_secs(), tr("farm.tree_first"));
    }
    // Town land (`town-growth` design 13): no digging outside the
    // player's own plot; said once, on the press.
    let town = !pbd_app::town_growth::land_of(&edits, block.0).allows();
    if town && !rooted && buttons.just_pressed(button) && digger.is_some() {
        note.say(time.elapsed_secs(), tr("digging.town_land"));
    }
    let rooted = rooted || town;
    // A shipyard's stages (`vehicle-yards` design 10): a dig piece the
    // stages hold back (the seaward bank before the gate) is not dug; said
    // once, on the press.
    let yard_held =
        yard_sites
            .as_deref()
            .zip(yard_builds.as_deref())
            .and_then(|(sites, builds)| {
                pbd_app::construction::yard_dig_refused(
                    sites,
                    &builds.pieces,
                    block.0,
                    block.1 as u16,
                )
            });
    if let Some(why) = yard_held
        && !rooted
        && buttons.just_pressed(button)
        && digger.is_some()
    {
        note.say(time.elapsed_secs(), why.text());
    }
    let rooted = rooted || yard_held.is_some();
    let held = buttons.pressed(button) && digger.is_some() && !rooted;
    let secs = match digger {
        // Keen (`cooking` design S5): a break takes its time over the
        // effect's strength while it runs.
        Some(digger) if held => mining
            .secs(block, digger, &fine, &edits, &dig.0)
            .map(|secs| secs / effects.as_deref().map_or(1.0, |e| e.keen)),
        _ => Err(Refusal::NotABlock),
    };
    // Say once, on the press, why a block will not break.
    if buttons.just_pressed(button)
        && let Err(why) = secs
        && let Some(line) = refusal_line(why)
    {
        note.say(time.elapsed_secs(), line);
    }
    // What the stroke meets (`held-swing` decision 11): a block under a
    // standing tree, or one too hard for the digger, is a thud; a cell
    // that is not a block (water) is the air.
    mining.meets = match secs {
        _ if rooted => Meets::Refused,
        Ok(_) => Meets::Breaks,
        Err(Refusal::NotByHand | Refusal::TierTooLow(_)) => Meets::Refused,
        Err(Refusal::NotADiggingTool | Refusal::NotABlock) => Meets::Air,
    };
    let secs = secs.ok();
    let step = mining
        .breaking
        .step(dt, held, secs.map(|secs| (block, secs)), between);
    if let Step::Broken((cell, layer)) = step {
        let wall_s = time.elapsed_secs();
        // Run 11's measurement: the finds before the edit, the edit, after.
        let dig_started = std::time::Instant::now();
        let was = material_of(&fine, &edits, (cell, layer));
        // A station with work in it is not broken (decision 7): nothing in a
        // queue is lost to a pick.
        if let Some(row) = was.and_then(pbd_core::station::station_of)
            && super::farm::station_state(&edits, cell, layer as u16, row).busy()
        {
            note.say(
                wall_s,
                tr_with("digging.empty_first", &[("station", &row.name())]),
            );
            return;
        }
        // Dug grass turns up a seed, one cell in a few (decision 14); or
        // grass seed, or where ferns grow a frond (`regrow-everything` 5).
        let seed = was
            .filter(|m| pbd_core::farming::sprouts_seed(*m))
            .and_then(|_| {
                let place = super::farm::place_at(&fine, cell, layer);
                let climate = place.and_then(|p| p.biome);
                let crop_seed = place.and_then(|p| farm.0.grass_seed(cell, p));
                crop_seed.or_else(|| {
                    let ferns = super::farm::biome_at_cell(&fine, cell, layer)
                        .is_some_and(|b| pbd_core::flora::BIOME_FLORA[b as usize].fern > 0.0);
                    regrow_settings.dug_grass(cell, climate, ferns)
                })
            });
        // And tier 0 (`tool-crafting` decision 2): fibre from grass, loose
        // stone from earth, never from a block a player placed.
        let placed = was.is_some_and(|m| {
            edits
                .edits
                .for_cell(cell)
                .iter()
                .any(|&(l, e)| usize::from(l) == layer && e == m)
        });
        let find = was.and_then(|m| gather.0.find(m, cell, layer as u16, placed));
        // Bait worms out of earth by a river or the sea (`starter-missions`
        // G1, `dig-fixes` 2).
        let bait = was.filter(|_| !placed).and_then(|m| {
            // Any earth, by the water or not (owner, 2026-11-19: "make bait
            // show up in all dirt blocks", "1 in 5 dirt blocks have worm").
            gather.0.bait(m, cell, layer as u16, placed, true)
        });
        // What an ore cell gives when it is not a block (coal): counted as
        // gathered at the cut, as a dug block is (`mission-playthrough` 3.1).
        let ore_good = was
            .filter(|m| *m == Material::Ore)
            .map(|m| yield_of(&edits, m, cell, layer))
            .and_then(|item| match item {
                Item::Good(good) => Some(good),
                _ => None,
            });
        let hands = if seed.is_none() && find.is_none() && bait.is_none() {
            Hands::Take
        } else {
            Hands::TakeFinds([
                seed.map(Item::Good),
                find.map(Item::Good),
                bait.map(Item::Good),
            ])
        };
        let found = dig_started.elapsed();
        let applied = apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            hands,
            cell,
            layer,
            Material::Air,
        );
        let edited = dig_started.elapsed();
        if edit_cost_logged() {
            info!(
                "dig cost: finds {:.2} ms, edit {:.2} ms",
                found.as_secs_f64() * 1000.,
                (edited - found).as_secs_f64() * 1000.
            );
        }
        if let Some(taken) = applied {
            for good in [seed, find, bait].into_iter().flatten() {
                gained.write(pbd_app::hotbar::Gained {
                    item: Item::Good(good),
                    count: 1,
                    how: pbd_app::hotbar::How::Found,
                });
            }
            if taken == Material::Tilled {
                super::farm::uproot(&mut edits, &slots.0, cell);
            }
            // A shipyard's dig piece dug: its record after the dig's
            // (`vehicle-yards` design 10).
            if let (Some(sites), Some(builds)) = (yard_sites.as_deref(), yard_builds.as_deref_mut())
            {
                pbd_app::construction::record_yard_dig(
                    &mut edits,
                    builds,
                    sites,
                    cell,
                    layer as u16,
                    &slots.0,
                );
            }
            // What the starter missions count: a block dug (`gather`).
            did.write(pbd_app::missions::Did::block(
                pbd_core::missions::Kind::Gather,
                taken,
            ));
            if let Some(good) = ore_good {
                did.write(pbd_app::missions::Did::new(
                    pbd_core::missions::Kind::Gather,
                    good.code(),
                    1,
                ));
            }
            info!(
                "dug {taken:?} from cell {cell} layer {layer} with the {} in {:.2} s, \
                 fine set version {}",
                match digger {
                    Some(Digger::Tool(tool, tier)) => pbd_core::inventory::tool_title(tool, tier),
                    _ => pbd_core::locale::tr("equipment.bare"),
                },
                secs.unwrap_or(0.0),
                fine.version
            );
        }
        return;
    }
    if held {
        return;
    }

    // The left hand places what the hotbar holds (`dual-wield`, owner
    // 2026-11-29). With a line out, it places nothing. This
    // runs before the fishing system, so it sees the line as it was when the
    // button went down.
    let line_out = fishery.is_some_and(|f| f.line.phase != pbd_core::fishing::Phase::Ready);
    if buttons.just_pressed(MouseButton::Right) && !line_out {
        let Some(place) = target.place else {
            info!("PLACE refused: no air along the ray to place into");
            return;
        };
        let wall_s = time.elapsed_secs();
        // A seed is planted on the tilled soil the ray meets
        // (`farming-and-smelting` decision 3).
        if let Some(Item::Good(seed)) = slots.held().map(|stack| stack.item)
            && pbd_core::farming::Crop::of_seed(seed).is_some()
        {
            super::farm::plant(
                &mut Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut edits,
                    slots: &mut slots,
                    drops: &mut drops,
                    now_s: sun.clock.seconds,
                },
                target.dig.cell,
                target.dig.layer,
                seed,
                &mut note,
                wall_s,
                &mut planted,
            );
            return;
        }
        // A propagule is planted on the open ground the ray meets
        // (`regrow-everything` design 7).
        if let Some(Item::Good(good)) = slots.held().map(|stack| stack.item)
            && pbd_core::regrow::Plant::of_good(good).is_some()
        {
            plant_propagule(
                &fine,
                &mut edits,
                &mut slots,
                (target.dig.cell, target.dig.layer),
                gather.0.axe_logs,
                sun.clock.seconds,
                &mut note,
                wall_s,
            );
            return;
        }
        // A sapling is planted on the ground of a felled tree the ray meets
        // (`tree-saplings` design 3).
        if let Some(Item::Good(good)) = slots.held().map(|stack| stack.item)
            && good == Good::SAPLING
        {
            plant_sapling(
                &mut edits,
                &mut slots,
                (target.dig.cell, target.dig.layer),
                gather.0.axe_logs,
                sun.clock.seconds,
                &mut note,
                wall_s,
            );
            return;
        }
        // The wooden bucket (`water-flow` E11): an empty one takes the
        // source the eye meets, a full one pours where a block would go.
        // The watering can (`crop-water` design 12) fills as the bucket
        // does, from fresh water only, and never pours.
        if let Some((vessel, fill)) =
            pbd_core::farming::water::Vessel::in_item(slots.held().map(|stack| stack.item))
        {
            use pbd_core::farming::water::{Fill, Unswapped};
            let full = fill != Fill::Empty;
            // A full can never pours: nothing is marched or changed.
            if vessel.swap(fill, false) == Err(Unswapped::NeverPours) {
                info!("PLACE refused: a watering can never pours");
                return;
            }
            // Where the empty bucket meets the water, for its salt
            // (`survival-mode` design 15): the sea's fills a sea bucket.
            let mut met: Option<Vec3> = None;
            let at = if full {
                Some((place.cell, place.layer))
            } else {
                // The ray stops at water for a bucket, as it does not for a
                // hand: the first source along it.
                aim::march(eye, look, |point| {
                    sample_at(&fine, &contact, point).map(|mut s| {
                        if material_of(&fine, &edits, (s.cell, s.layer)) == Some(Material::Water) {
                            s.solid = true;
                        }
                        s
                    })
                })
                .map(|t| {
                    met = Some(eye + look * t.distance);
                    (t.dig.cell, t.dig.layer)
                })
            };
            let Some((cell, layer)) = at else {
                info!("PLACE refused: the bucket found no water or cell along the ray");
                return;
            };
            let Some(now) = material_of(&fine, &edits, (cell, layer))
                .and_then(|was| pbd_core::liquid::bucket(full, was))
            else {
                info!("PLACE refused: the bucket has nothing to take or nowhere to pour");
                return;
            };
            let sea = met.is_some_and(|p| {
                pbd_app::survival::water_source_in(&edits, p, p.length() - planet_radius())
                    == pbd_core::survival::WaterSource::Sea
            });
            let swapped = match vessel.swap(fill, sea) {
                Ok(swapped) => swapped,
                // A can at the sea: refused plainly, the sea keeps its water.
                Err(Unswapped::SaltWater) => {
                    note.say(time.elapsed_secs(), tr("farm.salt_water"));
                    info!("PLACE refused: a watering can takes no salt water");
                    return;
                }
                Err(Unswapped::NeverPours) => return,
            };
            let poured = full;
            let salt_poured = fill == Fill::Sea;
            if apply_edit(
                &mut Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut edits,
                    slots: &mut slots,
                    drops: &mut drops,
                    now_s: sun.clock.seconds,
                },
                Hands::Swap(Item::Good(swapped)),
                cell,
                layer,
                now,
            )
            .is_some()
            {
                // The bucket swapped is full or empty: its fill starts over
                // (`crop-watering` 2).
                pbd_app::survival::places::reset_bucket(&mut edits, &slots.0);
                info!(
                    "{} cell {cell} layer {layer} with the bucket",
                    if full {
                        "poured into"
                    } else {
                        "took water from"
                    }
                );
                // Sea water poured stays salt, wherever it is poured
                // (`survival-mode` design 15).
                if salt_poured {
                    let at = eye + look * (target.distance - 0.3).max(0.0);
                    pbd_app::survival::places::note_salt_pour(
                        &mut edits,
                        (cell, layer as u16),
                        pbd_core::world_frame::WorldPos::new(
                            pbd_app::sim_origin::HOME,
                            at.as_dvec3(),
                        ),
                    );
                }
                if poured {
                    did.write(pbd_app::missions::Did::new(
                        pbd_core::missions::Kind::Pour,
                        "water",
                        1,
                    ));
                }
            }
            return;
        }
        let Some(Item::Block(material)) = slots.held().map(|stack| stack.item) else {
            info!("PLACE refused: the selected slot holds no block");
            return;
        };
        // Aimed at a chest or a workbench, or at the ground round one inside
        // its hex: the block goes on the ground the ray meets past it, or the
        // free cell beside it nearest that (`station-models` design 7).
        let place = match place_past_station(&fine, &contact, &edits, eye, look, reach, &target) {
            None => place,
            Some(Some(beside)) => {
                info!(
                    "PLACE past the {:?} in cell {}: cell {} layer {}",
                    material_of(&fine, &edits, (target.dig.cell, target.dig.layer)),
                    target.dig.cell,
                    beside.cell,
                    beside.layer
                );
                beside
            }
            Some(None) => {
                info!(
                    "PLACE refused: no free cell beside the station in cell {}",
                    target.dig.cell
                );
                note.say(wall_s, tr("digging.no_room"));
                return;
            }
        };
        // One good, four ways to set it (`early-power` design 15.3): a
        // wooden shaft lies along the axis nearest the view, or stands
        // upright when the player looks steeply up or down.
        let material = if material.shaft_axis().is_some() {
            pbd_app::power::shaft_for_view(place.cell, look)
        } else {
            material
        };
        if super::farm::crop_in_the_way(&fine, &edits, place.cell, place.layer) {
            info!(
                "PLACE refused: a crop grows in cell {} layer {}",
                place.cell, place.layer
            );
            note.say(wall_s, tr("digging.planted"));
            return;
        }
        // A block may not be placed into the player. Sealing yourself into
        // rock is a world you cannot move in, and the walker's own feet and
        // eye are what say where you are.
        // Under the player's own feet, with room over the head to rise
        // into: placed, and the player lifted onto it (`place-underfoot`).
        // A chest or a workbench is walked through (owner, 2026-12-05), so
        // the player's body refuses it nowhere and lifts onto it never: it
        // is set where it is aimed, around the player as anywhere else.
        let stops = material.stops_player();
        let underfoot = stops && underfoot(&contact, eye, place);
        if underfoot && !head_room(&fine, &edits, place) {
            info!(
                "PLACE refused: no room over the head to stand on {material:?} at cell {} layer {} (over it: {:?}, {:?})",
                place.cell,
                place.layer,
                material_of(&fine, &edits, (place.cell, place.layer + 1)),
                material_of(&fine, &edits, (place.cell, place.layer + 2)),
            );
            note.say(wall_s, tr("digging.no_room_above"));
            return;
        }
        // A noria or a fish trap on moving water, a chute downhill, a belt
        // within its rise, a fence in a Survival world (`early-automation`).
        if let Err(why) = pbd_app::automation::may_place(
            &edits,
            Some(&contact),
            material,
            place.cell,
            place.layer as u16,
        ) {
            info!(
                "PLACE refused: {material:?} at cell {}: automation",
                place.cell
            );
            note.say(wall_s, why);
            return;
        }
        // A windmill on a rise, a water mill on moving water (`early-power`
        // design 4, 5).
        if let Err(why) = pbd_app::power::may_place(
            &fine,
            Some(&contact),
            material,
            place.cell,
            place.layer as u16,
        )
        // A shaft where it can lie and rest (design 15.3): "Needs a
        // gearbox here", "Needs a support".
        .and_then(|()| {
            pbd_app::power::may_place_shaft(&edits, &fine, material, place.cell, place.layer as u16)
        }) {
            info!(
                "PLACE refused: {material:?} at cell {}: {why:?}",
                place.cell
            );
            note.say(wall_s, why.text());
            return;
        }
        if !pbd_app::town_growth::land_of(&edits, place.cell).allows() {
            info!("PLACE refused: cell {} is town land", place.cell);
            note.say(wall_s, tr("digging.town_land"));
            return;
        }
        if stops && !underfoot && occupies(&fine, &contact, eye, place) {
            info!(
                "PLACE refused: {material:?} into cell {} layer {} is where the player stands",
                place.cell, place.layer
            );
            note.say(wall_s, tr("digging.in_the_way"));
            return;
        }
        if apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            Hands::Spend,
            place.cell,
            place.layer,
            material,
        )
        .is_some()
        {
            info!(
                "PLACE ok: {material:?} in cell {} layer {}, fine set version {}{}",
                place.cell,
                place.layer,
                fine.version,
                if underfoot {
                    ", under the feet: lifted"
                } else {
                    ""
                }
            );
            if underfoot && let Some(lift) = lift.as_mut() {
                lift.0 = 1.0;
            }
            // A windmill faces the way the player looked, snapped to a
            // twelfth (`early-power` design 15.1): aimed by looking into
            // the wind.
            if material == Material::Windmill
                && let Some(facing) = pbd_app::power::facing_for_view(place.cell, look)
            {
                pbd_app::power::face_new_windmill(
                    &mut edits,
                    (place.cell, place.layer as u16),
                    facing,
                );
            }
            did.write(pbd_app::missions::Did::block(
                pbd_core::missions::Kind::Place,
                material,
            ));
        } else {
            // The reason is the `edit refused` / `edit BLOCKED` line just above.
            info!(
                "PLACE refused: {material:?} into cell {} layer {} (reason in the line above)",
                place.cell, place.layer
            );
        }
    }
}

/// A burnt tree standing charred on `cell` (`wildfire` design 8): its
/// generated tree is hidden from the foliage's rule, and its snag drawn.
fn is_snag(fire: Option<&pbd_app::wildfire::FireNow>, cell: u32) -> bool {
    fire.is_some_and(|f| {
        f.snags.iter().any(|s| {
            s.key == cell
                && matches!(
                    s.look,
                    pbd_core::fire::TreeLook::Snag | pbd_core::fire::TreeLook::Scorched
                )
        })
    })
}

/// The tree whose trunk the eye ray meets nearer than `before_m` and within
/// reach, by its cell's key: a vertical column at the centre of a cell that
/// grows a tree (`pbd_core::flora::grows_tree`, the foliage pass's own rule),
/// the trunk's width low down and the canopy's higher up.
///
/// Only a tree `standing` says still stands: a felled tree is not drawn, and
/// its trunk taking the ray left the ground where it stood undiggable by any
/// tool (`dig-fixes` 1).
///
/// A burnt tree's snag `snag` names (`wildfire` design 8) is a trunk too:
/// its generated tree is hidden from the foliage's rule while it stands.
pub fn tree_or_snag_on_ray(
    fine: &PlanetFine,
    eye: Vec3,
    look: Vec3,
    before_m: f32,
    standing: impl Fn(u32) -> bool,
    snag: impl Fn(u32) -> bool,
    planted: impl Fn(u32) -> bool,
) -> Option<u32> {
    let reach = before_m.min(aim::REACH_M);
    let toward = eye.normalize_or(Vec3::Y);
    let near = ((aim::REACH_M + 3.0) / planet_radius()).cos();
    let mut best: Option<(f32, u32)> = None;
    let records = fine.set.finest_records();
    for record in fine
        .set
        .finest_near(toward, aim::REACH_M + 3.0)
        .into_iter()
        .map(|i| &records[i])
    {
        let up = Vec3::from_slice(&record.direction_height[..3]);
        let Some(up) = up.try_normalize() else {
            continue;
        };
        if up.dot(toward) < near
            || !(pbd_core::flora::grows_tree(
                &pbd_app::planet::terrain_config().trees,
                record.spare[0],
                record.metadata[1],
            ) || snag(record.key())
                || planted(record.key()))
        {
            continue;
        }
        let base = up * (planet_radius() + record.direction_height[3]);
        // The ray in the trunk's frame: across (perpendicular to up) and up.
        let rel = eye - base;
        let d_across = look - up * look.dot(up);
        let p_across = rel - up * rel.dot(up);
        let a = d_across.length_squared();
        if a < 1e-6 {
            continue;
        }
        for (radius, low, high) in [(0.45_f32, 0.0_f32, 3.0_f32), (1.0, 3.0, 6.5)] {
            let b = 2.0 * p_across.dot(d_across);
            let c = p_across.length_squared() - radius * radius;
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                continue;
            }
            let t = (-b - disc.sqrt()) / (2.0 * a);
            let t = if t < 0.0 {
                (-b + disc.sqrt()) / (2.0 * a)
            } else {
                t
            };
            if !(0.0..=reach).contains(&t) {
                continue;
            }
            let height = (rel + look * t).dot(up);
            if (low..=high).contains(&height)
                && best.is_none_or(|(bt, _)| t < bt)
                && standing(record.key())
            {
                best = Some((t, record.key()));
            }
        }
    }
    best.map(|(_, key)| key)
}

/// Plant the held sapling on `block`, the ground of a felled tree, through
/// the server's rule (`tree-saplings` design 3), with a note either way.
pub(super) fn plant_sapling(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    (cell, layer): Block,
    axe_logs: u16,
    now_s: f64,
    note: &mut super::farm::FarmNote,
    wall_s: f32,
) -> bool {
    use pbd_core::net::protocol::Refusal;
    // A joined game has no request for it yet: the host's rule is the one
    // that would decide (`tree-saplings` task 3.4).
    if save.joined() {
        note.say(wall_s, tr("farm.sapling_needs_stump"));
        return false;
    }
    let slot = slots.0.selected();
    match save.decide_plant_sapling((cell, layer as u16, slot), axe_logs, now_s, &slots.0) {
        Ok(moved) => {
            slots.0 = moved;
            note.say(wall_s, tr("farm.sapling_planted"));
            info!("SAPLING planted at cell {cell} layer {layer}");
            true
        }
        Err(Refusal::Growing) => {
            note.say(wall_s, tr("farm.already_growing"));
            false
        }
        Err(Refusal::NotTilled) => {
            note.say(wall_s, tr("farm.sapling_needs_stump"));
            false
        }
        Err(refusal) => {
            error!("sapling BLOCKED: {refusal:?}");
            false
        }
    }
}

/// Whether a cell holds a grown planted tree the axe can work.
pub(super) fn planted_tree_stands(
    save: &WorldSave,
    settings: pbd_core::regrow::RegrowSettings,
    now_s: f64,
    axe_logs: u16,
    cell: u32,
) -> bool {
    save.planted(cell)
        .is_some_and(|p| p.standing_tree(&settings, now_s, axe_logs))
}

/// The species of the generated tree a cell stands, by the foliage pass's
/// roll on its record.
pub(super) fn species_of(fine: &PlanetFine, cell: u32) -> Option<pbd_core::tree_kit::Species> {
    let r = &fine.set.finest_records()[record_of(fine, cell)?];
    pbd_core::tree_kit::pick_word_in(
        pbd_app::planet::terrain_config().flora.roster(),
        &pbd_app::planet::terrain_config().trees,
        r.spare[0],
        r.metadata[1],
    )
    .map(|p| p.species)
}

/// Whether the generated tree of a cell stands: the cell grows one and the
/// axe has not felled it.
pub(super) fn generated_tree_stands(
    fine: &PlanetFine,
    save: &WorldSave,
    axe_logs: u16,
    cell: u32,
) -> bool {
    record_of(fine, cell).is_some_and(|i| {
        let r = &fine.set.finest_records()[i];
        pbd_core::flora::grows_tree(
            &pbd_app::planet::terrain_config().trees,
            r.spare[0],
            r.metadata[1],
        )
    }) && tree_standing(save, axe_logs, cell)
}

/// The plain note for a planting the rule refuses (`regrow-everything` 7).
pub(super) fn plant_refusal(
    plant: pbd_core::regrow::Plant,
    why: pbd_core::regrow::accept::Refused,
) -> pbd_core::locale::Localized {
    use pbd_core::farming::Climate;
    use pbd_core::regrow::{Ground, accept::Refused};
    let mild = plant.row().climates.contains(&Climate::Temperate);
    match why {
        Refused::EmptySlot | Refused::Occupied => tr("farm.already_growing"),
        Refused::Ground(g) => tr(match g {
            Ground::Sand => "farm.needs_sand",
            Ground::Earth => "farm.needs_earth",
            Ground::EarthOrSand => "farm.needs_earth_or_sand",
            Ground::EarthOrSnow => "farm.needs_earth_or_snow",
            Ground::Bare => "farm.needs_bare",
        }),
        Refused::Climate(None) => tr("farm.nothing_grows"),
        Refused::Climate(Some(Climate::Cold)) => tr("farm.too_cold"),
        Refused::Climate(Some(Climate::Hot)) if mild => tr("farm.too_hot"),
        Refused::Climate(Some(_)) => tr_with(
            "farm.wrong_climate",
            &[(
                "climates",
                &super::farm::climates_list(plant.row().climates),
            )],
        ),
    }
}

/// Plant the held propagule on `block` through the server's rule
/// (`regrow-everything` design 7), with a note either way.
#[allow(clippy::too_many_arguments)]
pub(super) fn plant_propagule(
    fine: &PlanetFine,
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    (cell, layer): Block,
    axe_logs: u16,
    now_s: f64,
    note: &mut super::farm::FarmNote,
    wall_s: f32,
) -> bool {
    let Some(Item::Good(good)) = slots.0.held().map(|s| s.item) else {
        return false;
    };
    let Some(plant) = pbd_core::regrow::Plant::of_good(good) else {
        return false;
    };
    if save.joined() {
        note.say(wall_s, tr("farm.already_growing"));
        return false;
    }
    let tree = generated_tree_stands(fine, save, axe_logs, cell);
    // The rule asked first, for the plain note; the server decides.
    if let Err(why) = super::farm::propagule_takes(fine, save, plant, (cell, layer), tree, axe_logs)
    {
        note.say(wall_s, plant_refusal(plant, why));
        return false;
    }
    let slot = slots.0.selected();
    match save.decide_plant_propagule((cell, layer as u16, slot), tree, axe_logs, now_s, &slots.0) {
        Ok(moved) => {
            slots.0 = moved;
            note.say(
                wall_s,
                tr_with("farm.plant_planted", &[("plant", &plant.row().name())]),
            );
            info!(
                "PLANT {} planted at cell {cell} layer {layer}",
                plant.row().code
            );
            true
        }
        Err(refusal) => {
            error!("plant BLOCKED: {refusal:?}");
            note.say(wall_s, tr("farm.already_growing"));
            false
        }
    }
}

/// A log from a grown planted tree into the slots, counted on its `plant`
/// record, in one saved line; the last brings its sapling
/// (`regrow-everything` design 8).
#[allow(clippy::too_many_arguments)]
fn take_planted_log(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    gather: &pbd_app::config::GatherConfig,
    tree: u32,
    by_axe: bool,
    note: &mut super::farm::FarmNote,
    wall_s: f32,
    (gained, did): (
        &mut MessageWriter<pbd_app::hotbar::Gained>,
        &mut MessageWriter<pbd_app::missions::Did>,
    ),
    fx: Option<&mut pbd_app::tree_fx::TreeFxQueue>,
    saplings: Option<&pbd_app::config::SaplingConfig>,
) {
    use pbd_core::regrow::{PLANT_KIND, PLANT_SCHEMA, Planted};
    let Some(planted) = save.planted(tree) else {
        return;
    };
    let Some(plant) = planted.kind() else { return };
    if gather.0.tree_gives(planted.logs, by_axe).is_err() {
        note.say(wall_s, tr("digging.no_wood"));
        return;
    }
    let log = Item::Good(pbd_core::goods::Good::LOG);
    let mut moved = slots.0.clone();
    if moved.give(log, 1) > 0 {
        note.say(wall_s, tr("farm.no_room"));
        return;
    }
    let fibre = Item::Good(pbd_core::goods::Good::FIBRE);
    let got_fibre = moved.give(fibre, 1) == 0;
    let felling = gather.0.tree_gives(planted.logs + 1, by_axe).is_err();
    let n = if felling {
        saplings.map_or_else(Default::default, |s| s.0).drops(tree)
    } else {
        0
    };
    let sapling = Item::Good(plant.row().good);
    let got = if n > 0 {
        let mut with = moved.clone();
        if with.give(sapling, n) == 0 {
            moved = with;
            n
        } else {
            0
        }
    } else {
        0
    };
    // Felled by hand or axe: the record says every log is taken.
    let logs = if felling {
        (planted.logs + 1).max(gather.0.axe_logs)
    } else {
        planted.logs + 1
    };
    let record = pbd_core::records::Record::of(
        PLANT_KIND,
        u64::from(tree),
        PLANT_SCHEMA,
        &Planted { logs, ..planted },
    );
    if !save.store_with_hands(record, PLANT_SCHEMA, &moved) {
        error!("log BLOCKED: the save did not accept it");
        return;
    }
    slots.0 = moved;
    gained.write(pbd_app::hotbar::Gained {
        item: log,
        count: 1,
        how: pbd_app::hotbar::How::Found,
    });
    if got_fibre {
        gained.write(pbd_app::hotbar::Gained {
            item: fibre,
            count: 1,
            how: pbd_app::hotbar::How::Found,
        });
    }
    if got > 0 {
        gained.write(pbd_app::hotbar::Gained {
            item: sapling,
            count: got,
            how: pbd_app::hotbar::How::Found,
        });
    }
    if felling {
        did.write(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Fell,
            "tree",
            1,
        ));
        info!("felled the planted tree at cell {tree}");
        if let Some(fx) = fx {
            fx.0.push(pbd_app::tree_fx::TreeFxEvent::Felled { cell: tree });
        }
    }
}

/// How many saplings the log the tree gives next brings: none unless it is
/// the last (`after` is the tree's answer once it has given it), then the
/// cell's roll (`tree-saplings` design 2).
pub(super) fn sapling_drop(
    saplings: Option<&pbd_app::config::SaplingConfig>,
    tree: u32,
    after: Result<(), pbd_core::gather::TreeSpent>,
) -> u16 {
    if after.is_ok() {
        return 0;
    }
    saplings.map_or_else(Default::default, |s| s.0).drops(tree)
}

/// A log from a worked tree into the slots, and what the tree has given, in
/// one saved line (`tool-crafting` decision 3).
#[allow(clippy::too_many_arguments)]
fn take_log(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    gather: &pbd_app::config::GatherConfig,
    tree: u32,
    by_axe: bool,
    note: &mut super::farm::FarmNote,
    wall_s: f32,
    gained: &mut MessageWriter<pbd_app::hotbar::Gained>,
    did: &mut MessageWriter<pbd_app::missions::Did>,
    fx: Option<&mut pbd_app::tree_fx::TreeFxQueue>,
    saplings: Option<&pbd_app::config::SaplingConfig>,
    species: Option<(
        pbd_core::tree_kit::Species,
        pbd_core::regrow::RegrowSettings,
    )>,
) {
    use pbd_core::gather::{TREE_KIND, TREE_SCHEMA, TreeSpent, TreeTaken};
    let (species, regrow) = (species.map(|s| s.0), species.map(|s| s.1));
    let taken: TreeTaken = save
        .records
        .get(TREE_KIND, u64::from(tree))
        .and_then(|r| r.read())
        .unwrap_or_default();
    match gather.0.tree_gives(taken.logs, by_axe) {
        Err(TreeSpent::Felled) => {
            note.say(wall_s, tr("digging.no_wood"));
            return;
        }
        Ok(()) => {}
    }
    let log = Item::Good(pbd_core::goods::Good::LOG);
    let mut moved = slots.0.clone();
    if moved.give(log, 1) > 0 {
        note.say(wall_s, tr("farm.no_room"));
        return;
    }
    // Bark fibre with each log (owner, 2026-11-21: "cutting down trees
    // should get me fibers too"; `gather-by-hand`): one, when there is room
    // for it; the log is not held back for want of room for the fibre.
    let fibre = Item::Good(pbd_core::goods::Good::FIBRE);
    let got_fibre = moved.give(fibre, 1) == 0;
    // The last log may bring saplings with it (`tree-saplings` design 2):
    // as many as the cell's roll gives, in the same line, when all fit.
    let saplings = sapling_drop(saplings, tree, gather.0.tree_gives(taken.logs + 1, by_axe));
    // The tree's own species' sapling (`regrow-everything` design 5).
    let sapling = Item::Good(species.map_or(pbd_core::goods::Good::SAPLING, |s| {
        pbd_core::regrow::Plant::of_species(s).row().good
    }));
    let got_saplings = if saplings > 0 {
        let mut with = moved.clone();
        if with.give(sapling, saplings) == 0 {
            moved = with;
            saplings
        } else {
            0
        }
    } else {
        0
    };
    // A fruit-tree sapling too, now and then (`more-crops` design 4).
    let fruit_sapling = match (species, regrow) {
        (Some(s), Some(r)) if gather.0.tree_gives(taken.logs + 1, by_axe).is_err() => {
            pbd_core::regrow::fruit_sapling(&r, s, tree).filter(|g| {
                let mut with = moved.clone();
                let fits = with.give(Item::Good(*g), 1) == 0;
                if fits {
                    moved = with;
                }
                fits
            })
        }
        _ => None,
    };
    let record = pbd_core::records::Record::of(
        TREE_KIND,
        u64::from(tree),
        TREE_SCHEMA,
        &TreeTaken {
            logs: taken.logs + 1,
        },
    );
    if !save.store_with_hands(record, TREE_SCHEMA, &moved) {
        error!("log BLOCKED: the save did not accept it");
        return;
    }
    slots.0 = moved;
    gained.write(pbd_app::hotbar::Gained {
        item: log,
        count: 1,
        how: pbd_app::hotbar::How::Found,
    });
    if got_fibre {
        gained.write(pbd_app::hotbar::Gained {
            item: fibre,
            count: 1,
            how: pbd_app::hotbar::How::Found,
        });
    }
    if let Some(good) = fruit_sapling {
        gained.write(pbd_app::hotbar::Gained {
            item: Item::Good(good),
            count: 1,
            how: pbd_app::hotbar::How::Found,
        });
    }
    if got_saplings > 0 {
        gained.write(pbd_app::hotbar::Gained {
            item: sapling,
            count: got_saplings,
            how: pbd_app::hotbar::How::Found,
        });
    }
    // The toast says it (`item-toasts` decision 6).
    info!("took log {} from the tree at cell {tree}", taken.logs + 1);
    // The last log fells the tree, by axe or by hand (`starter-missions`
    // H.1; `tree-punch-shake` decision 2).
    if gather.0.tree_gives(taken.logs + 1, by_axe).is_err() {
        did.write(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Fell,
            "tree",
            1,
        ));
        info!("felled the tree at cell {tree}");
        if let Some(fx) = fx {
            fx.0.push(pbd_app::tree_fx::TreeFxEvent::Felled { cell: tree });
        }
    }
}

/// Where a block goes when the ray met a chest or a workbench
/// (`station-models` design 7): `None` when it did not, and the place as
/// aimed stands. Its hex is wider than its model, so the ray is marched
/// again through what the player walks through, to the ground it meets; the
/// cell in front of that ground if it is open, else the free cell beside the
/// station nearest it (`pbd_core::aim::beside`); `Some(None)` when there is
/// none.
fn place_past_station(
    fine: &PlanetFine,
    contact: &PlanetContact,
    save: &WorldSave,
    eye: Vec3,
    look: Vec3,
    reach: f32,
    target: &aim::Target,
) -> Option<Option<Sample>> {
    let met = material_of(fine, save, (target.dig.cell, target.dig.layer))?;
    if !met.passes_player() {
        return None;
    }
    let past = aim::march_to(eye, look, reach, |point| {
        sample_at(fine, contact, point).map(|mut s| {
            if s.solid
                && material_of(fine, save, (s.cell, s.layer)).is_some_and(Material::passes_player)
            {
                s.solid = false;
            }
            s
        })
    });
    let Some((past, place)) = past.and_then(|p| Some((p, p.place?))) else {
        return Some(None);
    };
    let open = |cell: u32, layer: usize| {
        material_of(fine, save, (cell, layer)).is_some_and(|m| m == Material::Air || m.is_water())
    };
    // The player's own cell is taken last: aimed past a bench from beside
    // it, the nearest free cell to the grass is often the one the player
    // stands in, and the block lands on the player rather than where the
    // crosshair is (the second run of `bench-place-check`).
    let own = contact.finest_key(eye.normalize_or(Vec3::Y));
    if open(place.cell, place.layer) && Some(place.cell) != own {
        return Some(Some(place));
    }
    // The ground past the station is under it, or under its hex: the cell
    // beside it nearest where the ray met that ground, at the same layer,
    // open and on something solid.
    let ground = eye + look * past.distance;
    let records = fine.set.finest_records();
    let layer = place.layer;
    let cells: Vec<(u32, Vec3, bool)> = pbd_core::roads::neighbours(past.dig.cell)
        .into_iter()
        .filter_map(|key| {
            let record = records.get(record_of(fine, key)?)?;
            let centre = Vec3::from_slice(&record.direction_height[..3]);
            let stands = layer > 0
                && material_of(fine, save, (key, layer - 1))
                    .is_some_and(|m| !(m == Material::Air || m.is_water() || m.is_lamp()));
            Some((key, centre, open(key, layer) && stands))
        })
        .collect();
    let elsewhere = cells
        .iter()
        .map(|&(k, c, free)| (k, c, free && Some(k) != own));
    let cell = aim::beside(ground, elsewhere).or_else(|| aim::beside(ground, cells));
    Some(cell.map(|cell| Sample {
        cell,
        layer,
        solid: false,
    }))
}

/// Whether the player's own body stands in this cell and layer.
///
/// The eye is the camera; the body is the two layers under it, which is the
/// walker's capsule rounded to the lattice, in the cells the capsule's
/// footprint touches. A block placed in either is a block placed in the
/// player. Only those cells: the layer alone refused every block set on
/// level ground beside the player, a workbench or a campfire included
/// (`step-videos` 5.2, found by the showcase's bot).
/// Whether `place` is the block the feet stand in, in the player's own
/// cell (the cell under the eye): the one place a block may go into the
/// player, who is then lifted onto it (`place-underfoot` design 1).
fn underfoot(contact: &PlanetContact, eye: Vec3, place: Sample) -> bool {
    let altitude = eye.length() - planet_radius();
    let Some(head) = column::layer_at(altitude) else {
        return false;
    };
    let feet = head.saturating_sub(1);
    place.layer == feet && contact.finest_key(eye.normalize_or(Vec3::Y)) == Some(place.cell)
}

/// Whether the two layers over a block set under the feet are open: the
/// body's room once lifted onto it (owner, 2026-11-20: "there MUST BE
/// HEADROOM ABOVE TO PLACE A BLOCK ON YOUR FEET").
fn head_room(fine: &PlanetFine, save: &WorldSave, place: Sample) -> bool {
    (place.layer + 1..=place.layer + 2).all(|layer| {
        material_of(fine, save, (place.cell, layer))
            .is_some_and(|m| m == Material::Air || m.is_water() || m.is_lamp())
    })
}

fn occupies(fine: &PlanetFine, contact: &PlanetContact, eye: Vec3, place: Sample) -> bool {
    let altitude = eye.length() - planet_radius();
    let Some(head) = column::layer_at(altitude) else {
        return false;
    };
    let feet = head.saturating_sub(1);
    if !(feet..=head).contains(&place.layer) {
        return false;
    }
    // The capsule's footprint: its axis and four points on its rim.
    let up = eye.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    let rim = 0.35;
    // Keys from the contact tier's own set: a key is the same in every set,
    // so this holds while the tier lags the newest set after an edit. Asking
    // `contact.serves(&fine.set)` here refused every place at foot level in
    // that window, and the window followed every edit (owner, 2026-11-16:
    // "now suddenly I cant place anything").
    let _ = fine;
    let keys: Vec<u32> = [Vec3::ZERO, east, -east, north, -north]
        .into_iter()
        .filter_map(|offset| contact.finest_key((eye + offset * rim).normalize()))
        .collect();
    // No contact tier at all (the first frames): the body may be anywhere,
    // so refuse, as before.
    keys.is_empty() || keys.contains(&place.cell)
}

/// `--lamps`: every light in a row across the view, one cell apart, each on
/// the ground of its own cell (`lamps-and-lanterns` task 5.2). The wall
/// lantern gets a two-block pillar in the cell beyond it to hang on, and the
/// hanging lantern a block over it to hang from. Returns how many lights were
/// placed.
/// The cell `metres` ahead of the eye along the ground and `across` to its
/// right, as its key and the first layer over its ground: where a capture's
/// row of lamps or blocks stands each one.
fn row_spot(
    world: &Edited,
    eye: Vec3,
    forward: Vec3,
    metres: f32,
    across: f32,
) -> Option<(u32, usize)> {
    let up = eye.normalize_or(Vec3::Y);
    let ahead = (forward - up * forward.dot(up)).normalize_or(Vec3::X);
    let right = ahead.cross(up).normalize_or(Vec3::Z);
    let offset = ahead * metres + right * across;
    let angle = offset.length() / planet_radius();
    let direction = (up * angle.cos() + offset.normalize_or(ahead) * angle.sin()).normalize();
    let record = world.contact.finest_cell(direction)?;
    let key = world.fine.set.finest_records().get(record)?.key();
    let top = world.fine.set.columns.column(record)?.surface()?;
    Some((key, top + 1))
}

/// `--place-row` (`placed-blocks-keep-material`): each block on the ground
/// in a row across the view, `row` metres ahead, one cell apart, each in a
/// cell of its own. Nought before the fine set is under the camera.
fn block_row(world: &mut Edited, eye: Vec3, forward: Vec3, row: f32, blocks: &[Material]) -> usize {
    if row_spot(world, eye, forward, row, 0.0).is_none() {
        return 0;
    }
    let mut used = Vec::new();
    let mut across = -0.5 * LAMP_SPACING_M * (blocks.len() as f32 - 1.0);
    let mut placed = 0;
    for &block in blocks {
        let mut found = None;
        for _ in 0..16 {
            match row_spot(world, eye, forward, row, across) {
                Some((cell, layer)) if !used.contains(&cell) => {
                    found = Some((cell, layer));
                    break;
                }
                _ => across += 0.5,
            }
        }
        if let Some((cell, layer)) = found {
            used.push(cell);
            if apply_edit(world, Hands::Empty, cell, layer, block).is_some() {
                info!("scripted {block:?} placed in cell {cell} layer {layer}");
                placed += 1;
            }
        }
        across += LAMP_SPACING_M;
    }
    placed
}

fn lamp_row(world: &mut Edited, eye: Vec3, forward: Vec3, row: f32, aside: f32) -> usize {
    let spot =
        |world: &Edited, metres: f32, across: f32| row_spot(world, eye, forward, metres, across);
    // Before the fine set is under the camera there is no cell to put a lamp
    // in, and the caller tries again next frame.
    if spot(world, row, 0.0).is_none() {
        return 0;
    }
    let mut placed = 0;
    // One row across the view, so a single frame shows every light. Each
    // light walks right from the last until it is in a cell nobody has used:
    // a fixed step across a hex grid sometimes lands twice in one cell.
    let mut used = Vec::new();
    let mut across = aside - 2.5 * LAMP_SPACING_M;
    for &lamp in Material::LAMPS.iter() {
        let mut found = None;
        for _ in 0..16 {
            match spot(world, row, across) {
                Some((cell, layer)) if !used.contains(&cell) => {
                    found = Some((cell, layer));
                    break;
                }
                _ => across += 0.5,
            }
        }
        let Some((cell, layer)) = found else {
            warn!("scripted lamps: no free cell {across:.1} m across for {lamp:?}");
            continue;
        };
        used.push(cell);
        // A wall lantern needs a wall: two stones in the next cell back.
        if lamp == Material::LanternWall
            && let Some((wall, base)) = spot(world, row + LAMP_SPACING_M, across)
        {
            used.push(wall);
            for step in 0..2 {
                apply_edit(world, Hands::Empty, wall, base + step, Material::Stone);
            }
        }
        // A hanging lantern needs something to hang from: a stone over it.
        let layer = if lamp == Material::LanternHanging {
            apply_edit(world, Hands::Empty, cell, layer + 2, Material::Stone);
            layer + 1
        } else {
            layer
        };
        if apply_edit(world, Hands::Empty, cell, layer, lamp).is_some() {
            info!("scripted {lamp:?} in cell {cell} layer {layer}, {across:.1} m across");
            placed += 1;
        }
        across += LAMP_SPACING_M;
    }
    placed
}

/// How far apart `--lamps` puts its lights: about one cell, so each stands in
/// a cell of its own.
const LAMP_SPACING_M: f32 = 2.9;

/// The scripted dig: a headless run has no mouse, and a picture of a hole is
/// the only thing that says the verb works end to end.
///
/// It digs straight DOWN from the camera rather than along its look, because a
/// capture's camera is aimed at whatever its view frames and the one thing
/// certainly in reach of a standing player is the ground under them. Then
/// `--place` puts one block back on top of the hole, so a frame shows both
/// verbs: a pit, and a block standing in it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn scripted_dig(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    mut fine: ResMut<PlanetFine>,
    mut contact: ResMut<PlanetContact>,
    mut edits: ResMut<WorldSave>,
    mut slots: ResMut<super::slots::Hotbar>,
    (mut drops, sun): (ResMut<Drops>, Res<pbd_app::sky::Sun>),
    mut done: Local<bool>,
) {
    if *done
        || launch.capture.is_none()
        || (launch.dig == 0 && !launch.torch && !launch.lamps && launch.place_row.is_empty())
    {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, camera)| camera.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    // Down, or along the look where the capture asked for it.
    let down = if launch.dig_ahead {
        transform.forward().as_vec3()
    } else {
        -eye.normalize_or(Vec3::Y)
    };
    let mut dug = 0;
    let mut last: Option<Sample> = None;
    for _ in 0..launch.dig {
        let Some(target) = aim::march(eye, down, |point| sample_at(&fine, &contact, point)) else {
            break;
        };
        if apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            Hands::Take,
            target.dig.cell,
            target.dig.layer,
            Material::Air,
        )
        .is_none()
        {
            break;
        }
        // Every cell and layer taken, and what it is lit to once the edit's
        // own re-bake has run: a picture of a pit cannot say which column a
        // slanted dig landed in, nor whether the field under it is fresh.
        let lit = record_of(&fine, target.dig.cell)
            .and_then(|record| fine.set.columns.slots.get(record).copied())
            .map(|slot| fine.set.columns.sky(slot, target.dig.layer));
        info!(
            "scripted dig {}: cell {} layer {} now lit to {lit:?}",
            dug + 1,
            target.dig.cell,
            target.dig.layer
        );
        last = Some(target.dig);
        dug += 1;
    }
    if let Some(bottom) = last.filter(|_| launch.place > 0) {
        // A tower: N stones stacked on the hole. The harness has no player,
        // so the blocks come from nowhere, as they did before the hands were
        // part of the edit.
        for step in 1..=launch.place as usize {
            apply_edit(
                &mut Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut edits,
                    slots: &mut slots,
                    drops: &mut drops,
                    now_s: sun.clock.seconds,
                },
                Hands::Empty,
                bottom.cell,
                bottom.layer + step,
                Material::Stone,
            );
        }
    }
    // A torch on the ground under the camera, which is what `--torch` is for:
    // the place ray is the same one a dig uses, so the lamp lands in the air
    // the ground opens onto rather than inside it.
    if launch.torch
        && let Some(target) = aim::march(eye, down, |point| sample_at(&fine, &contact, point))
        && let Some(place) = target.place
    {
        let lit = apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            Hands::Empty,
            place.cell,
            place.layer,
            Material::Torch,
        );
        match lit {
            Some(_) => info!(
                "scripted torch in cell {} layer {}",
                place.cell, place.layer
            ),
            None => warn!("scripted torch refused at cell {}", place.cell),
        }
        *done = true;
    }
    if launch.lamps {
        let forward = transform.forward().as_vec3();
        let placed = lamp_row(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            eye,
            forward,
            launch.lamps_at,
            launch.lamps_across,
        );
        // Before the fine set is under the camera there is no cell to put a
        // lamp in; the next frame tries again, as the scripted dig does.
        if placed > 0 {
            info!("scripted lamps: {placed} placed");
            // And a stack of each in the hotbar, in place of the kit's
            // blocks, so the same frame shows every light's own icon (task
            // 5.3). A capture's save is memory-only, so nothing is kept.
            let mut carried = pbd_core::inventory::Slots::new();
            for light in Material::LAMPS {
                carried.give(pbd_core::inventory::Item::Block(light), 8);
            }
            **slots = carried;
            *done = true;
        }
    }
    if !launch.place_row.is_empty() {
        let forward = transform.forward().as_vec3();
        let placed = block_row(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut edits,
                slots: &mut slots,
                drops: &mut drops,
                now_s: sun.clock.seconds,
            },
            eye,
            forward,
            launch.lamps_at,
            &launch.place_row,
        );
        // Before the fine set is under the camera, the next frame tries again.
        if placed > 0 {
            info!("scripted blocks: {placed} placed");
            *done = true;
        }
        return;
    }
    if dug == 0 && !launch.torch && !launch.lamps {
        // Say why nothing happened rather than failing silently: a scripted
        // dig that finds no ground is either out of the tier or aimed wrong,
        // and a capture with no hole in it cannot tell those apart.
        let altitude = eye.length() - planet_radius();
        let cell = contact.finest_cell(eye.normalize_or(Vec3::Y));
        warn!("scripted dig found nothing: eye at {altitude:.1} m, cell {cell:?}");
    }
    if dug > 0 {
        *done = true;
        // What the dug cells are LIT to, which is the one thing a picture of a
        // hole cannot tell you: a stale field and a fresh one draw the same
        // geometry, and the stale one draws it black. Rock has a sky level of
        // zero because rock holds no light, so a cell dug out of it stays at
        // zero until something re-bakes - which is exactly the bug this
        // reports, and why it reports a NUMBER.
        if let Some(bottom) = last {
            let record = record_of(&fine, bottom.cell);
            let tier = &fine.set.columns;
            let sky = record
                .and_then(|record| tier.slots.get(record).copied())
                .map(|slot| tier.sky(slot, bottom.layer))
                .unwrap_or(0);
            info!(
                "scripted dig: {dug} layers taken under the camera;                  the hole's floor cell is lit to {sky} of {}",
                pbd_core::light::MAX
            );
        }
    }
}

#[cfg(test)]
mod tree_tests {
    /// A tree stands until the axe has taken all its logs, and its ground
    /// holds until then (`tool-crafting` decision 3a).
    #[test]
    fn a_tree_stands_until_its_last_log() {
        assert!(!super::tree_felled(0, 4));
        assert!(!super::tree_felled(3, 4));
        assert!(super::tree_felled(4, 4));
    }
}

/// Run 10, the owner's "TOO HARD TO DIG BY HAND" with a pickaxe drawn: a
/// station picked on the hotbar and a pickaxe in the tool slot dig with the
/// pickaxe; the "by hand" refusal came from the pickaxe being worn out
/// (`HeldBroken`, design 11). A worn-out tool now leaves for the pack.
#[cfg(test)]
mod refusal_tests {
    use super::*;
    use pbd_core::inventory::{Equipment, Hand, Hands, Tier};

    #[test]
    fn a_station_on_the_hotbar_and_a_pickaxe_in_the_slot_dig_stone_with_the_pickaxe() {
        let equipment =
            Equipment::from_tiers([None, None, Some(Tier::Stone), None], Some(Tool::Pickaxe));
        let hands = Hands {
            hotbar: Some(Item::Block(Material::Campfire)),
            slot: equipment.held(),
            dual: false,
        };
        assert!(!hands.bare(Hand::Left));
        assert_eq!(
            hands.digging(Hand::Left, &equipment).map(|(t, _)| t),
            Some(Tool::Pickaxe)
        );
        let secs = pbd_core::dig::DigSettings::default()
            .secs_by(Material::Stone, Digger::Tool(Tool::Pickaxe, Tier::Stone));
        assert!(secs.is_ok(), "{secs:?}");
    }
}

/// `placed-blocks-keep-material`: what a placed block gives back when it is
/// dug, wherever it was put down.
#[cfg(test)]
mod placed_tests {
    use super::*;
    use pbd_app::planet::terrain_config;
    use pbd_core::edits::Edit;
    use pbd_core::inventory::{Item, Slots};
    use pbd_core::planet_gen::{self, Biome};

    /// A block placed on desert sand is dug as that block, never as the
    /// sand under it: the column the tier builds from the save is what the
    /// dig reads (`material_of`), and that is what it yields.
    #[test]
    fn a_placed_block_on_desert_sand_digs_as_itself() {
        let cfg = terrain_config();
        let desert = (0..60_000)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 60_000.0;
                let r = (1.0 - y * y).sqrt();
                let phi = i as f32 * 2.399_963;
                Vec3::new(r * phi.cos(), y, r * phi.sin())
            })
            .find(|&d| {
                let surface = column::surface_m(cfg, d);
                planet_gen::biome_at(cfg, d, surface) == Biome::Desert
                    && planet_gen::top_material(cfg, d, surface) == Material::Sand
                    && surface > cfg.sea_level_m
            })
            .expect("the shipped world has a desert");
        let under = column::generate_solid(cfg, desert).surface().unwrap();
        for (cell, material) in Material::ALL
            .into_iter()
            .filter(|&m| column::home_biome(m).is_some() && !m.is_water())
            .enumerate()
        {
            let cell = cell as u32 + 1;
            let mut save = WorldSave::memory_only();
            assert!(save.accept(
                Edit {
                    cell,
                    layer: under as u16 + 1,
                    material,
                },
                None,
                &Slots::new()
            ));
            let built = column::generate_edited_solid(cfg, desert, save.edits.for_cell(cell));
            let was = built.material(under + 1);
            assert_eq!(was, material, "{material:?}: stored");
            let expected = match material {
                // Turned soil is dirt again (`farming-and-smelting` decision 2).
                Material::Tilled => Item::Block(Material::Dirt),
                Material::Ore => pbd_core::station::ore_yield(cell, under as u16 + 1, true),
                // A shaft on any axis is the one shaft item (`early-power` design 15).
                shaft if shaft.shaft_axis().is_some() => Item::Block(Material::WoodenShaft0),
                other => Item::Block(other),
            };
            assert_eq!(
                yield_of(&save, was, cell, under + 1),
                expected,
                "{material:?}"
            );
            // And the sand under it is still the desert's sand.
            assert_eq!(built.material(under), Material::Sand);
        }
    }
}

/// `sand-tiles` design 5 (c): sand dug in a desert is desert sand.
#[cfg(test)]
mod desert_sand_tests {
    use super::*;
    use pbd_app::planet::terrain_config;
    use pbd_core::cell_key::{self, Address};
    use pbd_core::edits::Edit;
    use pbd_core::inventory::{Item, Slots};
    use pbd_core::planet_gen::{self, Biome};

    /// The first finest cell, on a sparse sweep of the lattice, whose
    /// generated top is sand in `biome` above the sea: its key, direction and
    /// top layer.
    fn sand_cell(biome: Biome) -> (u32, Vec3, usize) {
        let cfg = terrain_config();
        let level = pbd_app::planet::finest_level();
        let side = 1u32 << level;
        for face in 0..20u8 {
            for i in (1..side).step_by(29) {
                for j in (1..side - i).step_by(31) {
                    let a = Address { face, level, i, j };
                    let Some(key) = cell_key::key(a) else {
                        continue;
                    };
                    let d = cell_key::direction(a);
                    let surface = column::surface_m(cfg, d);
                    if surface >= cfg.sea_level_m
                        && planet_gen::biome_at(cfg, d, surface) == biome
                        && planet_gen::top_material(cfg, d, surface) == Material::Sand
                        && pbd_core::settlement::ground::top(cfg, d).is_none()
                    {
                        let top = column::generate_solid(cfg, d).surface().unwrap();
                        return (key, d, top);
                    }
                }
            }
        }
        panic!("the shipped world has {biome:?} sand");
    }

    /// Dug in the dunes, put back in the dunes: desert sand, drawn from the
    /// desert sheet, and dug again, desert sand.
    #[test]
    fn sand_dug_in_the_dunes_is_desert_sand() {
        let cfg = terrain_config();
        let (cell, d, top) = sand_cell(Biome::Desert);
        let mut save = WorldSave::memory_only();
        let generated = column::generate_edited_solid(cfg, d, save.edits.for_cell(cell));
        assert_eq!(
            generated.material(top),
            Material::Sand,
            "generation is untouched"
        );
        assert_eq!(
            yield_of(&save, Material::Sand, cell, top),
            Item::Block(Material::DesertSand)
        );
        // Dug, then put back.
        for material in [Material::Air, Material::DesertSand] {
            assert!(save.accept(
                Edit {
                    cell,
                    layer: top as u16,
                    material,
                },
                None,
                &Slots::new()
            ));
        }
        let built = column::generate_edited_solid(cfg, d, save.edits.for_cell(cell));
        assert_eq!(built.material(top), Material::DesertSand);
        assert_eq!(
            pbd_app::planet::column::placed_sheet(&built, top),
            pbd_app::planet::tileset_slot(Biome::Desert) + 1,
            "drawn from the desert sheet"
        );
        assert_eq!(
            yield_of(&save, Material::DesertSand, cell, top),
            Item::Block(Material::DesertSand)
        );
    }

    /// Dug on the beach: sand. And sand PLACED in the dunes is still sand.
    #[test]
    fn beach_sand_and_placed_sand_dig_as_sand() {
        let (beach, _, top) = sand_cell(Biome::Beach);
        let save = WorldSave::memory_only();
        assert_eq!(
            yield_of(&save, Material::Sand, beach, top),
            Item::Block(Material::Sand)
        );
        let (cell, _, top) = sand_cell(Biome::Desert);
        let mut save = WorldSave::memory_only();
        assert!(save.accept(
            Edit {
                cell,
                layer: top as u16 + 1,
                material: Material::Sand,
            },
            None,
            &Slots::new()
        ));
        assert_eq!(
            yield_of(&save, Material::Sand, cell, top + 1),
            Item::Block(Material::Sand)
        );
    }
}

/// `dig-fixes` 1: a felled tree no longer takes the dig. Through
/// `dig_and_place` itself, on the shipped world's ground.
#[cfg(test)]
mod felled_tree_tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use pbd_core::gather::{TREE_KIND, TREE_SCHEMA, TreeTaken};
    use std::time::Duration;

    /// A tree near the fields spawn on level ground, and an eye a pace east
    /// of it: the tree's key, the ground at its foot, and the eye.
    fn tree_and_eye(fine: &PlanetFine, anchor: Vec3, stand_m: f32) -> (u32, Vec3, Vec3) {
        fine.set
            .finest_records()
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                pbd_core::flora::grows_tree(
                    &pbd_app::planet::terrain_config().trees,
                    r.spare[0],
                    r.metadata[1],
                )
            })
            .filter(|(_, r)| r.direction_height[3] > 2.0)
            .filter(|(record, _)| fine.set.columns.column(*record).is_some())
            .filter_map(|(_, r)| {
                let d = Vec3::from_slice(&r.direction_height[..3]).normalize();
                let base = d * (planet_radius() + r.direction_height[3]);
                let east = Vec3::Y.cross(d).normalize();
                let stand_d = (base + east * stand_m).normalize();
                let h = surface_height(stand_d);
                ((h - r.direction_height[3]).abs() < 0.3).then(|| {
                    let eye = stand_d * (planet_radius() + h + pbd_app::walking::EYE_HEIGHT);
                    (r.key(), base, eye, d.distance(anchor))
                })
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|(k, base, eye, _)| (k, base, eye))
            .expect("a tree near the spawn")
    }

    /// Hold the right button with a shovel in the tool slot (the right
    /// hand, `dual-wield`) for `frames`, looking at the foot
    /// of a tree that is felled or standing: the logs the tree has given and
    /// the cells dug.
    fn hold_at_the_foot(felled: bool, frames: usize) -> (u16, usize) {
        let (logs, dug, _) = hold_with(felled, None, MouseButton::Left, frames, 1.7);
        (logs, dug)
    }

    /// `hold_at_the_foot` with `selected` in the selected hotbar slot,
    /// `button` held and the eye `stand_m` off the tree: the logs, the
    /// cells dug, and the torches placed.
    fn hold_with(
        felled: bool,
        selected: Option<Item>,
        button: MouseButton,
        frames: usize,
        stand_m: f32,
    ) -> (u16, usize, usize) {
        let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
            "--walk".into(),
            "--spawn".into(),
            "fields".into(),
        ]));
        let (fine, contact) = pbd_app::planet::test_ground(anchor);
        let (tree, base, eye) = tree_and_eye(&fine, anchor, stand_m);
        let gather = pbd_app::config::GatherConfig::default();
        let mut save = WorldSave::memory_only();
        let mut hotbar = super::super::slots::Hotbar::restore(&mut save);
        if let Some(item) = selected {
            let at = hotbar.0.selected();
            hotbar
                .0
                .set(at, Some(pbd_core::inventory::Stack::new(item, 2)));
        }
        if felled {
            let record = pbd_core::records::Record::of(
                TREE_KIND,
                u64::from(tree),
                TREE_SCHEMA,
                &TreeTaken {
                    logs: gather.0.axe_logs,
                },
            );
            assert!(save.store_with_hands(record, TREE_SCHEMA, &hotbar.0));
        }
        let mut tools = pbd_app::fish::ToolSlot::default();
        assert!(tools.0.hold(Tool::Shovel));
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(fine)
            .insert_resource(contact)
            .insert_resource(save)
            .insert_resource(hotbar)
            .insert_resource(tools)
            .insert_resource(gather)
            .insert_resource(pbd_app::walking::WalkingReadout {
                active: true,
                captured: true,
                ..default()
            })
            .insert_resource(pbd_app::sky::Sun::default())
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Aim>()
            .init_resource::<Mining>()
            .init_resource::<NearField>()
            .init_resource::<Drops>()
            .init_resource::<pbd_app::config::DigConfig>()
            .init_resource::<pbd_app::config::FarmConfig>()
            .init_resource::<super::super::farm::FarmNote>()
            .add_message::<pbd_app::hotbar::Gained>()
            .add_message::<pbd_app::hotbar::Planted>()
            .add_message::<pbd_app::missions::Did>()
            .add_systems(Last, |mut b: ResMut<ButtonInput<MouseButton>>| b.clear())
            .add_systems(Update, dig_and_place);
        let up = eye.normalize();
        let at = Transform::from_translation(eye).looking_at(base, up);
        app.world_mut()
            .spawn((Camera3d::default(), Camera::default(), at));
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(button);
        for _ in 0..frames {
            app.update();
        }
        let save = app.world().resource::<WorldSave>();
        let logs = save
            .records
            .get(TREE_KIND, u64::from(tree))
            .and_then(|r| r.read::<TreeTaken>())
            .map_or(0, |t| t.logs);
        let edits = save.edits.all();
        let torches = edits
            .iter()
            .filter(|e| e.material == Material::Torch)
            .count();
        (logs, edits.len() - torches, torches)
    }

    /// `dual-wield` design 3c (owner, 2026-12-05: "why can't I mine and
    /// hold torch at same time?"): a torch selected beside the shovel in the
    /// tool slot is held in the left hand, and the left button digs with
    /// the shovel as with nothing selected; a right click places the torch
    /// and digs nothing.
    #[test]
    fn a_torch_beside_a_tool_leaves_the_left_button_digging() {
        let torch = Some(Item::Block(Material::Torch));
        let (_, alone, _) = hold_with(true, None, MouseButton::Left, 120, 1.7);
        let (_, dug, placed) = hold_with(true, torch, MouseButton::Left, 120, 1.7);
        assert!(dug > 0, "the left button digs beside the torch");
        assert_eq!(dug, alone, "at the shovel's own speed");
        assert_eq!(placed, 0);
        // Stood a cell off, so the torch is not placed where the eye stands.
        let (_, dug, placed) = hold_with(true, torch, MouseButton::Right, 120, 3.4);
        assert_eq!(placed, 1, "the right button places the torch");
        assert_eq!(dug, 0, "and digs nothing");
    }

    /// Standing, the tree takes the hold and gives a log, and the ground
    /// under it holds. Felled, the hold goes on to the ground and digs it:
    /// before `dig-fixes`, the felled tree's invisible trunk took every
    /// stroke ("No more wood") and nothing was dug.
    #[test]
    fn the_ground_at_a_felled_tree_s_foot_digs() {
        // A log by hand takes 4.8 s (`dig.hand_log_speed`): 360 frames at 60 Hz.
        let (logs, dug) = hold_at_the_foot(false, 360);
        assert_eq!(logs, 1, "a standing tree is worked by the hold");
        assert_eq!(dug, 0, "and its ground is not dug");
        let axe_logs = pbd_app::config::GatherConfig::default().0.axe_logs;
        let (logs, dug) = hold_at_the_foot(true, 120);
        assert_eq!(logs, axe_logs, "a felled tree gives nothing more");
        assert!(dug > 0, "the ground where it stood digs");
    }
}

/// `dig-fixes` 2: bait from earth by a river or the sea, on the shipped
/// world's own ground, and the mission counting it.
#[cfg(test)]
mod bait_tests {
    use super::*;
    use pbd_core::gather::GatherSettings;

    fn earth(m: Material) -> bool {
        matches!(
            m,
            Material::Grass
                | Material::DryGrass
                | Material::JungleGrass
                | Material::Soil
                | Material::Dirt
                | Material::Sand
        )
    }

    /// Over a fine set: the earth tops beside water whose top water layer
    /// passes `which` (a direct neighbour, the top at most 3 m over the
    /// water's), and the earth tops more than 30 m from any water at all,
    /// each as its cell and top layer.
    #[allow(clippy::type_complexity)]
    fn beside_and_far(
        fine: &PlanetFine,
        which: impl Fn(usize) -> bool,
    ) -> (Vec<(u32, usize)>, Vec<(u32, usize)>) {
        let records = fine.set.finest_records();
        let dir = |r: usize| Vec3::from_slice(&records[r].direction_height[..3]).normalize();
        let water_top = |r: usize| {
            let column = fine.set.columns.column(r)?;
            (0..column::LAYERS)
                .rev()
                .find(|&l| column.material(l).is_water())
        };
        let wet: Vec<(usize, usize)> = (0..records.len())
            .filter_map(|r| water_top(r).map(|top| (r, top)))
            .collect();
        let mut beside = Vec::new();
        let mut far = Vec::new();
        for (r, record) in records.iter().enumerate() {
            let Some(column) = fine.set.columns.column(r) else {
                continue;
            };
            let Some(top) = column.surface() else {
                continue;
            };
            if !earth(column.material(top)) || column.material(top + 1) != Material::Air {
                continue;
            }
            let next_to = fine.set.finest_neighbors[r].iter().any(|&n| {
                n != u32::MAX
                    && water_top(n as usize).is_some_and(|w| which(w) && top >= w && top <= w + 3)
            });
            if next_to {
                beside.push((record.key(), top));
            }
            // Far: 30 m from every water cell the tier holds, and inside the
            // tier by four cells, so no water past its edge is in reach.
            let d = dir(r);
            let within = (30.0 / planet_radius()).cos();
            let mut ring = vec![r];
            let mut inside = true;
            for _ in 0..4 {
                ring = ring
                    .iter()
                    .flat_map(|&k| fine.set.finest_neighbors[k])
                    .filter(|&n| n != u32::MAX)
                    .map(|n| n as usize)
                    .collect();
                inside &=
                    ring.len() >= 5 && ring.iter().all(|&k| fine.set.columns.column(k).is_some());
            }
            if inside && wet.iter().all(|&(w, _)| d.dot(dir(w)) < within) {
                far.push((record.key(), top));
            }
        }
        (beside, far)
    }

    /// Every earth top beside the water is by it, about a third give bait,
    /// and none far from water is (`dig-fixes` 2).
    fn check(fine: &PlanetFine, which: impl Fn(usize) -> bool, place: &str) {
        let save = WorldSave::memory_only();
        let g = GatherSettings::default();
        let (beside, far) = beside_and_far(fine, which);
        assert!(
            beside.len() >= 6,
            "{place}: {} earth cells beside",
            beside.len()
        );
        assert!(!far.is_empty(), "{place}: no earth far from water");
        let mut baits = 0;
        for &(cell, top) in &beside {
            assert!(
                by_water(fine, &save, &g, (cell, top)),
                "{place}: cell {cell}"
            );
            let m = material_of(fine, &save, (cell, top)).unwrap();
            if g.bait(m, cell, top as u16, false, true).is_some() {
                baits += 1;
            }
            assert_eq!(g.bait(m, cell, top as u16, true, true), None, "placed");
        }
        assert!(
            baits > 0 && baits < beside.len(),
            "{place}: {baits} of {}",
            beside.len()
        );
        for &(cell, top) in &far {
            assert!(
                !by_water(fine, &save, &g, (cell, top)),
                "{place}: far cell {cell}"
            );
        }
    }

    /// A river inland, its water metres over the sea: the river run's own
    /// spawn, in a river near its source.
    #[test]
    fn earth_by_a_river_inland_gives_bait() {
        let anchor =
            super::super::spawn_direction(&super::super::Launch::parse(&["--walk-river".into()]));
        let (fine, _) = pbd_app::planet::test_ground(anchor);
        // Water whose top is 3 m and more over the sea's level: a river's.
        check(&fine, |w| column::layer_altitude(w) >= 3.0, "river");
    }

    /// The shore: the ground at the sea's waterline nearest the default
    /// spawn, the sea's water at its level.
    #[test]
    fn earth_by_the_sea_gives_bait() {
        let default = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let shore = pbd_app::planet::nearest_ground_near(default, 0.5..4.0).expect("a shore");
        let (fine, _) = pbd_app::planet::test_ground(shore);
        let sea = column::layer_at(-0.5).unwrap();
        check(&fine, |w| w == sea, "sea");
    }

    /// Three baits dug while "Dig for bait" is open, each raised as the dig
    /// raises a find (`Gained`, one, `Found`), meet its `dig bait 3`.
    #[test]
    fn three_baits_dug_meet_the_mission() {
        use pbd_app::missions::{MissionChain, Missions};
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let (recipes, _) = pbd_app::config::recipe_book();
        app.insert_resource(recipes)
            .insert_resource(pbd_app::config::FaunaConfig(
                ron::from_str(include_str!("../../../../assets/config/fauna.ron")).unwrap(),
            ))
            .insert_resource(pbd_app::config::HusbandryConfig(Default::default()))
            .insert_resource(WorldSave::memory_only())
            .insert_resource(pbd_app::hotbar::Hotbar::default())
            .insert_resource(pbd_app::fish::ToolSlot(
                pbd_core::inventory::Equipment::new_world(),
            ))
            .add_plugins(pbd_app::missions::MissionsPlugin);
        app.update();
        // Everything "Dig for bait" needs, done.
        let chain = app.world().resource::<MissionChain>().0.clone();
        let mut need = chain.get("bait").expect("the bait mission").needs.clone();
        while let Some(id) = need.pop() {
            let mut missions = app.world_mut().resource_mut::<Missions>();
            if missions.progress.done.insert(id.clone()) {
                need.extend(chain.get(&id).map(|m| m.needs.clone()).unwrap_or_default());
            }
        }
        app.update();
        let bait = chain.get("bait").unwrap();
        let dug = |app: &App| app.world().resource::<Missions>().progress.counts(bait)[0];
        assert_eq!(dug(&app), 0);
        assert_eq!(
            pbd_core::missions::item_code(Item::Good(Good::BAIT)),
            "bait"
        );
        for n in 1..=3 {
            app.world_mut().write_message(pbd_app::hotbar::Gained {
                item: Item::Good(Good::BAIT),
                count: 1,
                how: pbd_app::hotbar::How::Found,
            });
            app.update();
            assert_eq!(dug(&app), n, "bait {n}");
        }
    }
}

/// `cooking` design S9 (owner, 2026-12-05: "I also can't break firepit like
/// I can with torch"): the eye ray stops at a light standing on the ground,
/// so the campfire, as the torch, is aimed at and broken, and gives itself
/// back by the same rule a server settles.
#[cfg(test)]
mod light_aim_tests {
    use super::*;

    /// A column of ground to layer 199 with `light` on it at 200, looked at
    /// from above: what the march stops at.
    fn aim_down_at(light: Material) -> Option<aim::Target> {
        let material = |layer: usize| match layer {
            0..=199 => Material::Dirt,
            200 => light,
            _ => Material::Air,
        };
        aim::march_to(Vec3::new(0.0, 0.0, 203.5), Vec3::NEG_Z, 5.0, |p| {
            let layer = p.z.floor() as usize;
            let m = material(layer);
            let walked = !(m == Material::Air || m.is_lamp());
            Some(met_by_eye(
                Sample {
                    cell: 7,
                    layer,
                    solid: walked,
                },
                Some(m),
            ))
        })
    }

    #[test]
    fn the_eye_meets_a_campfire_as_it_meets_a_torch() {
        for light in [Material::Torch, Material::Campfire] {
            let target = aim_down_at(light).expect("met");
            assert_eq!(target.dig.layer, 200, "{light:?} is aimed at");
            // the same class, so the same break time, as the torch
            assert_eq!(
                pbd_core::dig::Class::of(light),
                pbd_core::dig::Class::of(Material::Torch)
            );
        }
        // air over the ground: the ground is what is met
        assert_eq!(aim_down_at(Material::Air).unwrap().dig.layer, 199);
    }

    /// Broken, a campfire (lit, as every campfire is) leaves its cell as
    /// air and floats the campfire back, as a torch does.
    #[test]
    fn a_broken_campfire_gives_itself_back() {
        let slots = pbd_core::inventory::Slots::default();
        for light in [Material::Torch, Material::Campfire] {
            let ask = pbd_core::accept::Ask {
                cell: 7,
                layer: 200,
                material: Material::Air,
                was: light,
                lamp_in_column: true,
                hands: Hands::Take,
            };
            let taken = pbd_core::accept::edit(ask, &slots, || {
                pbd_core::accept::yield_of(
                    pbd_app::planet::terrain_config(),
                    &pbd_core::edits::Edits::new(),
                    light,
                    7,
                    200,
                )
            })
            .expect("broken");
            assert_eq!(taken.floats, Some(Item::Block(light)), "{light:?}");
        }
    }
}
