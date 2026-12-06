//! MEASUREMENT (`crop-water` 5.3, 6.7): `PBD_WATER_SHOT=<full|empty|sea|can|fullcan>:<frame>[:<press>]`,
//! a capture instrument for the stills of F with a bucket in hand. Once the
//! walker stands, the look turns onto the ground two metres ahead; on the
//! FRAME-th frame the block the eye meets is tilled and a wheat sown on it
//! (through `apply_edit` and the plot's own record, as the shovel and a seed
//! do), and a bucket of water (`full`) or an empty bucket (`empty`) is put
//! in the selected slot. With a third part, F is pressed on that frame, and
//! `farm::use_key` waters as it does for a player. `torch:<frame>` only puts
//! two torches in the selected slot (`dual-wield` 1b.3: with `--tool` and
//! `--break`, mining with a torch beside the tool). `hand:<frame>:<press>`
//! sows the wheat and leaves the hand empty, so F shows the growing crop's
//! hint (`crop-water` design 10). Nothing reads it in the game.

/// `hand`: the slot is left empty after the sowing.
fn bare_hand() -> bool {
    std::env::var("PBD_WATER_SHOT").is_ok_and(|v| v.starts_with("hand:"))
}

use super::digging::{Aim, Edited, Hands, apply_edit};
use bevy::prelude::*;
use pbd_app::drops::Drops;
use pbd_app::planet::{PlanetContact, PlanetFine};
use pbd_app::saves::WorldSave;
use pbd_core::farming::{Crop, Plot};
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Stack};
use pbd_core::terrain::Material;

/// What the instrument was asked for: the item, the sowing frame and the
/// frame F is pressed on.
pub fn wanted() -> Option<(Item, u32, Option<u32>)> {
    let value = std::env::var("PBD_WATER_SHOT").ok()?;
    let mut parts = value.split(':');
    let bucket = match parts.next()? {
        "empty" => Item::Good(Good::BUCKET),
        "torch" => Item::Block(Material::Torch),
        // `crop-water` design 12: the sea bucket, and the watering can
        // empty and full.
        "sea" => Item::Good(Good::SEA_BUCKET),
        "can" => Item::Good(Good::WATERING_CAN),
        "fullcan" => Item::Good(Good::FULL_WATERING_CAN),
        _ => Item::Good(Good::WATER_BUCKET),
    };
    let sow = parts.next()?.parse().ok()?;
    let press = parts.next().and_then(|p| p.parse().ok());
    Some((bucket, sow, press))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn script(
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut state: ResMut<pbd_app::walking::WalkingState>,
    aim: Res<Aim>,
    sun: Res<pbd_app::sky::Sun>,
    (mut fine, mut contact, mut save, mut slots, mut drops): (
        ResMut<PlanetFine>,
        ResMut<PlanetContact>,
        ResMut<WorldSave>,
        ResMut<super::slots::Hotbar>,
        ResMut<Drops>,
    ),
    mut count: Local<u32>,
    mut ahead: Local<Option<Vec3>>,
) {
    let Some((bucket, sow_at, press_at)) = wanted() else {
        return;
    };
    if !state.active {
        return;
    }
    state.scripted = true;
    state.captured = true;
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let up = eye.normalize_or(Vec3::Y);
    let forward = *ahead.get_or_insert_with(|| {
        transform
            .forward()
            .as_vec3()
            .reject_from(up)
            .normalize_or(Vec3::X)
    });
    state.look_toward(forward * 2.0 - up * 1.3);
    *count += 1;
    if *count == sow_at && bucket == Item::Block(Material::Torch) {
        let at = slots.0.selected();
        slots.0.set(at, Some(Stack::new(bucket, 2)));
        info!("WATER_SHOT two torches in hand");
        return;
    }
    if *count == sow_at {
        let Some(target) = aim.target.as_ref() else {
            warn!("WATER_SHOT no block in sight on frame {sow_at}");
            return;
        };
        let (cell, layer) = (target.dig.cell, target.dig.layer);
        let now_s = sun.clock.seconds;
        let tilled = apply_edit(
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut save,
                slots: &mut slots,
                drops: &mut drops,
                now_s,
            },
            Hands::Till(None),
            cell,
            layer,
            Material::Tilled,
        );
        let plot = Plot::sown(layer as u16, Crop::WHEAT, now_s - 3.0 * 3600.0);
        let stored = save.store_with_hands(
            super::farm::plot_record(cell, &plot),
            pbd_core::farming::PLOT_SCHEMA,
            &slots.0,
        );
        let at = slots.0.selected();
        slots
            .0
            .set(at, (!bare_hand()).then(|| Stack::new(bucket, 1)));
        info!(
            "WATER_SHOT sowed wheat on cell {cell} layer {layer} (tilled {tilled:?}, stored \
             {stored}) with {:?} in hand",
            bucket
        );
    }
    if press_at == Some(*count) {
        keys.press(KeyCode::KeyF);
        info!("WATER_SHOT pressed F on frame {}", *count);
    } else if press_at.is_some_and(|p| *count == p + 1) {
        keys.release(KeyCode::KeyF);
    }
}
