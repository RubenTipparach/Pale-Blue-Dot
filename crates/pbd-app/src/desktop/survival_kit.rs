//! Capture instruments for `survival-mode` task 4.10 (measurement only:
//! nothing a player meets). `--survival-kit` puts one of each survival good
//! and both new stations in the pack, as a player who had made them would
//! carry them, so a `--menu pack` capture shows their icons. `--lay-weapons
//! <m>` lays one of each weapon as a drop in a row that far ahead of the
//! eye, as a dropped or thrown one lies. A capture's save is memory-only.

use super::slots::Hotbar;
use bevy::prelude::*;
use pbd_app::drops::Drops;
use pbd_core::drops::ItemDrop;
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::terrain::Material;

/// The goods `--survival-kit` gives, in the pack's order.
pub const KIT: [&str; 21] = [
    "raw-meat",
    "hide",
    "bone",
    "feather",
    "straw",
    "stone-spear",
    "bronze-spear",
    "iron-spear",
    "bow",
    "stone-arrow",
    "bone-arrow",
    "bronze-arrow",
    "bronze-hunting-axe",
    "iron-hunting-axe",
    "bronze-sword",
    "iron-sword",
    "straw-hat",
    "wool-cloak",
    "bedroll",
    "meat-stew",
    // The still is filled from a bucket of sea water.
    "bucket",
];

/// `--survival-kit`: the kit given once a world, topped up to its counts
/// (validation pass 3: a `--new-world` start gave it to the first world
/// only, so the second had no still; and each resume of a checkpoint gave
/// it again until the pack was full and a crafted campfire had no room).
pub fn give_kit(
    launch: Res<super::Launch>,
    hotbar: Option<ResMut<Hotbar>>,
    save: Option<Res<pbd_app::saves::WorldSave>>,
    mut done: Local<Option<u64>>,
) {
    let (Some(mut hotbar), Some(save)) = (hotbar, save) else {
        return;
    };
    if !launch.survival_kit || *done == Some(save.serial()) {
        return;
    }
    *done = Some(save.serial());
    let mut slots = hotbar.0.clone();
    for (item, n) in kit_items() {
        let short = n.saturating_sub(u16::try_from(slots.count(item)).unwrap_or(u16::MAX));
        if short > 0 {
            slots.give(item, short);
        }
    }
    hotbar.0 = slots;
    info!("SURVIVAL_KIT given");
}

/// The kit's items and how many of each.
fn kit_items() -> Vec<(Item, u16)> {
    let mut items = Vec::new();
    for code in KIT {
        let Some(good) = Good::by_code(code) else {
            warn!("--survival-kit: no good {code}");
            continue;
        };
        items.push((Item::Good(good), good.stack_limit().min(4)));
    }
    for m in [Material::TanningRack, Material::Still] {
        items.push((Item::Block(m), 1));
    }
    items
}

/// The kits `--yard-kit <smelt|yard>` gives (vehicle-yards, "Desktop
/// playtest of PR #176"). Each is small enough to leave room in the pack
/// for what the bot digs, and carries a stack of dirt for its get-out
/// routine (CLAUDE.md, "A bot is never stuck").
/// `smelt`: the seven stations, a water mill and poles, and the chains'
/// inputs.
pub const SMELT_KIT: [&str; 7] = [
    "coal",
    "iron-ingot",
    "block:sand",
    "fibre",
    "log",
    "wool",
    "block:dirt",
];
/// `yard`: what the yards' and hangars' pieces cost, and a ship's blocks.
pub const YARD_KIT: [&str; 33] = [
    "block:dirt",
    "mallet",
    "iron-hammer",
    "log",
    "planks",
    "stone",
    "crushed-stone",
    "cement",
    "gravel",
    "rope",
    "iron-ingot",
    "steel-plate",
    "steel-bar",
    "iron-fittings",
    "glass",
    "ship-keel",
    "ship-hull",
    "ship-ballast",
    "ship-bulkhead",
    "ship-deck",
    "ship-hold",
    "ship-cabin",
    "ship-hatch",
    "ship-mast",
    "ship-sail",
    "ship-rudder",
    "ship-helm",
    "ship-capstan",
    "ship-rail",
    "ship-lantern",
    "ship-oar-bench",
    "ship-gangway",
    "ship-propeller",
];

