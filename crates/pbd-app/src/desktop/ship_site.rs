//! A ship hammered together in the dry dock (`vehicle-yards` design 18;
//! the owner: "player still has to go hammer the boat together", "1 layer
//! at a time"). The builder sets a design out as a site
//! (`pbd_app::ships::set_out`); here its built layers are drawn as the
//! ship's own cells and its layers to come as the sites' ghosts, in their
//! ghost materials. F strikes the lowest unbuilt layer with the site
//! system's rules: the tool its material takes (`build::layer_tool`, the
//! best one carried by `hammer::best_striker`), the strokes on the site's
//! own clock (`hammer::StrikeClock`, `building_planner.ron`'s beat and
//! hammer shares), the layer's blocks from the yard's supply crate or the
//! pack (`take_goods`, free in debug mode), and the stroke shown in hand
//! (`SiteStrike`). F on any layer works the lowest unbuilt one. The
//! compass's NEXT PIECE tick and the hammer marker point at the lowest
//! unbuilt layer.

use super::construction::{SiteGhost, SiteTick, Striking};
use super::farm::FarmNote;
use super::menu::Screen;
use super::slots::Hotbar;
use bevy::prelude::*;
use pbd_app::construction::PlannerData;
use pbd_app::planet::PlanetRenderFrame;
use pbd_app::saves::WorldSave;
use pbd_app::ships::{HexShip, Ships, Struck};
use pbd_app::ui_kit::{tr, tr_with};
use pbd_core::building::hammer::{SiteTool, StrikeClock, Striker, best_striker, strokes_for};
use pbd_core::inventory::Item;
use pbd_core::vehicle::hex_ship::ShipDesign;
use pbd_core::vehicle::hex_ship::build;

/// A ship site's drawing: its built cells and its ghosts, by yard.
#[derive(Component)]
pub struct ShipSiteDraw(pub u64);

/// The ship-site layer F works on, and its strokes.
#[derive(Resource, Default)]
pub struct ShipStriking {
    /// The yard and the layer aimed at.
    pub aimed: Option<(u64, i32)>,
    pub strokes: u32,
    clock: StrikeClock,
}

/// Draw every ship site again when the sites change: the built layers as
/// a ship's cells, the lowest unbuilt layer as the ready ghost and the
/// rest as waiting ghosts.
pub fn draw_sites(world: &mut World) {
    let Some(rev) = world.get_resource::<Ships>().map(|s| s.sites_rev) else {
        return;
    };
    let mut last = world.get_resource_or_insert_with(|| DrawnRev(u64::MAX));
    if last.0 == rev {
        return;
    }
    last.0 = rev;
    let old: Vec<Entity> = world
        .query_filtered::<Entity, With<ShipSiteDraw>>()
        .iter(world)
        .collect();
    for e in old {
        world.entity_mut(e).despawn();
    }
    if world.get_resource::<AssetServer>().is_none() {
        return;
    }
    // The sites' own ghost materials, dimmed and pulsed with theirs.
    let ghost_of = |world: &mut World, which: SiteGhost| {
        world
            .query::<(&SiteGhost, &MeshMaterial3d<StandardMaterial>)>()
            .iter(world)
            .find(|(g, _)| **g == which)
            .map(|(_, m)| m.0.clone())
    };
    let ready = ghost_of(world, SiteGhost::Ready);
    let waiting = ghost_of(world, SiteGhost::Waiting);
    let (config, sites) = {
        let ships = world.resource::<Ships>();
        (ships.config.clone(), ships.sites.clone())
    };
    for site in sites {
        let (built, ghost) = site.split();
        let current = site.current();
        let root = world
            .spawn((
                Name::new("Ship site"),
                ShipSiteDraw(site.yard),
                pbd_app::field_light::LitByField,
                pbd_app::field_light::LitLikeTerrain,
                Transform::default(),
                Visibility::default(),
            ))
            .id();
        if !built.is_empty() {
            let meshes = pbd_app::ships::design_meshes(&config, &built);
            pbd_app::ships::draw_cells(world, root, &meshes);
        }
        let (now, later): (ShipDesign, ShipDesign) = (
            ShipDesign {
                cells: ghost
                    .cells
                    .iter()
                    .filter(|(c, _)| Some(c.layer) == current)
                    .map(|(c, b)| (*c, *b))
                    .collect(),
            },
            ShipDesign {
                cells: ghost
                    .cells
                    .iter()
                    .filter(|(c, _)| Some(c.layer) != current)
                    .map(|(c, b)| (*c, *b))
                    .collect(),
            },
        );
        for (part, material) in [(now, ready.clone()), (later, waiting.clone())] {
            let Some(material) = material else { continue };
            if part.is_empty() {
                continue;
            }
            let meshes = pbd_app::ships::design_meshes(&config, &part);
            for (_, buf) in meshes.iter().filter(|(_, b)| !b.positions.is_empty()) {
                let mesh = world
                    .resource_mut::<Assets<Mesh>>()
                    .add(pbd_app::towns::to_mesh(buf));
                let child = world
                    .spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(material.clone()),
                        Transform::default(),
                        bevy::light::NotShadowCaster,
                        bevy::light::NotShadowReceiver,
                    ))
                    .id();
                world.entity_mut(root).add_child(child);
            }
        }
    }
}

