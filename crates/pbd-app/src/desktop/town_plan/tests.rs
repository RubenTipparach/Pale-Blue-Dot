use super::*;
use pbd_app::towns::Held;
use pbd_core::settlement::record::Town;
use pbd_core::sites::{Site, SiteKind};
use std::collections::BTreeMap;

fn towns(at: &[(u32, Vec3)]) -> Towns {
    let held = at
        .iter()
        .map(|&(id, direction)| Held {
            site: Site {
                id,
                kind: SiteKind::Village,
                direction: direction.normalize(),
                name: "Holbrook".into(),
                capital: false,
                home: false,
                pinned: false,
                river: false,
            },
            town: Town {
                site: id,
                template: "village".into(),
                layout: 1,
                terrace: 0,
                anchor: (0, 0),
                cells: Vec::new(),
                levels: Vec::new(),
                buildings: Vec::new(),
                over_sea: Vec::new(),
            },
        })
        .collect();
    Towns::holding(held, vec![])
}

/// A save whose towns have met the steward: each has its plan.
fn save_for(towns: &Towns) -> WorldSave {
    let mut save = WorldSave::memory_only();
    tg::step_towns(
        &mut save,
        towns,
        &Sites::default(),
        &BTreeMap::new(),
        tg::tunables(),
        1,
    );
    save
}

/// Task 4.1: PLAN on the map opens the plan of the town nearest the map's
/// middle, and BACK goes back to the map.
#[test]
fn the_map_opens_the_nearest_towns_plan_and_back_returns() {
    let middle = pbd_core::geo::unproject(Vec2::splat(0.5));
    let other = middle.any_orthonormal_vector();
    let towns = towns(&[(4, other), (9, middle)]);
    let save = save_for(&towns);
    let mut app = App::new();
    app.insert_resource(Screen::Map)
        .insert_resource(MapView::default())
        .insert_resource(towns)
        .insert_resource(save)
        .init_resource::<TownPlanView>()
        .init_resource::<Talking>()
        .add_systems(Update, (open_from_map, press).chain());
    app.world_mut()
        .spawn((MapButton::TownPlan, Interaction::Pressed));
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::TownPlan);
    assert_eq!(app.world().resource::<TownPlanView>().site, Some(9));
    app.world_mut()
        .spawn((PlanButton::Back, Interaction::Pressed));
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::Map);
}

/// Task 4.1: the street brush on the plan marks the cell under the pointer
/// through the checked rule, written as the player; pressed on the mark
/// again it comes off.
#[test]
fn the_street_brush_marks_the_cell_under_the_pointer() {
    let towns = towns(&[(9, Vec3::new(0.3, 0.8, 0.5))]);
    let save = save_for(&towns);
    let plan = tg::plan_of(&save, 9).unwrap();
    let cells = tg::claim_cells(&towns.held[0], plan.radius);
    assert!(cells.len() > 100, "a claim of {} cells", cells.len());
    let size = Vec2::new(VIEW_W, VIEW_H) * IMG_SCALE as f32;
    let fit = Fit::of(&cells, size);
    let target = cells[cells.len() / 3];
    let normalized = fit.to_image(target.at) / size - Vec2::splat(0.5);
    let mut app = App::new();
    let mut view = TownPlanView::default();
    view.open(9, Screen::Board, None);
    view.brush = Brush::ALL.iter().position(|b| *b == Brush::Street).unwrap();
    app.insert_resource(Screen::TownPlan)
        .insert_resource(towns)
        .insert_resource(save)
        .insert_resource(view)
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, input);
    app.world_mut().spawn((
        PlanImage,
        RelativeCursorPosition {
            normalized: Some(normalized),
            cursor_over: true,
        },
    ));
    let click = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let mut b = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        b.release(MouseButton::Left);
        b.clear();
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
    };
    click(&mut app);
    let marked = tg::plan_of(app.world().resource::<WorldSave>(), 9).unwrap();
    assert_eq!(marked.streets, vec![target.key]);
    click(&mut app);
    let unmarked = tg::plan_of(app.world().resource::<WorldSave>(), 9).unwrap();
    assert!(unmarked.streets.is_empty());
}

/// Task 4.1: a plot is refused where it fronts no street, and said so;
/// beside a marked street it is laid as the player's; the player erases
/// their own plot.
#[test]
fn plots_are_checked_painted_and_erased() {
    let towns = towns(&[(9, Vec3::new(-0.2, 0.4, 0.9))]);
    let mut save = save_for(&towns);
    let plan = tg::plan_of(&save, 9).unwrap();
    let cells = tg::claim_cells(&towns.held[0], plan.radius);
    let mut view = TownPlanView::default();
    view.open(9, Screen::Map, None);
    // Two touching cells near the middle, and a third beside the second.
    let near = |k: u64| -> Vec<u64> {
        pbd_core::roads::neighbours(k as u32)
            .into_iter()
            .map(u64::from)
            .filter(|n| cells.iter().any(|c| c.key == *n))
            .collect()
    };
    let a = cells
        .iter()
        .min_by(|x, y| x.at.length().total_cmp(&y.at.length()))
        .unwrap()
        .key;
    let b = near(a)[0];
    let s = near(b)
        .into_iter()
        .find(|n| *n != a && !near(a).contains(n))
        .unwrap();
    let paint = PlanEdit::Paint {
        cells: vec![a, b],
        kind: PlotKind::House,
    };
    assert!(!apply(&mut save, &towns, &mut view, &paint));
    assert_eq!(
        view.note,
        tg::refused_line(pbd_core::town_growth::layout::EditRefused::Plot(
            pbd_core::town_growth::PlotRefused::NoStreet
        ))
    );
    assert!(apply(
        &mut save,
        &towns,
        &mut view,
        &PlanEdit::Street { cell: s }
    ));
    assert!(apply(&mut save, &towns, &mut view, &paint));
    let laid = tg::plan_of(&save, 9).unwrap();
    let mine = laid.plots.iter().find(|p| p.by == Some(0)).unwrap();
    assert_eq!(mine.kind, PlotKind::House);
    assert!(mine.cells.contains(&a) && mine.cells.contains(&b));
    assert!(apply(
        &mut save,
        &towns,
        &mut view,
        &PlanEdit::Erase { cell: a }
    ));
    assert!(
        tg::plan_of(&save, 9)
            .unwrap()
            .plots
            .iter()
            .all(|p| p.by.is_none())
    );
    // The fit maps a cell's middle back to that cell.
    let fit = Fit::of(&cells, Vec2::new(600.0, 600.0));
    for c in cells.iter().step_by(17) {
        assert_eq!(
            tg::cell_near(&cells, fit.to_plan(fit.to_image(c.at))),
            Some(c.key)
        );
    }
}
