//! Hammer markers: where to finish (`building-planner` design). The tool a
//! piece wants, drawn as a UI icon over each piece of the player's site that
//! may be built now (`yard::open_pieces`, the compass's own rule), nearest
//! first and capped; the nearest one off screen pinned to the edge with a
//! pointer turned toward it. A fixed pool of nodes on the overlay layer,
//! under every panel, hidden whenever a panel or menu is open.

use super::build_mode::reference;
use super::menu::Screen;
use super::slots::{ICON, ItemIcons, paint_icon};
use bevy::prelude::*;
use pbd_app::builds::Builds;
use pbd_app::construction::{PlannerData, Sites};
use pbd_app::planet::{PlanetFine, PlanetRenderFrame};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::{self, KitText, Localized, Set, UiKit, UiLayer};
use pbd_core::building::hammer::{SiteTool, Striker};
use pbd_core::building::{Piece, Shape};
use pbd_core::inventory::{Item, Stack, Tool};

/// One pooled marker, by its slot.
#[derive(Component)]
pub struct SiteMarker(pub usize);

/// The off-screen marker: its icon and its pointer.
#[derive(Component)]
pub struct SiteMarkerEdge;
/// A badge's tool icon.
#[derive(Component)]
pub struct SiteMarkerIcon;
/// The edge badge's count of pieces that way.
#[derive(Component)]
pub struct SiteMarkerCount;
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

/// Which side the off-screen marker goes to: -1 left, 1 right (the way to
/// turn), and its tilt, -1 (the piece is up) to 1 (down).
pub fn edge_side(dir: Vec2) -> (f32, f32) {
    let side = if dir.x < 0.0 { -1.0 } else { 1.0 };
    let tilt = dir.try_normalize().map_or(0.0, |d| d.y).clamp(-1.0, 1.0);
    (side, tilt)
}

/// Where the off-screen marker's middle sits: `inset` px inside the left or
/// right edge it should turn toward, never low and central, and in the band
/// between the site and missions panels and the hotbar (0.55 to 0.75 of
/// the height), lower for a piece below and higher for one above.
pub fn edge_point(size: Vec2, dir: Vec2, inset: f32, badge: f32) -> Vec2 {
    let (side, tilt) = edge_side(dir);
    let x = if side < 0.0 {
        inset + badge * 0.5
    } else {
        size.x - inset - badge * 0.5
    };
    Vec2::new(x, size.y * (0.65 + 0.1 * tilt))
}

/// A slot-well badge with an icon inside, as the hotbar draws a slot.
fn badge(parent: &mut ChildSpawnerCommands, kit: &UiKit, side: f32, extra: impl Bundle) -> Entity {
    let inset = (side - ICON) * 0.5;
    parent
        .spawn((
            kit.whole(Set::Stone, "slot-idle"),
            Node {
                position_type: PositionType::Absolute,
                width: px(side),
                height: px(side),
                display: Display::None,
                ..default()
            },
            extra,
        ))
        .with_children(|b| {
            b.spawn((
                SiteMarkerIcon,
                ImageNode::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(inset),
                    top: px(inset),
                    width: px(ICON),
                    height: px(ICON),
                    ..default()
                },
            ));
            // How many pieces the badge stands for, in the slot's corner
            // as the hotbar's stack count is.
            b.spawn((
                SiteMarkerCount,
                KitText::new(Localized::empty(), ui_kit::LABEL).outline(ui_kit::INK),
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(1),
                    right: px(1),
                    ..default()
                },
            ));
        })
        .id()
}

/// Merge on-screen markers closer than `width` (a badge's) into one, in
/// the order given (nearest first): each joins the first badge within
/// `width` on both axes, so the badge keeps the nearest piece's place and
/// icon. Each badge: its position, the index of its first piece, and how
/// many pieces it stands for.
pub fn merge(points: &[Vec2], width: f32) -> Vec<(Vec2, usize, u32)> {
    let mut out: Vec<(Vec2, usize, u32)> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        match out
            .iter_mut()
            .find(|(at, _, _)| (*at - *p).abs().max_element() < width)
        {
            Some(badge) => badge.2 += 1,
            None => out.push((*p, i, 1)),
        }
    }
    out
}

/// The arrow's size, UI px: the kit's 12 x 12 `arrow`, at the kit's scale.
const ARROW: (f32, f32) = (12.0, 12.0);