#[derive(Resource)]
pub struct DrawnRev(u64);

/// Stand each ship site where it is drawn.
pub fn place_sites(
    frame: Option<Res<PlanetRenderFrame>>,
    ships: Option<Res<Ships>>,
    mut drawn: Query<(&ShipSiteDraw, &mut Transform)>,
) {
    let (Some(frame), Some(ships)) = (frame, ships) else {
        return;
    };
    for (draw, mut transform) in &mut drawn {
        let Some(site) = ships.sites.iter().find(|s| s.yard == draw.0) else {
            continue;
        };
        let pose = site.pose();
        transform.translation = (frame.center + pose.position).as_vec3();
        transform.rotation = pose.orientation.as_quat();
    }
}

/// F on a ship site's layer (design 18), after the sites' own strike: it
/// acts only where that strike has no piece aimed.
#[allow(clippy::too_many_arguments)]
pub fn strike(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    (save, ships, afloat): (
        Option<ResMut<WorldSave>>,
        Option<ResMut<Ships>>,
        Query<&HexShip>,
    ),
    data: Res<PlannerData>,
    mut hotbar: ResMut<Hotbar>,
    (sites_strike, mut shown, mut tick): (
        Res<Striking>,
        ResMut<pbd_app::construction::SiteStrike>,
        ResMut<SiteTick>,
    ),
    (mut note, mut work, crane): (
        ResMut<FarmNote>,
        ResMut<ShipStriking>,
        Res<super::crane::Crane>,
    ),
) {
    let tun = &data.tun;
    let (Some(mut save), Some(mut ships)) = (save, ships) else {
        return;
    };
    if ships.sites.is_empty() || sites_strike.target.is_some() {
        work.aimed = None;
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    // The compass's NEXT PIECE: the nearest site's lowest unbuilt layer.
    let next = ships
        .sites
        .iter()
        .filter_map(|s| pbd_app::ships::site_layer_middle(s, s.current()?))
        .map(|p| p.as_vec3())
        .filter(|p| p.distance(eye) <= tun.ghost_reach_m)
        .min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
    if let Some(at) = next {
        tick.0 = Some(at);
    }
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    // F on any layer of a site works its lowest unbuilt layer (the owner:
    // "instead of this message pop up 'finish layer below' just build it
    // bro"), reached from where the player stands.
    // From the crane (design 21): the hook's platform is the reach's
    // middle, and the crane's F the key.
    let from_hook = crane.on().then_some(crane.hook).flatten();
    let aimed = if let Some(hook) = from_hook {
        ships
            .sites
            .iter()
            .filter_map(|s| pbd_app::ships::hook_target(s, hook, tun.reach_m).map(|t| (s.yard, t)))
            .min_by(|a, b| {
                let d = |t: &Result<i32, f32>| t.as_ref().map_or_else(|d| *d, |_| 0.0);
                d(&a.1).total_cmp(&d(&b.1))
            })
    } else {
        on_foot
            .then(|| {
                ships.sites.iter().find_map(|s| {
                    pbd_app::ships::strike_target(s, eye, look, tun.reach_m).map(|t| (s.yard, t))
                })
            })
            .flatten()
    };
    let (held, tapped) = if crane.on() {
        (crane.build_held, crane.build_tapped)
    } else {
        (
            keys.pressed(KeyCode::KeyF),
            keys.just_pressed(KeyCode::KeyF),
        )
    };
    let key = aimed.and_then(|(y, t)| t.ok().map(|l| (y, l)));
    if key != work.aimed {
        work.aimed = key;
        work.strokes = 0;
    }
    let now = time.elapsed_secs();
    let Some((yard, target)) = aimed.filter(|_| held) else {
        work.clock
            .step(false, 0.0, tun.first_stroke_s, tun.stroke_s);
        return;
    };
    let layer = match target {
        Ok(layer) => layer,
        Err(_) => {
            // Out of reach: the NEXT PIECE tick and the marker point at it.
            if tapped {
                note.say(now, tr("farm.too_far"));
            }
            work.clock
                .step(false, 0.0, tun.first_stroke_s, tun.stroke_s);
            return;
        }
    };
    let Some(site) = ships.sites.iter().find(|s| s.yard == yard).cloned() else {
        return;
    };
    let design = site.design();
    let tool = build::layer_tool(&design, layer);
    let Some(striker) = best_striker(tool, &hotbar.0, |g| {
        pbd_app::survival::striker_broken(&save, g)
    }) else {
        if tapped {
            note.say(
                now,
                match tool {
                    SiteTool::Mallet => tr("site.needs_mallet"),
                    SiteTool::Hammer => tr("site.needs_hammer"),
                },
            );
        }
        return;
    };
    let cells = build::layer_of(&design, layer).cells.len();
    let need = layer_strokes(&ships, tun, cells, striker);
    let landed = work
        .clock
        .step(true, time.delta_secs(), tun.first_stroke_s, tun.stroke_s);
    *shown = pbd_app::construction::SiteStrike {
        striker: Some(striker),
        since_s: work.clock.since_s().unwrap_or(0.0),
        first_s: tun.first_stroke_s,
        beat_s: tun.stroke_s,
        dig_tool: None,
    };
    if landed == 0 {
        return;
    }
    work.strokes = (work.strokes + landed).min(need);
    if work.strokes < need {
        note.say_for(
            now,
            tr_with("site.stroke", &[("n", &work.strokes), ("of", &need)]),
            tun.stroke_s + 0.2,
        );
        return;
    }
    work.strokes = 0;
    // The placing stroke: the layer's blocks from the yard's supply crate
    // where it has one, what it lacks from the pack, as every site.
    let goods = build::layer_bill(&design, layer);
    let supply = pbd_app::construction::supply_of(&save, yard);
    let taken = match supply {
        Some(s) => {
            let hold = pbd_app::chests::read(&save, s.cell, s.layer);
            let (from_crate, from_pack) = pbd_app::construction::split_goods(&hold, &goods);
            match (
                pbd_app::construction::take_from_hold(&hold, &from_crate),
                pbd_app::construction::take_goods(&hotbar.0, &from_pack),
            ) {
                (Ok(h), Ok(pack)) => Ok((pack, Some((s, h)))),
                (_, Err(e)) | (Err(e), _) => Err(e),
            }
        }
        None => pbd_app::construction::take_goods(&hotbar.0, &goods).map(|p| (p, None)),
    };
    let (after, crate_after) = match taken {
        Ok(t) => t,
        Err((good, count)) => {
            let Some(name) = pbd_core::goods::Good::by_code(&good).map(|g| g.name()) else {
                return;
            };
            note.say(
                now,
                tr_with("site.needs", &[("count", &count), ("good", &name)]),
            );
            return;
        }
    };
    let existing: Vec<_> = afloat.iter().map(|s| s.record(&ships.config)).collect();
    let carried = hotbar.0.clone();
    match pbd_app::ships::strike_layer(
        &mut save, &mut ships, &existing, yard, layer, &after, &carried,
    ) {
        Ok(struck) => {
            if let Some((s, hold)) = &crate_after {
                pbd_app::chests::store(&mut save, s.cell, s.layer, hold, &after);
            }
            hotbar.0 = after;
            match struck {
                Struck::Layer => {
                    info!(
                        "SHIP site {yard} layer {layer} built with the {}",
                        striker.code()
                    );
                    note.say(now, tr_with("ship.site.layer", &[("layer", &layer)]));
                }
                Struck::Ship(id) => {
                    info!("SHIP {id} finished at site {yard}");
                    note.say(now, tr("ship.site.done"));
                }
            }
            if pbd_app::survival::spend_striker_wear(&mut save, striker)
                == pbd_core::survival::wear::Spend::Broke
            {
                note.say(
                    now,
                    tr_with("survival.broke", &[("tool", &striker.good().name())]),
                );
            }
        }
        Err(why) => note.say(now, why.text()),
    }
}

/// A layer of `cells` cells' strokes with `striker`: `ships.ron`'s
/// `build`, times the tool's share in `building_planner.ron`.
pub fn layer_strokes(
    ships: &Ships,
    tun: &pbd_core::building::planner::Tunables,
    cells: usize,
    striker: Striker,
) -> u32 {
    strokes_for(
        ships.config.build.strokes(cells),
        tun.hammer_strokes.of(striker),
    )
}

/// The hammer marker over the lowest unbuilt layer of the nearest ship
/// site within the markers' range: its planet-local point and its tool's
/// icon.
pub fn marker(ships: &Ships, eye: Vec3, range_m: f32) -> Option<(Vec3, Item)> {
    ships
        .sites
        .iter()
        .filter_map(|s| {
            let layer = s.current()?;
            let at = pbd_app::ships::site_layer_middle(s, layer)?.as_vec3();
            let tool = build::layer_tool(&s.design(), layer);
            Some((at, tool))
        })
        .filter(|(at, _)| at.distance(eye) <= range_m)
        .min_by(|a, b| a.0.distance(eye).total_cmp(&b.0.distance(eye)))
        .map(|(at, tool)| {
            let striker = match tool {
                SiteTool::Mallet => Striker::Mallet,
                SiteTool::Hammer => Striker::Stone,
            };
            (at, Item::Good(striker.good()))
        })
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ShipStriking>()
        .add_systems(Update, strike.after(super::construction::strike))
        .add_systems(Update, draw_sites)
        .add_systems(
            PostUpdate,
            place_sites
                .after(pbd_app::ships::place_ships)
                .before(bevy::transform::TransformSystems::Propagate),
        );
}
