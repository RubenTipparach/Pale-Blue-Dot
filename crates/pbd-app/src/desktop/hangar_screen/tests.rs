//! `vehicle-yards` 8.4 and 8.3: F on a finished hangar's bench opens its
//! parts panel, on an unfinished one says why; a part is queued at the
//! bench from the pack.

use super::*;
use bevy::time::TimeUpdateStrategy;
use pbd_app::builds::Builds;
use pbd_app::construction::set_out;
use pbd_core::building::Piece;
use pbd_core::building::hangar::{self, HangarPlan};
use pbd_core::building::shipyard::Part;
use std::time::Duration;

/// A hangar, every piece built but those of `held`, and the eye a few
/// metres from its bench looking at it.
fn app_at_a_bench(held: Option<Part>) -> App {
    let data = pbd_app::construction::load();
    let preset = data.presets.yard("hangar").unwrap().clone();
    let d = Vec3::new(0.31, 0.62, -0.72).normalize();
    let origin = pbd_core::roads::nearest_key(d).unwrap();
    let body = hangar::site_body(
        &preset,
        HangarPlan {
            preset: "hangar".into(),
            floor: 200,
        },
        origin,
        0,
    );
    let mut save = WorldSave::memory_only();
    let site = set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let pieces: Vec<Piece> = sites.by_id[&site]
        .charted
        .iter()
        .map(|(_, p)| p.clone())
        .filter(|p| held.is_none() || pbd_core::building::yard::part_of(p) != held)
        .collect();
    let mut builds = Builds::default();
    builds.follow_save(&save);
    assert!(builds.place(&mut save, pieces));
    let bench = benches(&sites, &data.presets, &builds.pieces).remove(0);
    let (up, foot) = pbd_app::dock::cell_foot(bench.cell, bench.floor).unwrap();
    let target = foot + up;
    let side = up.any_orthonormal_vector();
    let eye = target + side * 3.0;
    let hotbar = Hotbar::restore(&mut save);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(save)
        .insert_resource(hotbar)
        .insert_resource(sites)
        .insert_resource(builds)
        .insert_resource(data)
        .insert_resource(Screen::Playing)
        .insert_resource(pbd_app::walking::WalkingReadout {
            active: true,
            captured: true,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Interact>()
        .init_resource::<FarmNote>()
        .init_resource::<StationAt>()
        .init_resource::<HangarPanel>()
        .add_systems(Last, |mut k: ResMut<ButtonInput<KeyCode>>| k.clear())
        .add_systems(Update, (open, finish_open).chain());
    app.world_mut().spawn((
        Camera3d::default(),
        Camera::default(),
        Transform::from_translation(eye).looking_at(target, up),
    ));
    app.update();
    app
}

fn press_f(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyF);
    app.update();
}

#[test]
fn f_on_a_finished_hangars_bench_opens_its_parts_panel() {
    let mut app = app_at_a_bench(None);
    press_f(&mut app);
    assert_eq!(*app.world().resource::<Screen>(), Screen::Forge);
    let at = app
        .world()
        .resource::<StationAt>()
        .0
        .expect("the bench's station");
    assert_eq!(at.1, pbd_core::station::YARD_BENCH_LAYER);
    let save = app.world().resource::<WorldSave>();
    let row = super::super::craft::station_row_at(save, at.0, at.1).unwrap();
    assert_eq!(row.code, "hangar-bench");
    // Its recipes are the parts', and a part is queued from the pack.
    let recipes =
        pbd_app::config::Recipes(pbd_core::station::RecipeFile::default().resolve().unwrap());
    assert_eq!(recipes.0.at("hangar-bench").count(), 21);
    let mut hotbar = Hotbar(app.world().resource::<Hotbar>().0.clone());
    hotbar
        .0
        .give(Item::Good(pbd_core::goods::Good::STEEL_INGOT), 1);
    hotbar.0.give(Item::Good(pbd_core::goods::Good::CLOTH), 1);
    let mut note = FarmNote::default();
    let mut save = app.world_mut().resource_mut::<WorldSave>();
    assert!(super::super::craft::queue(
        &mut save,
        &mut hotbar,
        None,
        &recipes,
        super::super::craft::station_id(Some(at)),
        "part-wing",
        0.0,
        &mut note,
        0.0,
    ));
    assert_eq!(
        hotbar
            .0
            .count(Item::Good(pbd_core::goods::Good::STEEL_INGOT)),
        0
    );
}

#[test]
fn f_on_an_unfinished_hangars_bench_says_why() {
    let mut app = app_at_a_bench(Some(Part::HangarLamp));
    press_f(&mut app);
    assert_eq!(*app.world().resource::<Screen>(), Screen::Playing);
    assert!(app.world().resource::<StationAt>().0.is_none());
    let note = &app.world().resource::<FarmNote>().text;
    // How many pieces are left, not a bare "finish it".
    let sites = app.world().resource::<Sites>();
    let site = *sites.by_id.keys().next().expect("the hangar's site");
    let built = &app.world().resource::<pbd_app::builds::Builds>().pieces;
    let want = pbd_app::construction::unfinished_note(sites, site, built).to_string();
    assert_ne!(want, tr("hangar.unfinished").to_string());
    assert_eq!(*note, want.to_uppercase());
}
