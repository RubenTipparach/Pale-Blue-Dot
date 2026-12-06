//! Shut screens out of the UI's per-frame passes (`memory-leak`, towns at
//! 60 fps, cut 5).
//!
//! Bevy lays out, clips, stacks and hit-tests every UI node under every root
//! each frame, shown or not, and the game builds its big screens (settings,
//! the mission tree, the map, the stations) at startup and shuts them with
//! `Display::None`: about 6,500 of the UI's 8,500 nodes sit in shut screens.
//! A root shut for [`SHUT_FRAMES`] frames, with [`MIN_NODES`] nodes or more
//! under it, is made a child of one hidden entity that is not a UI node, so
//! it is no root and no UI pass reaches it. The game's systems still find
//! and fill it by its components. The frame anything sets its display back,
//! it is unparked before that frame's layout, so it opens when asked, as
//! before. Nothing drawn changes: a shut screen draws nothing either way.
//!
//! Unparking marks every `Children` under the screen changed. Bevy's layout
//! attaches a node's new children only on the frame they are added, and
//! only under a root it walks, so text rebuilt while its screen was parked
//! (a station's CRAFT word, the pack's counts) was in the ECS and never laid
//! out (`starter-missions`, "The CRAFT word never goes missing").
//! `PBD_UI_PARK_OFF` leaves every root where it is, for an A/B.

use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};

/// Frames a root stays shut before it is parked: a panel that blinks shut
/// for a frame or two is never moved.
const SHUT_FRAMES: u32 = 30;

/// Nodes under a root (itself included) worth parking it for.
const MIN_NODES: usize = 64;

pub struct UiParkPlugin;

impl Plugin for UiParkPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("PBD_UI_PARK_OFF").is_some() {
            return;
        }
        app.add_systems(Startup, spawn_park).add_systems(
            PostUpdate,
            park_shut_screens.before(bevy::ui::UiSystems::Prepare),
        );
    }
}

/// The one entity shut screens are parked under: no `Node`, and hidden, so
/// what is under it is neither laid out nor drawn.
#[derive(Component)]
pub struct UiPark;

fn spawn_park(mut commands: Commands) {
    commands.spawn((UiPark, Visibility::Hidden));
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn park_shut_screens(
    mut commands: Commands,
    park: Single<(Entity, Option<&Children>), With<UiPark>>,
    roots: Query<(Entity, &Node), Without<ChildOf>>,
    nodes: Query<&Node>,
    mut visibility: Query<&mut Visibility>,
    mut children: Query<&mut Children, Without<UiPark>>,
    mut shut: Local<HashMap<Entity, u32>>,
    mut small: Local<HashSet<Entity>>,
) {
    let (park, parked) = *park;
    // Opened: back to a root before this frame's layout. Its visibility is
    // touched so it is propagated again from its own, not the park's, and
    // every child list under it, so this frame's layout attaches whatever
    // was built or rebuilt while no UI pass reached it.
    for &screen in parked.into_iter().flatten() {
        if nodes.get(screen).is_ok_and(|n| n.display != Display::None) {
            commands.entity(screen).remove::<ChildOf>();
            if let Ok(mut v) = visibility.get_mut(screen) {
                v.set_changed();
            }
            let mut stack = vec![screen];
            while let Some(e) = stack.pop() {
                if let Ok(mut list) = children.get_mut(e) {
                    list.set_changed();
                    stack.extend(list.iter());
                }
            }
        }
    }
    shut.retain(|e, _| roots.contains(*e));
    for (root, node) in &roots {
        if node.display != Display::None {
            shut.remove(&root);
            continue;
        }
        if small.contains(&root) {
            continue;
        }
        let frames = shut.entry(root).or_default();
        *frames += 1;
        if *frames < SHUT_FRAMES {
            continue;
        }
        shut.remove(&root);
        // Its size, counted once, up to what is worth it.
        let mut n = 0usize;
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            n += 1;
            if n >= MIN_NODES {
                break;
            }
            if let Ok(c) = children.get(e) {
                stack.extend(c.iter());
            }
        }
        if n >= MIN_NODES {
            commands.entity(root).insert(ChildOf(park));
        } else {
            small.insert(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_kit::tr;
    use crate::ui_kit::{self, KitText, Set};

    /// The app with Bevy's own UI layout, the kit's text and the park.
    fn ui_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::image::ImagePlugin::default(),
            bevy::input::InputPlugin,
            bevy::window::WindowPlugin::default(),
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin,
            UiParkPlugin,
        ));
        ui_kit::install_bare(&mut app);
        app.add_systems(
            PostUpdate,
            ui_kit::draw_kit_text.before(bevy::ui::UiSystems::Prepare),
        );
        app.world_mut().spawn(Camera2d);
        app
    }

    /// The laid-out width of each glyph cell under a kit text.
    fn glyph_widths(app: &App, label: Entity) -> Vec<f32> {
        app.world()
            .get::<Children>(label)
            .into_iter()
            .flatten()
            .map(|&c| {
                app.world()
                    .get::<ComputedNode>(c)
                    .map_or(0.0, |n| n.size().x)
            })
            .collect()
    }

    /// Owner, 2026-12-05: "sometimes craft label goes missing". A word
    /// changed while its screen was parked (shut, and moved under the park
    /// where no UI pass reaches it) is built as new glyph nodes that Bevy's
    /// layout never attaches to their parent: the word is there in the ECS,
    /// and laid out zero wide. The screen opened again, every glyph is laid
    /// out on the first frame it is shown.
    #[test]
    fn a_word_changed_while_parked_is_laid_out_when_its_screen_opens() {
        let mut app = ui_app();
        let root = app
            .world_mut()
            .spawn(Node {
                display: Display::None,
                ..default()
            })
            .id();
        // Big enough to be parked.
        for _ in 0..MIN_NODES {
            app.world_mut().spawn((Node::default(), ChildOf(root)));
        }
        let plaque = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        let label = app
            .world_mut()
            .spawn((
                ui_kit::plaque_label(Set::Stone, tr("craft.craft")),
                ChildOf(plaque),
            ))
            .id();
        for _ in 0..SHUT_FRAMES + 2 {
            app.update();
        }
        assert!(app.world().get::<ChildOf>(root).is_some(), "parked");
        // The word moves while the screen is parked (CRAFT to LOCKED).
        app.world_mut().get_mut::<KitText>(label).unwrap().text = tr("craft.locked");
        app.update();
        // The screen opens.
        app.world_mut().get_mut::<Node>(root).unwrap().display = Display::Flex;
        app.update();
        assert!(app.world().get::<ChildOf>(root).is_none(), "unparked");
        let widths = glyph_widths(&app, label);
        assert!(!widths.is_empty(), "the word's glyphs are built");
        assert!(
            widths.iter().all(|&w| w > 0.0),
            "every glyph laid out on the first frame shown: {widths:?}"
        );
        assert!(app.world().get::<ComputedNode>(label).unwrap().size().x > 0.0);
        // And it stays.
        app.update();
        assert!(glyph_widths(&app, label).iter().all(|&w| w > 0.0));
    }
}
