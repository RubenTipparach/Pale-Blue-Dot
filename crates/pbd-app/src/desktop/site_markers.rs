//! Hammer markers: where to finish (`building-planner` design). The tool a
//! piece wants, drawn as a UI icon over each piece of the player's site that
//! may be built now (`yard::open_pieces`, the compass's own rule), nearest
//! first and capped; the nearest one off screen pinned to the edge with a
//! pointer turned toward it. A fixed pool of nodes on the overlay layer,
//! under every panel, hidden whenever a panel or menu is open.

use super::build_mode::reference;
use super::menu::Screen;
use super::slots::{ItemIcons, paint_icon};
use bevy::prelude::*;
use pbd_app::builds::Builds;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::planet::{PlanetFine, PlanetRenderFrame};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{Set, UiKit, UiLayer};
use pbd_core::building::hammer::{SiteTool, Striker};
use pbd_core::building::{Piece, Shape};
use pbd_core::inventory::{Item, Stack, Tool};

/// One pooled marker, by its slot.
#[derive(Component)]
pub struct SiteMarker(pub usize);

/// The off-screen marker: its icon and its pointer.
#[derive(Component)]
pub struct SiteMarkerEdge;
#[derive(Component)]
pub struct SiteMarkerEdgeIcon;
#[derive(Component)]
pub struct SiteMarkerEdgePointer;

/// The pieces marked now: each one's planet-local aim point and icon.
#[derive(Resource, Default)]
pub struct Marked {
    pub pieces: Vec<(Vec3, Item)>,
    next_s: f32,
    logged: usize,
}

/// The icon a piece shows: the tool it is built with. A dig piece's by the
/// block in its cell (`Tool::for_material`; the shovel while unknown), a
/// stone piece's the mallet, anything else a hammer.
pub fn marker_item(
    piece: &Piece,
    tool: Option<SiteTool>,
    dig: impl Fn(&Piece) -> Option<pbd_core::terrain::Material>,
) -> Item {
    if matches!(piece.shape, Shape::Yard { part, .. } if part.dug()) {
        return Item::Tool(dig(piece).map_or(Tool::Shovel, Tool::for_material));
    }
    match tool {
        Some(SiteTool::Mallet) => Item::Good(Striker::Mallet.good()),
        _ => Item::Good(Striker::Stone.good()),
    }
}

/// Where the off-screen marker sits: from the screen's middle along `dir`
/// (screen space, y down) to `inset` px inside the edge, kept in the middle
/// band of the height (0.3 to 0.7) so it never lands on the compass or the
/// hotbar and reads as "turn this way".
pub fn edge_point(size: Vec2, dir: Vec2, inset: f32) -> Vec2 {
    let half = Vec2::new((size.x * 0.5 - inset).max(0.0), size.y * 0.2);
    let d = dir.try_normalize().unwrap_or(Vec2::Y);
    let t = [
        if d.x.abs() > 1e-6 {
            half.x / d.x.abs()
        } else {
            f32::INFINITY
        },
        if d.y.abs() > 1e-6 {
            half.y / d.y.abs()
        } else {
            f32::INFINITY
        },
    ]
    .into_iter()
    .fold(f32::INFINITY, f32::min);
    size * 0.5 + d * t
}

/// The pool, spawned once: `cap` icons and the edge marker.
pub fn spawn(mut commands: Commands, kit: Res<UiKit>, data: Res<PlannerData>) {
    let m = data.tun.markers;
    let side = m.size_px as f32;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            UiLayer::Overlay.z(),
        ))
        .with_children(|root| {
            for k in 0..m.cap {
                root.spawn((
                    SiteMarker(k),
                    ImageNode::default(),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(side),
                        height: px(side),
                        display: Display::None,
                        ..default()
                    },
                ));
            }
            root.spawn((
                SiteMarkerEdge,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(side),
                    height: px(side),
                    display: Display::None,
                    ..default()
                },
            ))
            .with_children(|edge| {
                edge.spawn((
                    SiteMarkerEdgeIcon,
                    ImageNode::default(),
                    Node {
                        width: px(side),
                        height: px(side),
                        ..default()
                    },
                ));
                // The compass's pointer, turned toward the piece; it points
                // down as drawn.
                let k = (m.size_px / 16).max(1);
                let (w, h) = (7 * k, 6 * k);
                edge.spawn((
                    SiteMarkerEdgePointer,
                    kit.whole(Set::Stone, "compass-pointer"),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(w as f32),
                        height: px(h as f32),
                        left: px((side - w as f32) * 0.5),
                        top: px((side - h as f32) * 0.5),
                        ..default()
                    },
                    UiTransform::default(),
                ));
            });
        });
}