/// The pool, spawned once: `cap` badges and the edge badge with its arrow
/// and count.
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
                badge(root, &kit, side, SiteMarker(k));
            }
            let edge = badge(root, &kit, side, SiteMarkerEdge);
            root.commands().entity(edge).with_children(|e| {
                // The kit's arrow, drawn pointing right, turned the way to
                // go.
                e.spawn((
                    SiteMarkerEdgePointer,
                    kit.whole(Set::Stone, "arrow"),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(ARROW.0),
                        height: px(ARROW.1),
                        left: px((side - ARROW.0) * 0.5),
                        top: px((side - ARROW.1) * 0.5),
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
    ships: Option<Res<pbd_app::ships::Ships>>,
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
    // A ship being hammered together: its lowest unbuilt layer only
    // (`vehicle-yards` design 18).
    if let Some(at) = ships
        .as_deref()
        .and_then(|s| super::ship_site::marker(s, eye, m.range_m))
    {
        marked.pieces.push(at);
    }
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
        let at: Vec<Vec3> = marked.pieces.iter().map(|(at, _)| *at).collect();
        info!("SITE_MARKERS {} {at:?}", marked.logged);
    }
}

/// Place the pool's nodes each frame: on screen, the marked pieces'
/// badges over their aim points, merged where they would overlap; the
/// nearest off screen at the side edge to turn toward, with the arrow and
/// how many are that way. Hidden while any panel or menu is open: every
/// panel is a `Screen`, so the markers show only on `Screen::Playing`, on
/// foot.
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
    mut pool: Query<(&SiteMarker, &mut Node, &Children), Without<SiteMarkerEdge>>,
    mut edge: Query<(&mut Node, &Children), (With<SiteMarkerEdge>, Without<SiteMarker>)>,
    mut icon_nodes: Query<&mut ImageNode, With<SiteMarkerIcon>>,
    mut counts: Query<&mut KitText, With<SiteMarkerCount>>,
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
    let mut dress = |children: &Children, item: Item, n: u32| {
        for c in children.iter() {
            if let Ok(mut image) = icon_nodes.get_mut(c) {
                paint_icon(&mut image, Some(Stack::new(item, 1)), &icons, &images);
            }
            if let Ok(mut text) = counts.get_mut(c) {
                let label = if n > 1 {
                    Localized::verbatim(n.to_string())
                } else {
                    Localized::empty()
                };
                if text.text != label {
                    text.text = label;
                }
            }
        }
    };
    let size = camera
        .and_then(|(_, c)| c.logical_viewport_size())
        .unwrap_or(Vec2::ONE);
    // Each marked piece on screen (UI px), nearest first; the nearest off
    // screen, and how many are off each side.
    let mut seen: Vec<Vec2> = Vec::with_capacity(marked.pieces.len());
    let mut seen_items: Vec<Item> = Vec::with_capacity(marked.pieces.len());
    let mut off: Option<(Vec2, Item)> = None;
    let mut sides = [0u32; 2];
    if let (true, Some((gt, c))) = (playing, camera) {
        for &(at, item) in &marked.pieces {
            let render = pbd_app::render_origin::drawn_of(frame.as_deref(), at);
            let on = c
                .world_to_viewport(gt, render)
                .ok()
                .filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= size.x && p.y <= size.y);
            if let Some(p) = on {
                seen.push(p / scale);
                seen_items.push(item);
                continue;
            }
            // In front, the way on the screen's own proportions (NDC times
            // the half size); behind, left or right.
            let v = gt.affine().inverse().transform_point3(render);
            let ndc = (v.z < 0.0).then(|| c.world_to_ndc(gt, render)).flatten();
            let dir = match ndc {
                Some(n) if n.is_finite() => Vec2::new(n.x, -n.y) * size * 0.5,
                _ => Vec2::new(if v.x < 0.0 { -1.0 } else { 1.0 }, 0.0),
            };
            sides[usize::from(edge_side(dir).0 > 0.0)] += 1;
            if off.is_none() {
                off = Some((dir, item));
            }
        }
    }
    let badges = merge(&seen, side);
    for (slot, mut node, children) in &mut pool {
        let badge = badges.get(slot.0);
        if let Some(&(_, first, n)) = badge {
            dress(children, seen_items[first], n);
        }
        set(&mut node, badge.map(|b| b.0));
    }
    let Ok((mut node, children)) = edge.single_mut() else {
        return;
    };
    let edge_at = off.map(|(dir, item)| {
        let (way, tilt) = edge_side(dir);
        let at = edge_point(size / scale, dir, data.tun.markers.edge_px as f32, side);
        dress(children, item, sides[usize::from(way > 0.0)]);
        if let Ok(mut turn) = pointer.single_mut() {
            // Drawn pointing right; turned out past the badge's outer side,
            // tilted up or down toward the piece.
            let d = Vec2::new(way, tilt * 0.8).normalize();
            let rotation = Rot2::radians(d.y.atan2(d.x));
            let push = Vec2::new(way * ((side + ARROW.0) * 0.5 + 2.0), tilt * side * 0.3);
            let translation = Val2::px(push.x, push.y);
            if turn.rotation != rotation || turn.translation != translation {
                turn.rotation = rotation;
                turn.translation = translation;
            }
        }
        at
    });
    set(&mut node, edge_at);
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
    fn the_edge_marker_sits_at_the_side_to_turn_toward() {
        let size = Vec2::new(800.0, 600.0);
        // Right, level: the right edge, in the band.
        assert_eq!(
            edge_point(size, Vec2::X, 20.0, 24.0),
            Vec2::new(768.0, 390.0)
        );
        // Left and far below: still the left edge, never low and central.
        let low = edge_point(size, Vec2::new(-1.0, 50.0), 20.0, 24.0);
        assert_eq!(low.x, 32.0);
        assert!(low.y <= 600.0 * 0.75 + 1e-3);
        // Straight up: a side edge, high in the band.
        let up = edge_point(size, -Vec2::Y, 20.0, 24.0);
        assert!(up.x == 32.0 || up.x == 768.0);
        assert!(up.y >= 600.0 * 0.55 - 1e-3);
        assert_eq!(edge_side(Vec2::new(-3.0, 0.0)), (-1.0, 0.0));
    }

    #[test]
    fn overlapping_markers_merge_into_the_nearest() {
        // Nearest first: the second and third sit within a badge of the
        // first, the fourth is clear of it.
        let points = [
            Vec2::new(100.0, 100.0),
            Vec2::new(110.0, 95.0),
            Vec2::new(80.0, 120.0),
            Vec2::new(200.0, 100.0),
        ];
        let badges = merge(&points, 24.0);
        assert_eq!(
            badges,
            vec![
                (Vec2::new(100.0, 100.0), 0, 3),
                (Vec2::new(200.0, 100.0), 3, 1)
            ]
        );
        // Exactly a badge apart: two badges.
        assert_eq!(merge(&[Vec2::ZERO, Vec2::new(24.0, 0.0)], 24.0).len(), 2);
        assert!(merge(&[], 24.0).is_empty());
    }
}