/// `--yard-kit`: the kit named, topped up to full stacks on the world's
/// first frame and every five seconds after, as a player fetches goods from
/// the store a site's bill outruns the pack (a shipyard's is 786 stone).
pub fn give_yard_kit(
    launch: Res<super::Launch>,
    hotbar: Option<ResMut<Hotbar>>,
    save: Option<ResMut<pbd_app::saves::WorldSave>>,
    time: Res<Time>,
    sites: Option<Res<pbd_app::construction::Sites>>,
    builds: Option<Res<pbd_app::builds::Builds>>,
    data: Option<Res<pbd_app::construction::PlannerData>>,
    mut done: Local<Option<(u64, f32)>>,
) {
    let (Some(mut hotbar), Some(mut save), Some(sites), Some(builds), Some(data)) =
        (hotbar, save, sites, builds, data)
    else {
        return;
    };
    let Some(kit) = launch.yard_kit.as_deref() else {
        return;
    };
    let now = time.elapsed_secs();
    if done.is_some_and(|(serial, at)| serial == save.serial() && now - at < 5.0) {
        return;
    }
    let first = done.is_none_or(|(serial, _)| serial != save.serial());
    *done = Some((save.serial(), now));
    let mut items: Vec<(Item, u16)> = Vec::new();
    let codes: &[&str] = if kit == "smelt" {
        for m in [
            Material::CokeOven,
            Material::BlastFurnace,
            Material::AdvancedBlastFurnace,
            Material::RollingMill,
            Material::GlassKiln,
            Material::Loom,
            Material::TarKiln,
            Material::WaterMill,
        ] {
            items.push((Item::Block(m), 1));
        }
        items.push((Item::Block(Material::PowerPole), 8));
        &SMELT_KIT
    } else {
        &YARD_KIT
    };
    for code in codes {
        match pbd_core::station::item_named(code) {
            Some(item @ Item::Good(good)) => items.push((item, good.stack_limit())),
            Some(item) => items.push((item, 64)),
            None => warn!("--yard-kit: no item {code}"),
        }
    }
    // The yard kit (owner, 2026-12-04: materials never sit in the pack):
    // the pack keeps its tools and one stack of dirt to climb out by; the
    // site's goods go into its supply crate, topped up there, and any of
    // them in the pack are moved into it.
    if kit == "yard" {
        // Once a run: the crate filled once, never a refill (owner,
        // 2026-12-04: "every time it removes log you put more in").
        static FILLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        // Again only when the game says a good is short (the bot reads it).
        static SHORT_SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let short_now = super::construction::SITE_SHORT.load(std::sync::atomic::Ordering::Relaxed);
        if FILLED.load(std::sync::atomic::Ordering::Relaxed)
            && SHORT_SEEN.swap(short_now, std::sync::atomic::Ordering::Relaxed) == short_now
        {
            return;
        }
        let mut slots = hotbar.0.clone();
        let dirt = Item::Block(Material::Dirt);
        let short = 64u16.saturating_sub(u16::try_from(slots.count(dirt)).unwrap_or(u16::MAX));
        if short > 0 {
            slots.give(dirt, short);
        }
        // The site's tools in the pack: the mallet for stone, the hammer
        // for wood (2026-12-04: no hammer, and "build scaffolding" sat on F).
        for (item, _) in items.iter().copied().filter(|(i, _)| item_is_tool(*i)) {
            if slots.count(item) == 0 {
                slots.give(item, 1);
            }
        }
        // The site with a crate, and what its unbuilt pieces still need.
        let site = sites.by_id.iter().find_map(|(id, shown)| {
            pbd_app::construction::supply_of(&save, *id).map(|c| (c, shown))
        });
        if let Some((c, shown)) = site {
            let need = pbd_core::building::site::still_needed(
                &shown.charted,
                &builds.pieces,
                data.costs_for(shown.body.bill),
                &data.tun,
            )
            .unwrap_or_default();
            let mut hold = pbd_app::chests::read(&save, c.cell, c.layer);
            // The whole bill, once (2026-12-04: the first line read 30 of
            // 80): every good the unbuilt pieces need, the ones the kit
            // lacks too, in full stacks while slots last; past twenty
            // stacks the rest rides on its good's last stack (a playtest
            // crate, never a player's). The pack's copies move in.
            for slot in hold.slots.iter_mut() {
                *slot = None;
            }
            for (name, n) in &need {
                let Some(item) = pbd_core::station::item_named(name) else {
                    warn!("--yard-kit: no item {name}");
                    continue;
                };
                let carried = slots.count(item);
                if carried > 0 && !item_is_tool(item) && item != dirt {
                    slots.take_item(item, u16::try_from(carried).unwrap_or(u16::MAX));
                }
                let limit = u32::from(item.stack_limit().max(1));
                let mut left = *n;
                while left > 0 {
                    let take = left.min(limit);
                    if let Some(slot) = hold.slots.iter_mut().find(|s| s.is_none()) {
                        *slot = Some(pbd_core::inventory::Stack::new(item, take as u16));
                        left -= take;
                    } else if let Some(st) = hold
                        .slots
                        .iter_mut()
                        .rev()
                        .flatten()
                        .find(|st| st.item == item)
                    {
                        st.count = u16::try_from(u32::from(st.count) + left).unwrap_or(u16::MAX);
                        left = 0;
                    } else {
                        warn!("--yard-kit: crate full before {name}");
                        left = 0;
                    }
                }
            }
            info!("YARD_KIT crate stocked with the bill: {need:?}");
            pbd_app::chests::store(&mut save, c.cell, c.layer, &hold, &slots);
            FILLED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if slots != hotbar.0 {
            hotbar.0 = slots;
        }
        if first {
            info!("YARD_KIT given");
        }
        return;
    }
    let mut slots = hotbar.0.clone();
    for (item, n) in items {
        let short = n.saturating_sub(u16::try_from(slots.count(item)).unwrap_or(u16::MAX));
        if short > 0 {
            slots.give(item, short);
        }
    }
    if slots != hotbar.0 {
        hotbar.0 = slots;
    }
    if first {
        info!("YARD_KIT given");
    }
}

/// `--intro-done`: the intro's results owned, once: stone axe, shovel and
/// pickaxe in the tool slot (recorded in the save), a workbench and a
/// campfire in the pack. The missions are marked by
/// [`pbd_app::missions::IntroDone`].
pub fn give_intro(
    launch: Res<super::Launch>,
    hotbar: Option<ResMut<Hotbar>>,
    tools: Option<ResMut<pbd_app::fish::ToolSlot>>,
    save: Option<ResMut<pbd_app::saves::WorldSave>>,
    mut done: Local<Option<u64>>,
) {
    let (Some(mut hotbar), Some(mut tools), Some(mut save)) = (hotbar, tools, save) else {
        return;
    };
    // Once a world: a `--new-world` start opens a second world after the
    // first (Day pass 2: the kit went to the first and the cold leg had no
    // campfire to set down).
    if !launch.intro_done || *done == Some(save.serial()) {
        return;
    }
    *done = Some(save.serial());
    use pbd_core::inventory::{Tier, Tool};
    for tool in [Tool::Axe, Tool::Shovel, Tool::Pickaxe] {
        let _ = tools.0.grant(tool, Tier::Stone);
    }
    save.record_hand(&tools.0);
    let mut slots = hotbar.0.clone();
    for m in [Material::Workbench, Material::Campfire] {
        if slots.count(Item::Block(m)) == 0 {
            slots.give(Item::Block(m), 1);
        }
    }
    hotbar.0 = slots;
    info!("INTRO_DONE tools and stations given");
}

/// `--lay-weapons <m>`: lay each weapon as a drop, in a row across the
/// view that far ahead, once the eye has found the ground.
pub fn lay_weapons(
    launch: Res<super::Launch>,
    drops: Option<ResMut<Drops>>,
    origin: Option<Res<pbd_app::sim_origin::SimFrame>>,
    walker: Query<&Transform, With<pbd_app::walking::Walker>>,
    cameras: Query<&GlobalTransform, With<pbd_app::walking::WalkingCamera>>,
    time: Option<Res<pbd_app::sky::Sun>>,
    mut frames: Local<u32>,
) {
    let (Some(ahead_m), Some(mut drops), Some(origin)) = (launch.lay_weapons, drops, origin) else {
        return;
    };
    *frames += 1;
    if *frames != 90 {
        return;
    }
    let (Ok(feet), Some(eye)) = (walker.single(), cameras.iter().next()) else {
        return;
    };
    let origin = origin.0;
    let up = origin.up_at(feet.translation);
    let look = eye.forward().as_vec3();
    let ahead = (look - up * look.dot(up)).normalize_or(up.any_orthonormal_vector());
    let right = ahead.cross(up);
    let now = time.map_or(0.0, |s| s.clock.seconds);
    let base = feet.translation + ahead * ahead_m;
    let weapons = pbd_app::weapon_models::WEAPONS;
    for (k, good) in weapons.iter().take(11).enumerate() {
        let across = (k as f32 - 5.0) * 0.6;
        let at = base + right * across + ahead * ((k % 2) as f32 * 0.6)
            - up * (pbd_app::walking::HALF_HEIGHT - 0.3);
        let world = origin.to_world(at);
        drops.live.push(ItemDrop {
            id: 9_000_000 + k as u64,
            item: Item::Good(*good),
            count: 1,
            position: world.pos,
            made_s: now,
        });
    }
    info!("LAY_WEAPONS {} ahead {ahead_m} m", weapons.len().min(11));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kit tops a pack up to its counts: a second give adds nothing
    /// (validation pass 3: resumed checkpoints filled the pack).
    #[test]
    fn the_kit_tops_up_and_never_piles_on() {
        let items = kit_items();
        assert!(items.contains(&(Item::Block(Material::Still), 1)));
        let mut slots = pbd_core::inventory::Slots::default();
        for round in 0..2 {
            for &(item, n) in &items {
                let short = n.saturating_sub(u16::try_from(slots.count(item)).unwrap_or(u16::MAX));
                if short > 0 {
                    slots.give(item, short);
                }
            }
            for &(item, n) in &items {
                assert_eq!(slots.count(item), u32::from(n), "round {round}: {item:?}");
            }
        }
    }
}

/// A tool the kit gives (kept in the pack).
fn item_is_tool(item: Item) -> bool {
    ["mallet", "iron-hammer"]
        .iter()
        .any(|c| pbd_core::station::item_named(c) == Some(item))
}