/// Choose the marked pieces every `refresh_s`: the player's site (the one
/// with the nearest open piece among those within `ghost_reach_m`), its
/// open pieces within `range_m`, nearest first, at most `cap`.
#[allow(clippy::too_many_arguments)]
pub fn choose(
    time: Res<Time>,
    sites: Res<Sites>,
    builds: Res<Builds>,
    data: Res<PlannerData>,
    fine: Option<Res<PlanetFine>>,
    save: Option<Res<WorldSave>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut marked: ResMut<Marked>,
) {
    let now = time.elapsed_secs();
    if now < marked.next_s {
        return;
    }
    let m = data.tun.markers;
    marked.next_s = now + m.refresh_s;
    marked.pieces.clear();
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let place = |p: &Piece| {
        (!matches!(p.shape, Shape::Furniture { .. }))
            .then(|| reference(p))
            .flatten()
    };
    let reach = data.tun.ghost_reach_m;
    let site = sites
        .by_id
        .values()
        .filter(|s| {
            s.charted
                .iter()
                .any(|(_, p)| place(p).is_some_and(|at| at.distance(eye) <= reach))
        })
        .filter_map(|s| {
            pbd_core::building::yard::nearest_open(
                s.charted.iter().map(|(_, p)| p),
                &builds.pieces,
                |p| place(p).map(|at| at.distance(eye)),
            )
            .map(|(_, d)| (s, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((site, _)) = site else {
        return;
    };
    let open = pbd_core::building::yard::open_pieces(
        site.charted.iter().map(|(_, p)| p),
        &builds.pieces,
        |p| place(p).map(|at| at.distance(eye)),
        m.range_m,
        m.cap,
    );
    let dig = |p: &Piece| {
        let (Some(fine), Some(save), &Shape::Yard { cell, layer, .. }) =
            (fine.as_deref(), save.as_deref(), &p.shape)
        else {
            return None;
        };
        super::digging::material_of(fine, save, (cell, usize::from(layer)))
    };
    for (p, _) in open {
        let Some(at) = place(p) else { continue };
        let tool = data.costs.tool_of(p).ok().flatten();
        marked.pieces.push((at, marker_item(p, tool, dig)));
    }
    if marked.pieces.len() != marked.logged {
        marked.logged = marked.pieces.len();
        info!("SITE_MARKERS {}", marked.logged);
    }
}

/// Place the pool's nodes each frame: on screen, each marked piece's icon
/// over its aim point; the nearest off screen at the edge with its pointer.
/// Hidden while any panel or menu is open: every panel is a `Screen`, so
/// the markers show only on `Screen::Playing`, on foot.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn place(
    marked: Res<Marked>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    data: Res<PlannerData>,
    icons: Res<ItemIcons>,
    images: Res<Assets<Image>>,
    ui_scale: Option<Res<UiScale>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    mut pool: Query<(&SiteMarker, &mut Node, &mut ImageNode), Without<SiteMarkerEdge>>,
    mut edge: Query<&mut Node, (With<SiteMarkerEdge>, Without<SiteMarker>)>,
    mut edge_icon: Query<&mut ImageNode, (With<SiteMarkerEdgeIcon>, Without<SiteMarker>)>,
    mut pointer: Query<&mut UiTransform, With<SiteMarkerEdgePointer>>,
) {
    let playing = *screen == Screen::Playing && walking.is_some_and(|w| w.active);
    let camera = cameras.iter().find(|(_, c)| c.is_active);
    let scale = ui_scale.map_or(1.0, |s| s.0);
    let side = data.tun.markers.size_px as f32;
    let set = |node: &mut Mut<Node>, shown: Option<Vec2>| {
        let display = if shown.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(at) = shown {
            let (l, t) = (px(at.x - side * 0.5), px(at.y - side * 0.5));
            if node.left != l || node.top != t {
                node.left = l;
                node.top = t;
            }
        }
    };
    let mut off: Option<(Vec2, Item)> = None;
    let size = camera
        .and_then(|(_, c)| c.logical_viewport_size())
        .unwrap_or(Vec2::ONE);
    for (slot, mut node, mut image) in &mut pool {
        let piece = marked.pieces.get(slot.0).filter(|_| playing);
        let spot = piece.zip(camera).map(|(&(at, item), (gt, c))| {
            let render = pbd_app::render_origin::drawn_of(frame.as_deref(), at);
            let seen = c
                .world_to_viewport(gt, render)
                .ok()
                .filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= size.x && p.y <= size.y);
            if seen.is_none() && off.is_none() {
                // Nearest first, so the first off screen is the nearest.
                // Behind the view, the way to turn is left or right.
                let v = gt.affine().inverse().transform_point3(render);
                // In front, the way on the screen's own proportions (NDC
                // times the half size), so a piece far to the side goes to
                // the side edge, not the bottom.
                let ndc = (v.z < 0.0).then(|| c.world_to_ndc(gt, render)).flatten();
                let dir = match ndc {
                    Some(n) if n.is_finite() => Vec2::new(n.x, -n.y) * size * 0.5,
                    _ => Vec2::new(if v.x < 0.0 { -1.0 } else { 1.0 }, 0.0),
                };
                off = Some((dir, item));
            }
            (seen, item)
        });
        if let Some((Some(_), item)) = spot {
            paint_icon(&mut image, Some(Stack::new(item, 1)), &icons, &images);
        }
        set(&mut node, spot.and_then(|(s, _)| s).map(|p| p / scale));
    }
    let edge_at = off.map(|(dir, item)| {
        let at = edge_point(size / scale, dir, data.tun.markers.edge_px as f32);
        if let Ok(mut image) = edge_icon.single_mut() {
            paint_icon(&mut image, Some(Stack::new(item, 1)), &icons, &images);
        }
        if let Ok(mut turn) = pointer.single_mut() {
            // The pointer points down (screen +y) as drawn; turn it from the
            // middle toward the marker and push it out past the icon.
            let d = (at - size / scale * 0.5).try_normalize().unwrap_or(Vec2::Y);
            let rotation = Rot2::radians(d.y.atan2(d.x) - std::f32::consts::FRAC_PI_2);
            let push = d * side * 0.85;
            let translation = Val2::px(push.x, push.y);
            if turn.rotation != rotation || turn.translation != translation {
                turn.rotation = rotation;
                turn.translation = translation;
            }
        }
        at
    });
    if let Ok(mut node) = edge.single_mut() {
        set(&mut node, edge_at);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Marked>()
        .add_systems(PostStartup, spawn.after(super::slots::load_icons))
        .add_systems(
            Update,
            (choose, place).chain().after(super::construction::strike),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::building::shipyard::Part;
    use pbd_core::terrain::Material;

    fn yard(part: Part) -> Piece {
        Piece::new(
            "stone",
            Shape::Yard {
                cell: 1,
                across: 0,
                layer: 200,
                part,
            },
        )
    }

    #[test]
    fn a_dig_piece_shows_the_tool_for_its_block() {
        let dig = yard(Part::SeaCut);
        assert_eq!(
            marker_item(&dig, None, |_| Some(Material::Rock)),
            Item::Tool(Tool::Pickaxe)
        );
        assert_eq!(
            marker_item(&dig, None, |_| Some(Material::Sand)),
            Item::Tool(Tool::Shovel)
        );
        assert_eq!(marker_item(&dig, None, |_| None), Item::Tool(Tool::Shovel));
    }

    #[test]
    fn a_built_piece_shows_its_striker() {
        let wall = yard(Part::DockWall);
        assert_eq!(
            marker_item(&wall, Some(SiteTool::Mallet), |_| None),
            Item::Good(Striker::Mallet.good())
        );
        assert_eq!(
            marker_item(&wall, Some(SiteTool::Hammer), |_| None),
            Item::Good(Striker::Stone.good())
        );
    }

    #[test]
    fn the_edge_marker_sits_inside_the_edge_toward_the_piece() {
        let size = Vec2::new(800.0, 600.0);
        assert_eq!(edge_point(size, Vec2::X, 20.0), Vec2::new(780.0, 300.0));
        assert_eq!(edge_point(size, -Vec2::Y, 20.0), Vec2::new(400.0, 180.0));
        assert_eq!(edge_point(size, Vec2::new(-10.0, 1.0), 20.0).x, 20.0);
        // Down and right: on the right edge, held above the hotbar.
        let low = edge_point(size, Vec2::new(1.0, 1.0), 20.0);
        assert!(low.x <= 780.0 && low.y <= 420.0 + 1e-3);
    }
}
